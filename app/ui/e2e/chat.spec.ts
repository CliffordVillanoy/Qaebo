import { test, expect } from '@playwright/test';
import { mockIpc } from './ipc';
import { openChat, send, callsOf } from './helpers';

const part = { delta: 'Hello ', trimmed: false, end: null, error: null } as const;
const rest = { delta: 'world', trimmed: false, end: 'done', error: null } as const;

test('send a message and see the streamed reply', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: [part, rest] });
  await openChat(page);
  await send(page, 'Draft test cases for login');
  await expect(page.getByText('Hello world')).toBeVisible();
  const [request] = (await callsOf(page, 'chat_send')) as { request: { turns: { role: string; text: string }[] } }[];
  expect(request.request.turns.at(-1)).toEqual({ role: 'user', text: 'Draft test cases for login' });
});

test('Stop keeps the text so far, Resume continues from it', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: [part] });
  await openChat(page);
  await send(page, 'Plan my testing for checkout');
  await expect(page.getByText('Hello')).toBeVisible();
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Hello')).toBeVisible();
  await page.getByRole('button', { name: 'Resume' }).click();
  await expect.poll(async () => (await callsOf(page, 'chat_send')).length).toBe(2);
  const calls = (await callsOf(page, 'chat_send')) as { request: { turns: { role: string; text: string }[] } }[];
  expect(calls[1].request.turns.at(-1)?.role).toBe('assistant');
  expect(calls[1].request.turns.at(-1)?.text).toContain('Hello');
});

test('Copy shows "Copied", Save opens the save dialog and stores the artifact', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await mockIpc(page, { installed: true, polls: [part, rest] });
  await openChat(page);
  await send(page, 'Draft test cases for login');
  await expect(page.getByText('Hello world')).toBeVisible();
  await page.getByRole('button', { name: 'Copy' }).nth(1).click();
  await expect(page.getByText('Copied')).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('Hello world');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText('Save to Artifacts')).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await callsOf(page, 'artifact_save')).length).toBe(1);
});
