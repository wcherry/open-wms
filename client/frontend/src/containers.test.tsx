import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { ConfirmProvider, NotificationProvider } from './ui';
import { vi } from 'vitest';
import ContainersPage from './Containers';

afterEach(() => { vi.restoreAllMocks(); });

const pallet = (children: any[]) => ({ id: 5, lpn: 'P-LPN', containerType: 'PALLET', status: 'STORED', storageName: 'Cooler C', totalQty: 70, lots: [], children });
const kase = { id: 7, lpn: 'C-LPN', containerType: 'CASE', status: 'STORED', parentId: 5, parentLpn: 'P-LPN', totalQty: 40, children: [],
  lots: [{ lotId: 3, sku: 'S-1', qty: 40, status: 'STORED' }] };

test('a pallet shows its cases, and a case is put on it by LPN', async () => {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const call = { url: String(input), method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined };
    calls.push(call);
    let answer: unknown = [];
    if (call.url === '/api/containers/P-LPN') answer = pallet([]);
    if (call.url === '/api/containers/C-LPN') answer = { ...kase, parentId: null, parentLpn: null };
    if (call.url === '/api/containers/7/nest') answer = pallet([kase]);
    return Promise.resolve(new Response(JSON.stringify(answer), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  render(<QueryClientProvider client={new QueryClient()}><NotificationProvider><ConfirmProvider><ContainersPage /></ConfirmProvider></NotificationProvider></QueryClientProvider>);
  await userEvent.type(screen.getByLabelText('LPN'), 'P-LPN{Enter}');
  expect(await screen.findByText('Cooler C')).toBeInTheDocument();
  await userEvent.type(screen.getByLabelText('Put on it (LPN)'), 'C-LPN');
  await userEvent.click(screen.getByRole('button', { name: 'Put on' }));
  expect(await screen.findByText('Put C-LPN on P-LPN')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/containers/7/nest', body: { parentLpn: 'P-LPN' } });
  expect(screen.getByText('Lot 3: S-1')).toBeInTheDocument();
});
