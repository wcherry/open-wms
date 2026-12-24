import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import { MoveLotDialog } from './Moves';
import TransfersPage from './Transfers';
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

const client = () => new QueryClient({ defaultOptions: { queries: { retry: false } } });

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

test('moving part of a lot sends the quantity and destination', async () => {
  const calls = mockApi(() => ({ lots: [{ lotId: 9, sku: 'S-1', qty: 20, palletId: 4, palletScanCode: 'MV-4' }], to: { id: 2, name: 'Cooler B' } }));
  const done = vi.fn();
  render(<MoveLotDialog lot={{ id: 3, sku: 'S-1', qty: 50 }} onClose={() => {}} onDone={done} />);
  const qty = screen.getByLabelText(/Quantity/);
  await userEvent.clear(qty);
  await userEvent.type(qty, '20');
  await userEvent.type(screen.getByLabelText(/To location/), 'COOL-B');
  await userEvent.click(screen.getByRole('button', { name: 'Move' }));
  await waitFor(() => expect(done).toHaveBeenCalled());
  expect(calls[0]).toMatchObject({ method: 'POST', url: '/api/inventory/moves', body: { lotId: 3, qty: 20, toStorageScanCode: 'COOL-B' } });
});

test('a picking transfer can be shipped', async () => {
  const transfer = {
    id: 7, fromWarehouseId: 1, fromWarehouseName: 'Fresno', toWarehouseId: 2, toWarehouseName: 'Bakersfield', status: 'PICKING', overdue: false,
    shippingLoadId: 40, lines: [{ id: 1, sku: 'S-1', qty: 70, allocated: 70, picked: 70 }],
  };
  const calls = mockApi((c) => {
    if (c.url === '/api/transfers') return [transfer];
    if (c.url.endsWith('/status')) return { transfer: { ...transfer, status: 'IN_TRANSIT', receivingLoadId: 41 }, shortages: [] };
    return [];
  });
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: ['MANAGE_OPERATIONS' as const], tenant: 'default' };
  render(<QueryClientProvider client={client()}><MemoryRouter><AuthProvider initial={session}><NotificationProvider><ConfirmProvider><TransfersPage /></ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></QueryClientProvider>);
  expect(await screen.findByText('Fresno → Bakersfield')).toBeInTheDocument();
  expect(screen.getByText('S-1: 70 / 70')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Ship' }));
  expect(await screen.findByText('Transfer 7 is in transit')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/transfers/7/status', body: { status: 'IN_TRANSIT' } });
});
