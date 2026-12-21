import { test, expect } from '@playwright/test';
import { mockIpc, type Poll } from './ipc';
import { openChat, send, callsOf } from './helpers';

/** What the core sends for a validated artifact: nothing while it works, then the whole Markdown, always with its category. */
const result = (kind: string, markdown: string): Poll[] => [
  { delta: '', trimmed: false, end: null, error: null, kind },
  { delta: markdown, trimmed: false, end: 'done', error: null, kind },
];

const KINDS = [
  { request: 'Draft test cases for login', category: 'Test cases', markdown: '# Test cases\n\n## TC-1: Valid sign in\n\n- Priority: High\n- Type: Functional' },
  { request: 'Plan my testing for checkout', category: 'Test plans', markdown: '# Test plans\n\n## Objectives\n\n- Check login works' },
  { request: 'Review the requirement and find gaps', category: 'Requirement analysis', markdown: '# Requirement analysis\n\n## Ambiguities\n\n- What is a valid password?' },
  { request: 'Write a test strategy for the app', category: 'Test strategy', markdown: '# Test strategy\n\n## Levels\n\n- Unit' },
];

for (const { request, category, markdown } of KINDS) {
  test(`${category}: the result shows whole, and Save files it under ${category}`, async ({ page }) => {
    await mockIpc(page, { installed: true, polls: result(category, markdown) });
    await openChat(page);
    await send(page, request);
    const first = markdown.split('\n')[0];
    await expect(page.getByText(first, { exact: false })).toBeVisible();
    await expect(page.getByText(markdown.split('\n').at(-1) ?? '')).toBeVisible();
    await page.getByRole('button', { name: 'Save' }).click();
    await expect(page.getByRole('combobox', { name: 'Category' })).toHaveValue(category);
    await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
    await expect
      .poll(async () => ((await callsOf(page, 'artifact_save')) as { artifact: { cat: string; body: string } }[]).some((c) => c.artifact.cat === category && c.artifact.body === markdown))
      .toBe(true);
  });
}

test('the Response style goes with the request', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: result('Test cases', '# Test cases') });
  await openChat(page);
  await send(page, 'Draft test cases for login');
  await expect(page.getByText('# Test cases')).toBeVisible();
  const [call] = (await callsOf(page, 'chat_send')) as { request: { style: string } }[];
  expect(call.request.style).toBe('default');
});

test('output that fails the schema shows the format card, saves nothing, and Try again asks again', async ({ page }) => {
  const bad: Poll[] = [{ delta: '', trimmed: false, end: null, error: 'format', kind: 'Test cases' }];
  await mockIpc(page, { installed: true, scripts: [bad, result('Test cases', '# Test cases\n\n## TC-1: Valid sign in')] });
  await openChat(page);
  await send(page, 'Draft test cases for login');
  await expect(page.getByText('I could not format that')).toBeVisible();
  await expect(page.getByText('The answer came out in a shape I cannot show.')).toBeVisible();
  expect(await callsOf(page, 'artifact_save')).toHaveLength(0);
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByText('TC-1: Valid sign in')).toBeVisible();
  const sends = (await callsOf(page, 'chat_send')) as { request: { turns: { role: string; text: string }[] } }[];
  expect(sends).toHaveLength(2);
  expect(sends[1].request.turns.at(-1)).toEqual({ role: 'user', text: 'Draft test cases for login' });
});

test('Stop discards a structured answer: "Stopped.", no Resume', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: [{ delta: '', trimmed: false, end: null, error: null, kind: 'Test cases' }] });
  await openChat(page);
  await send(page, 'Draft test cases for login');
  await expect.poll(async () => (await callsOf(page, 'chat_poll')).length).toBeGreaterThan(1);
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Stopped.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Resume' })).toBeHidden();
});

test('markup in a result is shown as text and never runs', async ({ page }) => {
  const hostile = '# Test cases\n\n## TC-1: <img src="x-attack" onerror="window.pwned=1"> <script>window.pwned=1</script>';
  await mockIpc(page, { installed: true, polls: result('Test cases', hostile) });
  await openChat(page);
  await send(page, 'Draft test cases for login');
  await expect(page.getByText('<script>window.pwned=1</script>', { exact: false })).toBeVisible();
  expect(await page.locator('img[src="x-attack"]').count()).toBe(0);
  expect(await page.evaluate(() => (window as unknown as { pwned?: number }).pwned)).toBeUndefined();
});
