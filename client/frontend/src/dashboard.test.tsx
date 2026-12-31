import React from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter, Route, Routes } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider, type Session } from './auth';
import { AppThemeProvider } from './theme';
import { ConfirmProvider, NotificationProvider } from './ui';
import LandingPage from './LandingPage';

const user = { id: 1, username: 'admin', emailAddress: 'a@example.com', role: 'admin' };
const session: Session = { user, permissions: ['MANAGE_OPERATIONS'], tenant: 'default' };
const zero = { total: 0, completed: 0, cancelled: 0, open: 0, late: 0 };
const dashboard = {
  warehouseId: 0,
  exceptions: { errors: 0, warnings: 0, byCode: [] },
  inbound: zero, outbound: zero,
  docks: { total: 2, occupied: 0, utilizationPct: 0 },
  inventory: { units: 0, lots: 0, nearExpiry: 0, expired: 0, lowStockItems: 0, awaitingPutaway: 0 },
  workers: { onShift: 0, clockedIn: 0, busy: 0, idle: 0 },
  cycleCounts: { pending: 0, due: 0 },
  returns: { openRmas: 3, awaitingDisposition: 2, recalls: 1 },
  tasks: [], upcomingLoads: [], recentExceptions: [],
};

afterEach(() => vi.restoreAllMocks());

test('the dashboard has a returns tile that opens Returns (KI-128)', async () => {
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any) => {
    const url = String(input);
    const body = url.startsWith('/api/dashboard') ? dashboard : url.startsWith('/api/warehouses') ? [] : url.startsWith('/api/kpis') ? { kpis: [] } : {};
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AppThemeProvider><MemoryRouter><AuthProvider initial={session}><NotificationProvider><ConfirmProvider>
        <Routes>
          <Route path="/" element={<LandingPage user={user} />} />
          <Route path="/returns" element={<div>Returns page</div>} />
        </Routes>
      </ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter></AppThemeProvider>
    </QueryClientProvider>,
  );
  const tile = await screen.findByText('Returns to decide');
  expect(screen.getByText('3 open RMAs · 1 recall in force')).toBeInTheDocument();
  await userEvent.click(tile);
  expect(await screen.findByText('Returns page')).toBeInTheDocument();
});
