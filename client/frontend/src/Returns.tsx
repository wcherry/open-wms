/** Returns (design.md §18.1, §18.2): RMAs and their receipts, returns that came without one,
 * and the disposition queue. */
import React, { useEffect, useState } from 'react';
import { Box, Button, Checkbox, FormControlLabel, IconButton, Stack, Tab, Tabs, TextField, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type {
  ArrivalResult, DispositionResult, ReceiptResult, ReturnArrival, ReturnPending, ReturnReason, ReturnableLine, Rma,
} from './api-types';
import {
  DataTable, DateTime, DetailDialog, ErrorAlert, FormDialog, ItemPicker, KeyValueList, NumberField, PageHeader, PaperSheet, Progress, Section, SelectField,
  StatusChip, WarehouseSelect, humanize, useConfirm, useNotify, type Column,
} from './ui';

export const CONDITIONS = ['SEALED', 'OPENED', 'DAMAGED'];
export const DISPOSITIONS = ['RESTOCK', 'QUARANTINE', 'REFURBISH', 'RETURN_TO_VENDOR', 'DISPOSE'];

function useReasons(enabled: boolean) {
  return useQuery({ queryKey: ['return-reasons'], enabled, queryFn: () => api<ReturnReason[]>('GET', '/api/return-reasons'), staleTime: 60_000 });
}

// ------------------------------------------------------------------------------ create

type FreeLine = { sku: string | null; qty: number | null; reason: string | null };

/** Authorizes a return: against an order's shipped lines (`orderId`), or SKUs of a warehouse. */
export function CreateRmaDialog({ open, orderId, warehouseId, onClose, onDone }: {
  open: boolean; orderId?: number; warehouseId?: number; onClose: () => void; onDone: (r: Rma) => void;
}) {
  const reasons = useReasons(open);
  const returnable = useQuery({
    queryKey: ['returnable', orderId], enabled: open && !!orderId,
    queryFn: () => api<ReturnableLine[]>('GET', `/api/orders/${orderId}/returnable`),
  });
  const [qty, setQty] = useState<Record<number, number | null>>({});
  const [why, setWhy] = useState<Record<number, string | null>>({});
  const [free, setFree] = useState<FreeLine[]>([]);
  const [warehouse, setWarehouse] = useState<number | null>(warehouseId ?? null);
  const [reference, setReference] = useState('');
  const [note, setNote] = useState('');
  useEffect(() => {
    if (open) { setQty({}); setWhy({}); setFree(orderId ? [] : [{ sku: null, qty: null, reason: null }]); setReference(''); setNote(''); setWarehouse(warehouseId ?? null); }
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  const reasonOptions = (reasons.data ?? []).filter((r) => r.active).map((r) => ({ value: r.code, label: r.description }));
  const orderLines = (returnable.data ?? []).filter((l) => (qty[l.orderLineId] ?? 0) > 0);
  const freeLines = free.filter((l) => l.sku?.trim() && (l.qty ?? 0) > 0 && l.reason);
  const ready = !!warehouse && (orderLines.length + freeLines.length) > 0 && orderLines.every((l) => why[l.orderLineId]);

  const save = async () => {
    const lines = [
      ...orderLines.map((l) => ({ orderLineId: l.orderLineId, qty: qty[l.orderLineId]!, returnReason: why[l.orderLineId]! })),
      ...freeLines.map((l) => ({ sku: l.sku!.trim(), qty: l.qty!, returnReason: l.reason! })),
    ];
    onDone(await api<Rma>('POST', '/api/rmas', {
      warehouseId: warehouse!, orderId, customerReference: reference.trim() || undefined, note: note.trim() || undefined, lines,
    }));
  };

  return (
    <FormDialog open={open} onClose={onClose} title="Authorize a return" submitLabel="Create RMA" onSubmit={save} submitDisabled={!ready} maxWidth="md">
      {!warehouseId && <WarehouseSelect value={warehouse} onChange={setWarehouse} required size="medium" />}
      {orderId && (
        <DataTable label="Shipped lines" rows={returnable.data} rowKey={(l) => l.orderLineId} loading={returnable.isPending} error={returnable.error}
          empty="Nothing of this order has shipped yet."
          columns={[
            { id: 'sku', header: 'SKU', cell: (l) => l.sku },
            { id: 'shipped', header: 'Shipped', numeric: true, cell: (l) => l.qtyShipped },
            { id: 'returnable', header: 'Can return', numeric: true, cell: (l) => l.qtyReturnable },
            { id: 'qty', header: 'Return', cell: (l) => (
              <NumberField label={`Return of ${l.sku}`} value={qty[l.orderLineId] ?? null} integer min={0} max={l.qtyReturnable}
                onChange={(v) => setQty({ ...qty, [l.orderLineId]: v })} disabled={l.qtyReturnable <= 0} />
            ) },
            { id: 'reason', header: 'Reason', cell: (l) => (
              <SelectField label={`Reason for ${l.sku}`} value={why[l.orderLineId] ?? null} options={reasonOptions}
                onChange={(v) => setWhy({ ...why, [l.orderLineId]: v })} disabled={l.qtyReturnable <= 0} />
            ) },
          ]} />
      )}
      {free.map((l, i) => (
        <Stack key={i} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <ItemPicker label={`SKU, line ${i + 1}`} value={l.sku} onChange={(sku) => setFree(free.map((x, j) => (j === i ? { ...x, sku } : x)))} warehouseId={warehouse ?? undefined} fullWidth />
          <NumberField label="Quantity" value={l.qty} integer min={1} onChange={(q) => setFree(free.map((x, j) => (j === i ? { ...x, qty: q } : x)))} />
          <SelectField label="Reason" value={l.reason} options={reasonOptions} onChange={(r) => setFree(free.map((x, j) => (j === i ? { ...x, reason: r } : x)))} />
          <IconButton aria-label={`Remove line ${i + 1}`} onClick={() => setFree(free.filter((_, j) => j !== i))}><DeleteIcon /></IconButton>
        </Stack>
      ))}
      {!orderId && <Button sx={{ alignSelf: 'flex-start' }} onClick={() => setFree([...free, { sku: null, qty: null, reason: null }])}>Add a line</Button>}
      <TextField label="Customer reference" value={reference} onChange={(e) => setReference(e.target.value)} />
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} />
    </FormDialog>
  );
}

// ------------------------------------------------------------------------------ receive

/** Receives units against an RMA into a returns location. */
export function ReceiveDialog({ rma, onClose, onDone }: { rma: Rma | null; onClose: () => void; onDone: (r: ReceiptResult) => void }) {
  const [qty, setQty] = useState<Record<number, number | null>>({});
  const [condition, setCondition] = useState<Record<number, string | null>>({});
  const [lotCode, setLotCode] = useState<Record<number, string>>({});
  const [location, setLocation] = useState('');
  useEffect(() => { if (rma) { setQty({}); setCondition({}); setLotCode({}); setLocation(''); } }, [rma]);
  const lines = (rma?.lines ?? []).filter((l) => (qty[l.id] ?? 0) > 0);
  const ready = lines.length > 0 && lines.every((l) => condition[l.id]);
  const save = async () => {
    onDone(await api<ReceiptResult>('POST', `/api/rmas/${rma!.id}/receipts`, {
      lines: lines.map((l) => ({
        rmaLineId: l.id, qty: qty[l.id]!, condition: condition[l.id]!, lotCode: lotCode[l.id]?.trim() || undefined,
        toStorageScanCode: location.trim() || undefined,
      })),
    }));
  };
  return (
    <FormDialog open={!!rma} onClose={onClose} title={`Receive ${rma?.rmaNumber ?? ''}`} submitLabel="Receive" onSubmit={save} submitDisabled={!ready} maxWidth="md">
      <Typography color="text.secondary">Each line comes in as its own lot, held until someone decides what happens to it.</Typography>
      {rma?.lines.map((l) => (
        <Stack key={l.id} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <Typography sx={{ minWidth: 180, pt: 1 }}>{l.sku}: {l.qtyReceived} of {l.qtyAuthorized} in</Typography>
          <NumberField label={`Quantity of ${l.sku}`} value={qty[l.id] ?? null} integer min={0} onChange={(v) => setQty({ ...qty, [l.id]: v })} />
          <SelectField label="Condition" value={condition[l.id] ?? null} options={CONDITIONS} onChange={(v) => setCondition({ ...condition, [l.id]: v })} />
          <TextField size="small" label="Lot code" value={lotCode[l.id] ?? ''} onChange={(e) => setLotCode({ ...lotCode, [l.id]: e.target.value })} />
        </Stack>
      ))}
      <TextField label="Returns location (scan)" value={location} onChange={(e) => setLocation(e.target.value)} helperText="Leave empty to keep it on its pallet at the dock" />
    </FormDialog>
  );
}

// ------------------------------------------------------------------------------ detail

/** One RMA: lines, receipts, and what can be done with it. */
export function RmaDetailDialog({ id, onClose }: { id: number | null; onClose: () => void }) {
  const { can } = useAuth();
  const notify = useNotify();
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const rma = useQuery({ queryKey: ['rma', id], enabled: !!id, queryFn: () => api<Rma>('GET', `/api/rmas/${id}`) });
  const [receiving, setReceiving] = useState<Rma | null>(null);
  const [loadId, setLoadId] = useState<number | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [label, setLabel] = useState(false);
  const r = rma.data;
  const manage = can('MANAGE_RETURNS');
  const refresh = () => { queryClient.invalidateQueries({ queryKey: ['rma', id] }); queryClient.invalidateQueries({ queryKey: ['rmas'] }); };
  const status = async (to: string) => {
    if (to === 'CANCELLED' && !(await confirm({ title: `Cancel ${r!.rmaNumber}?`, confirmLabel: 'Cancel RMA', cancelLabel: 'Keep RMA', body: 'Nothing more can be received on it.' }))) return;
    setError(null);
    try { await api('PUT', `/api/rmas/${id}/status`, { status: to }); notify(`${r!.rmaNumber} is ${humanize(to)}`); refresh(); } catch (e) { setError(e); }
  };
  const attach = async () => {
    setError(null);
    try { await api('PUT', `/api/rmas/${id}/load`, { loadId }); notify(`${r!.rmaNumber} is on load ${loadId}`); refresh(); } catch (e) { setError(e); }
  };
  const receivable = !!r && ['OPEN', 'PARTIALLY_RECEIVED'].includes(r.status);
  return (
    <DetailDialog open={!!id} onClose={onClose} maxWidth="md" title={r ? `${r.rmaNumber} · ${r.customerName ?? 'no customer'}` : 'RMA'}
      status={r && <StatusChip status={r.status} />}
      actions={r && (
        <>
          <Button onClick={() => setLabel(true)}>Label</Button>
          {receivable && can('FLOOR_WORK') && <Button variant="contained" onClick={() => setReceiving(r)}>Receive</Button>}
          {manage && ['OPEN', 'PARTIALLY_RECEIVED', 'RECEIVED'].includes(r.status) && <Button onClick={() => status('CLOSED')}>Close</Button>}
        </>
      )}
      destructive={r && manage && r.status === 'OPEN' && r.qtyReceived === 0 && <Button color="error" onClick={() => status('CANCELLED')}>Cancel RMA</Button>}>
      <ErrorAlert error={error ?? rma.error} onClose={() => setError(null)} />
      {r && (
        <>
          <KeyValueList items={[
            { label: 'Order', value: r.orderNumber ?? '—' }, { label: 'Type', value: humanize(r.rmaType) },
            { label: 'Customer reference', value: r.customerReference ?? '—' }, { label: 'Expires', value: r.expiresAt ? <DateTime value={r.expiresAt} warehouseId={r.warehouseId} /> : '—' },
            { label: 'Received', value: <Progress done={r.qtyReceived} total={r.qtyAuthorized} of="units" /> },
            { label: 'Decided', value: <Progress done={r.qtyDecided} total={r.qtyReceived} of="units" /> },
            { label: 'Load', value: r.loadId ? `#${r.loadId}` : '—' },
            ...(r.unauthorized ? [{ label: 'Made at the dock', value: 'Yes, without an RMA (exception 22)' }] : []),
          ]} />
          <DataTable label="Lines" rows={r.lines} rowKey={(l) => l.id} empty="No lines."
            columns={[
              { id: 'n', header: '#', numeric: true, cell: (l) => l.lineNumber }, { id: 'sku', header: 'SKU', cell: (l) => l.sku },
              { id: 'reason', header: 'Reason', cell: (l) => humanize(l.returnReason) },
              { id: 'qty', header: 'Received / authorized', cell: (l) => `${l.qtyReceived} / ${l.qtyAuthorized}` },
            ]} />
          <DataTable label="Receipts" rows={r.receipts} rowKey={(x) => x.id} empty="Nothing received yet."
            columns={[
              { id: 'sku', header: 'SKU', cell: (x) => x.sku }, { id: 'qty', header: 'Qty', numeric: true, cell: (x) => x.qty },
              { id: 'condition', header: 'Condition', cell: (x) => <StatusChip status={x.condition} /> },
              { id: 'lot', header: 'Lot', cell: (x) => `${x.lotCode ?? '—'}${x.originalLotId ? '' : ' (origin unknown)'}` },
              { id: 'where', header: 'Where', cell: (x) => x.storageName ?? x.palletScanCode ?? '—' },
              { id: 'pending', header: 'Waiting', numeric: true, cell: (x) => x.qtyPending },
              { id: 'at', header: 'Received', cell: (x) => <DateTime value={x.receivedAt} warehouseId={r.warehouseId} /> },
            ]} />
          {manage && receivable && !r.loadId && (
            <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
              <NumberField label="Receiving load id" value={loadId} integer min={1} onChange={setLoadId} />
              <Button disabled={!loadId} onClick={attach}>Attach to receiving load</Button>
            </Stack>
          )}
        </>
      )}
      {r && (
        <DetailDialog open={label} onClose={() => setLabel(false)} maxWidth="xs" title={`Label for ${r.rmaNumber}`}
          actions={<Button variant="contained" onClick={() => window.print()}>Print</Button>}>
          <PaperSheet className="print-area" sx={{ p: 3, textAlign: 'center' }}>
            <Typography variant="overline">Return authorization</Typography>
            <Box sx={{ fontFamily: 'monospace', fontSize: 36, fontWeight: 700, letterSpacing: 2 }}>{r.rmaNumber}</Box>
            <Typography>{r.customerName ?? ''}{r.orderNumber ? ` · order ${r.orderNumber}` : ''}</Typography>
            <Typography variant="body2">Put this label on the outside of the parcel.</Typography>
          </PaperSheet>
        </DetailDialog>
      )}
      <ReceiveDialog rma={receiving} onClose={() => setReceiving(null)}
        onDone={(res) => { notify(`Received on ${res.rma.rmaNumber}: ${res.receiptIds.length} lots wait for a disposition`); refresh(); queryClient.invalidateQueries({ queryKey: ['returns-pending'] }); }} />
    </DetailDialog>
  );
}

// ------------------------------------------------------------------------------ disposition

type Part = { qty: number | null; disposition: string | null; gradedSku: string | null; holdReason: string | null };

/** Decides what happens to a returned lot, split across parts. */
export function DispositionDialog({ lot, onClose, onDone }: { lot: ReturnPending | null; onClose: () => void; onDone: (r: DispositionResult) => void }) {
  const [parts, setParts] = useState<Part[]>([]);
  const [answers, setAnswers] = useState<Record<string, boolean>>({});
  const [note, setNote] = useState('');
  useEffect(() => {
    if (lot) { setParts([{ qty: lot.qty, disposition: null, gradedSku: null, holdReason: null }]); setAnswers({}); setNote(''); }
  }, [lot]);
  const total = parts.reduce((s, p) => s + (p.qty ?? 0), 0);
  const options = DISPOSITIONS.filter((d) => d !== 'RESTOCK' || lot?.canRestock);
  const ready = !!lot && parts.length > 0 && parts.every((p) => (p.qty ?? 0) > 0 && p.disposition) && total <= lot.qty;
  const set = (i: number, patch: Partial<Part>) => setParts(parts.map((p, j) => (j === i ? { ...p, ...patch } : p)));
  const save = async () => {
    onDone(await api<DispositionResult>('POST', '/api/returns/dispositions', {
      lotId: lot!.lotId, note: note.trim() || undefined,
      checklist: lot!.checklist.map((item) => ({ item, passed: answers[item] ?? false })),
      lines: parts.map((p) => ({ qty: p.qty!, disposition: p.disposition!, gradedSku: p.gradedSku ?? undefined, holdReason: p.holdReason ?? undefined })),
    }));
  };
  return (
    <FormDialog open={!!lot} onClose={onClose} title={`Decide ${lot?.qty ?? ''} ${lot?.sku ?? ''} from ${lot?.rmaNumber ?? ''}`} submitLabel="Record disposition"
      onSubmit={save} submitDisabled={!ready} maxWidth="md" error={total > (lot?.qty ?? 0) ? `The parts add up to ${total}, more than ${lot?.qty}` : undefined}>
      <Typography color="text.secondary">
        {humanize(lot?.returnReason ?? '')}, {humanize(lot?.condition ?? '').toLowerCase()}{lot?.customerName ? `, from ${lot.customerName}` : ''}.
        {!lot?.canRestock && ' Recalled stock is never restocked.'}
      </Typography>
      {!!lot?.checklist.length && (
        <Stack>
          <Typography variant="subtitle2" component="h3">{lot.ruleName}</Typography>
          {lot.checklist.map((c) => (
            <FormControlLabel key={c} label={c} control={<Checkbox checked={answers[c] ?? false} onChange={(e) => setAnswers({ ...answers, [c]: e.target.checked })} />} />
          ))}
        </Stack>
      )}
      {parts.map((p, i) => (
        <Stack key={i} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <NumberField label={`Quantity, part ${i + 1}`} value={p.qty} integer min={1} max={lot?.qty} onChange={(qty) => set(i, { qty })} />
          <SelectField label="Disposition" value={p.disposition} options={options} onChange={(disposition) => set(i, { disposition })} />
          {p.disposition === 'RESTOCK' && !!lot?.gradedSkus.length && (
            <SelectField label="Restock as" value={p.gradedSku} none="The same SKU" options={lot.gradedSkus} onChange={(gradedSku) => set(i, { gradedSku })} />
          )}
          {p.disposition === 'QUARANTINE' && (
            <SelectField label="Hold for" value={p.holdReason} options={['DAMAGE', 'INVESTIGATION']} onChange={(holdReason) => set(i, { holdReason })} />
          )}
          {parts.length > 1 && <IconButton aria-label={`Remove part ${i + 1}`} onClick={() => setParts(parts.filter((_, j) => j !== i))}><DeleteIcon /></IconButton>}
        </Stack>
      ))}
      <Button sx={{ alignSelf: 'flex-start' }} onClick={() => setParts([...parts, { qty: null, disposition: null, gradedSku: null, holdReason: null }])}>Split off a part</Button>
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} />
    </FormDialog>
  );
}

// ------------------------------------------------------------------------------ tabs

const rmaColumns: Column<Rma>[] = [
  { id: 'rmaNumber', header: 'RMA', sortable: true, cell: (r) => r.rmaNumber },
  { id: 'customer', header: 'Customer', cell: (r) => r.customerName ?? '—' },
  { id: 'order', header: 'Order', cell: (r) => r.orderNumber ?? '—' },
  { id: 'type', header: 'Type', cell: (r) => (r.rmaType === 'RECALL' ? <StatusChip status="RECALL" tone="danger" /> : humanize(r.rmaType)) },
  { id: 'received', header: 'Received', cell: (r) => <Progress done={r.qtyReceived} total={r.qtyAuthorized} of="units" /> },
  { id: 'status', header: 'Status', cell: (r) => <StatusChip status={r.status} /> },
];

function RmasTab() {
  const { can } = useAuth();
  const notify = useNotify();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState<string | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [creating, setCreating] = useState(false);
  const rmas = useQuery({ queryKey: ['rmas', status], queryFn: () => api<Rma[]>('GET', `/api/rmas${status ? `?status=${status}` : ''}`) });
  return (
    <>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <SelectField label="Status" value={status} none="Any" onChange={setStatus}
          options={['OPEN', 'PARTIALLY_RECEIVED', 'RECEIVED', 'CLOSED', 'CANCELLED', 'EXPIRED']} />
        {can('MANAGE_RETURNS') && <Button variant="contained" onClick={() => setCreating(true)}>Create RMA</Button>}
      </Stack>
      <DataTable label="RMAs" columns={rmaColumns} rows={rmas.data} rowKey={(r) => r.id} loading={rmas.isPending} error={rmas.error} onRetry={() => rmas.refetch()}
        onRowClick={(r) => setOpen(r.id)} rowLabel={(r) => `Open ${r.rmaNumber}`}
        empty={{ title: 'No RMAs.', children: 'Authorize a return from an order, or here.' }} />
      <RmaDetailDialog id={open} onClose={() => setOpen(null)} />
      <CreateRmaDialog open={creating} onClose={() => setCreating(false)}
        onDone={(r) => { notify(`Authorized ${r.rmaNumber}`); queryClient.invalidateQueries({ queryKey: ['rmas'] }); setOpen(r.id); }} />
    </>
  );
}

function PendingTab() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const { can } = useAuth();
  const [deciding, setDeciding] = useState<ReturnPending | null>(null);
  const pending = useQuery({ queryKey: ['returns-pending'], queryFn: () => api<ReturnPending[]>('GET', '/api/returns/pending') });
  return (
    <>
      <DataTable label="Waiting for a disposition" rows={pending.data} rowKey={(p) => p.lotId} loading={pending.isPending} error={pending.error}
        onRetry={() => pending.refetch()} rowTone={(p) => (p.overdue ? 'danger' : undefined)}
        empty={{ title: 'Nothing waiting.', children: 'Returned units wait here until someone decides what happens to them.' }}
        columns={[
          { id: 'rma', header: 'RMA', cell: (p) => p.rmaNumber },
          { id: 'sku', header: 'SKU', cell: (p) => `${p.sku}${p.itemName ? ` · ${p.itemName}` : ''}` },
          { id: 'qty', header: 'Qty', numeric: true, cell: (p) => p.qty },
          { id: 'reason', header: 'Reason', cell: (p) => humanize(p.returnReason) },
          { id: 'condition', header: 'Condition', cell: (p) => <StatusChip status={p.condition} /> },
          { id: 'where', header: 'Where', cell: (p) => p.storageName ?? p.palletScanCode ?? '—' },
          { id: 'since', header: 'Received', cell: (p) => (
            <Stack direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
              <DateTime value={p.receivedAt} warehouseId={p.warehouseId} />{p.overdue && <StatusChip status="LATE" tone="danger" label="overdue" />}
            </Stack>
          ) },
        ]}
        actions={can('FLOOR_WORK') || can('MANAGE_RETURNS') ? (p) => <Button size="small" onClick={() => setDeciding(p)}>Decide</Button> : undefined} />
      <DispositionDialog lot={deciding} onClose={() => setDeciding(null)}
        onDone={(r) => {
          notify(`Recorded ${r.dispositions.length} dispositions${r.rmaClosed ? '; the RMA is closed' : ''}`);
          queryClient.invalidateQueries({ queryKey: ['returns-pending'] }); queryClient.invalidateQueries({ queryKey: ['rmas'] });
        }} />
    </>
  );
}

