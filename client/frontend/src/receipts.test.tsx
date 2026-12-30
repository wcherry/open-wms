import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import { renderWithQuery } from './testing';
import userEvent from '@testing-library/user-event';
import { vi } from 'vitest';
import { ExtraPanel, ReceiptReportView, ReceivePanel, VendorAccuracyReport, countProblem, countRows, countsToSend } from './ReceiptParts';
import VendorReportEmailDialog from './VendorReportEmailDialog';
import LoadDetailsModal from './LoadDetailsModal';
import type { Load, PalletDto as Pallet } from './api-types';
import { ConfirmProvider, NotificationProvider } from './ui';

vi.mock('./components/BarCode', () => ({ default: () => null }));

type Call = { url: string; method: string; body?: any };

const load = { id: 7, type: 'RECEIVING', status: 'UNLOADING', nextStatuses: ['COMPLETED'], referenceNumber: 'PO-7', expectedDelivery: new Date(), numberOfPallets: 1, vendorCompanyId: null } as unknown as Load;
const pallet = {
  id: 70, scanCode: 'P-70', loadId: 7, warehouseId: 1,
  lots: [
    { id: 701, status: 'INCOMING', sku: 'STRAW', itemQty: 10, palletId: 70 },
    { id: 702, status: 'INCOMING', sku: 'BLUE', itemQty: 20, palletId: 70 },
  ],
} as unknown as Pallet;
const report = {
  schemaVersion: 1, id: 1, loadId: 7, referenceNumber: 'PO-7', warehouseId: 1, vendorCompanyId: 4, vendorName: 'Berry Farms', status: 'OPEN',
  emailStatus: 'SKIPPED', emailNote: 'Not emailed: Email isn’t set up (SMTP_URL)',
  totals: { lines: 2, linesAsExpected: 1, unitsExpected: 30, unitsReceived: 28, unitsDamaged: 0, unitsShort: 2, unitsOver: 0, unitsExtra: 3, discrepancy: true },
  lines: [
    { palletId: 70, palletScanCode: 'P-70', lotId: 701, sku: 'STRAW', expected: 10, received: 8, damaged: 0, short: 2, over: 0, asExpected: false, neverArrived: false, note: 'Two missing' },
    { palletId: 70, palletScanCode: 'P-70', lotId: 702, sku: 'BLUE', expected: 20, received: 20, damaged: 0, short: 0, over: 0, asExpected: true, neverArrived: false },
  ],
  extras: [{ palletId: 71, palletScanCode: 'X-7-1', lotId: 703, sku: 'STRAW', qty: 3 }],
  photos: [{ palletId: 70, palletScanCode: 'P-70' }],
};

function mockApi(overrides: Record<string, { status: number; body: unknown }> = {}) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: typeof init?.body === 'string' ? JSON.parse(init.body) : init?.body });
    const o = Object.entries(overrides).find(([k]) => `${method} ${url}`.startsWith(k));
    if (o) return Promise.resolve(new Response(JSON.stringify(o[1].body), { status: o[1].status, headers: { 'Content-Type': 'application/json' } }));
    const body = url.includes('/vendor-accuracy') ? [{ vendorCompanyId: 4, vendorName: 'Berry Farms', month: '2026-12', shipments: 3, shipmentsAsExpected: 2, lines: 10, linesAsExpected: 8, lineAccuracyPct: 80, unitsExpected: 100, unitsReceived: 95, unitsShort: 5, unitsOver: 0, unitsDamaged: 1, unitsExtra: 0 }]
      : url.includes('/receipt-report/send') ? { ...report, emailStatus: 'SENT', emailNote: null, sentTo: 'claims@berry.example' }
      : url.includes('/receipt-report') && method === 'PUT' ? { ...report, status: 'ACKNOWLEDGED' }
      : url.includes('/receipt-report') ? report
      : url.includes('/extras') ? { id: 1, palletId: 71, palletScanCode: 'X-7-1', lotId: 703 }
      : url.includes('/receive/') ? { id: 70, message: 'Received 3 lots' }
      : url.startsWith('/api/loads/7/pallets') ? [pallet]
      : url.startsWith('/api/loads/7') ? load
      : url.startsWith('/api/companies') ? [{ id: 4, name: 'Berry Farms' }]
      : url.startsWith('/api/warehouses') ? [{ id: 1, name: 'Fresno' }]
      : { id: 1, message: 'ok' };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

