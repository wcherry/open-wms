import React from 'react';
import { LocalizationProvider } from '@mui/x-date-pickers/LocalizationProvider';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import LaborPage, { doing, duration, withExtra } from './LaborPage';
import { plannedOn } from './SchedulePage';
import { taskDetail } from './LandingPage';
import { ConfirmProvider, NotificationProvider } from './ui';

type Call = { url: string; method: string; body?: any };

const now = new Date().toISOString();
const row = (key: string, label: string, extra: object = {}) => ({
  key, label, tasks: 12, units: 40, lines: 14, shorts: 1, refusedScans: 2, timedTasks: 12, earnedSeconds: 1200, directSeconds: 1000,
  clockedSeconds: 28800, indirectSeconds: 1800, unaccountedSeconds: 26000, performance: 120, utilization: 3.5, unitsPerHour: 5, linesPerHour: 1.8,
  tasksPerHour: 1.5, ...extra,
});
const live = [
  { userId: 2, name: 'Jack Black', clockedInAt: now, taskId: 9, taskKind: 'MOVE', taskTitle: 'Move 5 x S-1', taskSince: now, taskStandardSeconds: 90,
    today: row('2', 'Jack Black', { performance: 95 }) },
  { userId: 3, name: 'Ted Jones', clockedInAt: now, activity: { id: 1, userId: 3, warehouseId: 1, activity: 'BREAK', startedAt: now }, today: row('3', 'Ted Jones') },
  { userId: 4, name: 'Fred Smith', clockedInAt: now, idleMinutes: 25, today: row('4', 'Fred Smith', { performance: null }) },
];
const report = { from: '2026-12-11', to: '2026-12-17', groupBy: 'worker', rows: [row('2', 'Jack Black'), row('3', 'Ted Jones', { performance: 70 })], total: row('total', 'Total') };
const standards = {
  warehouseId: 0,
  inUse: [
    { id: 1, warehouseId: 0, kind: 'PICK', baseSeconds: 30, perUnitSeconds: 3, perLineSeconds: 0, perDistanceSeconds: 1, source: 'HISTORICAL', samples: 0, effectiveFrom: now },
    { id: 2, warehouseId: 0, kind: 'MOVE', baseSeconds: 80, perUnitSeconds: 0, perLineSeconds: 0, perDistanceSeconds: 1, source: 'ENGINEERED', samples: 0, effectiveFrom: now },
  ],
  history: [],
};
const shift = (id: number, number: number, workers: number, peopleNeeded: number, extra: object = {}) => ({
  id, warehouseId: 1, shiftId: `2026-12-19-${number}`, date: '2026-12-19', number, startTime: now, endTime: now, hoursPerWorker: 7.5, workers,
  scheduledHours: workers * 7.5, requiredHours: 4, baselineHours: 6, neededHours: peopleNeeded * 7.5 - 1, gapHours: workers * 7.5 - (peopleNeeded * 7.5 - 1),
  peopleNeeded, gapPeople: workers - peopleNeeded,
  kinds: [{ kind: 'PICK', tasks: 3, units: 40, lines: 3, requiredHours: 4, baselineHours: 6, ableWorkers: workers }], ...extra,
});
const plan = (utilization: number) => ({
  warehouseId: 0, from: '2026-12-19', to: '2026-12-19', utilization, historicalUtilization: 72.5, breakMinutes: 30, unplacedHours: 0, computedAt: now,
  shifts: [shift(11, 1, 3, 2), shift(12, 2, 1, 2)],
});
const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };

function mockApi() {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    calls.push({ url, method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined });
    const body = url.startsWith('/api/warehouses') ? [{ id: 1, name: 'San Jose' }]
      : url.startsWith('/api/labor/live') ? live
      : url.startsWith('/api/labor/performance') ? report
      : url.startsWith('/api/labor/plan') ? plan(url.includes('utilization=') ? Number(url.split('utilization=')[1]) : 85)
      : standards;
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(permissions: string[]) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AuthProvider initial={{ user, permissions, tenant: 'default' } as any}><NotificationProvider><ConfirmProvider>
        <LocalizationProvider dateAdapter={AdapterDayjs}><MemoryRouter><LaborPage /></MemoryRouter></LocalizationProvider>
      </ConfirmProvider></NotificationProvider></AuthProvider>
    </QueryClientProvider>,
  );
}

afterEach(() => vi.restoreAllMocks());

