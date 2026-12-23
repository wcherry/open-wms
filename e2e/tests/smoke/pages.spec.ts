/** K2: every page in the menu opens for an admin, shows its content, and runs cleanly. */
import { test, expect } from '../../fixtures/base';
import { navEntries } from '../../fixtures/nav';

for (const entry of navEntries()) {
  test(`${entry.section} → ${entry.label} (${entry.to}) opens cleanly`, async ({ page }) => {
    await page.goto(entry.to);
    await expect(page).not.toHaveURL(/\/login/);
    await expect(page.getByText('Not available')).toHaveCount(0);
    // The page drew its content: a heading, a table, a tab list or a form, not a blank area.
    await expect(page.locator('main, #root').getByRole('heading').or(page.getByRole('table')).or(page.getByRole('tablist')).first()).toBeVisible();
    // Give queries started on load time to answer, so their errors are seen by the fixture.
    await page.waitForLoadState('networkidle');
  });
}

test('an unknown address shows the app, not a server error', async ({ page }) => {
  const res = await page.goto('/no-such-page');
  expect(res?.status()).toBeLessThan(500);
  await expect(page.locator('#root')).not.toBeEmpty();
});
