import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { LocalizationProvider } from '@mui/x-date-pickers/LocalizationProvider';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';
import { AuthProvider } from './auth';
import KpisPage, { kpiValue } from './KpisPage';
import { ReportLibrary, ReportSchedules, cellText } from './ReportLibrary';
import { ConfirmProvider, NotificationProvider } from './ui';

type Call = { url: string; method: string; body?: any };

function mockApi(answer: (c: Call) => unknown) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const call = { url: String(input), method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined };
    calls.push(call);
    return Promise.resolve(new Response(JSON.stringify(answer(call) ?? []), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function wrap(ui: React.ReactNode, permissions: string[] = ['MANAGE_SETTINGS', 'VIEW_FINANCIALS'], path = '/') {
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: permissions as any, tenant: 'default' };
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(<QueryClientProvider client={client}><LocalizationProvider dateAdapter={AdapterDayjs}><MemoryRouter initialEntries={[path]}><AuthProvider initial={session}>
    <NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></LocalizationProvider></QueryClientProvider>);
}

afterEach(() => { vi.restoreAllMocks(); });

const point = (bucket: string, value: number | null, count: number) => ({ bucket, value, numerator: 0, denominator: 0, count });
const report = {
  warehouseId: 0, from: '2026-12-18', to: '2026-12-24', grain: 'day', timeZone: 'UTC',
  kpis: [
    { kpi: 'on_time_shipment', name: 'On-time shipment', unit: 'percent', higherIsBetter: true, target: 95, warning: 90, status: 'warning',
      total: point('2026-12-18', 92.5, 40), points: [point('2026-12-23', 100, 3), point('2026-12-24', 80, 5)] },
    { kpi: 'dock_to_stock', name: 'Dock-to-stock time', unit: 'hours', higherIsBetter: false, target: null, warning: null, status: null,
      total: point('2026-12-18', 3.25, 12), points: [point('2026-12-23', null, 0), point('2026-12-24', 3.25, 12)] },
  ],
};

test('values carry their unit', () => {
  expect(kpiValue(92.5, 'percent')).toBe('92.5%');
  expect(kpiValue(3.25, 'hours')).toBe('3.3 h');
  expect(kpiValue(41, 'per_hour')).toBe('41 an hour');
  expect(kpiValue(null, 'percent')).toBe('—');
  expect(cellText(0.125, 'fraction')).toBe('12.5%');
  expect(cellText(true, 'bool')).toBe('Yes');
  expect(cellText(null, 'text')).toBe('—');
});

test('each KPI is a tile against its target, and opens to its records', async () => {
  const calls = mockApi((c) => {
    if (c.url.startsWith('/api/kpis?')) return report;
    if (c.url === '/api/kpis/on_time_shipment/definition') return { id: 'on_time_shipment', name: 'On-time shipment', formula: 'Orders shipped on or before the requested ship date ÷ orders shipped',
      unit: 'percent', higherIsBetter: true, aggregate: 'ratio', source: 'Orders', records: 'Orders shipped' };
    if (c.url.startsWith('/api/kpis/on_time_shipment/records')) return { kpi: {}, day: '2026-12-24', point: point('2026-12-24', 80, 5),
      records: [{ at: '2026-12-24 10:00:00', numerator: 0, denominator: 1, refType: 'ORDER', refId: 7, label: 'SO-7', due: '2026-12-23' }] };
    return [];
  });
  wrap(<KpisPage />);
  expect(await screen.findByText('92.5%')).toBeInTheDocument();
  expect(screen.getByText('Below target')).toBeInTheDocument();
  expect(screen.getByText('12 records · no target')).toBeInTheDocument();
  expect(calls.some((c) => /\/api\/kpis\?warehouseId=0&from=\d{4}-\d\d-\d\d&to=\d{4}-\d\d-\d\d&grain=day/.test(c.url))).toBe(true);

  await userEvent.click(screen.getByRole('button', { name: /On-time shipment/ }));
  const dialog = await screen.findByRole('dialog');
  expect(await within(dialog).findByText(/requested ship date ÷ orders shipped/)).toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole('button', { name: '2026-12-24' }));
  expect(await within(dialog).findByText('SO-7')).toBeInTheDocument();

  // By week asks the server again
  await userEvent.click(within(dialog).getAllByRole('button', { name: 'Close' }).at(-1)!);
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  await userEvent.click(screen.getByRole('button', { name: 'By week' }));
  await waitFor(() => expect(calls.some((c) => c.url.includes('grain=week'))).toBe(true));
});

