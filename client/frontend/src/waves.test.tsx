import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { vi } from 'vitest';
import { Providers } from './ui/testing';
import type { Permission } from './api-types';
import Waves from './Waves';

const wave = {
  id: 4, warehouseId: 1, name: 'Morning', status: 'PLANNED', strategy: 'BATCH', clusterSize: 4, orders: 2,
  tasksTotal: 0, tasksDone: 0, tasksShort: 0, tasksLeft: 0,
};
const picking = { ...wave, id: 5, name: 'Noon', status: 'PICKING', tasksTotal: 4, tasksDone: 1, tasksShort: 1, tasksLeft: 2 };
const template = { id: 9, warehouseId: 1, name: 'PM LTL', strategy: 'ZONE', shipMethod: 'LTL', maxOrders: 20, cutoffTime: '15:00' };
const preview = {
  orders: [{ orderId: 1, orderNumber: 'SO-1', priority: 1, status: 'NEW', lines: 1, qty: 10 }, { orderId: 2, orderNumber: 'SO-2', priority: 3, status: 'NEW', lines: 2, qty: 15 }],
  lines: 3, qty: 25, estimatedTasks: 3,
};
const detail = { wave, orders: [], byZone: [], byPicker: [] };
const user = { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' };

function mockApi() {
  const calls: { url: string; method: string; body?: any }[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
    const body = url.startsWith('/api/waves?') ? [wave, picking]
      : url.startsWith('/api/wave-templates') ? (method === 'GET' ? [template] : template)
      : url === '/api/waves/preview' ? preview
      : url.endsWith('/release') ? { wave: { ...detail, wave: { ...wave, status: 'RELEASED', tasksTotal: 3 } }, shortages: [] }
      : detail;
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
  });
  return calls;
}

function show(permissions: string[]) {
  render(<Providers permissions={permissions as Permission[]}><Waves warehouseId={1} /></Providers>);
}

afterEach(() => vi.restoreAllMocks());

describe('waves', () => {
  it('previews and plans a wave, then releases it', async () => {
    const calls = mockApi();
    show(['MANAGE_OPERATIONS']);
    expect(await screen.findByText('Noon')).toBeInTheDocument();
    expect(screen.getByText('1/4 · 1 short')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Plan wave' })).toBeDisabled();

    await userEvent.click(screen.getByRole('button', { name: 'Preview' }));
    const shown = await screen.findByTestId('wave-preview');
    expect(within(shown).getByText('2 orders · 3 lines · 25 units · about 3 picks')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Plan wave' }));
    await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.url === '/api/waves')).toBe(true));
    expect(calls.find((c) => c.url === '/api/waves')!.body.rules).toMatchObject({ warehouseId: 1 });

    await userEvent.click(screen.getByRole('button', { name: 'Release' }));
    expect(await screen.findByText('Released Morning: 3 picks')).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/waves/4/release')).toBe(true);
  });

  it('asks before cancelling a wave, and cancels only when confirmed', async () => {
    const calls = mockApi();
    show(['MANAGE_OPERATIONS']);
    await screen.findByText('Noon');
    const row = screen.getByText('Noon').closest('tr')!;
    await userEvent.click(within(row as HTMLElement).getByRole('button', { name: 'Cancel' }));
    expect(screen.getByRole('dialog', { name: 'Cancel wave Noon?' })).toHaveTextContent("Its 2 open picks are cancelled");
    await userEvent.click(screen.getByRole('button', { name: 'Keep wave' }));
    expect(calls.some((c) => c.url.endsWith('/cancel'))).toBe(false);
    await userEvent.click(within(row as HTMLElement).getByRole('button', { name: 'Cancel' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cancel wave' }));
    await waitFor(() => expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/waves/5/cancel')).toBe(true));
  });

  it('shows templates, and workers can only watch', async () => {
    mockApi();
    show([]);
    expect(await screen.findByText('PM LTL')).toBeInTheDocument();
    expect(screen.getByText('LTL · ≤ 20 orders')).toBeInTheDocument();
    expect(screen.queryByText('Plan a wave')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Release' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'New template' })).not.toBeInTheDocument();
  });
});
