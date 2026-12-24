import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import PickTasks from './PickTasks';
import { ConfirmProvider, NotificationProvider } from './ui';

const tasks = [
  { id: 11, warehouseId: 1, status: 'ASSIGNED', priority: 3, pickId: 1, loadId: 5, loadReference: 'OUT-5', orderNumber: 'SO-1', sku: 'S', itemName: 'Strawberries',
    qty: 60, qtyDisplay: '1 PL + 12 CS', lotId: 3, lotScanCode: 'LOT-A', storageName: 'Fresh Veggies', assignedTo: 2, assignedToName: 'Jack Black' },
  { id: 12, warehouseId: 1, status: 'SHORT', priority: 3, pickId: 2, loadId: 5, sku: 'S', qty: 10, lotId: 4, shortQty: 10, shortReason: 'Damaged' },
];
const pickers = [
  { id: 2, name: 'Jack Black', role: 'user', clockedIn: true, queued: 1, kinds: ['PICK'], zones: [] },
  { id: 3, name: 'Ann Picker', role: 'picker', clockedIn: false, queued: 0, kinds: ['PICK'], zones: [] },
];
const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };

function mockApi() {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    const body = url.includes('/api/tasks/workers') ? pickers : url.startsWith('/api/tasks/picks?') ? tasks : { ...tasks[0], assignedTo: 3 };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(permissions: string[]) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AuthProvider initial={{ user, permissions, tenant: 'default' } as any}><NotificationProvider><ConfirmProvider>
        <MemoryRouter><PickTasks warehouseId={1} /></MemoryRouter>
      </ConfirmProvider></NotificationProvider></AuthProvider>
    </QueryClientProvider>,
  );
}

afterEach(() => vi.restoreAllMocks());

describe('pick tasks', () => {
  it('lists live tasks and lets a supervisor reassign one', async () => {
    const calls = mockApi();
    show(['MANAGE_OPERATIONS']);
    expect(await screen.findByText('1 PL + 12 CS')).toBeInTheDocument();
    expect(calls.find((c) => c.url.startsWith('/api/tasks/picks'))!.url).toContain('status=OPEN%2CASSIGNED%2CIN_PROGRESS');
    expect(screen.getByText('10 short: Damaged')).toBeInTheDocument();

    await userEvent.click(within(screen.getByLabelText('Picker for task 11')).getByRole('combobox'));
    await userEvent.click(await screen.findByRole('option', { name: 'Ann Picker' }));
    expect(await screen.findByText('Task 11 given to Ann Picker')).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/tasks/11/assign', body: { userId: 3 } });
  });

  it('shows read-only pickers without MANAGE_OPERATIONS', async () => {
    mockApi();
    show([]);
    expect(await screen.findByText('Jack Black')).toBeInTheDocument();
    expect(screen.queryByLabelText('Picker for task 11')).not.toBeInTheDocument();
  });
});
