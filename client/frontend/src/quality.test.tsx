import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import QualityPage, { InspectDialog } from './Quality';
import { ConfirmProvider, NotificationProvider } from './ui';

const hold = {
  id: 4, scopeType: 'LOT', scopeId: 3, scopeLabel: 'Lot L-3', warehouseId: 1, reason: 'DAMAGE', note: 'forklift', status: 'ACTIVE',
  placedBy: 1, placedByName: 'Sam Super', placedAt: '2026-12-13T10:00:00Z', lots: 1, units: 60,
};
const pending = {
  holdId: 9, lotId: 7, lotScanCode: 'L-7', sku: 'S-1', qty: 40, warehouseId: 1, waitingSince: '2026-12-13T08:00:00Z', overdue: false,
  sampleQty: 4, checklist: ['Seal intact', 'No mould'], onFail: 'REJECT', ruleName: 'Berries',
};

function mockApi() {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    let body: unknown = [];
    if (url.startsWith('/api/inventory/holds?')) body = [hold];
    else if (url.endsWith('/release')) body = { ...hold, status: 'RELEASED' };
    else if (method === 'POST' && url === '/api/qc/inspections') body = { id: 12, lotId: 7, sku: 'S-1', result: 'FAIL', adjustmentId: 30, results: [], inspectedBy: 2, inspectedAt: '', sampleQty: 4, warehouseId: 1, hasPhoto: false };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const client = () => new QueryClient({ defaultOptions: { queries: { retry: false } } });

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

test('a quality manager releases a hold', async () => {
  const calls = mockApi();
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: ['MANAGE_QUALITY' as const], tenant: 'default' };
  render(<QueryClientProvider client={client()}><MemoryRouter><AuthProvider initial={session}><NotificationProvider><ConfirmProvider><QualityPage /></ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></QueryClientProvider>);
  expect(await screen.findByText('Lot L-3')).toBeInTheDocument();
  expect(screen.getByText('60 in 1 lots')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Release' }));
  // It asks first: the stock can be shipped again.
  await userEvent.click(within(await screen.findByRole('dialog', { name: /Release the hold on Lot L-3/ })).getByRole('button', { name: 'Release' }));
  await waitFor(() => expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/inventory/holds/4/release')).toBe(true));
  expect(await screen.findByText('Released the hold on Lot L-3')).toBeInTheDocument();
});

test('an inspection answers every checklist item and can reject part of the lot', async () => {
  const calls = mockApi();
  const done = vi.fn();
  render(<QueryClientProvider client={client()}><InspectDialog lot={pending as any} onClose={() => {}} onDone={done} /></QueryClientProvider>);
  const record = () => screen.getByRole('button', { name: /Record a/ });
  expect(record()).toBeDisabled();
  await userEvent.click(screen.getAllByRole('button', { name: 'Pass' })[0]);
  expect(record()).toBeDisabled();
  await userEvent.click(screen.getAllByRole('button', { name: 'Fail' })[1]);
  await userEvent.type(screen.getByLabelText(/Units to reject/), '10');
  await userEvent.type(screen.getByLabelText('Serials rejected, if tracked'), 'A-1 A-2');
  await userEvent.click(screen.getByRole('button', { name: 'Record a fail' }));
  await waitFor(() => expect(done).toHaveBeenCalled());
  expect(calls.find((c) => c.method === 'POST')!.body).toEqual({
    lotId: 7, results: [{ item: 'Seal intact', passed: true }, { item: 'No mould', passed: false }], rejectQty: 10, rejectSerials: ['A-1', 'A-2'],
  });
});
