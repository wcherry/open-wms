import React, { useState, useEffect } from 'react';
import { Box, Button, Tab, Tabs } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import type { ItemSummary as Inventory, Lot } from './api-types';
import { api } from './service';
import InventoryMovements from './InventoryMovements';
import ItemUnits from './ItemUnits';
import ItemFreightForm from './ItemFreightForm';
import { AdjustableLot, AdjustLotDialog } from './Adjustments';
import { HoldChips, PlaceHoldDialog } from './Quality';
import { MovableLot, MoveLotDialog } from './Moves';
import { useAuth } from './auth';
import { DataTable, DetailDialog, KeyValueList, formatDay, useNotify, type Column } from './ui';

interface InventoryDetailsModalProps {
  value : Inventory | null;
  onCancel?: () => void;
  show: boolean;
}

/** A lot as the lots list returns it: with its display quantity, holds and status. */
type LotRow = Lot & { qtyDisplay?: string; holds?: string[]; status?: string };

/** One item's stock: its lots (adjust, move, hold), movements, units and freight details. */
export default function InventoryDetailsModal({ value, onCancel, show }: InventoryDetailsModalProps) {
  const notify = useNotify();
  const [tab, setTab] = useState(0);
  const [adjusting, setAdjusting] = useState<AdjustableLot | null>(null);
  const [holding, setHolding] = useState<number | null>(null);
  const [moving, setMoving] = useState<MovableLot | null>(null);
  const { can } = useAuth();
  const lots = useQuery({
    queryKey: ['inventory-lots', value?.sku],
    enabled: show && !!value,
    queryFn: () => api<LotRow[]>('GET', `/api/inventory/${encodeURIComponent(value!.sku)}/lots`),
  });
  const refresh = () => lots.refetch();

  useEffect(() => { setTab(0); }, [show, value]);

  const sku = value?.sku ?? '';
  const columns: Column<LotRow>[] = [
    { id: 'id', header: 'Lot', numeric: true },
    { id: 'qty', header: 'Quantity', cell: (l) => <>{l.qtyDisplay ?? l.itemQty} <HoldChips holds={l.holds} /></> },
    { id: 'palletId', header: 'Pallet' },
    { id: 'itemBestByDate', header: 'Best by', cell: (l) => formatDay(l.itemBestByDate as unknown as string) },
  ];

  return (
    <DetailDialog open={show} onClose={() => onCancel?.()} maxWidth="md" title={`${sku}${value?.name ? ` · ${value.name}` : ''}`}>
      <KeyValueList columns={2} items={[{ label: 'SKU', value: sku, copy: sku, mono: true }, { label: 'Item', value: value?.name }]} />
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ my: 1 }}>
        <Tab label="Lots" />
        <Tab label="Movements" />
        <Tab label="Units" />
        <Tab label="Freight" />
      </Tabs>
      <Box>
        {tab === 3 && value ? <ItemFreightForm sku={value.sku} /> : tab === 2 && value ? <ItemUnits sku={value.sku} /> : tab === 1 && value ? <InventoryMovements sku={value.sku} /> : (
          <DataTable label={`Lots of ${sku}`} columns={columns} rows={lots.data} rowKey={(l) => l.id} loading={lots.isPending && show}
            error={lots.error} onRetry={refresh} empty="No lots in stock."
            actions={(l) => (
              <>
                <Button size="small" onClick={() => setAdjusting({ id: l.id, sku, qty: l.itemQty, scanCode: l.scanCode })}>Adjust</Button>
                {l.status === 'STORED' && <Button size="small" onClick={() => setMoving({ id: l.id, sku, qty: l.itemQty })}>Move</Button>}
                {can('MANAGE_QUALITY') && <Button size="small" color="warning" onClick={() => setHolding(l.id)}>Hold</Button>}
              </>
            )} />
        )}
      </Box>
      <AdjustLotDialog lot={adjusting} onClose={() => setAdjusting(null)}
        onDone={(a) => { notify(a.status === 'POSTED' ? `Adjusted ${a.sku} by ${a.qtyDelta}` : `The ${a.sku} adjustment waits for approval`); refresh(); }} />
      <MoveLotDialog lot={moving} onClose={() => setMoving(null)}
        onDone={(r) => { notify(`Moved ${r.lots.map((l) => `${l.qty} ${l.sku}`).join(', ')} to ${r.to.name}`); refresh(); }} />
      <PlaceHoldDialog open={holding !== null} preset={{ scopeType: 'LOT', scopeId: holding ?? undefined }} onClose={() => setHolding(null)}
        onDone={(h) => { notify(`Placed a hold on ${h.scopeLabel}`); refresh(); }} />
    </DetailDialog>
  );
}
