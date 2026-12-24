/**
 * K4 integrations: a webhook added in the web app receives signed events at the catcher (a stand-in
 * ERP, `doubles/webhook-catcher.mjs`); an API key created there works, and stops working once revoked.
 */
import { createHmac } from 'node:crypto';
import { request as playwrightRequest } from '@playwright/test';
import { Api } from '../../fixtures/api';
import { WEBHOOKS_INTERNAL_URL, WEBHOOKS_URL } from '../../fixtures/env';
import { test, expect, unique } from '../../fixtures/base';

type Caught = { path: string; headers: Record<string, string>; body: string };

async function caught(): Promise<Caught[]> {
  const ctx = await playwrightRequest.newContext({ storageState: { cookies: [], origins: [] } });
  try { return await (await ctx.get(`${WEBHOOKS_URL}/requests`)).json(); } finally { await ctx.dispose(); }
}

test('a webhook receives signed test and real events', async ({ page, api }) => {
  const name = unique('ERP');
  const path = `/${name}`;
  await page.goto('/integrations');
  await page.getByLabel('Name').last().fill(name);
  await page.getByLabel('URL').fill(`${WEBHOOKS_INTERNAL_URL}${path}`);
  await page.getByRole('checkbox', { name: 'inventory.adjusted' }).check();
  await page.getByRole('button', { name: 'Add webhook' }).click();
  const secret = (await page.getByTestId('secret').textContent())!.trim();
  expect(secret.length).toBeGreaterThan(10);

  const row = page.getByRole('row', { name: new RegExp(name) });
  await row.getByRole('button', { name: 'Test' }).click();
  await expect(row.getByText('SENT')).toBeVisible();

  // A real event: a stock adjustment, posted through the API.
  const lots = await api.get<{ lotId?: number; id?: number }[]>('/api/inventory/DRY-0001/lots');
  const lotId = lots[0].lotId ?? lots[0].id;
  await api.post('/api/inventory/adjustments', { lotId, qtyDelta: -1, reasonCode: 'DAMAGED', note: 'E2E webhook' });

  await expect.poll(async () => (await caught()).filter((c) => c.path === path).map((c) => c.headers['x-openwms-event'])).toEqual(['test', 'inventory.adjusted']);
  for (const c of (await caught()).filter((r) => r.path === path)) {
    const expected = `sha256=${createHmac('sha256', secret).update(c.body).digest('hex')}`;
    expect(c.headers['x-openwms-signature']).toBe(expected);
  }
  await row.getByRole('button', { name: 'Remove' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Remove webhook' }).click();
  await expect(row).toBeHidden();
});

test('an API key works until it is revoked', async ({ page }) => {
  const name = unique('key');
  await page.goto('/integrations');
  await page.getByLabel('Name').first().fill(name);
  await page.getByRole('button', { name: 'Create key' }).click();
  const key = (await page.getByTestId('secret').textContent())!.trim();

  // Api.anonymous starts without the test's signed-in cookie, which the server would prefer.
  const client = await Api.anonymous({ 'x-api-key': key });
  try {
    expect(await client.status('GET', '/api/warehouses')).toBe(200);
    await page.getByRole('row', { name: new RegExp(name) }).getByRole('button', { name: 'Revoke' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Revoke key' }).click();
    await expect(page.getByRole('row', { name: new RegExp(name) })).toBeHidden();
    expect(await client.status('GET', '/api/warehouses')).toBe(401);
  } finally {
    await client.dispose();
  }
});
