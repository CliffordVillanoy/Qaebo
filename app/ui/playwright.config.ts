import { resolve } from 'node:path';
import { defineConfig, devices } from '@playwright/test';

// Locally the browser lives inside the project (storage rule); CI uses its own cache path.
if (!process.env.CI) process.env.PLAYWRIGHT_BROWSERS_PATH = resolve(import.meta.dirname, '..', '..', '.cache', 'ms-playwright');

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: { baseURL: 'http://127.0.0.1:5173', trace: 'retain-on-failure' },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 } } }],
  webServer: { command: 'node serve.mjs', url: 'http://127.0.0.1:5173', reuseExistingServer: !process.env.CI },
});
