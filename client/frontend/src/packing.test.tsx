import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import PackingPage, { Label } from './PackingPage';
import IntegrationsPage from './IntegrationsPage';
import { ConfirmProvider, NotificationProvider } from './ui';

vi.mock('./components/BarCode', () => ({ default: ({ uuid }: { uuid: string }) => <span>barcode {uuid}</span> }));

const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };
const carton = (contents: any[], status = 'OPEN') => ({ id: 9, warehouseId: 1, orderId: 7, orderNumber: 'SO-7', scanCode: '000000000000000094', status, cartonTypeId: 2, contents });
const view = (cartons: any[]) => ({
  orderId: 7, orderNumber: 'SO-7', warehouseId: 1, status: 'PICKED', shipToName: 'Fresh Mart', unmeasuredSkus: [],
  lines: [{ orderLineId: 1, lineNumber: 1, sku: 'S', name: 'Strawberries', qtyOrdered: 10, qtyPicked: 10, qtyPacked: 0, qtyToPack: 10 }],
  suggested: [{ cartonTypeId: 2, cartonTypeName: 'Medium', items: [{ sku: 'S', qty: 10 }], weight: 10.6 }],
  cartons,
});

function mockApi(state: { cartons: any[] }) {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    const body = init?.body ? JSON.parse(init.body) : undefined;
    calls.push({ url, method, body });
    const json = (b: any, status = 200) => Promise.resolve(new Response(JSON.stringify(b), { status, headers: { 'Content-Type': 'application/json' } }));
    if (url.startsWith('/api/packing/find')) return json([{ orderId: 7, orderNumber: 'SO-7', status: 'PICKED', warehouseId: 1 }]);
    if (url === '/api/packing/7') return json(view(state.cartons));
    if (url.startsWith('/api/parcel/shipments')) return json([]);
    if (url.startsWith('/api/carton-types')) return json([{ id: 2, warehouseId: 0, name: 'Medium', length: 40, width: 30, height: 30, maxWeight: 20, tareWeight: 0.6 }]);
    if (url === '/api/cartons' && method === 'POST') { state.cartons = [carton([])]; return json(state.cartons[0]); }
    if (url === '/api/cartons/9/items') {
      if (body.scan === 'WRONG') return json({ status: 'fail', code: 'BAD_REQUEST', message: 'WRONG is not on order SO-7' }, 400);
      state.cartons = [carton([{ id: 1, pickId: 1, orderLineId: 1, lotId: 3, sku: 'S', qty: body.qty }])];
      return json(state.cartons[0]);
    }
    if (url === '/api/cartons/9/close') { state.cartons = [{ ...carton(state.cartons[0].contents, 'CLOSED'), weight: body.weight }]; return json(state.cartons[0]); }
    if (url === '/api/cartons/9/label') return json({ sscc: '000000000000000094', orderNumber: 'SO-7', shipTo: ['Fresh Mart'], shipFrom: ['Main'], cartonNumber: 1, cartonCount: 1, weight: 10.5, contents: [] });
    return json({});
  });
  return calls;
}

function show(ui: React.ReactElement, permissions = ['FLOOR_WORK']) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AuthProvider initial={{ user, permissions, tenant: 'default' } as any}><NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></AuthProvider>
    </QueryClientProvider>,
  );
}

afterEach(() => vi.restoreAllMocks());

describe('packing station', () => {
  it('finds an order, packs a carton with scans and prints its label', async () => {
    const calls = mockApi({ cartons: [] });
    show(<PackingPage />);
    await userEvent.type(screen.getByLabelText('Scan an order, pallet or tote'), 'OUT-1{Enter}');
    expect(await screen.findByText(/Suggested: Medium/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Open carton' }));
    await waitFor(() => expect(calls.find((c) => c.url === '/api/cartons')?.body).toEqual({ orderId: 7, cartonTypeId: 2 }));

    const item = await screen.findByLabelText('Scan item or lot');
    await userEvent.type(item, 'WRONG{Enter}');
    expect(await screen.findByText('WRONG is not on order SO-7')).toBeInTheDocument();
    await userEvent.clear(screen.getByLabelText('Qty'));
    await userEvent.type(screen.getByLabelText('Qty'), '10');
    await userEvent.type(item, 'S{Enter}');
    await waitFor(() => expect(calls.filter((c) => c.url === '/api/cartons/9/items').at(-1)?.body).toEqual({ scan: 'S', qty: 10 }));

    await userEvent.type(await screen.findByLabelText('Weight'), '10.5');
    await waitFor(() => expect(screen.getByRole('button', { name: 'Close carton' })).toBeEnabled());
    await userEvent.click(screen.getByRole('button', { name: 'Close carton' }));
    expect(await screen.findByTestId('carton-label')).toHaveTextContent('Carton 1 of 1');
    expect(calls.find((c) => c.url === '/api/cartons/9/close')?.body).toMatchObject({ weight: 10.5 });
    expect(await screen.findByText('Carton 000000000000000094 closed')).toBeInTheDocument();
  });

  it('labels show the SSCC with its application identifier', () => {
    render(<Label label={{ sscc: '000000000000000094', orderNumber: 'SO-7', shipTo: ['Fresh Mart', 'Springfield'], shipFrom: ['Main'], cartonNumber: 2, cartonCount: 3, contents: [] } as any} />);
    expect(screen.getByText('(00) 000000000000000094')).toBeInTheDocument();
    expect(screen.getByText('Carton 2 of 3')).toBeInTheDocument();
  });
});

describe('failed deliveries', () => {
  it('lists dead deliveries and sends one again', async () => {
    const calls: { url: string; method: string }[] = [];
    vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
      const url = String(input);
      calls.push({ url, method: init?.method ?? 'GET' });
      const body = url.includes('status=DEAD') ? [{ id: 4, webhookId: 1, webhookName: 'ERP', event: 'shipment.confirmed', status: 'DEAD', attempts: 6, lastError: 'The webhook answered 500' }]
        : url.includes('/retry') ? { id: 4, status: 'SENT' } : [];
      return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
    });
    show(<IntegrationsPage />, ['MANAGE_INTEGRATIONS']);
    expect(await screen.findByText('The webhook answered 500')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Send again' }));
    expect(await screen.findByText('Delivery 4 sent')).toBeInTheDocument();
    expect(calls.some((c) => c.url === '/api/integrations/outbox/4/retry' && c.method === 'PUT')).toBe(true);
  });
});