test('targets are saved per KPI', async () => {
  const calls = mockApi((c) => {
    if (c.url.startsWith('/api/kpis?')) return report;
    if (c.url.startsWith('/api/kpis/targets')) return [{ kpi: 'on_time_shipment', name: 'On-time shipment', unit: 'percent', higherIsBetter: true, target: null, warning: null, setFor: null }];
    return [];
  });
  wrap(<KpisPage />);
  await userEvent.click(await screen.findByRole('button', { name: 'Targets' }));
  await userEvent.type(await screen.findByLabelText(/On-time shipment target/), '95');
  await userEvent.click(screen.getByRole('button', { name: 'Save targets' }));
  await waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ warehouseId: 0, kpi: 'on_time_shipment', target: 95, warning: null }));
});

const library = [
  { id: 'adjustments', name: 'Adjustments', description: 'Approved adjustments', category: 'Inventory', permission: 'VIEW_FINANCIALS',
    params: [{ key: 'warehouseId', label: 'Warehouse', kind: 'warehouse', options: [], default: '0', required: false },
      { key: 'from', label: 'From', kind: 'date', options: [], default: 'today-29', required: false }],
    columns: [{ key: 'sku', label: 'SKU', kind: 'text' }, { key: 'netValue', label: 'Net value', kind: 'money' }] },
];

test('a report runs with its parameters and columns, and saves as a view', async () => {
  const calls = mockApi((c) => {
    if (c.url === '/api/reports') return library;
    if (c.url.startsWith('/api/reports/adjustments/run')) return { report: 'adjustments', name: 'Adjustments', params: {}, total: 1,
      columns: [{ key: 'netValue', label: 'Net value', kind: 'money' }], rows: [{ netValue: -12.5 }] };
    if (c.url === '/api/report-views' && c.method === 'POST') return { id: 9, message: 'View saved' };
    return [];
  });
  wrap(<ReportLibrary />, ['VIEW_FINANCIALS'], '/reports?tab=library&report=adjustments');
  expect(await screen.findByText('Approved adjustments')).toBeInTheDocument();
  await userEvent.click(screen.getByLabelText('Net value'));
  await userEvent.click(screen.getByRole('button', { name: 'Run' }));
  await waitFor(() => expect(calls.some((c) => c.url === '/api/reports/adjustments/run?warehouseId=0&from=today-29&columns=netValue')).toBe(true));
  expect(await screen.findByText('-$12.50')).toBeInTheDocument();

  await userEvent.click(screen.getByRole('button', { name: 'Save as view' }));
  const name = await screen.findByLabelText(/Name/);
  await userEvent.clear(name);
  await userEvent.type(name, 'Monthly write-offs');
  await userEvent.click(screen.getByRole('button', { name: 'Save view' }));
  await waitFor(() => expect(calls.find((c) => c.method === 'POST')?.body).toEqual({
    reportId: 'adjustments', name: 'Monthly write-offs', params: { warehouseId: '0', from: 'today-29' }, columns: ['netValue'], sortColumn: null, sortDesc: false, shared: false,
  }));
});

test('schedules list when they go and can be sent now', async () => {
  const calls = mockApi((c) => {
    if (c.url === '/api/report-schedules') return [{ id: 3, viewId: 9, viewName: 'Monthly write-offs', reportId: 'adjustments', format: 'XLSX', frequency: 'WEEKLY', weekday: 1,
      runTime: '07:00', warehouseId: 0, timeZone: 'UTC', recipients: [1, 2], ownerId: 1, active: true, nextRunAt: '2026-12-28T07:00:00Z', lastStatus: 'PARTIAL' }];
    if (c.url === '/api/report-schedules/3/send') return { id: 1, scheduleId: 3, attempt: 1, rowsCount: 4, sentTo: '[1]', skipped: '[2]', status: 'PARTIAL' };
    return [];
  });
  wrap(<ReportSchedules />);
  expect(await screen.findByText('Every Monday at 07:00 (UTC)')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Send now' }));
  await waitFor(() => expect(calls.some((c) => c.url === '/api/report-schedules/3/send' && c.method === 'POST')).toBe(true));
  expect(await screen.findByText('Sent (partial)')).toBeInTheDocument();
});
