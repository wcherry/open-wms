import { floorReady } from './theme/themes/floorReady';
import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { ConfirmProvider, NotificationProvider } from './ui';
import { vi } from 'vitest';
import YardPage, { DwellReport, MoveDialog, hoursMinutes } from './YardPage';
import FloorMap from './FloorMap';
import GatePage from './GatePage';
import type { Yard } from './api-types';
import { LocalizationProvider } from '@mui/x-date-pickers';
import { MemoryRouter } from 'react-router';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';

type Call = { url: string; method: string; body?: any };

const yard: Yard = {
  warehouseId: 1,
  spots: [
    { id: 1, warehouseId: 1, name: 'S1', spotType: 'STAGING', trailerId: 11, trailerNumber: 'T11', mapX: 0, mapY: 1200, mapWidth: 100, mapHeight: 200 },
    { id: 2, warehouseId: 1, name: 'P1', spotType: 'PARKING', mapX: 120, mapY: 1200, mapWidth: 100, mapHeight: 200 },
  ],
  docks: [
    { id: 8, name: '#1', direction: 'BOTH', trailerId: 12, trailerNumber: 'T12' },
    { id: 9, name: '#2', direction: 'INBOUND' },
  ],
  trailers: [
    { id: 11, warehouseId: 1, trailerNumber: 'T11', state: 'LOADED', yardSpotId: 1, spotName: 'S1', location: 'Spot S1', carrierName: 'Demo Freight', arrivedAt: '2026-12-18T08:00:00Z',
      dwellMinutes: 185, freeHours: 2, detentionMinutes: 65, loads: [{ id: 5, referenceNumber: 'PO-5', status: 'SCHEDULED', loadType: 'RECEIVING' } as any] },
    { id: 12, warehouseId: 1, trailerNumber: 'T12', state: 'PARTIAL', dockId: 8, dockName: '#1', location: 'Dock #1', arrivedAt: '2026-12-18T09:00:00Z',
      dwellMinutes: 30, freeHours: 2, detentionMinutes: 0, loads: [], moveTaskId: 44, moveTo: 'Spot P1' },
  ],
};

function mockApi() {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: typeof init?.body === 'string' ? JSON.parse(init.body) : init?.body });
    const body = url.startsWith('/api/yard/moves') ? { id: 45, message: 'Move trailer T11 to dock #2' }
      : url.startsWith('/api/yard') ? yard
      : url.startsWith('/api/reports/yard-dwell') ? [{ carrierName: 'Demo Freight', month: '2026-12', trailers: 4, onSite: 1, avgDwellHours: 2.5, maxDwellHours: 5.1, detained: 2, detentionHours: 3.2 }]
      : url.includes('/layout') ? { id: 1, layoutWidth: 1000, layoutHeight: 1000, docks: [], storage: [] }
      : url.startsWith('/api/gate/visits') && method === 'PUT' ? { id: 3, plateNumber: 'A 1', trailerNumber: 'T11' }
      : url.startsWith('/api/gate/visits') ? [{ id: 3, status: 'CHECKED_IN', plateNumber: 'A 1', trailerNumber: 'T11', loadIds: [], checkedInAt: '2026-12-18T08:00:00Z', driverName: 'Dee' }]
      : url.startsWith('/api/gate/check-in') ? { id: 4, message: 'Checked in B 1; collect trailer T11', loadIds: [], hookedTrailerId: 11 }
      : url.startsWith('/api/carriers') ? []
      : url.startsWith('/api/tasks') ? { id: 44, message: 'Cancelled' }
      : url.startsWith('/api/warehouses') ? [{ id: 1, name: 'Fresno' }]
      : {};
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

const show = (element: React.ReactNode) => render(
  <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><NotificationProvider><ConfirmProvider>
    <LocalizationProvider dateAdapter={AdapterDayjs}><MemoryRouter>{element}</MemoryRouter></LocalizationProvider>
  </ConfirmProvider></NotificationProvider></QueryClientProvider>,
);

afterEach(() => vi.restoreAllMocks());

