import { defineConfig } from '@playwright/test';

// Tests the built page (pnpm build first) in Chromium, headless.
export default defineConfig({
  testDir: 'tests/e2e',
  webServer: { command: 'pnpm preview', port: 4323, reuseExistingServer: true },
  use: { baseURL: 'http://localhost:4323' },
});
