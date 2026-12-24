/**
 * Group H: the KPIs with a target, a report run from the library and saved as a view, the view
 * emailed to a user (caught by Mailpit), and a reporting key that reads the views and nothing else.
 */
import { Api } from '../../fixtures/api';
import { test, expect, unique } from '../../fixtures/base';
import { mailTo } from '../../fixtures/mail';

test('KPIs show against a target set on the page', async ({ page, api }) => {
  // Start from no default target for on-time shipment.
  await api.put('/api/kpis/targets', { warehouseId: 0, kpi: 'on_time_shipment', target: null, warning: null });
  await page.goto('/kpis');
  await expect(page.getByRole('button', { name: /On-time shipment/ })).toBeVisible();
  await page.getByRole('button', { name: 'Targets' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('On-time shipment target').fill('95');
  await dialog.getByRole('button', { name: 'Save targets' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: /On-time shipment/ })).toContainText('target 95%');
  await api.put('/api/kpis/targets', { warehouseId: 0, kpi: 'on_time_shipment', target: null, warning: null });
});

test('a library report runs, saves as a view and is emailed to a user', async ({ page, api }) => {
  const email = `${unique('reports')}@e2e.test`.toLowerCase();
  const username = unique('reader');
  await api.post('/api/users', { username, firstName: 'Rae', lastName: username, emailAddress: email, role: 'supervisor', password: `pw-${username}-Long1` });
  const name = unique('Stock value');

  await page.goto('/reports?tab=library&report=inventory_valuation');
  await expect(page.getByText('Stock on hand and its value')).toBeVisible();
  await page.getByRole('button', { name: 'Run' }).click();
  await expect(page.getByRole('table', { name: 'Inventory valuation' })).toBeVisible();
  await page.getByRole('button', { name: 'Save as view' }).click();
  let dialog = page.getByRole('dialog');
  await dialog.getByLabel('Name').fill(name);
  await dialog.getByRole('button', { name: 'Save view' }).click();
  await expect(page.getByRole('button', { name: new RegExp(name) })).toBeVisible();

  await page.getByRole('button', { name: 'Email on a schedule' }).click();
  dialog = page.getByRole('dialog');
  await dialog.getByLabel(`Rae ${username}`).check();
  await dialog.getByRole('button', { name: 'Schedule' }).click();
  await expect(dialog).toBeHidden();

  await page.goto('/reports?tab=schedules');
  const row = page.getByRole('row', { name: new RegExp(name) });
  await row.getByRole('button', { name: 'Send now' }).click();
  const mail = await mailTo(email);
  expect(mail.Subject).toBe(`Report: ${name}`);
});

test('a reporting key reads the reporting views and nothing else', async ({ page }) => {
  await page.goto('/integrations');
  await page.getByLabel('Name').first().fill(unique('bi'));
  await page.getByRole('combobox', { name: 'Role' }).click();
  await page.getByRole('option', { name: 'reporting', exact: true }).click();
  await page.getByRole('button', { name: 'Create key' }).click();
  const key = (await page.getByTestId('secret').textContent())!.trim();
  const bi = await Api.anonymous({ 'x-api-key': key });
  try {
    const meta = await bi.get('/api/reporting/$metadata');
    expect(meta.views.map((v: { name: string }) => v.name)).toContain('rpt_inventory');
    const inventory = await bi.get('/api/reporting/rpt_inventory?warehouseId=1');
    expect(inventory.rows.length).toBeGreaterThan(0);
    expect(await bi.status('GET', '/api/warehouses')).toBe(403);
  } finally {
    await bi.dispose();
  }
});
