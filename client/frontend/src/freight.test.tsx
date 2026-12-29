import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import { renderWithQuery } from './testing';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import { BolView, LoadPackingLists } from './FreightDocs';
import ItemFreightForm from './ItemFreightForm';

vi.mock('./components/BarCode', () => ({ default: () => null }));

const mart = { name: 'Fresh Mart', street1: '1 Main St', city: 'Springfield', postalCode: '12345' };
const bol = {
  loadId: 10, bolNumber: 'BOL-OUT-1', referenceNumber: 'OUT-1', status: 'LOADING', carrierName: 'Demo Freight', trailerNumber: 'TR-9', sealNumber: 'S-1',
  shipper: { name: 'Main DC' }, handlingUnits: 3, pieces: 22, weight: 23, hazmat: false,
  stops: [
    { stop: 1, bolNumber: 'BOL-OUT-1-1', consignee: mart, handlingUnits: 2, cartons: 1, pallets: 1, pieces: 15, weight: 15.5, hazmat: false,
      instructions: ['Dock 2, call ahead'],
      orders: [{ orderId: 1, orderNumber: 'F-1', customerPo: 'PO-1', cartons: 1, pieces: 10, weight: 10.5 }, { orderId: 2, orderNumber: 'F-2', cartons: 0, pieces: 5, weight: 5 }],
      commodities: [{ description: 'Strawberries', freightClass: '70', hazmat: false, pieces: 15, weight: 15 }] },
    { stop: 2, bolNumber: 'BOL-OUT-1-2', consignee: { name: 'Corner Shop' }, handlingUnits: 1, cartons: 1, pallets: 0, pieces: 7, weight: 7.5, hazmat: true,
      instructions: [], orders: [{ orderId: 3, orderNumber: 'F-3', cartons: 1, pieces: 7, weight: 7.5 }],
      commodities: [{ description: 'UN1993, Paint, 3, PG III', hazmat: true, pieces: 7, weight: null }] },
  ],
};
const packingList = (orderId: number) => ({
  orderId, orderNumber: `F-${orderId}`, shipTo: mart, lines: [{ lineNumber: 1, sku: 'S', qtyOrdered: 10, qtyShipped: 10 }],
  cartons: [{ number: 1, sscc: '000000000000000017', weight: 10.5, contents: [{ sku: 'S', lotScanCode: 'LOT-A', bestBy: '2026-12-20T00:00:00Z', qty: 10 }] }],
  loose: [], cartonCount: 1, totalUnits: 10,
});
const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };

function mockApi() {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    const order = url.match(/\/api\/orders\/(\d+)\/packing-list/);
    const body = url.endsWith('/bol') ? bol : order ? packingList(Number(order[1])) : url.endsWith('/freight') ? { sku: 'S', freightClass: '70', hazmat: false } : {};
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

afterEach(() => vi.restoreAllMocks());

describe('freight documents', () => {
  it('prints a master bill and one bill per stop', () => {
    render(<BolView bol={bol as any} />);
    expect(screen.getByText('Master Bill of Lading')).toBeInTheDocument();
    const stops = screen.getAllByTestId('bol-stop');
    expect(stops).toHaveLength(2);
    expect(within(stops[0]).getByText('Dock 2, call ahead')).toBeInTheDocument();
    expect(within(stops[0]).getByText('2 handling units (1 cartons, 1 pallets)')).toBeInTheDocument();
    expect(within(stops[1]).getByText(/HAZARDOUS MATERIALS/)).toBeInTheDocument();
    expect(within(stops[1]).getByText('UN1993, Paint, 3, PG III')).toBeInTheDocument();
  });

  it("lists every order's packing list on a load", async () => {
    const calls = mockApi();
    renderWithQuery(<LoadPackingLists loadId={10} />);
    expect(await screen.findAllByTestId('packing-list')).toHaveLength(3);
    expect(calls.map((c) => c.url)).toContain('/api/orders/3/packing-list?loadId=10');
    expect(screen.getAllByText('LOT-A')).toHaveLength(3);
  });

  it('saves an item freight description', async () => {
    const calls = mockApi();
    render(
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <AuthProvider initial={{ user, permissions: ['MANAGE_OPERATIONS'], tenant: 'default' } as any}><ItemFreightForm sku="S" /></AuthProvider>
      </QueryClientProvider>,
    );
    await waitFor(() => expect(screen.getByLabelText('NMFC number')).toBeInTheDocument());
    await userEvent.type(screen.getByLabelText('NMFC number'), '79300-07');
    await userEvent.click(screen.getByLabelText('Hazardous material'));
    await userEvent.type(screen.getByLabelText(/Hazmat description/), 'UN1993');
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true));
    expect(calls.find((c) => c.method === 'PUT')!.body).toEqual({ freightClass: '70', nmfcCode: '79300-07', hazmat: true, hazmatDescription: 'UN1993' });
  });
});