function ArrivalsTab() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(false);
  const [form, setForm] = useState({ warehouseId: null as number | null, orderNumber: '', note: '', decision: 'REFUSE' });
  const arrivals = useQuery({ queryKey: ['return-arrivals'], queryFn: () => api<ReturnArrival[]>('GET', '/api/returns/arrivals') });
  const save = async () => {
    const r = await api<ArrivalResult>('POST', '/api/returns/arrivals', { ...form, orderNumber: form.orderNumber.trim() || undefined, decision: 'REFUSE' });
    notify(`Recorded the refused return (arrival ${r.arrival.id})`);
    queryClient.invalidateQueries({ queryKey: ['return-arrivals'] });
  };
  return (
    <>
      <Stack direction="row" spacing={2} sx={{ mb: 2 }}>
        <Button variant="outlined" onClick={() => { setForm({ warehouseId: null, orderNumber: '', note: '', decision: 'REFUSE' }); setOpen(true); }}>Record a refused return</Button>
      </Stack>
      <DataTable label="Returns without an RMA" rows={arrivals.data} rowKey={(a) => a.id} loading={arrivals.isPending} error={arrivals.error}
        empty="Every return so far came with an RMA."
        columns={[
          { id: 'at', header: 'When', cell: (a) => <DateTime value={a.recordedAt} warehouseId={a.warehouseId} /> },
          { id: 'customer', header: 'Customer', cell: (a) => a.customerName ?? a.orderNumber ?? '—' },
          { id: 'decision', header: 'Decision', cell: (a) => <StatusChip status={a.decision} /> },
          { id: 'rma', header: 'RMA', cell: (a) => a.rmaNumber ?? '—' },
          { id: 'note', header: 'Note', cell: (a) => a.note ?? '' },
          { id: 'by', header: 'By', cell: (a) => a.recordedByName ?? '—' },
        ]} />
      <FormDialog open={open} onClose={() => setOpen(false)} title="A return without an RMA" submitLabel="Refuse it" onSubmit={save}
        submitDisabled={!form.warehouseId || !form.note.trim()}>
        <Typography color="text.secondary">To take it in instead, authorize an RMA now (Create RMA) and receive it.</Typography>
        <WarehouseSelect value={form.warehouseId} onChange={(warehouseId) => setForm({ ...form, warehouseId })} required size="medium" />
        <TextField label="Order number on the parcel" value={form.orderNumber} onChange={(e) => setForm({ ...form, orderNumber: e.target.value })} />
        <TextField label="What arrived" required value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} />
      </FormDialog>
    </>
  );
}

/** Orders → Returns. */
export default function ReturnsPage() {
  const [tab, setTab] = useState('rmas');
  return (
    <Page>
      <PageHeader title="Returns" subtitle="Customers send stock back on an RMA; it waits on hold until it is restocked, quarantined, refurbished, sent to the vendor or scrapped.">
        <Tabs value={tab} onChange={(_, t) => setTab(t)}>
          <Tab value="rmas" label="RMAs" />
          <Tab value="pending" label="Disposition queue" />
          <Tab value="arrivals" label="Without an RMA" />
        </Tabs>
      </PageHeader>
      <Section>
        {tab === 'rmas' && <RmasTab />}
        {tab === 'pending' && <PendingTab />}
        {tab === 'arrivals' && <ArrivalsTab />}
      </Section>
    </Page>
  );
}
