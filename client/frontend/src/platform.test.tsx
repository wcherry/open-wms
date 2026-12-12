import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider, RequireAuth, RequirePermission, Session } from './auth';
import { configureLocale, formatDate, formatDateTime, formatTime } from './locale';
import NavBar from './NavBar';
import GatePage from './GatePage';

function respond(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } }));
}

const user = { id: 2, username: 'jblack', emailAddress: 'j@x', role: 'user', firstName: 'Jack', lastName: 'Black' };
const floor: Session = { user, permissions: ['FLOOR_WORK'], tenant: 'default' };

function wrap(ui: React.ReactNode, session: Session | null, path = '/') {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <AuthProvider initial={session}>{ui}</AuthProvider>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('route guards', () => {
  const routes = (
    <Routes>
      <Route path="/login" element={<div>login page</div>} />
      <Route path="/gate" element={<RequireAuth><div>gate page</div></RequireAuth>} />
      <Route path="/settings" element={<RequirePermission anyOf={['MANAGE_SETTINGS']}><div>settings page</div></RequirePermission>} />
    </Routes>
  );

  it('sends a logged-out visitor to the login page', () => {
    wrap(routes, null, '/gate');
    expect(screen.getByText('login page')).toBeInTheDocument();
  });

  it('shows pages to a logged-in user, but not pages their role lacks', () => {
    wrap(routes, floor, '/gate');
    expect(screen.getByText('gate page')).toBeInTheDocument();
  });

  it('explains a page the role does not include', () => {
    wrap(routes, floor, '/settings');
    expect(screen.queryByText('settings page')).not.toBeInTheDocument();
    expect(screen.getByText('Not available')).toBeInTheDocument();
  });
});

describe('locale', () => {
  afterEach(() => configureLocale({}));

  it('shows times in the warehouse time zone, not the browser\'s', () => {
    configureLocale({ timeZone: 'America/Los_Angeles', locale: 'en-US' });
    // 16:00 UTC on 1 July is 09:00 in Los Angeles (PDT).
    expect(formatTime('2026-07-01T16:00:00Z')).toBe('9:00');
    expect(formatDate('2026-07-01T03:00:00Z')).toBe('2026-06-30');
    configureLocale({ timeZone: 'Europe/Berlin' });
    expect(formatDateTime('2026-07-01T16:00:00Z')).toBe('2026-07-01 18:00');
  });

  it('falls back to UTC for an unknown zone and shows nothing for no date', () => {
    configureLocale({ timeZone: 'Mars/Base' });
    expect(formatTime('2026-07-01T16:00:00Z')).toBe('16:00');
    expect(formatDate(null)).toBe('');
  });
});

describe('NavBar', () => {
  afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

  it('lists only what the role may use and collapses to icons', async () => {
    vi.spyOn(window, 'fetch').mockImplementation(() => respond({ unread: 3, notifications: [] }));
    wrap(<NavBar />, floor);
    expect(screen.getByText('Gate')).toBeInTheDocument();
    // People and Settings sections: workers, users and settings need other permissions.
    expect(screen.queryByText('People')).not.toBeInTheDocument();
    await userEvent.click(screen.getByText('Settings'));
    expect(screen.getByText('Companies')).toBeInTheDocument();
    expect(screen.queryByText('Integrations')).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Collapse menu' }));
    expect(screen.queryByText('Gate')).not.toBeInTheDocument();
    expect(localStorage.getItem('nav-collapsed')).toBe('true');
    expect(screen.getByRole('button', { name: 'Expand menu' })).toBeInTheDocument();
  });
});

describe('GatePage', () => {
  afterEach(() => vi.restoreAllMocks());

  it('checks a truck in with its references and lists it', async () => {
    const posted: unknown[] = [];
    vi.spyOn(window, 'fetch').mockImplementation((url, init) => {
      const u = String(url);
      if (u === '/api/warehouses') return respond([{ id: 1, name: 'Main', active: true }]);
      if (u === '/api/carriers') return respond([{ id: 5, name: 'Road Kings' }]);
      if (u.startsWith('/api/gate/visits')) {
        return respond(posted.length ? [{ id: 9, status: 'CHECKED_IN', containerType: 'TRAILER', plateNumber: '7ABC123', driverName: 'Dana', loadIds: [4], checkedInAt: '2026-07-01T16:00:00Z' }] : []);
      }
      if (u === '/api/gate/check-in') {
        posted.push(JSON.parse(String(init?.body)));
        return respond({ id: 9, loadIds: [4], docks: ['Load 4: Dock 2'], message: 'Checked in 7ABC123; go to Load 4: Dock 2' });
      }
      return respond({});
    });
    const notify = vi.fn();
    wrap(<GatePage setNotification={notify} />, floor);
    await screen.findByText('Main');
    await userEvent.type(screen.getByTestId('plate'), '7ABC123');
    await userEvent.type(screen.getByTestId('driver'), 'Dana');
    await userEvent.type(screen.getByLabelText(/Load references/), 'PO-1, PO-2');
    await userEvent.click(screen.getByRole('button', { name: 'Check in' }));

    await waitFor(() => expect(notify).toHaveBeenCalledWith('Checked in 7ABC123; go to Load 4: Dock 2'));
    expect(posted[0]).toMatchObject({ warehouseId: 1, plateNumber: '7ABC123', driverName: 'Dana', referenceNumbers: ['PO-1', 'PO-2'] });
    expect(await screen.findByText('#4')).toBeInTheDocument();
  });
});
