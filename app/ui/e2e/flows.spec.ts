import { test, expect, type Page } from '@playwright/test';
import { mockIpc, type Poll } from './ipc';
import { openChat, send, callsOf, commandsCalled } from './helpers';

const card = {
  title: 'Urgent-change analysis',
  basis: '1 hour · Payments',
  must: [
    { text: 'Pay with a valid card', mins: 15, risk: 'high' },
    { text: 'No duplicate charge after a retry', mins: 20, risk: 'high' },
  ],
  defer: [{ text: 'Refund keeps the order status correct', mins: 20, risk: 'low' }],
  summary: 'A change to payments. The must-do checks take about 35 min.',
  impacted: ['Checkout and payment'],
  plan: [
    { at: '0–15 min', text: 'Pay with a valid card' },
    { at: '15–35 min', text: 'No duplicate charge after a retry' },
    { at: '35–50 min', text: 'Write up results and tell the team' },
  ],
  assumptions: ['You have about 1 hour.'],
  notCovered: ['Performance and load.'],
};
const ticket = {
  title: 'Checkout – Pay button does nothing – on the second click',
  platform: 'Web · Frontend',
  env: 'Test',
  build: '2.4.1',
  sev: 'High',
  pri: 'Highest',
  steps: '1. open\n2. click pay',
  exp: 'Paid',
  act: 'Nothing happens',
  basis: 'Based on your answers.',
};

const done = (kind: string, payload: object): Poll[] => [
  { delta: '', trimmed: false, end: null, error: null, kind },
  { delta: JSON.stringify(payload), trimmed: false, end: 'done', error: null, kind },
];
const URGENT = 'Urgent test items';
const BUG = 'Bug tickets';

/** Rows with a hint line are named "High Main feature broken", so match the start of the name. */
const pick = async (page: Page, chip: string, button = 'Next') => {
  await page
    .getByRole('button', { name: new RegExp(`^${chip}( |$)`) })
    .first()
    .click();
  await page.getByRole('button', { name: button, exact: true }).click();
};

async function startUrgent(page: Page): Promise<void> {
  await openChat(page);
  await page.keyboard.press('Alt+2');
  await send(page, 'urgent change to the payment retry');
}

test('urgent flow: three questions go to the core, then the ranked card shows and Save files it', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: done(URGENT, card) });
  await startUrgent(page);
  await expect(page.getByText('How much time do you have?')).toBeVisible();
  await pick(page, '1 hour');
  await pick(page, 'Payments');
  await expect(page.getByText('Question 3 of 3')).toBeVisible();
  await pick(page, 'Yes', 'Proceed');
  await expect(page.getByText('Urgent-change analysis')).toBeVisible();
  await expect(page.locator('.uc-text', { hasText: 'Pay with a valid card' })).toBeVisible();
  const start = (await callsOf(page, 'flow_start')) as { request: { kind: string; topic: string } }[];
  expect(start[0].request).toEqual({ kind: 'urgent', topic: 'urgent change to the payment retry' });
  expect(await commandsCalled(page)).toContain('flow_finish');
  expect(await callsOf(page, 'chat_send')).toHaveLength(0);
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => ((await callsOf(page, 'artifact_save')) as { artifact: { cat: string } }[]).some((c) => c.artifact.cat === URGENT)).toBe(true);
});

test('urgent flow: Skip, and Back keeps the answer', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: done(URGENT, card) });
  await startUrgent(page);
  await pick(page, '3 hours');
  await page.getByRole('button', { name: 'Skip' }).click();
  await page.getByRole('button', { name: 'Back' }).click();
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(page.getByRole('button', { name: /^3 hours/ })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await page.getByRole('button', { name: 'Skip' }).click();
  await page.getByRole('button', { name: 'Skip' }).click();
  await expect(page.getByText('Urgent-change analysis')).toBeVisible();
  await expect(page.getByText('Skipped').first()).toBeVisible();
});

test('urgent flow: Esc ends the questions with "Stopped." and tells the core', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await startUrgent(page);
  await expect(page.getByText('How much time do you have?')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByText('Stopped.')).toBeVisible();
  expect(await commandsCalled(page)).toContain('flow_cancel');
});

test('urgent flow: Stop while the card is written shows "Stopped." and no card', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: [{ delta: '', trimmed: false, end: null, error: null, kind: URGENT }] });
  await startUrgent(page);
  await pick(page, '1 hour');
  await pick(page, 'Payments');
  await pick(page, 'Yes', 'Proceed');
  await expect.poll(async () => (await callsOf(page, 'chat_poll')).length).toBeGreaterThan(1);
  await page.getByRole('button', { name: 'Stop' }).click();
  await expect(page.getByText('Stopped.')).toBeVisible();
  await expect(page.getByText('Urgent-change analysis')).toBeHidden();
  expect(await callsOf(page, 'chat_stop')).toHaveLength(1);
});

