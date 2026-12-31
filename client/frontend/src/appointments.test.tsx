import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter, Route, Routes } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider, isLoginPath } from './auth';
import DockSchedulePage, { arrivalLabel, closedSpans, hoursRows, snap } from './DockSchedulePage';
import CarrierPortal, { freeTimes } from './CarrierPortal';
import InvitePage from './InvitePage';
import CarrierUsersDialog from './CarrierUsersDialog';
import { addDays, localHHMM, localParts, zonedToUtc } from './zonedTime';
import { ConfirmProvider, NotificationProvider } from './ui';
import { LocalizationProvider } from '@mui/x-date-pickers';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';

type Call = { url: string; method: string; body?: any };

const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };
const carrierUser = { id: 9, username: 'd@x', emailAddress: 'd@x', role: 'carrier', firstName: 'Dee', lastName: 'Spatch' };
const day = '2026-12-21';
const settings = {
  warehouseId: 1, timeZone: 'America/Los_Angeles',
  docks: [
    { dockId: 1, name: '#1', direction: 'INBOUND', hours: [{ weekday: 0, opens: '06:00', closes: '14:00' }] },
    { dockId: 2, name: '#2', direction: 'BOTH', hours: [] },
  ],
  closures: [],
};
const appointment = (id: number, start: string, status = 'BOOKED', extra: object = {}) => ({
  id, warehouseId: 1, dockId: 1, dockName: '#1', direction: 'INBOUND', startsAt: start, endsAt: new Date(Date.parse(start) + 30 * 60000).toISOString(),
  status, reference: `PO-${id}`, carrierCompanyId: 3, carrierName: 'Demo Freight Lines', bookedByCarrier: false, timeZone: 'America/Los_Angeles',
  loads: [{ id: 100 + id, type: 'RECEIVING', status: 'SCHEDULED', referenceNumber: `PO-${id}`, numberOfPallets: 2 }], ...extra,
});
const carrierLoads = [
  { id: 101, type: 'RECEIVING', status: 'SCHEDULED', referenceNumber: 'PO-1', warehouseId: 1, warehouseName: 'Fresno', expectedDelivery: `${day}T16:00:00Z`,
    numberOfPallets: 2, timeZone: 'America/Los_Angeles', appointmentId: 1, appointmentStartsAt: `${day}T16:00:00Z`, appointmentStatus: 'BOOKED' },
  { id: 102, type: 'RECEIVING', status: 'SCHEDULED', referenceNumber: 'PO-2', warehouseId: 1, warehouseName: 'Fresno', expectedDelivery: `${day}T18:00:00Z`,
    numberOfPallets: 4, timeZone: 'America/Los_Angeles' },
];
const availability = {
  warehouseId: 1, date: day, timeZone: 'America/Los_Angeles', minutes: 60, slotMinutes: 30,
  docks: [
    { dockId: 1, dockName: '#1', direction: 'INBOUND', slots: [`${day}T15:00:00Z`, `${day}T15:30:00Z`] },
    { dockId: 2, dockName: '#2', direction: 'BOTH', slots: [`${day}T15:00:00Z`, `${day}T14:30:00Z`] },
  ],
};

function mockApi(overrides: Record<string, { status: number; body: unknown }> = {}) {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    const o = Object.entries(overrides).find(([k]) => `${method} ${url}`.startsWith(k));
    if (o) return Promise.resolve(new Response(JSON.stringify(o[1].body), { status: o[1].status, headers: { 'Content-Type': 'application/json' } }));
    const body = url.startsWith('/api/warehouses/1/dock-settings') ? settings
      : url.startsWith('/api/warehouses') ? [{ id: 1, name: 'Fresno' }]
      : url.startsWith('/api/dock-appointments/unbooked-loads') ? [{ id: 102, type: 'RECEIVING', referenceNumber: 'PO-2', expectedDelivery: `${day}T18:00:00Z`, numberOfPallets: 4, carrierName: 'Demo Freight Lines' }]
      : url.startsWith('/api/dock-appointments') && method === 'GET' ? [appointment(1, `${day}T16:00:00Z`), appointment(2, `${day}T17:00:00Z`, 'ARRIVED', { arrival: 'LATE', arrivalMinutes: 12, arrivedAt: `${day}T17:12:00Z` })]
      : url.startsWith('/api/carrier/loads') ? carrierLoads
      : url.startsWith('/api/carrier/appointments') && method === 'GET' ? [appointment(1, `${day}T16:00:00Z`)]
      : url.startsWith('/api/carrier/availability') ? availability
      : url.startsWith('/api/companies/3/users') && method === 'GET' ? [{ id: 9, username: 'd@x', emailAddress: 'd@x', firstName: 'Dee', lastName: 'Spatch', active: true, accepted: false, invitationExpiresAt: `${day}T00:00:00Z` }]
      : url.startsWith('/api/companies/3/users') ? { userId: 10, username: 'n@x', invitePath: '/invite/abc', expiresAt: `${day}T00:00:00Z`, emailed: false, message: 'Invited n@x.' }
      : {};
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(element: React.ReactNode, who: object = user, permissions = ['MANAGE_OPERATIONS', 'MANAGE_SETTINGS', 'MANAGE_USERS'], path = '/') {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AuthProvider initial={{ user: who, permissions, tenant: 'default' } as any}><NotificationProvider><ConfirmProvider>
        <LocalizationProvider dateAdapter={AdapterDayjs}>
          <MemoryRouter initialEntries={[path]}><Routes><Route path="/invite/:token" element={element} /><Route path="*" element={element} /></Routes></MemoryRouter>
        </LocalizationProvider>
      </ConfirmProvider></NotificationProvider></AuthProvider>
    </QueryClientProvider>,
  );
}

