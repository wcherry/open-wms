/**
 * K3 inbound journey: a PO is booked into a dock, the truck checks in at the gate and its trailer
 * goes to the yard, the pallets are received (one short, one damaged), labelled, put away, and
 * the receipt lists what differed.
 */
import { test, expect } from '../../fixtures/base';
import * as f from '../../fixtures/factories';
import { choose } from '../../fixtures/ui';

test('appointment → gate → yard → receive with discrepancies → put away', async ({ page, api, apiAs }) => {
  const wh = await f.warehouse(api, 'San Jose');
  const item = await f.item(api, wh.id);
  const carrier = (await api.get<{ id: number; name: string }[]>('/api/companies')).find((c) => c.name === 'Demo Freight Lines')!;
  const load = await f.receivingLoad(api, wh.id, [[{ sku: item.sku, qty: 10 }], [{ sku: item.sku, qty: 5 }]], { carrierCompanyId: carrier.id });
  const [p1, p2] = load.pallets;
  const plate = `E2E ${load.reference.slice(-6)}`;
  const trailer = `TR-${load.reference.slice(-8)}`;

  await test.step('book a dock appointment at the first free slot', async () => {
    const avail = await api.get<{ docks: { dockId: number; slots: string[] }[] }>(`/api/docks/availability?warehouseId=${wh.id}&loadIds=${load.id}`);
    const dock = avail.docks.find((d) => d.slots.length)!;
    expect(dock, 'a dock with a free slot today').toBeTruthy();
    const booked = await api.post<{ id: number; status: string }>('/api/dock-appointments', { loadIds: [load.id], startsAt: dock.slots[0], dockId: dock.dockId });
    expect(booked.status).toBe('BOOKED');
  });

  await test.step('check the truck in at the gate', async () => {
    await page.goto('/gate');
    await choose(page, 'Warehouse', wh.name);
    await page.getByLabel('Plate number').fill(plate);
    await page.getByLabel('Trailer / container number').fill(trailer);
    await page.getByLabel('Driver name').fill('E2E Driver');
    await page.getByLabel('Load references (PO, BOL or ASN numbers)').fill(load.reference);
    await page.getByRole('button', { name: 'Check in' }).click();
    await expect(page.getByRole('row', { name: new RegExp(plate) })).toBeVisible();
    // The visit found the load by its reference and the trailer is in the yard.
    const yard = await api.get<{ trailers: { trailerNumber: string; loads: { id: number }[] }[] }>(`/api/yard?warehouseId=${wh.id}`);
    const ours = yard.trailers.find((t) => t.trailerNumber === trailer);
    expect(ours?.loads.map((l) => l.id)).toContain(load.id);
  });

  await test.step('the yard page shows the trailer', async () => {
    await page.goto('/yard');
    await choose(page, 'Warehouse', wh.name);
    await expect(page.getByText(trailer).first()).toBeVisible();
  });

  await test.step('receive pallet 1 short and damaged in the web app', async () => {
    await page.goto('/ship-receive');
    await page.getByText(`Ref #${load.reference}`).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('row', { name: new RegExp(p1.scanCode) }).getByRole('button', { name: 'Receive' }).click();
    await dialog.getByLabel('Quantity differs').check();
    await dialog.getByLabel(`Received ${item.sku}`).fill('7');
    await dialog.getByLabel(`Damaged ${item.sku}`).fill('1');
    await dialog.getByLabel(`Damage reason ${item.sku}`).fill('Crushed');
    await dialog.getByLabel(`Note ${item.sku}`).fill('Two missing');
    // The panel's own button comes before the pallet rows' Receive buttons.
    await dialog.getByRole('button', { name: 'Receive', exact: true }).first().click();
    await expect(dialog.getByRole('row', { name: new RegExp(p1.scanCode) })).toContainText(/Received/i);
  });

  await test.step('receive pallet 2 in full and put both away on the handheld (handheld API)', async () => {
    const receiver = await apiAs('user');
    await receiver.put(`/api/loads/${load.id}/receive/${p2.id}`);
    const shelf = await f.location(api, wh.id);
    for (const pallet of [p1, p2]) {
      // The pallet's label (D4) carries its licence plate, item and the PO it came on.
      const label = await api.get<{ lpn: string; sku?: string; loadReference?: string }>(`/api/pallets/${pallet.id}/label`);
      expect(label.lpn).toBeTruthy();
      expect(label.sku).toBe(item.sku);
      expect(label.loadReference).toBe(load.reference);
      const stored = await receiver.put(`/api/pallets/${pallet.id}/putaway`, { storageScanCode: shelf.scanCode });
      expect(stored.lots).toBeGreaterThan(0);
    }
    // 7 good + 5: the damaged unit is stock too, on hold.
    expect(await f.onHand(api, item.sku, wh.id)).toBe(13);
  });

  await test.step('complete the load; the receipt lists the short and the damage', async () => {
    await api.put(`/api/loads/${load.id}/status`, { status: 'COMPLETED' });
    await page.goto('/ship-receive');
    await page.getByLabel('Show completed and cancelled').check();
    await page.getByText(`Ref #${load.reference}`).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByText(/short/i).first()).toBeVisible();
    await expect(dialog.getByText(/Crushed/).first()).toBeVisible();
  });
});
