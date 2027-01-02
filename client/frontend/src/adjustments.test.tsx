import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import AdjustmentsPage, { AdjustLotDialog } from './Adjustments';
import { ConfirmProvider, NotificationProvider } from './ui';

const reasons = [
  { code: 'DAMAGED', description: 'Damaged', direction: 'OUT', requiresApproval: false, active: true },
  { code: 'FOUND', description: 'Found stock', direction: 'IN', requiresApproval: false, active: true },
  { code: 'CORRECTION', description: 'Correcting a mistake', direction: 'BOTH', requiresApproval: false, active: true },
];
const pending = {
  id: 9, warehouseId: 1, lotId: 3, lotScanCode: 'LOT-3', sku: 'S-1', qtyBefore: 50, qtyDelta: -20, unitCost: 2, value: 40, reasonCode: 'LOST',
  status: 'PENDING_APPROVAL', requestedBy: 2, requestedByName: 'Jo Black', hasPhoto: false, serials: ['A-1', 'A-2'],
};

function mockApi() {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    let body: unknown = [];
    if (url.startsWith('/api/adjustment-reasons')) body = reasons;
    else if (method === 'POST') body = { ...pending, id: 10, qtyDelta: -3, status: 'POSTED', reasonCode: 'DAMAGED' };
    else if (url.includes('status=PENDING_APPROVAL')) body = [pending];
    else if (url.endsWith('/approve')) body = { ...pending, status: 'POSTED' };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const wrap = (ui: React.ReactElement) =>
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><MemoryRouter>{ui}</MemoryRouter></QueryClientProvider>);

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

test('a lot is adjusted down with a reason that fits', async () => {
  const calls = mockApi();
  const done = vi.fn();
  wrap(<AdjustLotDialog lot={{ id: 3, sku: 'S-1', qty: 50, scanCode: 'LOT-3' }} onClose={() => {}} onDone={done} />);
  await userEvent.type(await screen.findByLabelText(/^Quantity \(base units\)/), '3');
  await userEvent.click(screen.getByRole('combobox', { name: /^Reason/ }));
  // Removing offers OUT and BOTH reasons, not FOUND.
  expect(await screen.findByRole('option', { name: /DAMAGED/ })).toBeInTheDocument();
  expect(screen.queryByRole('option', { name: /FOUND/ })).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole('option', { name: /DAMAGED/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Adjust' }));
  await waitFor(() => expect(done).toHaveBeenCalled());
  expect(calls.find((c) => c.method === 'POST')!.body).toEqual({ lotId: 3, qtyDelta: -3, reasonCode: 'DAMAGED' });
});

test('the serials of the units removed are sent', async () => {
  const calls = mockApi();
  const done = vi.fn();
  wrap(<AdjustLotDialog lot={{ id: 3, sku: 'S-1', qty: 50 }} onClose={() => {}} onDone={done} />);
  await userEvent.type(await screen.findByLabelText(/^Quantity \(base units\)/), '2');
  await userEvent.click(screen.getByRole('combobox', { name: /^Reason/ }));
  await userEvent.click(await screen.findByRole('option', { name: /DAMAGED/ }));
  await userEvent.type(screen.getByLabelText('Serials, if tracked'), 'A-1{enter}A-2, ');
  await userEvent.click(screen.getByRole('button', { name: 'Adjust' }));
  await waitFor(() => expect(done).toHaveBeenCalled());
  expect(calls.find((c) => c.method === 'POST')!.body.serials).toEqual(['A-1', 'A-2']);
});

test('an approver approves a pending adjustment', async () => {
  const calls = mockApi();
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: ['APPROVE_ADJUSTMENTS' as const], tenant: 'default' };
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <MemoryRouter><AuthProvider initial={session}><NotificationProvider><ConfirmProvider><AdjustmentsPage /></ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter>
    </QueryClientProvider>,
  );
  expect(await screen.findByText('LOT-3')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Approve' }));
  await waitFor(() => expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/inventory/adjustments/9/approve')).toBe(true));
  expect(await screen.findByText('Approved the S-1 adjustment')).toBeInTheDocument();
});
