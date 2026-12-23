/**
 * K3 labor journey: a worker logs indirect time on the handheld, a supervisor sees it on the live
 * view, the worker's day shows it, and ending it closes the activity. Clocking in needs a shift
 * that starts near now, which the demo schedule does not have; the backend tests cover it.
 */
import { test, expect } from '../../fixtures/base';

test('indirect time → live view → my day → ended', async ({ page, api, apiAs }) => {
  const worker = await apiAs('user');
  const me = await worker.get<{ isWorker: boolean; user: { firstName: string; lastName: string } }>('/api/me');
  expect(me.isWorker).toBeTruthy();
  const name = `${me.user.firstName} ${me.user.lastName}`;

  const meeting = await test.step('the worker starts a meeting on the handheld (handheld API)', async () => {
    const started = await worker.post<{ id: number; warehouseId: number; activity: string }>('/api/labor/indirect', { activity: 'meeting', note: 'E2E huddle' });
    expect(started.activity).toBe('MEETING');
    // Not a known activity.
    expect(await worker.status('POST', '/api/labor/indirect', { activity: 'NAPPING' })).toBe(400);
    return started;
  });

  await test.step('the supervisor sees it on the live view', async () => {
    await page.goto('/labor');
    await expect(page.getByRole('tab', { name: 'Live' })).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByRole('row', { name: new RegExp(name) })).toContainText(/meeting/i);
  });

  await test.step("the worker's day shows the activity, and ending it closes it", async () => {
    const day = await worker.get<{ activity?: { id: number } | null }>('/api/labor/me');
    expect(day.activity?.id).toBe(meeting.id);
    await worker.put(`/api/labor/indirect/${meeting.id}/end`);
    expect((await worker.get<{ activity?: unknown }>('/api/labor/me')).activity ?? null).toBeNull();
    const live = await api.get<{ userId: number; activity?: unknown }[]>(`/api/labor/live?warehouseId=${meeting.warehouseId}`);
    expect(live.every((w) => !w.activity || (w.activity as { id: number }).id !== meeting.id)).toBeTruthy();
  });

  await test.step('the Performance tab lists the worker for today', async () => {
    await page.getByRole('tab', { name: 'Performance' }).click();
    await expect(page.getByRole('row', { name: new RegExp(name) }).first()).toBeVisible();
  });

  await test.step('a worker cannot see the live view', async () => {
    expect(await worker.status('GET', `/api/labor/live?warehouseId=${meeting.warehouseId}`)).toBe(403);
  });
});
