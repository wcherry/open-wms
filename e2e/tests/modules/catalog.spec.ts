/**
 * K4 catalog: a location added on a warehouse's storage page, and an item's units edited from its
 * stock details (items themselves arrive through the API or an integration: there is no page to
 * create one).
 */
import { test, expect, unique } from '../../fixtures/base';
import * as f from '../../fixtures/factories';

test('add a location to a warehouse', async ({ page, api }) => {
  const wh = await f.warehouse(api);
  const name = unique('E2E SHELF');
  const scan = unique('SC');
  await page.goto(`/warehouse/${wh.id}/storage`);
  await page.getByRole('button', { name: 'New location' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Name').fill(name);
  await dialog.getByLabel('Scan Code').fill(scan);
  await dialog.getByLabel('Storage Region').fill('E2E');
  await dialog.getByLabel('Capacity (pallets)').fill('2');
  for (const side of ['Shelf Width', 'Shelf Height', 'Shelf Depth']) await dialog.getByLabel(side).fill('48');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText(name)).toBeVisible();
  const stored = await api.get<{ name: string; scanCode: string; capacity?: number }[]>(`/api/warehouses/${wh.id}/storage`);
  expect(stored.find((s) => s.name === name)).toMatchObject({ scanCode: scan });
});

test("add a case to an item's units", async ({ page, api }) => {
  const wh = await f.warehouse(api);
  const item = await f.item(api, wh.id);
  await f.stock(api, wh.id, item.sku, 24);
  await page.goto('/inventory');
  await page.getByLabel('Search').fill(item.sku);
  await page.getByText(item.sku).first().click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('tab', { name: 'Units' }).click();
  await dialog.getByRole('button', { name: 'Add unit' }).click();
  await dialog.getByLabel('Unit code').last().fill('CS');
  await dialog.getByLabel('Holds').last().fill('12');
  await dialog.getByRole('button', { name: 'Save units' }).click();
  await expect.poll(async () => (await api.get<{ uomCode: string; qtyInBase: number }[]>(`/api/items/${item.sku}/uoms`)).find((u) => u.uomCode === 'CS')?.qtyInBase).toBe(12);
});
