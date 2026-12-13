/** One order: its lines and loads, history, and what can be done with it (design.md §17.1, §17.2). */
import React, { useState } from 'react';
import {
  Alert, Button, Chip, CircularProgress, Dialog, DialogActions, DialogContent, DialogTitle, MenuItem, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import { formatDateTime } from './locale';
import { canCancel, canHold, canPlan, statusColor } from './orders';
import type { HistoryEntry, OrderDetail, PlannedLoad } from './api-types';

type LoadSummary = { id: number; type: string; status: string; warehouseId: number; referenceNumber: string; expectedDelivery: string };

export default function OrderDetailsModal({ orderId, onClose, setNotification }: {
  orderId: number | null; onClose: (changed: boolean) => void; setNotification: (m: string) => void;
}) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [error, setError] = useState('');
  const [reason, setReason] = useState('');
  const [loadId, setLoadId] = useState<number | ''>('');
  const [history, setHistory] = useState<HistoryEntry[] | null>(null);
  const [changed, setChanged] = useState(false);
  const detail = useQuery({
    queryKey: ['order', orderId],
    queryFn: () => api<OrderDetail>('GET', `/api/orders/${orderId}`),
    enabled: !!orderId,
  });
  const manage = can('MANAGE_OPERATIONS');
  const order = detail.data?.order;
  const loads = useQuery({
    queryKey: ['loads'],
    queryFn: () => api<LoadSummary[]>('GET', '/api/loads'),
    enabled: !!order && manage && canPlan(order.status),
  });
  if (!orderId) return null;

  const close = () => {
    setError('');
    setReason('');
    setLoadId('');
    setHistory(null);
    onClose(changed);
    setChanged(false);
  };
  const run = async (action: () => Promise<unknown>, done: string) => {
    try {
      setError('');
      await action();
      setNotification(done);
      setChanged(true);
      await queryClient.invalidateQueries({ queryKey: ['order', orderId] });
      await queryClient.invalidateQueries({ queryKey: ['orders'] });
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const act = (action: string, done: string) => run(() => api('PUT', `/api/orders/${orderId}/status`, { action, reason: reason.trim() || undefined }), done);
  const openLoads = (loads.data ?? []).filter((l) => order && l.type === 'SHIPPING' && l.warehouseId === order.warehouseId && (l.status === 'SCHEDULED' || l.status === 'PICKING'));

  return (
    <Dialog open maxWidth="md" fullWidth onClose={close}>
      <DialogTitle>
        Order {order?.orderNumber ?? ''} {order && <Chip size="small" color={statusColor(order.status)} label={order.status.replace('_', ' ').toLowerCase()} />}
      </DialogTitle>
      <DialogContent dividers>
        {detail.isLoading && <CircularProgress size={24} />}
        {detail.error && <Alert severity="error">{errorMessage(detail.error)}</Alert>}
        {order && detail.data && (
          <Stack spacing={2}>
            <Typography variant="body2">
              {order.customerName ?? 'No customer'}{order.customerPo ? ` · PO ${order.customerPo}` : ''} · priority {order.priority}
              {order.shipMethod ? ` · ${order.shipMethod}` : ''}{order.carrierName ? ` via ${order.carrierName}` : ''}
              {order.requestedShipDate ? ` · ship by ${formatDateTime(new Date(order.requestedShipDate))}` : ''}
            </Typography>
            {(order.shipToName || order.shipToAddress1) && (
              <Typography variant="body2" color="text.secondary">
                Ship to: {[order.shipToName, order.shipToAddress1, order.shipToCity, order.shipToState, order.shipToPostalCode].filter(Boolean).join(', ')}
              </Typography>
            )}
            {order.deliveryInstructions && <Typography variant="body2" color="text.secondary">Delivery: {order.deliveryInstructions}</Typography>}
            {order.holdReason && <Alert severity="warning">On hold: {order.holdReason}</Alert>}
            <Table size="small">
              <TableHead>
                <TableRow>
                  <TableCell>#</TableCell><TableCell>SKU</TableCell><TableCell>Ordered</TableCell><TableCell>Planned</TableCell>
                  <TableCell>Allocated</TableCell><TableCell>Picked</TableCell><TableCell>Shipped</TableCell><TableCell>Lot rule</TableCell>
                </TableRow>
              </TableHead>
              <TableBody>
                {detail.data.lines.map((l) => (
                  <TableRow key={l.id}>
                    <TableCell>{l.lineNumber}</TableCell>
                    <TableCell>{l.sku} <Typography component="span" variant="caption" color="text.secondary">{l.name}</Typography></TableCell>
                    <TableCell>{l.qtyDisplay ?? l.qtyOrdered}</TableCell>
                    <TableCell>{l.qtyPlanned}</TableCell>
                    <TableCell>{l.qtyAllocated}</TableCell>
                    <TableCell>{l.qtyPicked}</TableCell>
                    <TableCell>{l.qtyShipped}</TableCell>
                    <TableCell>{[l.lotScanCode && `lot ${l.lotScanCode}`, l.minDaysToExpiry != null && `≥ ${l.minDaysToExpiry} days left`].filter(Boolean).join(', ') || '–'}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
            <Typography variant="subtitle2">Loads</Typography>
            {detail.data.loads.length === 0 ? <Typography variant="body2" color="text.secondary">Not planned onto a load yet.</Typography> : (
              <Table size="small">
                <TableBody>
                  {detail.data.loads.map((l) => (
                    <TableRow key={l.loadId}>
                      <TableCell>Load {l.loadId} {l.referenceNumber}</TableCell>
                      <TableCell>{l.status}</TableCell>
                      <TableCell>{formatDateTime(new Date(l.expectedDelivery))}</TableCell>
                      <TableCell>{l.qty}</TableCell>
                      <TableCell>
                        {manage && (l.status === 'SCHEDULED' || l.status === 'PICKING') && (
                          <Button size="small" onClick={() => run(() => api('DELETE', `/api/loads/${l.loadId}/orders/${order.id}`), `Took the order off load ${l.loadId}`)}>
                            Take off load
                          </Button>
                        )}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
            {manage && canPlan(order.status) && order.qtyPlanned < order.qtyOrdered && (
              <Stack direction="row" spacing={1} sx={{ alignItems: "center" }}>
                <TextField select size="small" label="Add to load" sx={{ minWidth: 260 }} value={loadId} onChange={(e) => setLoadId(Number(e.target.value))}>
                  {openLoads.length === 0 && <MenuItem value="" disabled>No open shipping loads</MenuItem>}
                  {openLoads.map((l) => <MenuItem key={l.id} value={l.id}>Load {l.id} {l.referenceNumber} ({l.status.toLowerCase()})</MenuItem>)}
                </TextField>
                <Button disabled={loadId === ''} onClick={() => run(() => api('POST', `/api/loads/${loadId}/orders`, { orderIds: [order.id] }), `Planned onto load ${loadId}`)}>Add</Button>
                <Button onClick={() => run(async () => {
                  const planned = await api<PlannedLoad[]>('POST', '/api/orders/plan', {
                    warehouseId: order.warehouseId, date: new Date().toISOString().slice(0, 10), groupBy: 'carrier', orderIds: [order.id],
                  });
                  if (!planned.length) throw new Error('Nothing left to plan');
                }, 'Planned onto a new load')}>New load</Button>
              </Stack>
            )}
            {history && (
              <Table size="small">
                <TableBody>
                  {history.map((h) => (
                    <TableRow key={h.versionId}>
                      <TableCell>{h.versionAt ? formatDateTime(new Date(h.versionAt)) : ''}</TableCell>
                      <TableCell>{h.status}</TableCell>
                      <TableCell>{h.changedByName ?? 'system'}</TableCell>
                      <TableCell>{h.detail}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
            {error && <Alert severity="error">{error}</Alert>}
          </Stack>
        )}
      </DialogContent>
      <DialogActions>
        {order && !history && <Button onClick={() => api<HistoryEntry[]>('GET', `/api/history/orders/${order.id}`).then(setHistory).catch((e) => setError(errorMessage(e)))}>History</Button>}
        {order && manage && (canHold(order.status) || canCancel(order.status)) && (
          <TextField size="small" label="Reason" value={reason} onChange={(e) => setReason(e.target.value)} />
        )}
        {order && manage && canHold(order.status) && <Button onClick={() => act('HOLD', 'Order held')}>Hold</Button>}
        {order && manage && order.status === 'ON_HOLD' && <Button onClick={() => act('RELEASE', 'Order released')}>Release</Button>}
        {order && manage && canCancel(order.status) && <Button color="error" onClick={() => act('CANCEL', 'Order cancelled')}>Cancel order</Button>}
        <Button onClick={close}>Close</Button>
      </DialogActions>
    </Dialog>
  );
}
