import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';

for (const [path, lang, pick] of [
  ['/', 'en', 'Choose your sin'],
  ['/de/', 'de', 'Wähle deine Sünde'],
] as const) {
  test.describe(`page ${path}`, () => {
    test('loads with every file it asks for', async ({ page }) => {
      const missing: string[] = [];
      page.on('response', (response) => {
        const url = new URL(response.url());
        if (url.host.startsWith('localhost') && response.status() >= 400) missing.push(url.pathname);
      });
      await page.goto(path);
      await expect(page.locator('html')).toHaveAttribute('lang', lang);
      await expect(page.getByRole('heading', { name: pick })).toBeVisible();
      // Lazy pictures load once they come close.
      await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
      await page.waitForLoadState('networkidle');
      expect(missing).toEqual([]);
    });

    test('has no serious accessibility problems', async ({ page }) => {
      await page.goto(path);
      const results = await new AxeBuilder({ page }).analyze();
      const serious = results.violations.filter((v) => v.impact === 'serious' || v.impact === 'critical');
      expect(serious.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
    });

    test('shows one fighter at a time, chosen with the portraits', async ({ page }) => {
      await page.goto(path);
      const cards = page.locator('.fighter:not([hidden])');
      await expect(cards).toHaveCount(1);
      await expect(cards).toHaveAttribute('data-fighter', 'queen');
      await page.locator('.portrait', { has: page.locator('input[value="reaper"]') }).click();
      await expect(cards).toHaveCount(1);
      await expect(cards).toHaveAttribute('data-fighter', 'reaper');
    });

    test('opens and closes the trailer', async ({ page }) => {
      await page.goto(path);
      await page.locator('[data-open="trailer"]').click();
      const dialog = page.locator('#trailer');
      await expect(dialog).toBeVisible();
      await expect(dialog.locator('source')).toHaveAttribute('src', `/media/trailer_${lang}.mp4`);
      await dialog.getByRole('button').click();
      await expect(dialog).toBeHidden();
    });
  });
}