afterEach(() => vi.restoreAllMocks());

test('counts start at what was expected and are checked before they are sent', () => {
  const rows = countRows(pallet);
  expect(rows.map((r) => [r.sku, r.received, r.damaged])).toEqual([['STRAW', '10', '0'], ['BLUE', '20', '0']]);
  expect(countProblem(rows)).toBeNull();
  expect(countProblem([{ ...rows[0], damaged: '2' }])).toMatch(/say why 2 are damaged/);
  expect(countProblem([{ ...rows[0], received: '-1' }])).toMatch(/whole numbers/);
  expect(countProblem([{ ...rows[0], received: '1.5' }])).toMatch(/whole numbers/);
  expect(countsToSend([{ ...rows[0], received: '', damaged: '2', reason: ' Crushed ' }])).toEqual([
    { lotId: 701, qtyReceived: 0, qtyDamaged: 2, damageReason: 'Crushed', note: null },
  ]);
});

test('a pallet is received as expected unless "Quantity differs" is ticked', async () => {
  const calls = mockApi();
  const done = vi.fn();
  render(<ReceivePanel load={load} pallet={pallet} onDone={done} onCancel={() => {}} />);
  expect(screen.getByText(/10 × STRAW, 20 × BLUE received as expected/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Receive' }));
  await waitFor(() => expect(done).toHaveBeenCalledWith('Pallet P-70: received 3 lots'));
  const put = calls.find((c) => c.method === 'PUT')!;
  expect(put.url).toBe('/api/loads/7/receive/70');
  expect(put.body).toBeUndefined();
});

test('counted damage needs a reason, then the counts are sent', async () => {
  const calls = mockApi();
  const done = vi.fn();
  render(<ReceivePanel load={load} pallet={pallet} onDone={done} onCancel={() => {}} />);
  await userEvent.click(screen.getByLabelText('Quantity differs'));
  const received = screen.getByLabelText('Received STRAW');
  await userEvent.clear(received);
  await userEvent.type(received, '8');
  const damaged = screen.getByLabelText('Damaged BLUE');
  await userEvent.clear(damaged);
  await userEvent.type(damaged, '2');
  const blue = screen.getByLabelText('Received BLUE');
  await userEvent.clear(blue);
  await userEvent.type(blue, '18');
  await userEvent.click(screen.getByRole('button', { name: 'Receive' }));
  expect(await screen.findByText('BLUE: say why 2 are damaged')).toBeInTheDocument();
  expect(calls.filter((c) => c.method === 'PUT')).toHaveLength(0);

  await userEvent.type(screen.getByLabelText('Damage reason BLUE'), 'Crushed');
  await userEvent.click(screen.getByRole('button', { name: 'Receive' }));
  await waitFor(() => expect(done).toHaveBeenCalled());
  expect(calls.find((c) => c.method === 'PUT')!.body).toEqual({
    lots: [
      { lotId: 701, qtyReceived: 8, qtyDamaged: 0, damageReason: null, note: null },
      { lotId: 702, qtyReceived: 18, qtyDamaged: 2, damageReason: 'Crushed', note: null },
    ],
  });
});

test('the server’s refusal shows in the panel', async () => {
  mockApi({ 'PUT /api/loads/7/receive/70': { status: 400, body: { message: 'Lot 701 (STRAW): 12 counted is 2 more than the 10 expected' } } });
  render(<ReceivePanel load={load} pallet={pallet} onDone={() => {}} onCancel={() => {}} />);
  await userEvent.click(screen.getByRole('button', { name: 'Receive' }));
  expect(await screen.findByText(/2 more than the 10 expected/)).toBeInTheDocument();
});

test('an unexpected item is received onto a new pallet', async () => {
  const calls = mockApi();
  const done = vi.fn();
  render(<ExtraPanel load={load} onDone={done} onCancel={() => {}} />);
  const receive = screen.getByRole('button', { name: 'Receive' });
  expect(receive).toBeDisabled();
  await userEvent.type(screen.getByLabelText('SKU'), 'STRAW');
  await userEvent.type(screen.getByLabelText('Quantity'), '3');
  await userEvent.click(receive);
  await waitFor(() => expect(done).toHaveBeenCalledWith('3 × STRAW received onto pallet X-7-1'));
  expect(calls.find((c) => c.method === 'POST')).toMatchObject({ url: '/api/loads/7/extras', body: { sku: 'STRAW', qty: 3, lotCode: null, note: null } });
});

test('the receipt report shows the differences and can be acknowledged and sent', async () => {
  const calls = mockApi();
  renderWithQuery(<ReceiptReportView loadId={7} />);
  expect(await screen.findByText(/1 of 2 lines as expected/)).toBeInTheDocument();
  expect(screen.getByText(/short 2, over 0, not on the ASN 3/)).toBeInTheDocument();
  expect(screen.getByText(/Berry Farms · Not emailed/)).toBeInTheDocument();
  expect(screen.getByText('Not on the ASN')).toBeInTheDocument();
  expect(screen.getByAltText('Pallet P-70')).toHaveAttribute('src', '/api/loads/7/receive/70/photo');
  await userEvent.click(screen.getByRole('button', { name: 'Send to vendor' }));
  expect(await screen.findByText(/Emailed to claims@berry.example/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Acknowledge' }));
  expect(await screen.findByText('acknowledged')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/loads/7/receipt-report', body: { status: 'ACKNOWLEDGED' } });
  expect(screen.queryByRole('button', { name: 'Acknowledge' })).not.toBeInTheDocument();
});

test('a load not yet completed has no report to show', async () => {
  mockApi({ 'GET /api/loads/7/receipt-report': { status: 404, body: { message: 'A receipt report for load 7 (it is made when a receiving load is completed)' } } });
  renderWithQuery(<ReceiptReportView loadId={7} />);
  expect(await screen.findByText(/it is made when a receiving load is completed/)).toBeInTheDocument();
});

test('the load dialog receives through the panel and records unexpected items', async () => {
  const calls = mockApi();
  renderWithQuery(<NotificationProvider><ConfirmProvider><LoadDetailsModal value={load} show onClose={() => {}} /></ConfirmProvider></NotificationProvider>);
  const row = (await screen.findByText('P-70')).closest('tr')!;
  await userEvent.click(within(row).getByRole('button', { name: 'Receive' }));
  expect(screen.getByText('Receive pallet P-70')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Unexpected item' }));
  expect(screen.getByText('Unexpected item (not on the ASN)')).toBeInTheDocument();
  expect(screen.getByLabelText('Vendor')).toBeInTheDocument();
  expect(calls.some((c) => c.url === '/api/companies?type=VENDOR')).toBe(true);
});

test('vendor accuracy lists vendors by month', async () => {
  mockApi();
  renderWithQuery(<VendorAccuracyReport warehouses={[{ id: 1, name: 'Fresno' } as any]} />);
  const row = (await screen.findByText('Berry Farms')).closest('tr')!;
  expect(within(row).getByText('80%')).toBeInTheDocument();
  expect(within(row).getByText('2026-12')).toBeInTheDocument();
});

test('a vendor’s receipt report address is saved, or cleared to use the contact email', async () => {
  const calls = mockApi();
  const close = vi.fn();
  render(<VendorReportEmailDialog companyId={4} companyName="Berry Farms" contactEmail="sales@berry.example" current={null} onClose={close} />);
  expect(screen.getByText(/use the contact email \(sales@berry.example\)/)).toBeInTheDocument();
  await userEvent.type(screen.getByLabelText('Receipt report email'), 'claims@berry.example');
  await userEvent.click(screen.getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(close).toHaveBeenCalledWith(true));
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/companies/4/receiving-report-email', body: { receivingReportEmail: 'claims@berry.example' } });
});
