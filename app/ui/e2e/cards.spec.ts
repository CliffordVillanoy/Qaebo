import { test, expect, type Page } from '@playwright/test';
import { mockIpc } from './ipc';
import { openChat, addMenu, callsOf, failSaves } from './helpers';

// Notes, Tasks and Artifacts save through the sync helper, which reports a failed save.
async function newNote(page: Page): Promise<void> {
  await addMenu(page, 'Menu');
  await page.getByRole('button', { name: 'Notes' }).first().click();
  await page.getByRole('button', { name: 'New note' }).click();
  await page.getByRole('textbox', { name: 'Note title' }).fill('Login checks');
}

test('"Could not save" shows when a save fails', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await openChat(page);
  await failSaves(page, 'disk_full');
  await newNote(page);
  await expect(page.getByText('Could not save')).toBeVisible();
});

test('"Data needs repair" shows when saved data is unreadable, and Repair runs the repair', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await openChat(page);
  await failSaves(page, 'needs_repair');
  await newNote(page);
  await expect(page.getByText('Qaebo’s data needs repair')).toBeVisible();
  await expect(page.getByText('Some saved data could not be read. Repair keeps what it can and never touches your artifacts.')).toBeVisible();
  await page.getByRole('button', { name: 'Repair', exact: true }).click();
  await expect.poll(async () => (await callsOf(page, 'storage_repair')).length).toBe(1);
});
