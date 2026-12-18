import React from 'react';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import { AuthProvider } from './auth';
import TasksPage, { age, cancellable } from './TasksPage';

type Call = { url: string; method: string; body?: any };

const now = new Date().toISOString();
const tasks = [
  { id: 21, warehouseId: 1, kind: 'PICK', status: 'OPEN', priority: 2, held: false, late: true, title: 'Pick 12 x S-1', fromLocation: 'A-01', createdAt: now,
    dueAt: '2020-01-01T08:00:00Z', events: [] },
  { id: 22, warehouseId: 1, kind: 'PUTAWAY', status: 'ASSIGNED', priority: 3, held: true, late: false, title: 'Put away pallet P-9', toLocation: 'Fresh Veggies',
    assignedTo: 2, assignedToName: 'Jack Black', createdAt: now, events: [] },
  { id: 23, warehouseId: 1, kind: 'MOVE', status: 'IN_PROGRESS', priority: 3, held: false, late: false, title: 'Move 5 x S-2', assignedTo: 2,
    assignedToName: 'Jack Black', createdAt: now, events: [] },
];
const workers = [
  { id: 2, name: 'Jack Black', role: 'user', clockedIn: true, currentTaskId: 23, currentTitle: 'Move 5 x S-2', currentSince: now, queued: 1, kinds: ['PICK'], zones: [] },
  { id: 3, name: 'Ann Picker', role: 'picker', clockedIn: false, queued: 0, kinds: ['PICK'], zones: [] },
];
const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };

function mockApi() {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const call = { url, method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined };
    calls.push(call);
    const body = url.startsWith('/api/warehouses') ? [{ id: 1, name: 'San Jose' }]
      : url.startsWith('/api/tasks/workers') ? workers
      : url.startsWith('/api/tasks?') ? tasks
      : url === '/api/tasks/bulk' ? tasks.slice(0, 2)
      : tasks[0];
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(permissions: string[], setNotification = vi.fn()) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AuthProvider initial={{ user, permissions, tenant: 'default' } as any}>
        <MemoryRouter><TasksPage setNotification={setNotification} /></MemoryRouter>
      </AuthProvider>
    </QueryClientProvider>,
  );
  return setNotification;
}

afterEach(() => vi.restoreAllMocks());

describe('tasks board', () => {
  it('shows every kind by status, with the late and held ones marked, and the workers', async () => {
    const calls = mockApi();
    show(['MANAGE_OPERATIONS']);
    expect(await screen.findByText('Pick 12 x S-1')).toBeInTheDocument();
    expect(within(screen.getByLabelText('open tasks')).getByText('late')).toBeInTheDocument();
    expect(within(screen.getByLabelText('assigned tasks')).getByText('Put away pallet P-9')).toBeInTheDocument();
    expect(within(screen.getByLabelText('assigned tasks')).getByText('held')).toBeInTheDocument();
    expect(within(screen.getByLabelText('in progress tasks')).getByText('Move 5 x S-2')).toBeInTheDocument();
    expect(screen.getByText('3 to do, 1 late. Workers get them from "Get next task" on the handheld.')).toBeInTheDocument();
    const panel = screen.getByLabelText('Workers');
    expect(within(panel).getByText(/Move 5 x S-2 · 0 min/)).toBeInTheDocument();
    expect(within(panel).getByText('Off the clock')).toBeInTheDocument();
    expect(calls.find((c) => c.url.startsWith('/api/tasks?'))!.url).toBe('/api/tasks?warehouseId=1');

    // Filtering by kind asks the server again.
    await userEvent.click(screen.getByRole('button', { name: 'count' }));
    await waitFor(() => expect(calls.some((c) => c.url === '/api/tasks?warehouseId=1&kind=COUNT')).toBe(true));
  });

  it('holds and releases a task, and cannot hold one in progress', async () => {
    const calls = mockApi();
    const notify = show(['MANAGE_OPERATIONS']);
    await userEvent.click(await screen.findByLabelText('Hold task 21'));
    await waitFor(() => expect(notify).toHaveBeenCalledWith('Task 21 held'));
    expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/tasks/21/hold' });
    await userEvent.click(screen.getByLabelText('Release task 22'));
    await waitFor(() => expect(notify).toHaveBeenCalledWith('Task 22 released'));
    expect(screen.getByLabelText('Hold task 23')).toBeDisabled();
  });

  it('reassigns a task by dropping it on a worker', async () => {
    const calls = mockApi();
    const notify = show(['MANAGE_OPERATIONS']);
    const card = await screen.findByLabelText('Task 21: Pick 12 x S-1');
    const data = new Map<string, string>();
    const dataTransfer = { setData: (k: string, v: string) => data.set(k, v), getData: (k: string) => data.get(k) ?? '', effectAllowed: '' };
    fireEvent.dragStart(card, { dataTransfer });
    fireEvent.dragOver(screen.getByLabelText('Worker Ann Picker'), { dataTransfer });
    fireEvent.drop(screen.getByLabelText('Worker Ann Picker'), { dataTransfer });
    await waitFor(() => expect(notify).toHaveBeenCalledWith('Task 21 given to Ann Picker'));
    expect(calls.find((c) => c.method === 'PUT')).toMatchObject({ url: '/api/tasks/21/assign', body: { userId: 3 } });
  });

  it('assigns, reprioritises and holds many at once in the list', async () => {
    const calls = mockApi();
    const notify = show(['MANAGE_OPERATIONS']);
    await screen.findByText('Pick 12 x S-1');
    await userEvent.click(screen.getByRole('button', { name: 'List' }));
    await userEvent.click(screen.getByLabelText('Select task 21'));
    await userEvent.click(screen.getByLabelText('Select task 22'));
    await userEvent.click(within(screen.getByLabelText('Bulk actions')).getByRole('button', { name: 'Priority 1' }));
    await waitFor(() => expect(notify).toHaveBeenCalledWith('2 tasks are priority 1'));
    expect(calls.find((c) => c.url === '/api/tasks/bulk')).toMatchObject({ method: 'PUT', body: { ids: [21, 22], action: 'PRIORITY', priority: 1 } });
    // Only moves, replenishments and counts can be cancelled here.
    expect(screen.getAllByRole('button', { name: 'Cancel' })).toHaveLength(1);
  });

  it('is read-only without MANAGE_OPERATIONS', async () => {
    mockApi();
    show([]);
    expect(await screen.findByText('Pick 12 x S-1')).toBeInTheDocument();
    expect(screen.queryByLabelText('Hold task 21')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Worker for task 21')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'List' }));
    expect(screen.queryByLabelText('Bulk actions')).not.toBeInTheDocument();
  });
});

test('ages read as minutes, hours or days', () => {
  const t = Date.parse('2026-01-02T12:00:00Z');
  expect(age('2026-01-02T11:48:00Z', t)).toBe('12 min');
  expect(age('2026-01-02T08:55:00Z', t)).toBe('3 h 5 min');
  expect(age('2025-12-31T12:00:00Z', t)).toBe('2 d');
  expect(age(null, t)).toBe('');
  expect(cancellable({ kind: 'COUNT' } as any)).toBe(true);
  expect(cancellable({ kind: 'PICK' } as any)).toBe(false);
});
