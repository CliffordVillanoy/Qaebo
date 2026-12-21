import { test, expect } from '@playwright/test';
import { mockIpc } from './ipc';
import { openChat, addMenu } from './helpers';

test('Privacy pane opens from Settings', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await openChat(page);
  await addMenu(page, 'Settings');
  await page.getByRole('button', { name: 'View details' }).first().click();
  await expect(page.getByRole('heading', { name: 'About privacy' })).toBeVisible();
});

test('Licences pane opens from Settings, About', async ({ page }) => {
  await mockIpc(page, { installed: true });
  await openChat(page);
  await addMenu(page, 'Settings');
  await page.getByRole('button', { name: 'View details' }).last().click();
  await expect(page.getByRole('heading', { name: 'Licences and third-party notices' })).toBeVisible();
});
