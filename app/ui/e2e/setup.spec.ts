import { test, expect } from '@playwright/test';
import { mockIpc } from './ipc';
import { commandsCalled } from './helpers';

test('first run: bundled model, model step, folder step, download, done', async ({ page }) => {
  await mockIpc(page, { setup: true });
  await page.goto('/');
  await expect(page.getByText('Choose Qaebo setup')).toBeVisible();
  await page.getByText('Bundled AI model').click();
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.getByText('Hi, I’m Qaebo.')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.getByText('Choose Qaebo’s AI model')).toBeVisible();
  await expect(page.getByText('Recommended for your PC · about 2.5 GB')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.getByText('Choose a storage folder')).toBeVisible();
  await page.getByRole('button', { name: 'Download' }).click();
  await expect(page.getByText('Qaebo’s setup is successful')).toBeVisible();
  expect(await commandsCalled(page)).toEqual(expect.arrayContaining(['folder_use', 'model_download_start', 'model_switch']));
});

test('folder step: a Windows folder is refused, the default-folder link clears it', async ({ page }) => {
  await mockIpc(page, { setup: true, folderIssue: 'system_folder', pickedFolder: 'C:\\Windows' });
  await page.goto('/');
  await page.getByText('Bundled AI model').click();
  for (let i = 0; i < 3; i++) await page.getByRole('button', { name: 'Next' }).click();
  await page.getByRole('button', { name: 'Browse' }).click();
  await expect(page.getByText('Qaebo can not use this folder. Windows folders are not allowed.')).toBeVisible();
  await page.getByText('Use the default folder').click();
  await expect(page.getByText('Qaebo can not use this folder. Windows folders are not allowed.')).toBeHidden();
  expect(await commandsCalled(page)).toContain('folder_default');
});
