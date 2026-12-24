import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import KittingPage from './Kitting';
import { ConfirmProvider, NotificationProvider } from './ui';

afterEach(() => { vi.restoreAllMocks(); });

test('a building work order shows what is at the assembly location and can be completed', async () => {
  const calls: { url: string; method: string; body?: any }[] = [];
  const wo = { id: 4, warehouseId: 1, direction: 'BUILD', kitSku: 'KIT-1', bomId: 1, qty: 10, status: 'BUILDING', assemblyStorageId: 9,
    assemblyName: 'ASM-1', assemblyScanCode: 'ASM-1', tasksOpen: 0, tasksDone: 2, lines: [{ sku: 'S-1', needed: 20, atAssembly: 20 }] };
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const call = { url: String(input), method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined };
    calls.push(call);
    const answer = call.url === '/api/kit-work-orders' ? [wo] : call.url.endsWith('/status') ? { ...wo, status: 'DONE' } : [];
    return Promise.resolve(new Response(JSON.stringify(answer), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  const session = { user: { id: 2, username: 'floor', role: 'worker' } as any, permissions: [], tenant: 'default' };
  render(<QueryClientProvider client={new QueryClient()}><AuthProvider initial={session}><NotificationProvider><ConfirmProvider><KittingPage /></ConfirmProvider></NotificationProvider></AuthProvider></QueryClientProvider>);
  expect(await screen.findByText('S-1: 20 / 20')).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Cancel' })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Complete' }));
  expect(await screen.findByText('Kit work order 4 is done')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/kit-work-orders/4/status', body: { status: 'DONE' } });
});
