import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { ConfirmProvider, NotificationProvider } from './ui';
import { PutBackDialog } from './LoadDetailsModal';
import type { Pick } from './api-types';

type Call = { url: string; method: string; body?: any };

const pick = { id: 31, loadId: 9, loadLineId: 1, lotId: 5, sku: 'JAM-1', qty: 12, status: 'PICKED', palletScanCode: 'OUT-1', crossDocked: false } as Pick;

function mockApi(status = 200, answer: unknown = { ...pick, status: 'CANCELLED' }) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: typeof init?.body === 'string' ? JSON.parse(init.body) : init?.body });
    const [code, body] = url.includes('/storage') ? [200, [{ id: 4, name: 'Dry Goods', scanCode: 'DRY-1', warehouseId: 1 }]] : [status, answer];
    return Promise.resolve(new Response(JSON.stringify(body), { status: code, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const show = (ui: React.ReactNode) => render(
  <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></QueryClientProvider>,
);

afterEach(() => vi.restoreAllMocks());

test('a picked pick is put back in the location chosen (KI-67)', async () => {
  const calls = mockApi();
  const onClose = vi.fn();
  show(<PutBackDialog pick={pick} loadId={9} warehouseId={1} onClose={onClose} />);
  const submit = screen.getByRole('button', { name: 'Put back' });
  expect(submit).toBeDisabled();
  await userEvent.click(screen.getByRole('combobox', { name: /Back to/ }));
  await userEvent.click(await screen.findByRole('option', { name: /Dry Goods/ }));
  await userEvent.click(submit);
  await waitFor(() => expect(onClose).toHaveBeenCalledWith(true));
  const put = calls.find((c) => c.method === 'PUT');
  expect(put?.url).toBe('/api/loads/9/picks/31/unpick');
  expect(put?.body).toEqual({ toStorageScanCode: 'DRY-1' });
});

test('a pick packed in a carton is refused, with the reason', async () => {
  mockApi(409, { status: 'fail', code: 'CONFLICT', message: 'Pick 31 is packed in carton 4; take it out of the carton first' });
  const onClose = vi.fn();
  show(<PutBackDialog pick={pick} loadId={9} warehouseId={1} onClose={onClose} />);
  await userEvent.click(screen.getByRole('combobox', { name: /Back to/ }));
  await userEvent.click(await screen.findByRole('option', { name: /Dry Goods/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Put back' }));
  expect(await screen.findByText(/take it out of the carton first/)).toBeInTheDocument();
  expect(onClose).not.toHaveBeenCalled();
});
