/**
 * A SKU's inventory ledger (design.md §16.1): stock on hand per warehouse by the ledger, and
 * every recent movement with the balance after it.
 */
import React from 'react';
import { Alert, Chip, CircularProgress, Stack, Table, TableBody, TableCell, TableHead, TableRow, Typography } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { formatDateTime, formatNumber } from './locale';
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

  if (ledger.isLoading) return <CircularProgress size={24} />;
  if (ledger.error) return <Alert severity="error">{errorMessage(ledger.error)}</Alert>;
  const data = ledger.data!;

  return (
    <Stack spacing={2}>
      <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', alignItems: 'center' }}>
        {data.balances.map((b) => (
          <Chip
            key={b.warehouseId}
            color={b.ledger === b.onHand ? 'default' : 'error'}
            label={`Warehouse ${b.warehouseId}: ${formatNumber(b.ledger)} on hand${b.ledger === b.onHand ? '' : ` (lots say ${formatNumber(b.onHand)})`}`}
          />
        ))}
      </Stack>
      {data.transactions.length === 0 ? (
        <Typography color="text.secondary">No movements yet.</Typography>
      ) : (
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell>When</TableCell>
              <TableCell>What</TableCell>
              <TableCell>Lot</TableCell>
              <TableCell>Where</TableCell>
              <TableCell align="right">Change</TableCell>
              <TableCell align="right">Balance</TableCell>
              <TableCell>By</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {data.transactions.map((t) => (
              <TableRow key={t.id}>
                <TableCell>{formatDateTime(t.createdAt)}</TableCell>
                <TableCell title={t.note ?? t.reasonCode ?? ''}>
                  {TYPE_LABELS[t.txnType] ?? t.txnType}{t.reasonCode === 'OPENING_BALANCE' ? ' (opening)' : ''}
                </TableCell>
                <TableCell>{t.lotId}</TableCell>
                <TableCell>{describeMovement(t)}</TableCell>
                <TableCell align="right">{t.qtyDelta === 0 ? formatNumber(t.qty) : signed(t.qtyDelta)}</TableCell>
                <TableCell align="right">{t.balanceAfter == null ? '' : formatNumber(t.balanceAfter)}</TableCell>
                <TableCell>{t.createdByName ?? (t.createdBy === 0 ? 'System' : `User ${t.createdBy}`)}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </Stack>
  );
}
