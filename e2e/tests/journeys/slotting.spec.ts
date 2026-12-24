/**
 * K3 slotting journey (Group E), on the Bakersfield demo aisle (seed 9011), which exists for it:
 * the ABC analysis ranks the dry goods, a slotting run proposes swaps, a planner applies some,
 * the floor does the move tasks (swaps through a temporary location), and the pick faces follow.
 * It changes that demo aisle, which no other spec uses.
 */
import { test, expect } from '../../fixtures/base';
import * as f from '../../fixtures/factories';
import { choose } from '../../fixtures/ui';

type Face = { id: number; sku: string; storageId: number; storageName?: string };

test('ABC analysis → slotting run → apply → move tasks → faces follow', async ({ page, api, apiAs }) => {
  const wh = await f.warehouse(api, 'Bakersfield');

  await test.step('run the ABC analysis from the report', async () => {
    await page.goto('/reports?tab=abc');
    await choose(page, 'Warehouse', wh.name);
    await page.getByRole('button', { name: 'Run now' }).click();
    // DRY-0001 is the fastest mover: class A.
    await expect(page.getByRole('row', { name: /DRY-0001/ }).first()).toContainText('A');
  });

  let leaveOut = false;
  let applied: { sku: string; toStorageId: number }[] = [];
  await test.step('propose moves, leave the last one out, and apply the rest', async () => {
    await page.goto('/slotting');
    await choose(page, 'Warehouse', wh.name);
    await page.getByRole('button', { name: 'Propose moves' }).click();
    // Wait for the new run: until then the list may still show an earlier draft.
    await expect(page.getByText(/Proposed \d+ moves saving/)).toBeVisible();
    await expect(page.getByRole('combobox', { name: 'Run' })).toContainText('draft');
    const boxes = page.getByRole('checkbox', { name: /^Select move of / });
    await expect(boxes.first()).toBeVisible();
    const proposed = await boxes.count();
    // On the fresh demo aisle there are three swaps; one is left out to check a rejection.
    leaveOut = proposed > 1;
    if (leaveOut) await boxes.last().uncheck();
    const taking = leaveOut ? proposed - 1 : proposed;
    await page.getByRole('button', { name: `Apply ${taking} move${taking === 1 ? '' : 's'}` }).click();
    await expect(page.getByRole('combobox', { name: 'Run' })).toContainText('applied');
    const runs = await api.get<{ id: number; status: string }[]>(`/api/slotting/runs?warehouseId=${wh.id}`);
    const run = await api.get<{ proposed: { sku: string; toStorageId: number; status: string }[] }>(`/api/slotting/runs/${runs[0].id}`);
    applied = run.proposed.filter((m) => m.status === 'TASKED');
    expect(applied.length).toBeGreaterThan(0);
    if (leaveOut) expect(run.proposed.some((m) => m.status === 'REJECTED')).toBeTruthy();
  });

  await test.step('a worker does the move tasks on the handheld (handheld API)', async () => {
    const worker = await apiAs('user');
    for (let i = 0; i < 20; i += 1) {
      const res = await worker.send('GET', `/api/mobile/tasks/next?warehouseId=${wh.id}&kinds=MOVE`);
      if (res.status() === 204) break;
      const next = await res.json();
      // The handheld shows where to take it; the task names the destination's scan code.
      const task = await worker.get<{ toScanCode?: string }>(`/api/tasks/${next.taskId}`);
      expect(task.toScanCode, JSON.stringify(task)).toBeTruthy();
      await worker.put(`/api/tasks/${next.taskId}/confirm`, { toStorageScanCode: task.toScanCode });
    }
  });

  await test.step('each applied move is done and its pick face is in the new place', async () => {
    const runs = await api.get<{ id: number }[]>(`/api/slotting/runs?warehouseId=${wh.id}`);
    const run = await api.get<{ proposed: { sku: string; toStorageId: number; status: string }[] }>(`/api/slotting/runs/${runs[0].id}`);
    const faces = await api.get<Face[]>(`/api/pick-faces?warehouseId=${wh.id}`);
    for (const move of applied) {
      expect(run.proposed.find((m) => m.sku === move.sku)?.status).toBe('DONE');
      expect(faces.find((f) => f.sku === move.sku)?.storageId).toBe(move.toStorageId);
    }
  });
});