afterEach(() => vi.restoreAllMocks());

describe('closed hours on the schedule (KI-102)', () => {
  const tz = 'America/Los_Angeles';
  it('shades outside the hours, with last night\'s shift running into the morning', () => {
    // 2026-12-29 is a Tuesday (weekday 1); Monday's shift runs 22:00 to 05:30
    const dock = { dockId: 8, hours: [{ weekday: 0, opens: '22:00', closes: '05:30' }, { weekday: 1, opens: '08:00', closes: '17:00' }] };
    expect(closedSpans(dock, [], '2026-12-29', tz)).toEqual([
      { from: 330, to: 480, reason: 'Closed' }, { from: 1020, to: 1440, reason: 'Closed' },
    ]);
    // A weekday missing is closed all day; no hours at all is open all day
    expect(closedSpans(dock, [], '2026-12-31', tz)).toEqual([{ from: 0, to: 1440, reason: 'Closed' }]);
    expect(closedSpans({ dockId: 8, hours: [] }, [], '2026-12-31', tz)).toEqual([]);
  });
  it('adds the closures of the dock or of every dock, clipped to the day', () => {
    const closures = [
      { id: 1, warehouseId: 1, dockId: 0, startsAt: zonedToUtc('2026-12-28', '20:00', tz), endsAt: zonedToUtc('2026-12-29', '02:00', tz), reason: 'Stocktake' },
      { id: 2, warehouseId: 1, dockId: 9, startsAt: zonedToUtc('2026-12-29', '10:00', tz), endsAt: zonedToUtc('2026-12-29', '11:00', tz) },
      { id: 3, warehouseId: 1, dockId: 8, startsAt: zonedToUtc('2026-12-29', '12:00', tz), endsAt: zonedToUtc('2026-12-29', '13:00', tz) },
    ];
    expect(closedSpans({ dockId: 8, hours: [] }, closures, '2026-12-29', tz)).toEqual([
      { from: 0, to: 120, reason: 'Closure: Stocktake' }, { from: 720, to: 780, reason: 'Closure' },
    ]);
  });
});

describe('zoned times', () => {
  it('converts a warehouse wall-clock time to UTC and back, across daylight saving', () => {
    expect(zonedToUtc('2026-12-21', '08:00', 'America/Los_Angeles')).toBe('2026-12-21T16:00:00Z');
    expect(zonedToUtc('2026-07-01', '08:00', 'America/Los_Angeles')).toBe('2026-07-01T15:00:00Z');
    expect(localHHMM('2026-12-21T16:00:00Z', 'America/Los_Angeles')).toBe('08:00');
    expect(localParts('2026-12-22T03:30:00Z', 'America/Los_Angeles')).toEqual({ date: '2026-12-21', minutes: 19 * 60 + 30 });
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
  });

  it('snaps a drop to the slot grid and labels arrivals', () => {
    expect(snap(487, 30)).toBe(480);
    expect(snap(1430, 30)).toBe(1410);
    expect(arrivalLabel({ arrival: 'EARLY', arrivalMinutes: -5 })).toBe('5 min early');
    expect(arrivalLabel({ arrival: 'ON_TIME', arrivalMinutes: 3 })).toBe('on time');
    expect(arrivalLabel({ arrival: null, arrivalMinutes: null })).toBe('');
    expect(hoursRows([{ weekday: 2, opens: '07:00', closes: '15:00' }]).map((r) => r.open)).toEqual([false, false, true, false, false, false, false]);
  });

  it('lists each free time once, earliest first', () => {
    expect(freeTimes(availability)).toEqual([
      { startsAt: `${day}T14:30:00Z`, dockId: 2 }, { startsAt: `${day}T15:00:00Z`, dockId: 1 }, { startsAt: `${day}T15:30:00Z`, dockId: 1 },
    ]);
  });

  it('keeps the invitation page off the session', () => {
    expect(isLoginPath('/invite/abc')).toBe(true);
    expect(isLoginPath('/docks/schedule')).toBe(false);
  });
});

