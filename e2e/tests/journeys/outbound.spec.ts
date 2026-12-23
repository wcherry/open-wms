/**
 * K3 outbound journey: an order is entered, planned onto a load, waved, picked on the handheld,
 * packed at the station, and shipped; stock and the ledger follow at each step.
 */
import { test, expect } from '../../fixtures/base';
import * as f from '../../fixtures/factories';
import { choose } from '../../fixtures/ui';

test('order → wave → pick → pack → ship', async ({ page, api, apiAs }) => {
  const wh = await f.warehouse(api);
  const item = await f.item(api, wh.id);
  const { location } = await f.stock(api, wh.id, item.sku, 40);
  expect(await f.onHand(api, item.sku, wh.id)).toBe(40);
  const orderNumber = `SO-${item.sku}`;

  await test.step('enter the order in the web app', async () => {
    await page.goto('/orders');
    await page.getByRole('button', { name: 'New order' }).click();
    const dialog = page.getByRole('dialog', { name: 'New order' });
    await choose(page, 'Warehouse', wh.name, dialog);
    await dialog.getByLabel('Order number').fill(orderNumber);
    await dialog.getByLabel('Ship to name').fill('E2E Customer');
    await dialog.getByLabel('City').fill('Springfield');
    await dialog.getByLabel('SKU 1').fill(item.sku);
    await dialog.getByLabel('Qty 1').fill('12');
    await dialog.getByRole('button', { name: 'Create order' }).click();
    await expect(dialog).toBeHidden();
    await page.getByLabel('Search').fill(orderNumber);
    await expect(page.getByRole('row', { name: new RegExp(orderNumber) })).toContainText('new');
  });
  const orders = await api.get<{ id: number; orderNumber: string }[] | { items: { id: number; orderNumber: string }[] }>(`/api/orders?warehouseId=${wh.id}&search=${orderNumber}`);
  const list = Array.isArray(orders) ? orders : orders.items;
  const order = list.find((o) => o.orderNumber === orderNumber)!;
  expect(order, 'the order the form created').toBeTruthy();

  let waveName = '';
  await test.step('plan it onto a load and release a wave from the web app', async () => {
    const [group] = await api.post<{ loadId: number }[]>('/api/orders/plan', { warehouseId: wh.id, date: new Date().toISOString().slice(0, 10), groupBy: 'customer', orderIds: [order.id] });
    expect(group.loadId).toBeTruthy();
    waveName = `Wave ${orderNumber}`;
    await api.post('/api/waves', { name: waveName, strategy: 'DISCRETE', rules: { warehouseId: wh.id, orderIds: [order.id] } });
    await page.goto('/orders');
    await page.getByRole('tab', { name: 'Waves' }).click();
    const row = page.getByRole('row', { name: new RegExp(waveName) });
    await expect(row).toContainText('planned');
    await row.getByRole('button', { name: 'Release' }).click();
    await expect(row).toContainText('released');
  });

  await test.step('a picker picks it on the handheld (handheld API)', async () => {
    const picker = await apiAs('user');
    // Zone picking keeps the claim to this test's own location.
    const task = await picker.get(`/api/mobile/tasks/next?warehouseId=${wh.id}&kinds=PICK&zone=${location.scanCode}`);
    expect(task.kind).toBe('PICK');
    expect(task.scanCode).toBe(location.scanCode);
    // A wrong location is refused with the place to go.
    const wrong = await picker.status('PUT', `/api/tasks/${task.taskId}/confirm`, { locationScan: 'NOWHERE', itemScan: item.sku, toScanCode: `TOTE-${orderNumber}` });
    expect(wrong).toBe(400);
    const done = await picker.put(`/api/tasks/${task.taskId}/confirm`, { locationScan: location.scanCode, itemScan: item.sku, toScanCode: `TOTE-${orderNumber}` });
    expect(done.task.status).toBe('DONE');
    expect((await api.get(`/api/orders/${order.id}`)).order.status).toBe('PICKED');
  });

  await test.step('pack it into a carton at the packing station', async () => {
    await page.goto('/packing');
    await page.getByLabel('Scan an order, pallet or tote').fill(orderNumber);
    await page.getByRole('button', { name: 'Find' }).click();
    await expect(page.getByRole('heading', { name: `Order ${orderNumber} picked` })).toBeVisible();
    await page.getByRole('button', { name: 'Open carton' }).click();
    await page.getByLabel('Scan item or lot').fill(item.sku);
    await page.getByLabel('Qty', { exact: true }).fill('12');
    await page.getByLabel('Scan item or lot').press('Enter');
    await expect(page.getByRole('row', { name: new RegExp(`${item.sku}.*12`) }).last()).toBeVisible();
    await page.getByLabel('Weight', { exact: true }).fill('12.5');
    await page.getByRole('button', { name: 'Close carton' }).click();
    await expect(page.getByRole('button', { name: 'Print label' })).toBeVisible();
    expect((await api.get(`/api/orders/${order.id}`)).order.status).toBe('PACKED');
  });

  await test.step('the load leaves and the order shows shipped', async () => {
    const detail = await api.get(`/api/orders/${order.id}`);
    const loadId = detail.loads[0].loadId;
    await api.put(`/api/loads/${loadId}/status`, { status: 'COMPLETED' });
    await page.goto('/orders');
    // Shipped orders aren't open: pick them in the status filter.
    await choose(page, 'Status', 'shipped');
    await page.getByLabel('Search').fill(orderNumber);
    await expect(page.getByRole('row', { name: new RegExp(orderNumber) })).toContainText('shipped');
    expect(await f.onHand(api, item.sku, wh.id)).toBe(28);
    const types = (await f.ledger(api, item.sku)).transactions.map((t) => t.txnType);
    expect(types).toEqual(expect.arrayContaining(['RECEIVE', 'PICK', 'SHIP']));
  });
});