test('urgent flow: a format error shows the card, nothing is saved, Try again asks the core again', async ({ page }) => {
  const bad: Poll[] = [{ delta: '', trimmed: false, end: null, error: 'format', kind: URGENT }];
  await mockIpc(page, { installed: true, scripts: [bad, done(URGENT, card)] });
  await startUrgent(page);
  await pick(page, '1 hour');
  await pick(page, 'Payments');
  await pick(page, 'Yes', 'Proceed');
  await expect(page.getByText('I could not format that')).toBeVisible();
  expect(await callsOf(page, 'artifact_save')).toHaveLength(0);
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByText('Urgent-change analysis')).toBeVisible();
  expect(await callsOf(page, 'flow_finish')).toHaveLength(2);
  expect(await callsOf(page, 'flow_start')).toHaveLength(1);
});

test('urgent flow: text in the card is shown as text and never runs', async ({ page }) => {
  const hostile = { ...card, must: [{ text: '<img src="x" onerror="window.pwned=1"> [a](http://evil)', mins: 15, risk: 'high' }, card.must[1]] };
  await mockIpc(page, { installed: true, polls: done(URGENT, hostile) });
  await startUrgent(page);
  await pick(page, '1 hour');
  await pick(page, 'Payments');
  await pick(page, 'Yes', 'Proceed');
  await expect(page.getByText('<img src="x"', { exact: false })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { pwned?: number }).pwned)).toBeUndefined();
  expect(await page.locator('img[src="x"]').count()).toBe(0);
});

async function answerBug(page: Page, platform: string): Promise<void> {
  await openChat(page);
  await send(page, 'write a bug ticket for the pay button');
  await pick(page, platform);
  if (platform === 'Web') await pick(page, 'Frontend');
  await pick(page, 'Test');
  await page.getByRole('textbox', { name: 'Which build or version?' }).fill('2.4.1');
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await pick(page, 'High');
  await pick(page, 'Highest');
  await page.getByRole('textbox', { name: 'What are the test steps?' }).fill('open\nclick pay');
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await page.getByRole('textbox', { name: 'What did you expect?' }).fill('Paid');
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await page.getByRole('textbox', { name: 'What actually happened?' }).fill('Nothing happens');
  await page.getByRole('button', { name: 'Proceed', exact: true }).click();
}

test('bug flow: nine questions, then the ticket shows its fields, Copy ticket and Save work', async ({ page }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await mockIpc(page, { installed: true, polls: done(BUG, ticket) });
  await answerBug(page, 'Web');
  await expect(page.getByRole('textbox', { name: 'Summary' })).toHaveValue(ticket.title);
  await expect(page.getByText('Web · Frontend', { exact: true })).toBeVisible();
  await expect(page.getByText('2.4.1', { exact: true })).toBeVisible();
  const asked = (await callsOf(page, 'flow_answer')) as { value: string | null }[];
  expect(asked.map((a) => a.value)).toEqual(['Web', 'Frontend', 'Test', '2.4.1', 'High', 'Highest', 'open\nclick pay', 'Paid', 'Nothing happens']);
  await page.getByRole('button', { name: 'Copy ticket' }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(`Summary: ${ticket.title}`);
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => ((await callsOf(page, 'artifact_save')) as { artifact: { cat: string } }[]).some((c) => c.artifact.cat === BUG)).toBe(true);
});

test('bug flow: an API bug is not asked frontend or backend (eight questions)', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: done(BUG, { ...ticket, platform: 'API' }) });
  await openChat(page);
  await send(page, 'bug report for the orders endpoint');
  await pick(page, 'API');
  await expect(page.getByText('Which environment?')).toBeVisible();
  await expect(page.getByText('Question 2 of 8')).toBeVisible();
});

test('bug flow: every question skipped still gives a ticket with "Not provided"', async ({ page }) => {
  await mockIpc(page, { installed: true, polls: done(BUG, { title: 'Bug in the product', platform: 'Not provided', basis: 'Some answers were skipped.' }) });
  await openChat(page);
  await send(page, 'defect in checkout');
  for (let i = 0; i < 9; i++) await page.getByRole('button', { name: 'Skip' }).click();
  await expect(page.getByRole('textbox', { name: 'Summary' })).toHaveValue('Bug in the product');
  await expect(page.getByText('Not provided').first()).toBeVisible();
  await expect(page.getByText('Some answers were skipped.')).toBeVisible();
});