describe('dock schedule', () => {
  it('shows the day by dock, opens an appointment and moves it', async () => {
    const calls = mockApi();
    show(<DockSchedulePage />);
    // The mock serves the same appointments whatever the day.
    expect(await screen.findByLabelText(/, appointment 1$/)).toBeInTheDocument();
    expect(screen.getByText(/2 appointments · 1 booked · 1 arrived/)).toBeInTheDocument();
    await userEvent.click(screen.getByLabelText(/, appointment 2$/));
    expect(await screen.findByText(/arrived 09:12 \(12 min late\)/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
    await userEvent.click(screen.getByLabelText(/, appointment 1$/));
    const start = await screen.findByLabelText('Start');
    expect(start).toHaveValue('08:00');
    await userEvent.clear(start);
    await userEvent.type(start, '10:30');
    await userEvent.click(screen.getByRole('button', { name: 'Save appointment' }));
    await waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.url === '/api/dock-appointments/1')?.body).toMatchObject({ startsAt: `${day}T18:30:00Z`, dockId: 1 }));
  });

  it('books chosen loads, showing why a time doesn\'t fit', async () => {
    const calls = mockApi({ 'POST /api/dock-appointments': { status: 409, body: { message: 'Dock #1 is booked then (appointment 1)' } } });
    show(<DockSchedulePage />);
    await userEvent.click(await screen.findByRole('button', { name: 'Book' }));
    await userEvent.click(await screen.findByLabelText('Select load PO-2'));
    await userEvent.click(screen.getByRole('button', { name: 'Book appointment' }));
    expect(await screen.findByText('Dock #1 is booked then (appointment 1)')).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'POST')?.body).toMatchObject({ warehouseId: 1, loadIds: [102], dockId: null, minutes: null });
  });

  it('a worker sees the schedule but cannot book', async () => {
    mockApi();
    show(<DockSchedulePage />, user, []);
    expect(await screen.findByRole('tab', { name: 'Schedule' })).toBeInTheDocument();
    expect(await screen.findByLabelText(/, appointment 1$/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Book' })).not.toBeInTheDocument();
  });

  it('saves a dock\'s direction and hours', async () => {
    const calls = mockApi();
    show(<DockSchedulePage />);
    await userEvent.click(await screen.findByRole('tab', { name: 'Docks and hours' }));
    const closes = await screen.findByLabelText('#1 Mon closes');
    await userEvent.clear(closes);
    await userEvent.type(closes, '16:00');
    await userEvent.click(screen.getByRole('button', { name: 'Save #1' }));
    await waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.url === '/api/docks/1/settings')?.body).toEqual({
      direction: 'INBOUND', hours: [{ weekday: 0, opens: '06:00', closes: '16:00' }],
    }));
  });
});

describe('carrier portal', () => {
  it('lists the carrier\'s loads and books a free time', async () => {
    const calls = mockApi();
    show(<CarrierPortal />, carrierUser, ['BOOK_APPOINTMENTS']);
    expect(await screen.findByText('PO-2')).toBeInTheDocument();
    expect(screen.getByText('not booked')).toBeInTheDocument();
    await userEvent.click(screen.getByLabelText('Select PO-2'));
    await userEvent.click(screen.getByRole('button', { name: /Book a time for 1 selected/ }));
    expect(await screen.findByText(/60 minutes at the dock/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: '06:30' }));
    await waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.url === '/api/carrier/appointments')?.body).toEqual({
      loadIds: [102], startsAt: `${day}T14:30:00Z`, dockId: 2, reference: null,
    }));
    expect(calls.some((c) => c.url.startsWith('/api/carrier/availability?loadIds=102&date=2026-12-21'))).toBe(true);
    expect(calls.every((c) => c.url.startsWith('/api/carrier/'))).toBe(true);
  });

  it('cancels an appointment, and shows why when it is too late', async () => {
    mockApi({ 'PUT /api/carrier/appointments/1/cancel': { status: 409, body: { message: 'Appointments can be changed only at least 2 hours ahead' } } });
    show(<CarrierPortal />, carrierUser, ['BOOK_APPOINTMENTS']);
    await userEvent.click(await screen.findByRole('tab', { name: 'My appointments' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Cancel appointment' }));
    expect(await screen.findByText(/at least 2 hours ahead/)).toBeInTheDocument();
  });
});

describe('carrier accounts', () => {
  it('invites a carrier user and shows the link to send', async () => {
    const calls = mockApi();
    show(<CarrierUsersDialog companyId={3} companyName="Demo Freight Lines" onClose={vi.fn()} />);
    expect(await screen.findByText(/invited, until/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText('Email'), 'n@x');
    await userEvent.click(screen.getByRole('button', { name: 'Invite' }));
    expect(await screen.findByText(/\/invite\/abc/)).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ emailAddress: 'n@x', firstName: '', lastName: '' });
  });

  it('sets a password from the invitation link', async () => {
    const calls = mockApi({ 'POST /api/invitations/accept': { status: 200, body: { username: 'd@x' } } });
    show(<InvitePage />, carrierUser, [], '/invite/tok123');
    await userEvent.type(screen.getByLabelText('Password'), 'a-good-password');
    await userEvent.type(screen.getByLabelText('Password again'), 'a-good-password');
    await userEvent.click(screen.getByRole('button', { name: 'Set password' }));
    expect(await screen.findByText(/Sign in as d@x/)).toBeInTheDocument();
    expect(calls.find((c) => c.url === '/api/invitations/accept')?.body).toEqual({ token: 'tok123', password: 'a-good-password' });
  });
});
