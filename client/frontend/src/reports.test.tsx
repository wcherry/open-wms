import { LocalizationProvider } from '@mui/x-date-pickers/LocalizationProvider';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';
import React from 'react';
import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import ReportsPage from './ReportsPage';
import { ConfirmProvider, NotificationProvider } from './ui';

afterEach(() => { vi.restoreAllMocks(); });

function show(permissions: string[], path = '/reports') {
  vi.spyOn(globalThis, 'fetch').mockImplementation(() =>
    Promise.resolve(new Response('[]', { status: 200, headers: { 'Content-Type': 'application/json' } })));
  const session = { user: { id: 2, username: 'u', role: 'receiver' }, permissions, tenant: 'default' } as any;
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <MemoryRouter initialEntries={[path]}>
        <AuthProvider initial={session}><NotificationProvider><ConfirmProvider><LocalizationProvider dateAdapter={AdapterDayjs}><ReportsPage /></LocalizationProvider></ConfirmProvider></NotificationProvider></AuthProvider>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

test('report tabs the server would refuse are not offered', () => {
  show([], '/reports?tab=timesheets');
  for (const name of ['Inventory valuation', 'Cost of goods shipped', 'Timesheets']) {
    expect(screen.queryByRole('tab', { name })).not.toBeInTheDocument();
  }
  // A link to a refused tab opens the first one instead.
  expect(screen.getByRole('tab', { name: 'Labels & badges' })).toHaveAttribute('aria-selected', 'true');
});

test('the tabs are offered with their permissions', () => {
  show(['VIEW_FINANCIALS', 'MANAGE_WORKFORCE'], '/reports?tab=timesheets');
  expect(screen.getByRole('tab', { name: 'Inventory valuation' })).toBeInTheDocument();
  expect(screen.getByRole('tab', { name: 'Timesheets' })).toHaveAttribute('aria-selected', 'true');
});
