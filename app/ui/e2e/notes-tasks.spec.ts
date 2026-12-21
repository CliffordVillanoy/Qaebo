import { test, expect } from '@playwright/test';
import { mockIpc } from './ipc';
import { openChat, addMenu, callsOf } from './helpers';

test('Notes: new note is saved with its title and text', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await openChat(page);
  await addMenu(page, 'Menu');
  await page.getByRole('button', { name: 'Notes' }).first().click();
  await expect(page.getByText('No notes yet. Select New note to start one.')).toBeVisible();
  await page.getByRole('button', { name: 'New note' }).click();
  await page.getByRole('textbox', { name: 'Note title' }).fill('Login checks');
  await page.getByRole('textbox', { name: 'Note text' }).fill('Wrong password shows an error.');
  await expect(page.getByText('Saved')).toBeVisible();
  await expect
    .poll(async () =>
      ((await callsOf(page, 'note_save')) as { note: { title: string; text?: string; body?: string } }[]).some(
        (c) => c.note.title === 'Login checks' && JSON.stringify(c.note).includes('Wrong password'),
      ),
    )
    .toBe(true);
});

test('Tasks: a new task is listed and saved', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await openChat(page);
  await addMenu(page, 'Menu');
  await page.getByRole('button', { name: 'Tasks' }).first().click();
  await expect(page.getByText('No open tasks. Add one above.')).toBeVisible();
  await page.getByRole('textbox', { name: 'Add a task' }).fill('Check session refresh');
  await page.getByRole('textbox', { name: 'Add a task' }).press('Enter');
  await expect(page.locator('.modal-backdrop[data-open="true"]').getByText('Check session refresh')).toBeVisible();
  await expect(page.getByText('No open tasks. Add one above.')).toBeHidden();
  await expect.poll(async () => (await callsOf(page, 'task_save')).length).toBeGreaterThan(0);
});
