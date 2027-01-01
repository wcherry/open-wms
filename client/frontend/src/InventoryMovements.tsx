/**
 * A SKU's inventory ledger (design.md §16.1): stock on hand per warehouse by the ledger, and
 * every recent movement with the balance after it.
 */
import React from 'react';
import { Chip, Stack } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import { api } from './service';
import { formatNumber } from './locale';
import { DataTable, DateTime, ErrorAlert, Loading } from './ui';
import type { InventoryTransaction, SkuLedger } from './api-types';

const TYPE_LABELS: Record<string, string> = {
  RECEIVE: 'Received', PUTAWAY: 'Put away', MOVE: 'Moved', PICK: 'Picked', SHIP: 'Shipped', COUNT: 'Count', DISPOSE: 'Disposed',
};

/** Where the stock went, in words: "Dock → Fresh Veggies", or the status change. */
export function describeMovement(t: InventoryTransaction): string {
  const from = t.fromStorageName ?? null;
  const to = t.toStorageName ?? null;
  if (from !== to && (from || to)) return `${from ?? '—'} → ${to ?? '—'}`;
  if (t.fromStatus && t.fromStatus !== t.toStatus) return `${t.fromStatus} → ${t.toStatus}`;
  return t.toStatus ?? '';
}

export function signed(n: number): string {
  return n > 0 ? `+${formatNumber(n)}` : n < 0 ? `−${formatNumber(-n)}` : '0';
}

export default function InventoryMovements({ sku, warehouseId = 0 }: { sku: string; warehouseId?: number }) {
  const ledger = useQuery({
    queryKey: ['sku-ledger', sku, warehouseId],
    queryFn: () => api<SkuLedger>('GET', `/api/inventory/${encodeURIComponent(sku)}/ledger?warehouseId=${warehouseId}&limit=100`),
  });

  if (ledger.isLoading) return <Loading label="Loading the movements" />;
  if (ledger.error) return <ErrorAlert error={ledger.error} onRetry={() => ledger.refetch()} />;
  const data = ledger.data!;

  return (
    <Stack spacing={2}>
      <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', alignItems: 'center', rowGap: 1 }}>
        {data.balances.map((b) => (
          <Chip
            key={b.warehouseId}
            variant="outlined"
            color={b.ledger === b.onHand ? 'default' : 'error'}
            label={`Warehouse ${b.warehouseId}: ${formatNumber(b.ledger)} on hand${b.ledger === b.onHand ? '' : ` (lots say ${formatNumber(b.onHand)})`}`}
          />
        ))}
      </Stack>
      <DataTable label={`Movements of ${sku}`} rows={data.transactions} rowKey={(t) => t.id} empty="No movements yet." pageSize={25}
        columns={[
          { id: 'createdAt', header: 'When', cell: (t) => <DateTime value={t.createdAt} warehouseId={t.warehouseId} /> },
          { id: 'txnType', header: 'What', cell: (t) => (
            <span title={t.note ?? t.reasonCode ?? ''}>{TYPE_LABELS[t.txnType] ?? t.txnType}{t.reasonCode === 'OPENING_BALANCE' ? ' (opening)' : ''}</span>
          ) },
          { id: 'lotId', header: 'Lot' },
          { id: 'where', header: 'Where', cell: describeMovement },
          { id: 'change', header: 'Change', numeric: true, cell: (t) => (t.qtyDelta === 0 ? formatNumber(t.qty) : signed(t.qtyDelta)) },
          { id: 'balanceAfter', header: 'Balance', numeric: true, cell: (t) => (t.balanceAfter == null ? '' : formatNumber(t.balanceAfter)) },
          { id: 'by', header: 'By', cell: (t) => t.createdByName ?? (t.createdBy === 0 ? 'System' : `User ${t.createdBy}`) },
        ]} />
    </Stack>
  );
}