describe('labor page', () => {
  it('shows who is doing what: a task against its standard, a break, an idle worker', async () => {
    mockApi();
    show(['MANAGE_WORKFORCE']);
    expect(await screen.findByText('Move 5 x S-1')).toBeInTheDocument();
    expect(screen.getByText('break')).toBeInTheDocument();
    expect(screen.getByText('idle 25 min')).toBeInTheDocument();
    expect(screen.getByText('3 at work · 1 on a task · 1 on indirect work · 1 idle')).toBeInTheDocument();
    expect(screen.getByText(/of 2 min standard/)).toBeInTheDocument();
    expect(screen.getByLabelText('Performance 95%')).toBeInTheDocument();
  });

  it('lists performance by worker with a total, and changes the grouping', async () => {
    const calls = mockApi();
    show(['MANAGE_WORKFORCE']);
    await userEvent.click(await screen.findByRole('tab', { name: 'Performance' }));
    expect(await screen.findByText('Ted Jones')).toBeInTheDocument();
    expect(screen.getByText('Total')).toBeInTheDocument();
    expect(screen.getByLabelText('Performance 70%')).toBeInTheDocument();
    expect(calls.some((c) => /\/api\/labor\/performance\?warehouseId=0&from=\d{4}-\d\d-\d\d&to=\d{4}-\d\d-\d\d&groupBy=worker$/.test(c.url))).toBe(true);
    await userEvent.click(screen.getByLabelText('Group by'));
    await userEvent.click(await screen.findByRole('option', { name: 'Kind of work' }));
    await waitFor(() => expect(calls.some((c) => c.url.includes('groupBy=kind'))).toBe(true));
  });

  it('a worker sees only their own performance, by day', async () => {
    const calls = mockApi();
    show(['FLOOR_WORK']);
    expect(await screen.findByRole('tab', { name: 'My performance' })).toBeInTheDocument();
    expect(screen.queryByRole('tab', { name: 'Live' })).toBeNull();
    await waitFor(() => expect(calls.some((c) => c.url.includes('groupBy=day'))).toBe(true));
    expect(calls.some((c) => c.url.startsWith('/api/labor/live'))).toBe(false);
  });

  it('saves an engineered standard and goes back to the historical one', async () => {
    const calls = mockApi();
    show(['MANAGE_WORKFORCE']);
    await userEvent.click(await screen.findByRole('tab', { name: 'Standards' }));
    const base = await screen.findByLabelText('pick Base s');
    expect(screen.getByText('starting point')).toBeInTheDocument();
    await userEvent.clear(base);
    await userEvent.type(base, '40');
    const pickRow = base.closest('tr')!;
    await userEvent.click(within(pickRow as HTMLElement).getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({
      warehouseId: 0, kind: 'PICK', clear: false, baseSeconds: 40, perUnitSeconds: 3, perLineSeconds: 0, perDistanceSeconds: 1,
    }));
    const moveRow = screen.getByLabelText('move Base s').closest('tr')!;
    await userEvent.click(within(moveRow as HTMLElement).getByRole('button', { name: 'Use historical' }));
    await waitFor(() => expect(calls.filter((c) => c.method === 'PUT')[1]?.body).toMatchObject({ kind: 'MOVE', clear: true }));
  });

  it('plans each shift: needed against scheduled, with a what-if', async () => {
    const calls = mockApi();
    show(['MANAGE_WORKFORCE']);
    await userEvent.click(await screen.findByRole('tab', { name: 'Plan' }));
    expect(await screen.findByText(/Planning at 85% utilization \(the last four weeks: 72.5%\)/)).toBeInTheDocument();
    expect(screen.getByLabelText('Gap 2026-12-19 shift 1')).toHaveTextContent('+1 (+8.5 h)');
    expect(screen.getByLabelText('Gap 2026-12-19 shift 2')).toHaveTextContent('-1 (-6.5 h)');
    expect(screen.getAllByText('pick 6 h')).toHaveLength(2);
    // One more on the second shift closes its gap
    await userEvent.click(screen.getByRole('button', { name: 'More workers 2026-12-19 shift 2' }));
    expect(screen.getByLabelText('Gap 2026-12-19 shift 2')).toHaveTextContent('0 (+1 h)');
    await userEvent.click(screen.getByRole('button', { name: 'Reset workers' }));
    expect(screen.getByLabelText('Gap 2026-12-19 shift 2')).toHaveTextContent('-1 (-6.5 h)');
    // Another utilization asks the server again
    await userEvent.type(screen.getByLabelText('Utilization %'), '70');
    await waitFor(() => expect(calls.some((c) => c.url === '/api/labor/plan?warehouseId=0&utilization=70')).toBe(true));
    expect(await screen.findByText(/Planning at 70% utilization/)).toBeInTheDocument();
  });

  it('works out the what-if and the schedule row', () => {
    const s = shift(1, 1, 2, 3) as any;
    expect(withExtra(s, 1)).toMatchObject({ workers: 3, scheduledHours: 22.5, gapPeople: 0, gapHours: 1 });
    expect(withExtra(s, -5)).toMatchObject({ workers: 0, scheduledHours: 0, gapPeople: -3 });
    const shifts = [shift(2, 2, 1, 1), shift(1, 1, 2, 3), { ...shift(3, 1, 0, 0), date: '2026-12-20' }] as any;
    expect(plannedOn(shifts, '2026-12-19').map((x: any) => x.number)).toEqual([1, 2]);
  });

  it('formats durations, what a worker is doing and the dashboard task line', () => {
    expect([duration(40), duration(600), duration(3900), duration(null)]).toEqual(['40 s', '10 min', '1 h 5 min', '—']);
    expect(doing(live[2] as any)).toEqual({ label: 'idle 25 min', color: 'warning' });
    expect(doing({ userId: 5, name: 'X', today: row('5', 'X') } as any).label).toBe('not clocked in');
    const d = { tasks: [{ kind: 'PICK', waiting: 10, inProgress: 2, late: 1, oldestMinutes: 95 }, { kind: 'PUTAWAY', waiting: 3, inProgress: 0, late: 0, oldestMinutes: 5 }] };
    expect(taskDetail(d as any)).toBe('pick 12 · put away 3 · 1 late · oldest 1 h');
    expect(taskDetail({ tasks: [] } as any)).toBe('nothing waiting');
  });
});
