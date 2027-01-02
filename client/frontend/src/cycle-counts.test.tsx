/** Counting a serial-tracked lot (design.md §14.6, §16.8). */
import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import CycleCountsPage from './CycleCountsPage';
import { ConfirmProvider, NotificationProvider } from './ui';

const count = { id: 3, warehouseId: 1, storageId: 12, storageName: 'Fresh', storageScanCode: 'LOC-1', scheduledFor: '2026-12-17', status: 'PENDING', variances: 0 };
const lines = [
  { lotId: 30, sku: 'S-1', expectedQty: 3, serialTracking: 'FULL', serialsOnHand: 3, serials: [] },
  { lotId: 31, sku: 'S-2', expectedQty: 5, serialTracking: 'NONE', serialsOnHand: 0, serials: [] },
];

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

test('the serials found are sent with the count, for tracked lots only', async () => {
  let sent: any;
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    let body: unknown = [];
    if (init?.method === 'PUT') { sent = JSON.parse(init.body); body = { ...count, status: 'COUNTED', variances: 1, lines }; }
    else if (url.endsWith('/api/cycle-counts/3')) body = { ...count, lines };
    else if (url.includes('/api/cycle-counts?')) body = [count];
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  const session = { user: { id: 1, username: 'a', role: 'admin' } as any, permissions: ['MANAGE_COUNTS' as const], tenant: 'default' };
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><MemoryRouter><AuthProvider initial={session}>
    <NotificationProvider><ConfirmProvider><CycleCountsPage /></ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></QueryClientProvider>);
  await userEvent.click(await screen.findByText('LOC-1'));
  await userEvent.type(await screen.findByLabelText('Counted for lot 30'), '2');
  await userEvent.type(screen.getByLabelText('Counted for lot 31'), '5');
  expect(screen.queryByLabelText('Serials found in lot 31')).not.toBeInTheDocument();
  await userEvent.type(screen.getByLabelText('Serials found in lot 30'), 'A-1{enter}A-3');
  await userEvent.click(screen.getByRole('button', { name: 'Submit count' }));
  await waitFor(() => expect(sent).toBeDefined());
  expect(sent.lines).toEqual([{ lotId: 30, countedQty: 2, serials: ['A-1', 'A-3'] }, { lotId: 31, countedQty: 5 }]);
});
