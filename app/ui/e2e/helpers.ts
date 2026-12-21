import type { Page } from '@playwright/test';

export async function openChat(page: Page): Promise<void> {
  await page.goto('/');
  await page.getByRole('button', { name: 'Open chat with Qaebo' }).click();
}

export async function send(page: Page, text: string): Promise<void> {
  await page.getByRole('textbox', { name: 'Message' }).fill(text);
  await page.getByRole('button', { name: 'Send' }).click();
}

/** Opens an entry of the "Add" menu, for example Settings or Menu. */
export async function addMenu(page: Page, item: string): Promise<void> {
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await page.getByRole('menuitem', { name: item }).click();
}

export const commandsCalled = (page: Page) => page.evaluate(() => window.__ipc.calls.map((c) => c.command));
export const callsOf = (page: Page, command: string) => page.evaluate((c) => window.__ipc.calls.filter((x) => x.command === c).map((x) => x.args), command);

/** From now on every save fails with this storage code, like a full disk or unreadable data. */
export const failSaves = (page: Page, code: string) => page.evaluate((c) => void (window.__ipc.storage = c), code);
