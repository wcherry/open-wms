import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { ParcelCloseOut, ParcelLabel } from './ParcelShipping';

const rate = (id: string, carrier: string, service: string, price: number, days: number, meetsDate: boolean) =>
  ({ id, carrier, service, rate: price, currency: 'USD', deliveryDays: days, deliveryDate: null, meetsDate, matchesService: true });
const quote = {
  cartonId: 7, parcelShipmentId: 1, recommendedRateId: 'rate_ups', note: null, serviceLevel: null, requestedDeliveryDate: '2026-12-17T12:00:00Z',
  address: { verified: true, messages: ['The carrier corrected the address'], suggested: { street1: '1 Main St', city: 'Springfield', state: 'IL', zip: '62701-1234' } },
  rates: [rate('rate_ground', 'USPS', 'GroundAdvantage', 5, 5, false), rate('rate_ups', 'UPS', 'Ground', 6, 3, true), rate('rate_priority', 'USPS', 'Priority', 8, 2, true)],
};
const labeled = (id: number, carrier: string, status = 'LABELED') => ({
  id, warehouseId: 1, cartonId: id, sscc: `00000000000000000${id}`, orderId: id, orderNumber: `PC-${id}`, provider: 'EASYPOST', status, carrier, service: 'Ground',
  rate: 6, currency: 'USD', trackingNumber: `TRK-${id}`, hasLabel: true,
});

function mockApi(shipments: () => unknown[]) {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    let body: unknown = {};
    if (url.startsWith('/api/parcel/shipments')) body = shipments();
    else if (url.endsWith('/rates')) body = quote;
    else if (url.endsWith('/shipping-label')) body = labeled(7, 'UPS');
    else if (url === '/api/warehouses') body = [{ id: 1, name: 'Fresno' }];
    else if (url === '/api/parcel/manifest') body = { carrier: 'UPS', count: 2, manifestId: 'sf_1', manifestUrl: 'https://example.test/sf_1.pdf', trackingNumbers: ['TRK-1', 'TRK-2'] };
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const wrap = (ui: React.ReactElement) => render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>{ui}</QueryClientProvider>);

afterEach(() => vi.restoreAllMocks());

test('a packer rates a carton, takes the recommended rate and prints the label', async () => {
  let bought = false;
  const calls = mockApi(() => (bought ? [labeled(7, 'UPS')] : []));
  const open = vi.spyOn(window, 'open').mockImplementation(() => null);
  const notify = vi.fn();
  wrap(<ParcelLabel cartonId={7} onNotify={notify} />);

  await userEvent.click(await screen.findByRole('button', { name: 'Rate & label' }));
  expect(await screen.findByText(/Rated to the corrected address: 1 Main St, Springfield, IL, 62701-1234/)).toBeInTheDocument();
  expect(screen.getByText('best')).toBeInTheDocument();
  expect(screen.getByText('late')).toBeInTheDocument();
  expect(screen.getByRole('radio', { name: 'UPS Ground' })).toBeChecked();

  bought = true;
  await userEvent.click(screen.getByRole('button', { name: 'Buy label' }));
  await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.url === '/api/cartons/7/shipping-label')).toBe(true));
  expect(calls.find((c) => c.url === '/api/cartons/7/shipping-label')!.body).toEqual({ rateId: 'rate_ups' });
  expect(notify).toHaveBeenCalledWith('Label bought: UPS TRK-7');
  expect(open).toHaveBeenCalledWith('/api/cartons/7/shipping-label', '_blank', 'noopener');
  expect(await screen.findByText('TRK-7')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Void label' })).toBeInTheDocument();
});

test('the day is closed out per carrier', async () => {
  const calls = mockApi(() => [labeled(1, 'UPS'), labeled(2, 'UPS'), labeled(3, 'USPS', 'DELIVERED')]);
  wrap(<ParcelCloseOut />);
  await userEvent.click(await screen.findByRole('button', { name: 'Close out UPS (2)' }));
  expect(screen.queryByRole('button', { name: /Close out USPS/ })).not.toBeInTheDocument();
  expect(await screen.findByText(/2 UPS parcel\(s\) manifested/)).toBeInTheDocument();
  expect(calls.find((c) => c.url === '/api/parcel/manifest')!.body).toEqual({ warehouseId: 1, carrier: 'UPS' });
  expect(screen.getByRole('link', { name: 'Print the manifest' })).toHaveAttribute('href', 'https://example.test/sf_1.pdf');
});
