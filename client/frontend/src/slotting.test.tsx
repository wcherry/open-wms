import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import SlottingPage from './Slotting';
import { ConfirmProvider, NotificationProvider } from './ui';
import ReplenishmentPage from './Replenishment';
import { AbcReportView, SpaceReportView } from './SpaceParts';

type Call = { url: string; method: string; body?: any };

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

function mock(answer: (c: Call) => unknown) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const call = { url: String(input), method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined };
    calls.push(call);
    const body = call.url === '/api/warehouses' ? [{ id: 1, name: 'Fresno', active: true }] : answer(call) ?? [];
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(ui: React.ReactElement, permissions: string[] = ['MANAGE_OPERATIONS']) {
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: permissions as any, tenant: 'default' };
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><MemoryRouter>
    <AuthProvider initial={session}><NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></QueryClientProvider>);
}

const move = (over: object) => ({
  id: 1, runId: 7, sku: 'S1', abcClass: 'A', fromStorageId: 3, fromName: 'F3', toStorageId: 1, toName: 'F1', swapWithMoveId: 2, qty: 5, velocity: 10,
  fromCost: 10, toCost: 1, travelSaving: 81, reason: 'S1 (A, 10 picks) moves from F3 to F1; S2 takes its place', status: 'PROPOSED', openTasks: 0, doneTasks: 0, ...over,
});
const run = (over: object) => ({
  id: 7, warehouseId: 1, scope: 'PICK_FACES', status: 'DRAFT', costMode: 'SEQUENCE', moves: 2, expectedSaving: 81, costBefore: 6.9, costAfter: 1.9,
  createdAt: '2026-12-20T10:00:00Z', movesDone: 0, movesTasked: 0,
  proposed: [move({}), move({ id: 2, sku: 'S2', abcClass: 'C', fromName: 'F1', toName: 'F3', swapWithMoveId: 1, travelSaving: 0, reason: 'S2 trades places' })], ...over,
});
const coverage = {
  warehouseId: 1, costMode: 'SEQUENCE', locations: 5, locationsWithCost: 5, locationsWithHeight: 5, locationsWithSize: 5, pickFaces: 3, items: 3,
  itemsWithSize: 0, itemsWithWeight: 0, hasVelocity: true, locationCosts: [],
  settings: { goldenZoneMin: 24, goldenZoneMax: 60, goldenZoneWeight: 2, maxMoves: 50, minSaving: 1, heavyItemWeight: 50, minCoveragePct: 50 },
};

test('slotting proposes moves, shows the swap and applies the chosen ones', async () => {
  let applied = false;
  const calls = mock((c) => {
    if (c.url.startsWith('/api/slotting/coverage')) return coverage;
    if (c.url.startsWith('/api/slotting/runs?')) return [run({ status: applied ? 'APPLIED' : 'DRAFT' })];
    if (c.url === '/api/slotting/runs' && c.method === 'POST') return run({});
    if (c.url === '/api/slotting/runs/7/apply') { applied = true; return run({ status: 'APPLIED', proposed: [move({ status: 'TASKED', viaName: 'T1', openTasks: 1 }), move({ id: 2, sku: 'S2', status: 'ACCEPTED', travelSaving: 0 })] }); }
    if (c.url === '/api/slotting/runs/7') return run({ status: applied ? 'APPLIED' : 'DRAFT' });
    return undefined;
  });
  show(<SlottingPage />);
  expect(await screen.findByText(/pick sequence, plus 2 per unit of height/)).toBeInTheDocument();
  expect(await screen.findByText('swaps with S2')).toBeInTheDocument();
  expect(screen.getByText(/travel per pick 6.9 → 1.9/)).toBeInTheDocument();
  // Only the lead of the pair is listed; propose selects it
  await userEvent.click(screen.getByRole('button', { name: 'Propose moves' }));
  expect(await screen.findByText('Proposed 2 moves saving 81')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'POST')).toMatchObject({ body: { warehouseId: 1, scope: 'PICK_FACES' } });
  await userEvent.click(await screen.findByRole('button', { name: 'Apply 1 move' }));
  await waitFor(() => expect(calls.find((c) => c.url === '/api/slotting/runs/7/apply')).toMatchObject({ method: 'PUT', body: { moveIds: [1] } }));
  expect(await screen.findByText('Applied: the moves are on the Moves page')).toBeInTheDocument();
});

