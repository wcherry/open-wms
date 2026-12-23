/**
 * K5 tenant isolation: the `beta` organization (its own database) can't see the default one's
 * data, a signed-in token keeps its own organization whatever X-Tenant says, and signing in to an
 * organization that doesn't exist fails.
 */
import * as fs from 'node:fs';
import { test, expect } from '../../fixtures/base';
import { Api } from '../../fixtures/api';
import * as f from '../../fixtures/factories';
import { password } from '../../fixtures/env';
import { tokenPath } from '../../fixtures/roles';

const token = (tenant: string): string => JSON.parse(fs.readFileSync(tokenPath('admin', tenant), 'utf8')).token;

test("one organization's data is not in another's", async ({ api, apiAs }) => {
  const wh = await f.warehouse(api);
  const item = await f.item(api, wh.id);
  const beta = await apiAs('admin', 'beta');
  expect((await beta.get<{ tenant: string }>('/api/me')).tenant).toBe('beta');
  const book = await beta.get<{ balances: unknown[]; transactions: unknown[] }>(`/api/inventory/${item.sku}/ledger`);
  expect([book.balances, book.transactions]).toEqual([[], []]);
  const betaItems = await beta.get<{ sku: string }[] | { items: { sku: string }[] }>(`/api/inventory?search=${item.sku}`);
  expect(JSON.stringify(betaItems)).not.toContain(item.sku);
});

test('a token keeps its organization whatever X-Tenant says', async () => {
  const forDefault = await Api.anonymous({ Authorization: `Bearer ${token('default')}`, 'X-Tenant': 'beta' });
  const forBeta = await Api.anonymous({ Authorization: `Bearer ${token('beta')}`, 'X-Tenant': 'default' });
  try {
    expect((await forDefault.get<{ tenant: string }>('/api/me')).tenant).toBe('default');
    expect((await forBeta.get<{ tenant: string }>('/api/me')).tenant).toBe('beta');
  } finally {
    await forDefault.dispose();
    await forBeta.dispose();
  }
});

test.describe('signed out', () => {
  test.use({ role: null });

  test('sign in to the beta organization in the web app', async ({ page }) => {
    await page.goto('/login');
    await page.getByRole('button', { name: 'Sign in to another organization' }).click();
    await page.getByLabel('Organization').fill('beta');
    await page.getByLabel('Username').fill('admin');
    await page.getByLabel('Password').fill(password());
    await page.getByRole('button', { name: 'Submit' }).click();
    await expect(page.getByRole('button', { name: 'Account menu' })).toBeVisible();
    const session = await page.evaluate(() => JSON.parse(localStorage.getItem('session') ?? '{}'));
    expect(session.tenant).toBe('beta');
  });

  test('an organization that does not exist is refused', async () => {
    const anon = await Api.anonymous({ 'X-Tenant': 'no-such-org' });
    try {
      const status = await anon.status('POST', '/api/login', { username: 'admin', password: password() });
      expect(status).toBeGreaterThanOrEqual(400);
      expect(status).toBeLessThan(500);
    } finally {
      await anon.dispose();
    }
  });
});
