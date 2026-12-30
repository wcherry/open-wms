import React from 'react';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import NotificationsPage from './NotificationsPage';
import OrdersPage from './OrdersPage';
import { AuthProvider } from './auth';
import { ConfirmProvider, NotificationProvider } from './ui';
import { renderWithQuery } from './testing';

const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };

function mockApi(routes: Record<string, unknown>) {
  const calls: { url: string, method: string }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method });
    const key = Object.keys(routes).find((k) => (k.includes(' ') ? `${method} ${url}` === k : url.split('?')[0] === k && method === 'GET'));
    const body = url.includes('/api/me') ? { user, permissions: ['MANAGE_OPERATIONS'], tenant: 'default' } : key ? routes[key] : { message: 'ok' };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const page = (ui: React.ReactElement) => renderWithQuery(
  <MemoryRouter><AuthProvider initial={{ user, permissions: ['MANAGE_OPERATIONS'], tenant: 'default' } as any}>
    <NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider>
  </AuthProvider></MemoryRouter>,
);

afterEach(() => vi.restoreAllMocks());

describe('notifications page', () => {
  it('shows the feed and subscriptions, and reloads after marking one read', async () => {
    const calls = mockApi({
      '/api/notifications': { unread: 1, items: [{ id: 3, exceptionId: 9, warehouseId: 1, level: 0, code: 6, message: 'Lot 9 is too warm', readAt: null, createdAt: '2026-12-01T10:00:00Z' }] },
      '/api/notifications/subscriptions': [{ id: 4, userId: 1, channel: 'EMAIL', target: 'ops@example.com', warehouseId: 0, maxLevel: 0 }],
      '/api/warehouses': [{ id: 1, name: 'Fresno', active: true }],
    });
    page(<NotificationsPage />);
    expect(await screen.findByText('Lot 9 is too warm')).toBeInTheDocument();
    expect(screen.getByText('1 unread')).toBeInTheDocument();
    expect(await screen.findByText('ops@example.com')).toBeInTheDocument();
    expect(screen.getByText(/Fresno/)).toBeInTheDocument();

    const feedLoads = () => calls.filter((c) => c.url === '/api/notifications' && c.method === 'GET').length;
    const before = feedLoads();
    await userEvent.click(screen.getByRole('button', { name: 'Mark read' }));
    await waitFor(() => expect(calls).toContainEqual({ url: '/api/notifications/3/read', method: 'PUT' }));
    await waitFor(() => expect(feedLoads()).toBeGreaterThan(before));
  });
});

describe('orders page', () => {
  it('lists open orders for every warehouse', async () => {
    const calls = mockApi({
      '/api/warehouses': [{ id: 1, name: 'Fresno', active: true }],
      '/api/orders': [{ id: 7, warehouseId: 1, orderNumber: 'SO-7', customerName: 'Fresh Mart', priority: 2, status: 'NEW', requestedShipDate: '2026-12-13T12:00:00Z',
        qtyOrdered: 20, qtyPlanned: 0, qtyAllocated: 0, qtyPicked: 0, qtyShipped: 0 }],
    });
    page(<OrdersPage />);
    expect(await screen.findByText('SO-7')).toBeInTheDocument();
    const list = calls.find((c) => c.url.startsWith('/api/orders?'))!;
    expect(list.url).toContain('warehouseId=0');
    expect(list.url).toContain('status=NEW');
    expect(calls.filter((c) => c.url === '/api/warehouses')).toHaveLength(1);
  });
});