test('the ABC report runs, shows the classes and locks one', async () => {
  const calls = mock((c) => {
    if (c.url.startsWith('/api/velocity/report')) {
      return {
        warehouseId: 1, computedAt: '2026-12-20T02:00:00Z', settings: { windowDays: 90, basis: 'PICK_LINES', aPct: 80, bPct: 95 },
        classes: [{ abcClass: 'A', skus: 1, pickLines: 8, units: 360, shareOfLines: 80, shareOfUnits: 78 }, { abcClass: 'B', skus: 2, pickLines: 2, units: 101, shareOfLines: 20, shareOfUnits: 22 }],
        pareto: [{ rank: 1, sku: 'V1', abcClass: 'A', cumulativePct: 80 }, { rank: 2, sku: 'V2', abcClass: 'B', cumulativePct: 100 }], changes: [{ sku: 'V2', oldClass: 'C', newClass: 'B', source: 'RUN', changedAt: '' }],
      };
    }
    if (c.url.startsWith('/api/velocity?')) {
      return { total: 1, page: 1, pageSize: 100, rows: [{ warehouseId: 1, sku: 'V1', itemName: 'Item', windowDays: 90, pickLines: 8, units: 360, orders: 3, avgDailyUnits: 4,
        rank: 1, shareBefore: 0, abcClass: 'A', computedClass: 'A', classLocked: false, basis: 'PICK_LINES', computedAt: '' }] };
    }
    if (c.url === '/api/velocity/run') return { warehouseId: 1, basis: 'PICK_LINES', windowDays: 90, skus: 3, a: 1, b: 2, c: 0, n: 0, changed: 1, computedAt: '' };
    return {};
  });
  show(<AbcReportView warehouses={[{ id: 1, name: 'Fresno' } as any]} />);
  expect(await screen.findByRole('img', { name: 'Pareto curve of 2 SKUs' })).toBeInTheDocument();
  expect(screen.getByText('8 (80%)')).toBeInTheDocument();
  expect(screen.getByText(/V2 C→B/)).toBeInTheDocument();
  expect(screen.queryByText('Value')).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Run now' }));
  expect(await screen.findByText('Ranked 3 SKUs: 1 A, 2 B, 0 C, 0 N; 1 changed class')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('combobox', { name: 'Class of V1' }));
  await userEvent.click(await screen.findByRole('option', { name: 'C (locked)' }));
  await waitFor(() => expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/velocity/1/V1/class', body: { abcClass: 'C' } }));
});

test('space utilization shows regions, flags the nearly full and draws the trend', async () => {
  const group = (key: string | null, p: number, c: number | null) => ({ key, locations: 2, locationsEmpty: 1, locationsUnknownSize: c == null ? 2 : 0, positionsCapacity: 4,
    positionsUsed: 4 * p / 100, positionsPct: p, cubeCapacity: 100, cubeUsed: c ?? 0, cubePct: c, cubeUnknownUnits: c == null ? 7 : 0, weightUsed: 16, weightUnknownUnits: 0 });
  mock((c) => {
    if (c.url.startsWith('/api/space/utilization')) return { warehouseId: 1, groupBy: 'region', alertPct: 90, total: group(null, 75, 50), groups: [group('Dry', 100, 50), group('Cold', 50, null)], locations: [] };
    if (c.url.startsWith('/api/space/history')) return [{ snapshotOn: '2026-12-19', positionsPct: 50, cubePct: 40 }, { snapshotOn: '2026-12-20', positionsPct: 75, cubePct: 50 }];
    return undefined;
  });
  show(<SpaceReportView warehouses={[{ id: 1, name: 'Fresno' } as any]} />);
  const dry = (await screen.findByText('Dry')).closest('tr')!;
  expect(within(dry).getByText('nearly full')).toBeInTheDocument();
  const cold = screen.getByText('Cold').closest('tr')!;
  expect(within(cold).getByText('2 loc · 7 units')).toBeInTheDocument();
  expect(screen.getByText(/Positions 3 of 4 \(75%\)/)).toBeInTheDocument();
  expect(await screen.findByRole('img', { name: 'Space used over time' })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Take snapshot now' })).not.toBeInTheDocument();
});

test('replenishment suggests min and max from demand and applies the chosen faces', async () => {
  const calls = mock((c) => {
    if (c.url.startsWith('/api/pick-faces')) return c.method === 'PUT' ? {} : [{ id: 3, warehouseId: 1, storageId: 9, storageName: 'F1', storageScanCode: 'F1', sku: 'V1', minQty: 1, maxQty: 2, active: true, onHand: 5, available: 5 }];
    if (c.url.startsWith('/api/velocity/face-suggestions')) return [{ faceId: 3, storageId: 9, storageName: 'F1', sku: 'V1', abcClass: 'A', avgDailyUnits: 4, minQty: 1, maxQty: 2, suggestedMin: 4, suggestedMax: 8, fitsUnits: 8, capped: true }];
    return undefined;
  });
  show(<ReplenishmentPage />);
  await userEvent.click(await screen.findByRole('button', { name: 'Suggest min/max' }));
  expect(await screen.findByText('capped: 8 fit')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Apply 1' }));
  expect(await screen.findByText('Updated 1 pick face')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/pick-faces/3', body: { storageId: 9, sku: 'V1', minQty: 4, maxQty: 8 } });
});
