import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { LocalizationProvider } from '@mui/x-date-pickers/LocalizationProvider';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';
import { AuthProvider } from './auth';
import ReturnsPage, { DispositionDialog } from './Returns';
import VendorReturnsPage from './VendorReturns';
import { RecallBanner } from './Recalls';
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

const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: ['MANAGE_RETURNS' as const, 'FLOOR_WORK' as const], tenant: 'default' };
function wrap(ui: React.ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(<QueryClientProvider client={client}><LocalizationProvider dateAdapter={AdapterDayjs}><MemoryRouter><AuthProvider initial={session}><NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></LocalizationProvider></QueryClientProvider>);
}

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

const pending = {
  lotId: 31, receiptId: 5, rmaId: 2, rmaNumber: 'RMA-00002', sku: 'S-1', qty: 10, returnReason: 'DAMAGED', condition: 'OPENED',
  receivedAt: '2026-12-20T10:00:00Z', overdue: true, canRestock: true, gradedSkus: ['S-1-B'], checklist: ['Packaging intact'], ruleName: 'Returned goods check',
};

test('the RMA list shows progress and the queue flags overdue lots', async () => {
  mockApi((c) => {
    if (c.url.startsWith('/api/rmas')) return [{ id: 2, rmaNumber: 'RMA-00002', rmaType: 'CUSTOMER', status: 'PARTIALLY_RECEIVED', customerName: 'Fresh Mart',
      qtyAuthorized: 20, qtyReceived: 10, qtyDecided: 0, lines: [], receipts: [] }];
    if (c.url === '/api/returns/pending') return [pending];
    return [];
  });
  wrap(<ReturnsPage />);
  expect(await screen.findByText('RMA-00002')).toBeInTheDocument();
  expect(screen.getByText('Fresh Mart')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('tab', { name: 'Disposition queue' }));
  expect(await screen.findByText('overdue')).toBeInTheDocument();
});

test('a returned lot is split across two dispositions with its checklist', async () => {
  const calls = mockApi(() => ({ dispositions: [{ id: 1 }, { id: 2 }], adjustments: [], rmaClosed: true }));
  const done = vi.fn();
  wrap(<DispositionDialog lot={pending as any} onClose={() => {}} onDone={done} />);
  await userEvent.click(screen.getByLabelText('Packaging intact'));
  const qty = screen.getByLabelText(/Quantity, part 1/);
  await userEvent.clear(qty);
  await userEvent.type(qty, '6');
  await userEvent.click(screen.getByLabelText(/^Disposition/));
  await userEvent.click(await screen.findByRole('option', { name: 'Restock' }));
  await userEvent.click(screen.getByRole('button', { name: 'Split off a part' }));
  await userEvent.type(screen.getByLabelText(/Quantity, part 2/), '4');
  const second = screen.getAllByLabelText(/^Disposition/)[1];
  await userEvent.click(second);
  await userEvent.click(await screen.findByRole('option', { name: 'Dispose' }));
  await userEvent.click(screen.getByRole('button', { name: 'Record disposition' }));
  await waitFor(() => expect(done).toHaveBeenCalled());
  expect(calls[0]).toMatchObject({
    method: 'POST', url: '/api/returns/dispositions',
    body: { lotId: 31, checklist: [{ item: 'Packaging intact', passed: true }], lines: [{ qty: 6, disposition: 'RESTOCK' }, { qty: 4, disposition: 'DISPOSE' }] },
  });
});

test('a picking vendor return can be shipped', async () => {
  const rtv = { id: 3, rtvNumber: 'RTV-00003', vendorName: 'Valley Berry Farms', status: 'PICKING', qty: 12, value: 30, loadId: 50,
    lines: [{ id: 1, lotId: 9, sku: 'S-1', qty: 12, reason: 'QC_FAILED', serials: [], pickStatus: 'COMPLETED' }] };
  const calls = mockApi((c) => (c.url === '/api/vendor-returns' ? [rtv] : { ...rtv, status: 'SHIPPED' }));
  wrap(<VendorReturnsPage />);
  await userEvent.click(await screen.findByText('RTV-00003'));
  const dialog = await screen.findByRole('dialog');
  await userEvent.click(within(dialog).getByRole('button', { name: 'Ship' }));
  expect(await screen.findByText('RTV-00003 is shipped')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/vendor-returns/3/status', body: { status: 'SHIPPED' } });
});

test('the recall banner names recalls in force and ignores closed ones', async () => {
  mockApi(() => [
    { id: 1, recallNumber: 'RCL-00001', sku: 'S-1', severity: 'CLASS_I', status: 'RECOVERING', scopes: [], customers: [] },
    { id: 2, recallNumber: 'RCL-00002', sku: 'S-2', severity: 'CLASS_II', status: 'CLOSED', scopes: [], customers: [] },
  ]);
  wrap(<RecallBanner />);
  expect(await screen.findByText(/RCL-00001 \(S-1, class i\)/i)).toBeInTheDocument();
  expect(screen.queryByText(/RCL-00002/)).not.toBeInTheDocument();
});

test('the returns report shows a SKU\'s return rate and the vendor summary', async () => {
  const { ReturnsReport } = await import('./ReportsPage');
  const calls = mockApi((c) => (c.url.startsWith('/api/reports/vendor-returns')
    ? { rows: [{ vendorId: 4, vendorName: 'Valley Berry Farms', reason: 'QC_FAILED', returns: 1, units: 12, valueShipped: 30, creditReceived: 25 }], waitingUnits: 3, waitingValue: 7.5 }
    : [{ key: 'S-1', label: 'Strawberries', units: 4, value: 10, shipped: 40, returnRate: 0.1 }]));
  wrap(<ReturnsReport />);
  expect(await screen.findByText('Valley Berry Farms')).toBeInTheDocument();
  expect(screen.getByText(/Waiting to go back: 3 units/)).toBeInTheDocument();
  await userEvent.click(screen.getByLabelText(/^By/));
  await userEvent.click(await screen.findByRole('option', { name: 'SKU' }));
  expect(await screen.findByText('10%')).toBeInTheDocument();
  expect(calls.some((c) => c.url.includes('groupBy=sku'))).toBe(true);
});
