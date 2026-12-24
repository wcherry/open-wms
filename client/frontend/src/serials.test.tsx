import React from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import SerialsPage from './Serials';
import { ConfirmProvider, NotificationProvider } from './ui';

afterEach(() => { vi.restoreAllMocks(); });

test('a shipped serial shows the order, customer and history', async () => {
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any) => {
    const answer = String(input) === '/api/serials/S-1/B-002'
      ? { serial: { id: 1, sku: 'S-1', serial: 'B-002', status: 'SHIPPED', orderId: 4, orderNumber: 'SER-1', customer: 'Fresh Mart', lotId: 9 },
          events: [{ event: 'RECEIVED', refType: 'PALLET', refId: 3 }, { event: 'SHIPPED', refType: 'LOAD', refId: 8 }] }
      : [];
    return Promise.resolve(new Response(JSON.stringify(answer), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: [], tenant: 'default' };
  render(<QueryClientProvider client={new QueryClient()}><AuthProvider initial={session}><NotificationProvider><ConfirmProvider><SerialsPage /></ConfirmProvider></NotificationProvider></AuthProvider></QueryClientProvider>);
  await userEvent.type(screen.getByLabelText('SKU'), 'S-1');
  await userEvent.type(screen.getByLabelText('Serial (empty: all)'), 'B-002{Enter}');
  expect(await screen.findByText(/Order SER-1 for Fresh Mart/)).toBeInTheDocument();
  expect(screen.getByText('shipped (load 8)')).toBeInTheDocument();
});
