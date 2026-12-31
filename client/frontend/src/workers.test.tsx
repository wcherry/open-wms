import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider, type Session } from './auth';
import { ConfirmProvider, NotificationProvider } from './ui';
import WorkerDetailsModal from './WorkerDetailsModal';
import type { WorkerSummary } from './api-types';
import { LocalizationProvider } from '@mui/x-date-pickers';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';

type Call = { url: string; method: string; body?: any };

const worker: WorkerSummary = {
  id: 7, userId: 6, username: 'hware', emailAddress: 'h@example.com', firstName: 'Hal', lastName: 'Ware', role: 'user',
  phoneNumber: '555-0100', defaultShiftNumber: 1, shift: 'Morning', defaultWarehouseId: 1, warehouse: 'Fresno', skills: 'Forklift',
};

const perf = { key: '2026-12-30', label: '2026-12-30', tasks: 12, units: 340, lines: 20, timedTasks: 12, shorts: 1, refusedScans: 0, directSeconds: 3600, earnedSeconds: 3960, performance: 110 };

function mockApi() {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: typeof init?.body === 'string' ? JSON.parse(init.body) : init?.body });
    const body = url.startsWith('/api/warehouses') ? [{ id: 1, name: 'Fresno' }, { id: 2, name: 'Reno' }]
      : url.startsWith('/api/workers/7') ? { id: 7, message: 'Saved the worker' }
      : url.startsWith('/api/labor/performance') ? { from: '2026-12-24', to: '2026-12-30', groupBy: 'day', rows: [perf], total: perf }
      : {};
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const session = (permissions: string[]): Session => ({
  user: { id: 1, username: 'admin', emailAddress: 'a@example.com', role: 'admin' }, permissions: permissions as Session['permissions'], tenant: 'default',
});

const show = (ui: React.ReactNode, permissions: string[]) => render(
  <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
    <LocalizationProvider dateAdapter={AdapterDayjs}><MemoryRouter><AuthProvider initial={session(permissions)}><NotificationProvider><ConfirmProvider>{ui}</ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></LocalizationProvider>
  </QueryClientProvider>,
);

afterEach(() => vi.restoreAllMocks());

test('a manager changes a worker\'s warehouse, shift and phone (KI-123)', async () => {
  const calls = mockApi();
  const onClose = vi.fn();
  show(<WorkerDetailsModal value={worker} show onClose={onClose} />, ['MANAGE_WORKFORCE']);
  expect(screen.getByText(/Hal Ware · h@example.com/)).toBeInTheDocument();
  const phone = screen.getByLabelText('Phone number');
  await userEvent.clear(phone);
  await userEvent.type(phone, '2065550199');
  await userEvent.click(screen.getByRole('combobox', { name: /Shift/ }));
  await userEvent.click(screen.getByRole('option', { name: /Overnight/ }));
  await userEvent.click(await screen.findByRole('combobox', { name: /Warehouse/ }));
  await userEvent.click(await screen.findByRole('option', { name: 'Reno' }));
  await userEvent.click(screen.getByRole('button', { name: 'Save worker' }));
  await waitFor(() => expect(onClose).toHaveBeenCalledWith(true));
  const put = calls.find((c) => c.method === 'PUT');
  expect(put?.url).toBe('/api/workers/7');
  expect(put?.body).toEqual({ phoneNumber: '(206) 555-0199', defaultWarehouseId: 2, defaultShiftNumber: 3, skills: 'Forklift' });
});

test('without MANAGE_WORKFORCE a worker is only shown', () => {
  mockApi();
  show(<WorkerDetailsModal value={worker} show onClose={() => undefined} />, []);
  expect(screen.queryByRole('button', { name: 'Save worker' })).toBeNull();
  expect(screen.getByText('555-0100')).toBeInTheDocument();
});

test('a worker\'s Performance tab shows their own numbers (KI-99)', async () => {
  const calls = mockApi();
  show(<WorkerDetailsModal value={worker} show onClose={() => undefined} />, ['MANAGE_WORKFORCE']);
  await userEvent.click(screen.getByRole('tab', { name: 'Performance' }));
  expect(await screen.findByRole('cell', { name: '340' })).toBeInTheDocument();
  expect(calls.some((c) => c.url.startsWith('/api/labor/performance') && c.url.includes('userId=6') && c.url.includes('groupBy=day'))).toBe(true);
  expect(screen.queryByLabelText('Phone number')).toBeNull();
});
