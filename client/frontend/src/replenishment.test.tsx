import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import ReplenishmentPage from './Replenishment';
import { ConfirmProvider, NotificationProvider } from './ui';

type Call = { url: string; method: string; body?: any };

afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

test('faces show their fill, and Replenish now reports what it did', async () => {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const call = { url: String(input), method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined };
    calls.push(call);
    let answer: unknown = [];
    if (call.url === '/api/warehouses') answer = [{ id: 1, name: 'Fresno', active: true }];
    if (call.url.startsWith('/api/pick-faces')) {
      answer = [{ id: 3, warehouseId: 1, storageId: 9, storageName: 'Cooler F', storageScanCode: 'COOL-F', sku: 'S-1', minQty: 20, maxQty: 60,
        active: true, onHand: 10, available: 10 }];
    }
    if (call.url === '/api/replenishment/run') answer = { created: [41], noReserve: [] };
    return Promise.resolve(new Response(JSON.stringify(answer), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  const session = { user: { id: 1, username: 'sup', role: 'supervisor' } as any, permissions: ['MANAGE_OPERATIONS' as const], tenant: 'default' };
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><MemoryRouter>
    <AuthProvider initial={session}><NotificationProvider><ConfirmProvider><ReplenishmentPage /></ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></QueryClientProvider>);
  expect(await screen.findByText('10 / 60')).toBeInTheDocument();
  expect(screen.getByText('below min')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Replenish now' }));
  expect(await screen.findByText('Created 1 replenishment task')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'POST')).toMatchObject({ url: '/api/replenishment/run', body: { warehouseId: 1 } });
});
