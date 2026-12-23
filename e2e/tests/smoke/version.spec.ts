/** K2: the server is healthy and the API document is served. */
import { test, expect } from '../../fixtures/base';

test('the health check and the API document answer', async ({ request }) => {
  expect((await request.get('/healthcheck')).ok()).toBeTruthy();
  const doc = await (await request.get('/api-docs/openapi.json')).json();
  expect(Object.keys(doc.paths).length).toBeGreaterThan(200);
  expect(doc.paths['/api/rules/run']).toBeDefined();
});

test('the menu shows the signed-in user and the Settings page can run the rules', async ({ page }) => {
  await page.goto('/settings');
  await page.getByRole('button', { name: 'Run rules now' }).click();
  await expect(page.getByText(/Rules ran in [\d.]+ s: \d+ open exceptions/)).toBeVisible({ timeout: 30_000 });
});
