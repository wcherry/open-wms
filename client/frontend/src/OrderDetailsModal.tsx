/** One order: its lines and loads, history, and what can be done with it (design.md §17.1, §17.2). */
import React, { useState } from 'react';
import { Alert, Button, MenuItem, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import { timeZoneFor } from './locale';
import { localToday } from './zonedTime';
import { canCancel, canHold, canPlan } from './orders';
import type { HistoryEntry, OrderDetail, PlannedLoad, Rma } from './api-types';
import { CreateRmaDialog, RmaDetailDialog } from './Returns';
import {
  DataTable, DateTime, DetailDialog, ErrorAlert, KeyValueList, Loading, Section, StatusChip, formatDay, humanize, useConfirm, useNotify, type Column,
} from './ui';

type LoadSummary = { id: number; type: string; status: string; warehouseId: number; referenceNumber: string; expectedDelivery: string };

export default function OrderDetailsModal({ orderId, onClose }: {
  orderId: number | null; onClose: (changed: boolean) => void
}) {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [error, setError] = useState<unknown>(null);
  const [reason, setReason] = useState('');
  const [loadId, setLoadId] = useState<number | ''>('');
  const [history, setHistory] = useState<HistoryEntry[] | null>(null);
  const [changed, setChanged] = useState(false);
  const [returning, setReturning] = useState(false);
  const [rmaOpen, setRmaOpen] = useState<number | null>(null);
  const detail = useQuery({
    queryKey: ['order', orderId],
    queryFn: () => api<OrderDetail>('GET', `/api/orders/${orderId}`),
    enabled: !!orderId,
  });
  const manage = can('MANAGE_OPERATIONS');
  const order = detail.data?.order;
  const shipped = !!order && ['PARTIALLY_SHIPPED', 'SHIPPED'].includes(order.status);
  const rmas = useQuery({ queryKey: ['rmas', 'order', orderId], enabled: shipped, queryFn: () => api<Rma[]>('GET', `/api/rmas?orderId=${orderId}`) });
  const loads = useQuery({
    queryKey: ['loads'],
    queryFn: () => api<LoadSummary[]>('GET', '/api/loads'),
    enabled: !!order && manage && canPlan(order.status),
  });
  if (!orderId) return null;

  const close = () => {
    setError(null);
    setReason('');
    setLoadId('');
    setHistory(null);
    onClose(changed);
    setChanged(false);
  };
  const run = async (action: () => Promise<unknown>, done: string) => {
    try {
      setError(null);
      await action();
      notify(done);
      setChanged(true);
      await queryClient.invalidateQueries({ queryKey: ['order', orderId] });
      await queryClient.invalidateQueries({ queryKey: ['orders'] });
    } catch (e) {
      setError(e);
    }
  };
  const act = (action: string, done: string) => run(() => api('PUT', `/api/orders/${orderId}/status`, { action, reason: reason.trim() || undefined }), done);
  const cancelOrder = async () => {
    const yes = await confirm({
      title: `Cancel order ${order?.orderNumber}?`, confirmLabel: 'Cancel order', cancelLabel: 'Keep order',
      body: "Its open picks are cancelled and it comes off its loads. This can't be undone.",
    });
    if (yes) await act('CANCEL', 'Order cancelled');
  };
  type Line = NonNullable<typeof detail.data>['lines'][number];
  type OnLoad = NonNullable<typeof detail.data>['loads'][number];
  const lineColumns: Column<Line>[] = [
    { id: 'lineNumber', header: 'Line', numeric: true },
    { id: 'sku', header: 'SKU', cell: (l) => <>{l.sku} <Typography component="span" variant="caption" color="text.secondary">{l.name}</Typography></> },
    { id: 'qtyOrdered', header: 'Ordered', numeric: true, cell: (l) => l.qtyDisplay ?? l.qtyOrdered },
    { id: 'qtyPlanned', header: 'Planned', numeric: true },
    { id: 'qtyAllocated', header: 'Allocated', numeric: true },
    { id: 'qtyPicked', header: 'Picked', numeric: true },
    { id: 'qtyShipped', header: 'Shipped', numeric: true },
    { id: 'rule', header: 'Lot rule', cell: (l) => [l.lotScanCode && `lot ${l.lotScanCode}`, l.minDaysToExpiry != null && `≥ ${l.minDaysToExpiry} days left`].filter(Boolean).join(', ') || '—' },
  ];
  const loadColumns: Column<OnLoad>[] = [
    { id: 'loadId', header: 'Load', cell: (l) => `Load ${l.loadId} ${l.referenceNumber ?? ''}` },
    { id: 'status', header: 'Status', cell: (l) => <StatusChip status={l.status} kind="load" /> },
    { id: 'expectedDelivery', header: 'Expected', cell: (l) => <DateTime value={l.expectedDelivery} warehouseId={order?.warehouseId} /> },
    { id: 'qty', header: 'Quantity', numeric: true },
  ];
  const historyColumns: Column<HistoryEntry>[] = [
    { id: 'versionAt', header: 'When', cell: (h) => <DateTime value={h.versionAt} warehouseId={h.warehouseId} /> },
    { id: 'status', header: 'Status', cell: (h) => <StatusChip status={h.status} kind="order" /> },
    { id: 'changedByName', header: 'By', cell: (h) => h.changedByName ?? 'system' },
    { id: 'detail', header: 'What changed', cell: (h) => h.detail ?? '' },
  ];
  const openLoads = (loads.data ?? []).filter((l) => order && l.type === 'SHIPPING' && l.warehouseId === order.warehouseId && (l.status === 'SCHEDULED' || l.status === 'PICKING'));

  return (
    <DetailDialog open onClose={close} maxWidth="md" title={`Order ${order?.orderNumber ?? ''}`}
      status={order && <StatusChip status={order.status} kind="order" />}
      destructive={order && manage && canCancel(order.status) && <Button color="error" onClick={cancelOrder}>Cancel order</Button>}
      actions={(
        <>
          {shipped && can('MANAGE_RETURNS') && <Button onClick={() => setReturning(true)}>Create return</Button>}
          {order && !history && <Button onClick={() => api<HistoryEntry[]>('GET', `/api/history/orders/${order.id}`).then(setHistory).catch(setError)}>History</Button>}
          {order && manage && (canHold(order.status) || canCancel(order.status)) && (
            <TextField size="small" label="Reason" value={reason} onChange={(e) => setReason(e.target.value)} />
          )}
          {order && manage && canHold(order.status) && <Button onClick={() => act('HOLD', 'Order held')}>Hold</Button>}
          {order && manage && order.status === 'ON_HOLD' && <Button onClick={() => act('RELEASE', 'Order released')}>Release</Button>}
        </>
      )}>
        {detail.isLoading && <Loading label="Loading the order" />}
        <ErrorAlert error={detail.error} onRetry={() => detail.refetch()} />
        {order && detail.data && (
          <Stack spacing={2}>
            <KeyValueList columns={3} items={[
              { label: 'Customer', value: order.customerName ?? 'No customer' },
              { label: 'Customer PO', value: order.customerPo },
              { label: 'Priority', value: order.priority },
              { label: 'Ship method', value: [order.shipMethod, order.carrierName && `via ${order.carrierName}`].filter(Boolean).join(' ') },
              { label: 'Ship by', value: order.requestedShipDate ? formatDay(order.requestedShipDate) : null },
              { label: 'Ship to', value: [order.shipToName, order.shipToAddress1, order.shipToCity, order.shipToState, order.shipToPostalCode].filter(Boolean).join(', ') },
            ]} />
            {order.deliveryInstructions && <Typography variant="body2" color="text.secondary">Delivery: {order.deliveryInstructions}</Typography>}
            {order.holdReason && <Alert severity="warning">On hold: {order.holdReason}</Alert>}
            <DataTable label="Order lines" columns={lineColumns} rows={detail.data.lines} rowKey={(l) => l.id} empty="No lines." />
            <Section title="Loads" plain>
              <DataTable label="Loads for the order" columns={loadColumns} rows={detail.data.loads} rowKey={(l) => l.loadId} empty="Not planned onto a load yet."
                actions={manage ? (l) => (l.status === 'SCHEDULED' || l.status === 'PICKING') && (
                  <Button size="small" onClick={() => run(() => api('DELETE', `/api/loads/${l.loadId}/orders/${order.id}`), `Took the order off load ${l.loadId}`)}>
                    Take off load
                  </Button>
                ) : undefined} />
            </Section>
            {manage && canPlan(order.status) && order.qtyPlanned < order.qtyOrdered && (
              <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
                <TextField select size="small" label="Add to load" sx={{ minWidth: 260 }} value={loadId} onChange={(e) => setLoadId(Number(e.target.value))}>
                  {openLoads.length === 0 && <MenuItem value="" disabled>No open shipping loads</MenuItem>}
                  {openLoads.map((l) => <MenuItem key={l.id} value={l.id}>Load {l.id} {l.referenceNumber} ({humanize(l.status)})</MenuItem>)}
                </TextField>
                <Button disabled={loadId === ''} onClick={() => run(() => api('POST', `/api/loads/${loadId}/orders`, { orderIds: [order.id] }), `Planned onto load ${loadId}`)}>Add</Button>
                <Button onClick={() => run(async () => {
                  const planned = await api<PlannedLoad[]>('POST', '/api/orders/plan', {
                    warehouseId: order.warehouseId, date: localToday(timeZoneFor(order.warehouseId)), groupBy: 'carrier', orderIds: [order.id],
                  });
                  if (!planned.length) throw new Error('Nothing left to plan');
                }, 'Planned onto a new load')}>New load</Button>
              </Stack>
            )}
            {history && (
              <Section title="History" plain>
                <DataTable label="Order history" columns={historyColumns} rows={history} rowKey={(h) => h.versionId} empty="No changes recorded." />
              </Section>
            )}
            <ErrorAlert error={error} onClose={() => setError(null)} />
          </Stack>
        )}
      {shipped && !!rmas.data?.length && (
        <DataTable label="Returns" rows={rmas.data} rowKey={(r) => r.id} empty="No returns." onRowClick={(r) => setRmaOpen(r.id)} rowLabel={(r) => `Open ${r.rmaNumber}`}
          columns={[
            { id: 'rma', header: 'RMA', cell: (r) => r.rmaNumber },
            { id: 'qty', header: 'Received / authorized', cell: (r) => `${r.qtyReceived} / ${r.qtyAuthorized}` },
            { id: 'status', header: 'Status', cell: (r) => <StatusChip status={r.status} /> },
          ]} />
      )}
      {order && (
        <CreateRmaDialog open={returning} orderId={order.id} warehouseId={order.warehouseId} onClose={() => setReturning(false)}
          onDone={(r) => { notify(`Authorized ${r.rmaNumber}`); queryClient.invalidateQueries({ queryKey: ['rmas'] }); setRmaOpen(r.id); }} />
      )}
      <RmaDetailDialog id={rmaOpen} onClose={() => setRmaOpen(null)} />
    </DetailDialog>
  );
}
