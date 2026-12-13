import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { configureLocale } from './locale';
import InventoryMovements, { describeMovement, signed } from './InventoryMovements';
import type { InventoryTransaction } from './api-types';
import ItemUnits, { rowsToDtos } from './ItemUnits';
import { AuthProvider } from './auth';

function txn(over: Partial<InventoryTransaction>): InventoryTransaction {
  return {
    id: 1, warehouseId: 1, txnType: 'RECEIVE', sku: 'S', lotId: 7, qty: 10, qtyDelta: 10, createdAt: '2026-03-01T15:00:00Z', createdBy: 2,
    fromStatus: 'INCOMING', toStatus: 'RECEIVED', ...over,
  } as InventoryTransaction;
}

describe('inventory movements', () => {
  beforeEach(() => configureLocale({ timeZone: 'UTC', locale: 'en-US' }));
  afterEach(() => vi.restoreAllMocks());

  it('describes where stock went', () => {
    expect(describeMovement(txn({ txnType: 'PUTAWAY', fromStatus: 'RECEIVED', toStatus: 'STORED', toStorageName: 'Fresh Veggies' }))).toBe('— → Fresh Veggies');
    expect(describeMovement(txn({ txnType: 'MOVE', fromStorageName: 'A', toStorageName: 'B', fromStatus: 'STORED', toStatus: 'STORED' }))).toBe('A → B');
    expect(describeMovement(txn({}))).toBe('INCOMING → RECEIVED');
    expect([signed(5), signed(-3), signed(0)]).toEqual(['+5', '−3', '0']);
  });

  it('shows the balances and the movements', async () => {
    const ledger = {
      sku: 'S',
      balances: [{ warehouseId: 1, ledger: 6, onHand: 6 }, { warehouseId: 2, ledger: 3, onHand: 4 }],
      transactions: [
        txn({ id: 2, txnType: 'PICK', qty: 4, qtyDelta: -4, balanceAfter: 6, fromStatus: 'STORED', toStatus: 'STORED', createdByName: 'Jack Black' }),
        txn({ id: 1, reasonCode: 'OPENING_BALANCE', balanceAfter: 10, createdBy: 0 }),
      ],
    };
    vi.spyOn(globalThis, 'fetch').mockImplementation(() => Promise.resolve(new Response(JSON.stringify(ledger), { status: 200, headers: { 'Content-Type': 'application/json' } })));
    render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><InventoryMovements sku="S" /></QueryClientProvider>);

    expect(await screen.findByText('Warehouse 1: 6 on hand')).toBeInTheDocument();
    expect(screen.getByText('Warehouse 2: 3 on hand (lots say 4)')).toBeInTheDocument();
    expect(screen.getByText('−4')).toBeInTheDocument();
    expect(screen.getByText('Received (opening)')).toBeInTheDocument();
    expect(screen.getByText('System')).toBeInTheDocument();
    expect(screen.getByText('Jack Black')).toBeInTheDocument();
    expect(String(vi.mocked(fetch).mock.calls[0][0])).toContain('/api/inventory/S/ledger?warehouseId=0&limit=100');
  });
});

describe('item units', () => {
  const units = [
    { id: 2, sku: 'S', uomCode: 'PL', name: 'Pallet', qtyInBase: 48, isBase: false, gtin: '10036000291459', isReceivingDefault: true, isPickingDefault: false },
    { id: 1, sku: 'S', uomCode: 'CS', name: 'Case', qtyInBase: 1, isBase: true, gtin: null, isReceivingDefault: false, isPickingDefault: true },
  ];
  const admin = { user: { id: 1, username: 'admin', emailAddress: 'a@x', role: 'admin', firstName: 'A', lastName: 'B' }, permissions: ['MANAGE_OPERATIONS'], tenant: 'default' } as any;
  const reader = { ...admin, permissions: [] } as any;

  function mockApi() {
    const calls: { url: string; method: string; body?: any }[] = [];
    vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined });
      const body = url.includes('/api/me') ? { user: admin.user, permissions: admin.permissions, tenant: 'default' } : units;
      return Promise.resolve(new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } }));
    });
    return calls;
  }

  function show(session: any) {
    return render(
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <AuthProvider initial={session}><ItemUnits sku="S" /></AuthProvider>
      </QueryClientProvider>,
    );
  }

  afterEach(() => vi.restoreAllMocks());

  it('turns edited rows into units to save', () => {
    const dtos = rowsToDtos([
      { uomCode: ' cs ', name: 'Case', qtyInBase: '7', isBase: true, gtin: '' },
      { uomCode: 'pl', name: '', qtyInBase: '48', isBase: false, gtin: '10036000291459' },
    ], 'PL', 'CS');
    expect(dtos).toEqual([
      { uomCode: 'CS', name: 'Case', qtyInBase: 1, isBase: true, gtin: null, isReceivingDefault: false, isPickingDefault: true },
      { uomCode: 'PL', name: null, qtyInBase: 48, isBase: false, gtin: '10036000291459', isReceivingDefault: true, isPickingDefault: false },
    ]);
  });

  it('shows units read-only without MANAGE_OPERATIONS', async () => {
    mockApi();
    show(reader);
    expect(await screen.findByText('48 CS')).toBeInTheDocument();
    expect(screen.queryByText('Save units')).not.toBeInTheDocument();
  });

  it('saves the units', async () => {
    const calls = mockApi();
    show(admin);
    const save = await screen.findByText('Save units');
    await userEvent.click(save);
    await waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true));
    const put = calls.find((c) => c.method === 'PUT')!;
    expect(put.url).toContain('/api/items/S/uoms');
    expect(put.body.map((u: any) => [u.uomCode, u.qtyInBase, u.isBase])).toEqual([['PL', 48, false], ['CS', 1, true]]);
  });
});
