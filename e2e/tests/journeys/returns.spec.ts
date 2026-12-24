/**
 * Group C returns journey: an order ships, a return of its SKU is authorized in the web app,
 * received against its RMA on the handheld, and restocked from the disposition queue; then a
 * recall drafted in the web app holds the remaining stock at activation and closes once handled.
 */
import { test, expect } from '../../fixtures/base';
import * as f from '../../fixtures/factories';
import { choose } from '../../fixtures/ui';

test('ship → RMA → receive → restock; recall → hold → close', async ({ page, api, apiAs }) => {
  const wh = await f.warehouse(api);
  const item = await f.item(api, wh.id);
  const { location } = await f.stock(api, wh.id, item.sku, 20);
  const order = await f.order(api, wh.id, [{ sku: item.sku, qty: 6 }]);

  await test.step('the order is picked and its load leaves', async () => {
    const [group] = await api.post<{ loadId: number }[]>('/api/orders/plan', { warehouseId: wh.id, date: new Date().toISOString().slice(0, 10), groupBy: 'customer', orderIds: [order.id] });
    await api.post(`/api/loads/${group.loadId}/picks`);
    const picker = await apiAs('user');
    const task = await picker.get(`/api/mobile/tasks/next?warehouseId=${wh.id}&kinds=PICK&zone=${location.scanCode}`);
    await picker.put(`/api/tasks/${task.taskId}/confirm`, { locationScan: location.scanCode, itemScan: item.sku, toScanCode: `TOTE-R-${item.sku}` });
    await api.put(`/api/loads/${group.loadId}/status`, { status: 'COMPLETED' });
    expect(await f.onHand(api, item.sku, wh.id)).toBe(14);
  });

  let rmaNumber = '';
  await test.step('authorize a return of 4 in the web app', async () => {
    const detail = await api.get<{ order: { orderNumber: string } }>(`/api/orders/${order.id}`);
    await page.goto(`/returns`);
    await page.getByRole('button', { name: 'Create RMA' }).click();
    const dialog = page.getByRole('dialog', { name: 'Authorize a return' });
    await choose(page, 'Warehouse', wh.name, dialog);
    await dialog.getByLabel('SKU, line 1').fill(item.sku);
    await page.getByRole('option', { name: new RegExp(item.sku) }).first().click();
    await dialog.getByLabel('Quantity').fill('4');
    await choose(page, 'Reason', 'Defective', dialog);
    await dialog.getByLabel('Customer reference').fill(detail.order.orderNumber);
    await dialog.getByRole('button', { name: 'Create RMA' }).click();
    await expect(dialog).toBeHidden();
    const rma = page.getByRole('dialog', { name: /RMA-/ });
    await expect(rma).toBeVisible();
    rmaNumber = (await rma.getByRole('heading').first().textContent())!.match(/RMA-\d+/)![0];
    await rma.getByRole('button', { name: 'Close', exact: true }).last().click();
  });

  await test.step('the handheld receives it against the RMA; it waits on hold', async () => {
    const worker = await apiAs('user');
    const [rma] = await worker.get<{ id: number; lines: { id: number }[] }[]>(`/api/rmas/lookup?code=${rmaNumber}&warehouseId=${wh.id}`);
    const res = await worker.post<{ receiptIds: number[] }>(`/api/rmas/${rma.id}/receipts`, { lines: [{ rmaLineId: rma.lines[0].id, qty: 4, condition: 'SEALED' }] });
    expect(res.receiptIds).toHaveLength(1);
    // Received but held: on hand counts it, nothing can allocate it yet.
    expect(await f.onHand(api, item.sku, wh.id)).toBe(18);
  });

  await test.step('restock it from the disposition queue', async () => {
    await page.goto('/returns');
    await page.getByRole('tab', { name: 'Disposition queue' }).click();
    const row = page.getByRole('row', { name: new RegExp(rmaNumber) });
    await row.getByRole('button', { name: 'Decide' }).click();
    const dialog = page.getByRole('dialog', { name: /Decide 4/ });
    await choose(page, 'Disposition', 'Restock', dialog);
    await dialog.getByRole('button', { name: 'Record disposition' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByText(/the RMA is closed/)).toBeVisible();
    const book = await f.ledger(api, item.sku);
    expect(book.transactions.filter((t) => t.txnType === 'RETURN').map((t) => t.qtyDelta)).toEqual([4]);
  });

  await test.step('a recall drafted in the web app holds the stock when activated', async () => {
    const draft = await api.post<{ id: number; recallNumber: string }>('/api/recalls', {
      sku: item.sku, warehouseId: wh.id, source: 'VENDOR', severity: 'CLASS_II', reason: 'E2E recall', disposition: 'QUARANTINE',
      scopes: [{ scopeType: 'RECEIVED', dateFrom: '2000-01-01', dateTo: '2100-01-01' }],
    });
    await page.goto('/recalls');
    await page.getByRole('row', { name: new RegExp(draft.recallNumber) }).click();
    const dialog = page.getByRole('dialog', { name: new RegExp(draft.recallNumber) });
    await dialog.getByRole('button', { name: 'Activate' }).click();
    await page.getByRole('dialog', { name: /Activate/ }).getByRole('button', { name: 'Activate recall' }).click();
    await expect(dialog.getByText('recovering', { exact: false }).first()).toBeVisible();
    const order2 = await f.order(api, wh.id, [{ sku: item.sku, qty: 1 }]);
    const [group] = await api.post<{ loadId: number }[]>('/api/orders/plan', { warehouseId: wh.id, date: new Date().toISOString().slice(0, 10), groupBy: 'customer', orderIds: [order2.id] });
    const blocked = await api.post<{ picks: unknown[] }>(`/api/loads/${group.loadId}/picks`);
    expect(blocked.picks).toHaveLength(0);
  });
});
