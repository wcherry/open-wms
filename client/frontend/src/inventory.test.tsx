import React from 'react';
import { render, screen } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { configureLocale } from './locale';
import InventoryMovements, { describeMovement, signed } from './InventoryMovements';
import type { InventoryTransaction } from './api-types';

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
