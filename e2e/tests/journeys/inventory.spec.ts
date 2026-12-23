/**
 * K3 inventory control journey: a blind cycle count finds 3 missing, a supervisor accepts the
 * variance from its exception and the ledger records the adjustment; a hold keeps stock from being
 * allocated until it is released; a pick face below its minimum is refilled by a REPLENISH task.
 */
import { test, expect } from '../../fixtures/base';
import * as f from '../../fixtures/factories';

type Exception = { id: number; code: number; refId: number; status: string; message: string };

async function exceptionFor(api: import('../../fixtures/api').Api, warehouseId: number, code: number, refId: number): Promise<Exception> {
  const page = await api.get<{ items?: Exception[] } | Exception[]>(`/api/exceptions?warehouseId=${warehouseId}&status=NEW&pageSize=1000`);
  const list = Array.isArray(page) ? page : page.items ?? [];
  const found = list.find((e) => e.code === code && e.refId === refId);
  if (!found) throw new Error(`No open exception ${code} for ${refId}`);
  return found;
}

test('count → variance → adjustment; hold → release; replenish a pick face', async ({ page, api, apiAs }) => {
  const wh = await f.warehouse(api);
  const item = await f.item(api, wh.id);
  const { location, pallet } = await f.stock(api, wh.id, item.sku, 30);

  let countId = 0;
  await test.step('count the location blind in the web app: 27, not 30', async () => {
    const { created } = await api.post<{ created: number[] }>('/api/cycle-counts', { warehouseId: wh.id, storageIds: [location.id] });
    countId = created[0];
    await page.goto('/cycle-counts');
    await page.getByText(location.name).first().click();
    const dialog = page.getByRole('dialog', { name: new RegExp(`Count ${location.name}`) });
    // Blind: the expected quantity isn't shown until the count is in.
    await expect(dialog.getByRole('row', { name: new RegExp(pallet.scanCode) })).toContainText('–');
    await dialog.getByLabel(/^Counted for lot/).fill('27');
    await dialog.getByRole('button', { name: 'Submit count' }).click();
    await expect(dialog).toBeHidden();
  });

  await test.step('a supervisor accepts the variance from its exception', async () => {
    const ex = await exceptionFor(api, wh.id, 12, countId);
    const supervisor = await apiAs('supervisor');
    const actions = await supervisor.get<{ actionId: number; refId: number; name?: string; description?: string }[]>(`/api/exceptions/${ex.id}/actions`);
    expect(actions.map((a) => a.actionId)).toContain(120);
    await page.goto('/exceptions');
    await page.getByText(ex.message).first().click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: 'Accept the counted quantities (correct the stock)' }).click();
    await dialog.getByRole('button', { name: 'Resolve', exact: true }).click();
    await expect(dialog).toBeHidden();
    const book = await f.ledger(api, item.sku);
    // The accepted variance is a COUNT row of -3 in the ledger.
    expect(book.transactions.find((t) => t.txnType === 'COUNT')?.qtyDelta).toBe(-3);
    expect(await f.onHand(api, item.sku, wh.id)).toBe(27);
  });

  await test.step('a held pallet is not allocated until it is released', async () => {
    const hold = await api.post<{ id: number }>('/api/inventory/holds', { scopeType: 'PALLET', scopeId: pallet.id, reason: 'INVESTIGATION', note: 'E2E' });
    const order = await f.order(api, wh.id, [{ sku: item.sku, qty: 5 }]);
    const [group] = await api.post<{ loadId: number }[]>('/api/orders/plan', { warehouseId: wh.id, date: new Date().toISOString().slice(0, 10), groupBy: 'customer', orderIds: [order.id] });
    const blocked = await api.post<{ picks: unknown[]; shortages: { qty: number }[] }>(`/api/loads/${group.loadId}/picks`);
    expect(blocked.picks).toHaveLength(0);
    expect(blocked.shortages[0].qty).toBe(5);

    await page.goto('/quality');
    const row = page.getByRole('row', { name: new RegExp(`${pallet.scanCode}|INVESTIGATION`) }).filter({ hasText: 'E2E' }).first();
    await row.getByRole('button', { name: 'Release' }).click();
    const confirm = page.getByRole('dialog');
    if (await confirm.isVisible()) await confirm.getByRole('button', { name: 'Release' }).click();
    await expect.poll(async () => (await api.get<{ id: number }[]>('/api/inventory/holds?status=RELEASED')).some((h) => h.id === hold.id)).toBeTruthy();
    const allocated = await api.post<{ picks: unknown[] }>(`/api/loads/${group.loadId}/picks`);
    expect(allocated.picks.length).toBeGreaterThan(0);
  });

  await test.step('a pick face below its minimum is refilled by a REPLENISH task', async () => {
    const face = await f.location(api, wh.id);
    await api.post('/api/pick-faces', { storageId: face.id, sku: item.sku, minQty: 5, maxQty: 10 });
    await page.goto('/replenishment');
    await expect(page.getByRole('row', { name: new RegExp(face.name) })).toBeVisible();
    await page.getByRole('button', { name: 'Replenish now' }).click();
    const worker = await apiAs('user');
    // The button starts the run; the task appears once it has finished.
    let task: { kind?: string; taskId?: number } | undefined;
    await expect.poll(async () => {
      const res = await worker.send('GET', `/api/mobile/tasks/next?warehouseId=${wh.id}&kinds=REPLENISH&zone=${location.scanCode}`);
      task = res.status() === 200 ? await res.json() : undefined;
      return task?.kind;
    }, { message: 'a REPLENISH task for the face' }).toBe('REPLENISH');
    await worker.put(`/api/tasks/${task!.taskId}/confirm`, { toStorageScanCode: face.scanCode });
    const faces = await api.get<{ onHand: number; taskId: number | null }[]>(`/api/pick-faces?storageId=${face.id}`);
    expect(faces[0].onHand).toBeGreaterThanOrEqual(5);
    expect(faces[0].taskId).toBeNull();
    expect((await f.ledger(api, item.sku)).transactions.some((t) => t.txnType === 'MOVE')).toBeTruthy();
  });
});
