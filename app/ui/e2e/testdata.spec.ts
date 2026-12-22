import { test, expect, type Page } from '@playwright/test';
import { mockIpc, type Poll } from './ipc';
import { openChat, send, callsOf } from './helpers';

const DATA = '[\n  {\n    "name": "Alex Sample",\n    "email": "alex.sample1@example.com"\n  }\n]\n';
const NOTE = 'Synthetic data. Not real people or accounts. Assumed 10 rows. Assumed JSON.';
const KIND = 'Test data';

const done = (text: string, note = NOTE): Poll[] => [
  { delta: '', trimmed: false, end: null, error: null, kind: KIND },
  { delta: text, trimmed: false, end: 'done', error: null, kind: KIND, note },
];

async function ask(page: Page, text = 'Generate test data for users'): Promise<void> {
  await openChat(page);
  await send(page, text);
}

const sentTurns = async (page: Page) => ((await callsOf(page, 'chat_send')) as { request: { turns: { role: string; text: string }[] } }[]).at(-1)!.request.turns;

test('test data shows with its note; Save files the data only, under Test data', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: done(DATA) });
  await ask(page);
  await expect(page.locator('.bubble', { hasText: 'alex.sample1@example.com' })).toBeVisible();
  await expect(page.getByText(NOTE)).toBeVisible();
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await page.locator('.dlg-box').getByRole('button', { name: 'Save', exact: true }).click();
  await expect.poll(async () => ((await callsOf(page, 'artifact_save')) as { artifact: { cat: string; body: string } }[]).map((c) => [c.artifact.cat, c.artifact.body])).toContainEqual([KIND, DATA]);
});

test('a refused request shows the refusal card, and the safe option only fills the chat box', async ({ page }) => {
  const reason = "I can't create real credentials, keys or account numbers. I can use clear placeholders instead.";
  await mockIpc(page, { installed: true, sendError: `refused:Test data:${reason}`, polls: done(DATA) });
  await ask(page, 'test data with real API keys');
  await expect(page.getByRole('alert')).toContainText('Qaebo can not do that');
  await expect(page.getByRole('alert')).toContainText(reason);
  await expect(page.locator('.row.qaebo .bubble')).toHaveCount(0);
  await page.getByRole('button', { name: 'Use the safe option' }).click();
  await expect(page.getByRole('textbox', { name: 'Message' })).toHaveValue('Generate test data for ');
  expect(await callsOf(page, 'chat_send')).toHaveLength(1);
});

test('output refused after the scan shows nothing, and the refused request is not sent again', async ({ page }) => {
  const reason = "I couldn't make this data safely. Try fewer or simpler fields.";
  await mockIpc(page, {
    installed: true,
    scripts: [
      [
        { delta: '', trimmed: false, end: null, error: null, kind: KIND },
        { delta: '', trimmed: false, end: null, error: 'refused', kind: KIND, note: reason },
      ],
      done(DATA),
    ],
  });
  await ask(page, 'test data with a secret field');
  await expect(page.getByRole('alert')).toContainText(reason);
  await expect(page.locator('.row.qaebo .bubble')).toHaveCount(0);
  await send(page, 'Generate test data for orders');
  await expect(page.getByText(NOTE)).toBeVisible();
  expect((await sentTurns(page)).map((t) => t.text)).toEqual(['Generate test data for orders']);
});

test('a format error offers Try again, which asks again', async ({ page }) => {
  await mockIpc(page, { installed: true, scripts: [[{ delta: '', trimmed: false, end: null, error: 'format', kind: KIND }], done(DATA)] });
  await ask(page);
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByText(NOTE)).toBeVisible();
});

test('markup in the data stays text', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: done('comment\r\n<b>qaebo-marker</b>\r\n') });
  await ask(page);
  await expect(page.locator('.bubble', { hasText: '<b>qaebo-marker</b>' })).toBeVisible();
  await expect(page.locator('.bubble b')).toHaveCount(0);
});
