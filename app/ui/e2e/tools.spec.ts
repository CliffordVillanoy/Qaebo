import { test, expect, type Page } from '@playwright/test';
import { mockIpc, type IpcOptions, type Poll } from './ipc';
import { openChat, send, addMenu, callsOf, failSaves } from './helpers';

const REPLY: Poll[] = [{ delta: 'Sure.', trimmed: false, end: 'done', error: null }];

async function start(page: Page, options: IpcOptions = {}): Promise<void> {
  await mockIpc(page, { installed: true, polls: REPLY, ...options });
  await openChat(page);
}

test('a listed tool is opened by id and never sent to the model, now or later', async ({ page }) => {
  await start(page);
  await send(page, 'Please open VS Code');
  await send(page, 'open the browser');
  await expect.poll(() => callsOf(page, 'tool_open')).toEqual([{ id: 'vscode' }, { id: 'browser' }]);
  expect(await callsOf(page, 'chat_send')).toHaveLength(0);
  await expect(page.getByText(/find|is not installed/)).toHaveCount(0);
  await send(page, 'What is a smoke test?');
  await expect(page.locator('.row.qaebo .bubble')).toHaveText('Sure.');
  const [{ request }] = (await callsOf(page, 'chat_send')) as { request: { turns: { text: string }[] } }[];
  expect(request.turns.map((t) => t.text)).toEqual(['What is a smoke test?']);
});

test('a missing tool shows the line, and its button opens the official website', async ({ page }) => {
  await start(page, { toolResult: 'not_installed' });
  await send(page, 'open vscode');
  await expect(page.getByText("Qaebo can't find VS Code on this computer.")).toBeVisible();
  await page.getByRole('button', { name: 'Open official website' }).click();
  await expect.poll(() => callsOf(page, 'tool_website')).toEqual([{ id: 'vscode' }]);
});

test('a missing Notepad has no website button', async ({ page }) => {
  await start(page, { toolResult: 'not_installed' });
  await send(page, 'open notepad');
  await expect(page.getByText("Qaebo can't find Notepad on this computer.")).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open official website' })).toHaveCount(0);
});

test('a tool that does not start says so', async ({ page }) => {
  await start(page, { openError: 'launch_failed' });
  await send(page, 'open Postman');
  await expect(page.getByText("Qaebo can't open Postman.")).toBeVisible();
});

test('a tool that is not on the list opens nothing and keeps the old line', async ({ page }) => {
  await start(page);
  await send(page, 'open Slack');
  await expect(page.getByText('Slack is not installed.')).toBeVisible();
  await expect.poll(async () => (await callsOf(page, 'chat_send')).length).toBe(1);
  expect(await callsOf(page, 'tool_open')).toHaveLength(0);
});

test('an answer to a guided-flow question opens nothing', async ({ page }) => {
  await start(page);
  await send(page, 'write a bug report');
  await expect(page.getByText('Which platform?')).toBeVisible();
  await send(page, 'open browser');
  await expect(page.getByText('Frontend or backend?').or(page.getByText('Which environment?'))).toBeVisible();
  expect(await callsOf(page, 'tool_open')).toHaveLength(0);
});

async function newNote(page: Page): Promise<void> {
  await addMenu(page, 'Menu');
  await page.getByRole('button', { name: 'Notes' }).first().click();
  await page.getByRole('button', { name: 'New note' }).click();
  await page.getByRole('textbox', { name: 'Note text' }).fill('Login steps');
}

const noteCommands = (page: Page) => page.evaluate(() => window.__ipc.calls.filter((c) => c.command === 'note_save' || c.command === 'note_open').map((c) => c.command));

test('Open in Notepad saves the pending edit first, then opens that note', async ({ page }) => {
  await start(page);
  await newNote(page);
  // Pressed before the autosave delay has passed.
  await page.getByRole('button', { name: 'Open in Notepad' }).click();
  await expect.poll(() => callsOf(page, 'note_open')).toHaveLength(1);
  const commands = await noteCommands(page);
  expect(commands.at(-1)).toBe('note_open');
  const saves = (await callsOf(page, 'note_save')) as { note: { id: number; body: string } }[];
  expect(saves.at(-1)!.note.body).toBe('Login steps');
  expect(await callsOf(page, 'note_open')).toEqual([{ id: saves.at(-1)!.note.id }]);
});

test('a note that does not open says so', async ({ page }) => {
  await start(page, { openError: 'not_found' });
  await newNote(page);
  await page.getByRole('button', { name: 'Open in Notepad' }).click();
  await expect(page.getByText("Qaebo can't open this note.")).toBeVisible();
});

test('the chat reply for a saved note opens it too', async ({ page }) => {
  await start(page);
  await page.keyboard.press('Alt+3'); // Note mode
  await send(page, 'Note: check the logout link');
  await page.getByRole('button', { name: 'Open in Notepad' }).click();
  await expect.poll(() => callsOf(page, 'note_open')).toHaveLength(1);
});

test('notes changed in Notepad are read again when the window gets focus', async ({ page }) => {
  await start(page);
  await newNote(page);
  await expect(page.getByText('Saved just now')).toBeVisible();
  await page.evaluate(() => {
    window.__ipc.notes[0].body = 'Changed in Notepad';
    window.dispatchEvent(new Event('focus'));
  });
  await expect(page.getByRole('textbox', { name: 'Note text' })).toHaveValue('Changed in Notepad');
});

test('notes are not read again while a save has failed', async ({ page }) => {
  await start(page);
  await newNote(page);
  await expect(page.getByText('Saved just now')).toBeVisible();
  await failSaves(page, 'unreadable');
  await page.getByRole('textbox', { name: 'Note text' }).fill('Typed over an unreadable file');
  await expect(page.getByText('Could not save')).toBeVisible();
  const reads = (await callsOf(page, 'note_list')).length;
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await page.waitForTimeout(200); // the listener is async: give a wrong read the time to happen
  expect(await callsOf(page, 'note_list')).toHaveLength(reads);
});
