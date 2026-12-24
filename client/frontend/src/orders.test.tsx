import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { configureLocale } from './locale';
import { AuthProvider } from './auth';
import OrderDetailsModal from './OrderDetailsModal';
import { canCancel, canHold, canPlan, emptyLine, progress, toOrderDto } from './orders';
import { toneOf } from './ui/status';
import { ConfirmProvider, NotificationProvider } from './ui';

const order = {
  id: 7, warehouseId: 1, orderNumber: 'SO-7', customerName: 'Fresh Mart', priority: 2, status: 'NEW', shipMethod: 'LTL',
  requestedShipDate: '2026-12-13T12:00:00Z', qtyOrdered: 20, qtyPlanned: 0, qtyAllocated: 0, qtyPicked: 0, qtyShipped: 0,
};
const detail = {
  order,
  lines: [{ id: 1, orderId: 7, lineNumber: 1, sku: 'S', name: 'Strawberries', qtyOrdered: 20, qtyPlanned: 0, qtyAllocated: 0, qtyPicked: 0, qtyShipped: 0, minDaysToExpiry: 10, qtyDisplay: '20 CS' }],
  loads: [],
};
const loads = [
  { id: 3, type: 'SHIPPING', status: 'SCHEDULED', warehouseId: 1, referenceNumber: 'OUT-3', expectedDelivery: '2026-12-13T14:00:00Z' },
  { id: 4, type: 'SHIPPING', status: 'COMPLETED', warehouseId: 1, referenceNumber: 'OUT-4', expectedDelivery: '2026-12-10T14:00:00Z' },
  { id: 5, type: 'RECEIVING', status: 'SCHEDULED', warehouseId: 1, referenceNumber: 'IN-5', expectedDelivery: '2026-12-13T14:00:00Z' },
];
const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };
const session = (permissions: string[]) => ({ user, permissions, tenant: 'default' }) as any;

function mockApi() {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    const body = url.includes('/api/me') ? { user, permissions: ['MANAGE_OPERATIONS'], tenant: 'default' }
      : url === '/api/loads' ? loads
      : url.includes('/api/orders/7') && method === 'GET' ? detail
      : { id: 7, message: 'ok' };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(permissions: string[]) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AuthProvider initial={session(permissions)}><NotificationProvider><ConfirmProvider>
        <OrderDetailsModal orderId={7} onClose={vi.fn()} />
      </ConfirmProvider></NotificationProvider></AuthProvider>
    </QueryClientProvider>,
  );
}

describe('order helpers', () => {
  it('turns the form into an order, dropping blank lines and fields', () => {
    const dto = toOrderDto({
      warehouseId: 1, orderNumber: ' SO-1 ', customerCompanyId: '', customerPo: '', shipToName: ' Fresh Mart ', shipToAddress1: '',
      shipToCity: '', shipToState: '', shipToPostalCode: '', requestedShipDate: '2026-12-13', priority: 2, shipMethod: '',
      lines: [{ sku: ' S ', qty: '12', uom: 'cs', minDaysToExpiry: '' }, emptyLine(), { ...emptyLine(), sku: 'T', minDaysToExpiry: '5' }],
    });
    expect(dto).toMatchObject({
      orderNumber: 'SO-1', customerCompanyId: null, shipToName: 'Fresh Mart', shipToCity: null, requestedShipDate: '2026-12-13T12:00:00Z',
      shipMethod: null, priority: 2,
    });
    expect(dto.lines).toEqual([{ sku: 'S', qty: 12, uom: 'CS', minDaysToExpiry: null }, { sku: 'T', qty: 1, uom: null, minDaysToExpiry: 5 }]);
  });

  it('knows what each status allows', () => {
    expect([canHold('NEW'), canHold('ALLOCATED'), canHold('PICKING')]).toEqual([true, true, false]);
    expect([canCancel('PICKED'), canCancel('SHIPPED'), canCancel('CANCELLED')]).toEqual([true, false, false]);
    expect([canPlan('PARTIALLY_SHIPPED'), canPlan('ON_HOLD')]).toEqual([true, false]);
    expect(toneOf('ON_HOLD', 'order')).toBe('danger');
    expect(progress({ qtyOrdered: 20, qtyPlanned: 10, qtyAllocated: 10, qtyPicked: 4, qtyShipped: 0 })).toBe('planned 10 · allocated 10 · picked 4 · shipped 0 of 20');
  });
});

describe('order dialog', () => {
  beforeEach(() => configureLocale({ timeZone: 'UTC', locale: 'en-US' }));
  afterEach(() => vi.restoreAllMocks());

  it('shows the lines and offers only open shipping loads in the warehouse', async () => {
    mockApi();
    show(['MANAGE_OPERATIONS']);
    expect(await screen.findByText('20 CS')).toBeInTheDocument();
    expect(screen.getByText('≥ 10 days left')).toBeInTheDocument();
    expect(screen.getByText('Not planned onto a load yet.')).toBeInTheDocument();
    await userEvent.click(screen.getByLabelText('Add to load'));
    expect(await screen.findByText('Load 3 OUT-3 (scheduled)')).toBeInTheDocument();
    expect(screen.queryByText(/OUT-4/)).not.toBeInTheDocument();
    expect(screen.queryByText(/IN-5/)).not.toBeInTheDocument();
  });

  it('holds the order with a reason', async () => {
    const calls = mockApi();
    show(['MANAGE_OPERATIONS']);
    await screen.findByText('20 CS');
    await userEvent.type(screen.getByLabelText('Reason'), 'Credit check');
    await userEvent.click(screen.getByText('Hold'));
    expect(await screen.findByText('Order held')).toBeInTheDocument();
    const put = calls.find((c) => c.method === 'PUT')!;
    expect(put.url).toBe('/api/orders/7/status');
    expect(put.body).toEqual({ action: 'HOLD', reason: 'Credit check' });
  });

  it('is read-only without MANAGE_OPERATIONS', async () => {
    mockApi();
    show([]);
    await screen.findByText('20 CS');
    expect(screen.queryByText('Hold')).not.toBeInTheDocument();
    expect(screen.queryByText('Cancel order')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Add to load')).not.toBeInTheDocument();
  });
});