test('hours and minutes', () => {
  expect(hoursMinutes(185)).toBe('3 h 05 min');
  expect(hoursMinutes(9)).toBe('9 min');
});

test('the yard lists trailers with where they are, their clocks and their moves', async () => {
  const calls = mockApi();
  show(<YardPage />);
  const rowOf = async (n: string) => (await screen.findAllByText(n)).map((e) => e.closest('tr')).find(Boolean)!;
  const row = await rowOf('T11');
  expect(within(row).getByText('Spot S1')).toBeInTheDocument();
  expect(within(row).getByText('3 h 05 min')).toBeInTheDocument();
  expect(within(row).getByText('1 h 05 min')).toBeInTheDocument();
  expect(within(row).getByText(/PO-5/)).toBeInTheDocument();
  const docked = await rowOf('T12');
  expect(within(docked).getByText('2 h free')).toBeInTheDocument();
  expect(within(docked).getByText(/To Spot P1/)).toBeInTheDocument();
  await userEvent.click(within(docked).getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/tasks/44/cancel')).toBe(true));
  expect(await screen.findByText('Cancelled the yard move')).toBeInTheDocument();
});

test('a move offers only free docks and spots and sends the choice', async () => {
  const calls = mockApi();
  const done = vi.fn();
  show(<MoveDialog yard={yard} trailer={yard.trailers[0]} onClose={() => {}} onDone={done} />);
  await userEvent.click(screen.getByLabelText('To'));
  const options = screen.getAllByRole('option').map((o) => o.textContent);
  expect(options).toEqual(['Dock #2 (inbound)', 'Spot P1 (parking)']);
  await userEvent.click(screen.getByRole('option', { name: 'Dock #2 (inbound)' }));
  await userEvent.click(screen.getByRole('button', { name: 'Make the move' }));
  await waitFor(() => expect(done).toHaveBeenCalledWith('Move trailer T11 to dock #2'));
  expect(calls.find((c) => c.url === '/api/yard/moves')!.body).toEqual({ trailerId: 11, priority: 3, toDockId: 9, toSpotId: null });
});

test('the dwell report shows detention by carrier and month, with a CSV link', async () => {
  mockApi();
  show(<DwellReport warehouseId={1} />);
  const row = (await screen.findByText('Demo Freight')).closest('tr')!;
  expect(within(row).getByText('3.2')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Download CSV' }).getAttribute('href')).toMatch(/^\/api\/reports\/yard-dwell\?warehouseId=1&from=.*&format=csv$/);
});

test('the map draws yard spots and trailers, outlined red past their free time', () => {
  const { container } = render(<FloorMap layout={{ id: 1, layoutWidth: 1000, layoutHeight: 1000, docks: [], storage: [] } as any} yard={yard} />);
  expect(container.querySelector('svg')!.getAttribute('viewBox')).toContain('1400');
  expect(screen.getByText('S1')).toBeInTheDocument();
  const mark = screen.getByText('T11').closest('g')!;
  expect(mark.querySelector('rect')!.getAttribute('stroke')).toBe(floorReady.palettes.light.status.danger.fill);
});

test('the gate hooks a trailer from the yard and drops one at check-out', async () => {
  const calls = mockApi();
  show(<GatePage />);
  await userEvent.click(await screen.findByLabelText('Take a trailer from the yard'));
  await userEvent.click(await screen.findByRole('option', { name: /T11 · Spot S1/ }));
  await userEvent.type(screen.getByTestId('plate'), 'B 1');
  await userEvent.type(screen.getByTestId('driver'), 'Dee');
  await userEvent.click(screen.getByRole('button', { name: 'Check in' }));
  await waitFor(() => expect(calls.find((c) => c.url === '/api/gate/check-in')?.body.hookTrailerNumber).toBe('T11'));
  await userEvent.click(screen.getByRole('button', { name: 'Drop trailer' }));
  await waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.url === '/api/gate/visits/3/check-out')?.body).toEqual({ dropTrailer: true }));
});
