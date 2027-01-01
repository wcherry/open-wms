/** Recalls (design.md §18.4): drafts with a live preview, activation (holds everywhere at once),
 * the trace, the customer checklist and closing. */
import React, { useEffect, useState } from 'react';
import { Alert, Button, Checkbox, FormControlLabel, IconButton, Stack, Tab, Tabs, TextField, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { Recall, RecallCustomer, RecallDto, RecallScope, Trace } from './api-types';
import {
  DataTable, DateField, DateTime, DetailDialog, ErrorAlert, FormDialog, ItemPicker, KeyValueList, PageHeader, Progress, Section, SelectField,
  StatusChip, WarehouseSelect, formatMoney, humanize, useConfirm, useNotify, type Column,
} from './ui';

const SOURCES = ['VENDOR', 'REGULATOR', 'INTERNAL'];
const SEVERITIES = ['CLASS_I', 'CLASS_II', 'CLASS_III', 'WITHDRAWAL'];
const OUTCOMES = ['QUARANTINE', 'RETURN_TO_VENDOR', 'DISPOSE'];
const SCOPE_TYPES = [
  { value: 'LOT_CODES', label: 'Lot codes' }, { value: 'BEST_BY', label: 'Best-by dates' },
  { value: 'RECEIVED', label: 'Received dates' }, { value: 'SERIALS', label: 'Serial numbers' },
];

type ScopeForm = { scopeType: string; values: string; dateFrom: string | null; dateTo: string | null };
const blankScope = (): ScopeForm => ({ scopeType: 'LOT_CODES', values: '', dateFrom: null, dateTo: null });

function toScope(s: ScopeForm): RecallScope {
  const list = s.values.split(/[\n,]/).map((v) => v.trim()).filter(Boolean);
  return ['LOT_CODES', 'SERIALS'].includes(s.scopeType)
    ? { id: 0, scopeType: s.scopeType, values: list }
    : { id: 0, scopeType: s.scopeType, values: [], dateFrom: s.dateFrom ?? undefined, dateTo: s.dateTo ?? undefined };
}

function scopeLabel(s: RecallScope) {
  return ['LOT_CODES', 'SERIALS'].includes(s.scopeType)
    ? `${s.scopeType === 'SERIALS' ? 'Serials' : 'Lots'} ${(s.values ?? []).join(', ')}`
    : `${s.scopeType === 'BEST_BY' ? 'Best by' : 'Received'} ${s.dateFrom} to ${s.dateTo}`;
}

/** A trace: counts, then what is where. */
export function TraceView({ trace }: { trace: Trace }) {
  const [tab, setTab] = useState('onHand');
  const p = trace.progress;
  return (
    <>
      <KeyValueList columns={3} items={[
        { label: 'Received under it', value: p.affected }, { label: 'On hand', value: p.onHand }, { label: 'In transit', value: p.inTransit },
        { label: 'Shipped', value: p.shipped }, { label: 'Recovered', value: p.recovered }, { label: 'With customers', value: p.withCustomers },
        { label: 'Sent to vendor', value: p.sentToVendor }, { label: 'Disposed', value: p.disposed },
      ]} />
      <Tabs value={tab} onChange={(_, t) => setTab(t)}>
        <Tab value="onHand" label={`On hand (${trace.onHand.length})`} />
        <Tab value="transit" label={`In transit (${trace.inTransit.length})`} />
        <Tab value="kits" label={`In kits (${trace.kits.length})`} />
        <Tab value="shipped" label={`Shipped (${trace.shipped.length})`} />
        <Tab value="handled" label={`Handled (${trace.handled.length})`} />
      </Tabs>
      {tab !== 'shipped' && tab !== 'handled' && (
        <DataTable label="Lots" rowKey={(l) => l.lotId} empty="None."
          rows={tab === 'onHand' ? trace.onHand : tab === 'transit' ? trace.inTransit : trace.kits}
          columns={[
            { id: 'wh', header: 'Warehouse', cell: (l) => l.warehouse ?? '—' }, { id: 'where', header: 'Where', cell: (l) => l.storageName ?? l.palletScanCode ?? '—' },
            { id: 'lot', header: 'Lot', cell: (l) => l.lotCode ?? `#${l.lotId}` }, { id: 'sku', header: 'SKU', cell: (l) => l.sku },
            { id: 'qty', header: 'Qty', numeric: true, cell: (l) => l.qty }, { id: 'value', header: 'Value', numeric: true, cell: (l) => (l.value == null ? '—' : formatMoney(l.value)) },
            { id: 'held', header: 'Held', cell: (l) => (l.held ? <StatusChip status="RECALL" tone="danger" label="held" /> : 'no') },
          ]} />
      )}
      {tab === 'shipped' && (
        <DataTable label="Shipped" rows={trace.shipped} rowKey={(s) => `${s.loadId}-${s.lotId}-${s.orderLineId}`} empty="Nothing shipped."
          columns={[
            { id: 'customer', header: 'Customer', cell: (s) => s.customerName ?? '—' }, { id: 'order', header: 'Order', cell: (s) => s.orderNumber ?? '—' },
            { id: 'load', header: 'Load', cell: (s) => `#${s.loadId}` }, { id: 'date', header: 'Shipped', cell: (s) => (s.shipDate ? <DateTime value={s.shipDate} /> : '—') },
            { id: 'lot', header: 'Lot', cell: (s) => s.lotCode ?? `#${s.lotId}` }, { id: 'qty', header: 'Qty', numeric: true, cell: (s) => s.qty },
            { id: 'serials', header: 'Serials', cell: (s) => s.serials.join(', ') },
          ]} />
      )}
      {tab === 'handled' && (
        <DataTable label="Handled" rows={trace.handled} rowKey={(h) => `${h.kind}-${h.lotId}-${h.reference}`} empty="Nothing handled yet."
          columns={[
            { id: 'kind', header: 'What', cell: (h) => humanize(h.kind) }, { id: 'ref', header: 'Reference', cell: (h) => h.reference ?? '—' },
            { id: 'lot', header: 'Lot', cell: (h) => h.lotCode ?? `#${h.lotId}` }, { id: 'qty', header: 'Qty', numeric: true, cell: (h) => h.qty },
            { id: 'at', header: 'When', cell: (h) => (h.at ? <DateTime value={h.at} /> : '—') },
          ]} />
      )}
    </>
  );
}

/** A draft recall: what it covers, with a preview of what it would hold. */
export function RecallEditor({ open, recall, onClose, onDone }: { open: boolean; recall?: Recall | null; onClose: () => void; onDone: (r: Recall) => void }) {
  const [sku, setSku] = useState<string | null>(null);
  const [warehouse, setWarehouse] = useState<number | null>(null);
  const [source, setSource] = useState<string | null>('VENDOR');
  const [severity, setSeverity] = useState<string | null>('CLASS_II');
  const [outcome, setOutcome] = useState<string | null>('QUARANTINE');
  const [reason, setReason] = useState('');
  const [reference, setReference] = useState('');
  const [scopes, setScopes] = useState<ScopeForm[]>([blankScope()]);
  const [preview, setPreview] = useState<Trace | null>(null);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => {
    if (!open) return;
    setSku(recall?.sku ?? null); setWarehouse(recall?.warehouseId || null); setSource(recall?.source ?? 'VENDOR'); setSeverity(recall?.severity ?? 'CLASS_II');
    setOutcome(recall?.disposition ?? 'QUARANTINE'); setReason(recall?.reason ?? ''); setReference(recall?.externalRef ?? '');
    setScopes(recall?.scopes.length ? recall.scopes.map((s) => ({ scopeType: s.scopeType, values: (s.values ?? []).join('\n'), dateFrom: s.dateFrom ?? null, dateTo: s.dateTo ?? null })) : [blankScope()]);
    setPreview(null); setError(null);
  }, [open, recall]);
  const dto = (): RecallDto => ({
    sku: sku ?? '', warehouseId: warehouse ?? 0, source: source ?? 'VENDOR', severity: severity ?? 'CLASS_II', disposition: outcome ?? undefined,
    reason: reason.trim(), externalRef: reference.trim() || undefined, scopes: scopes.map(toScope),
  });
  const ready = !!sku?.trim() && !!reason.trim() && scopes.length > 0;
  const runPreview = async () => {
    setError(null);
    try { setPreview(await api<Trace>('POST', '/api/recalls/preview', dto())); } catch (e) { setError(e); }
  };
  const save = async () => {
    onDone(recall ? await api<Recall>('PUT', `/api/recalls/${recall.id}`, dto()) : await api<Recall>('POST', '/api/recalls', dto()));
  };
  const set = (i: number, patch: Partial<ScopeForm>) => setScopes(scopes.map((s, j) => (j === i ? { ...s, ...patch } : s)));
  return (
    <FormDialog open={open} onClose={onClose} title={recall ? `Edit ${recall.recallNumber}` : 'New recall'} submitLabel="Save draft" onSubmit={save}
      submitDisabled={!ready} maxWidth="md" error={error}>
      <Stack direction="row" spacing={2}>
        <ItemPicker label="SKU" value={sku} onChange={setSku} required fullWidth />
        <WarehouseSelect value={warehouse} onChange={setWarehouse} all="Every warehouse" size="medium" fullWidth />
      </Stack>
      <Stack direction="row" spacing={2}>
        <SelectField label="Source" value={source} onChange={setSource} options={SOURCES} size="medium" fullWidth />
        <SelectField label="Severity" value={severity} onChange={setSeverity} options={SEVERITIES} size="medium" fullWidth />
        <SelectField label="Stock becomes" value={outcome} onChange={setOutcome} options={OUTCOMES} size="medium" fullWidth />
      </Stack>
      <TextField label="Reason" required value={reason} onChange={(e) => setReason(e.target.value)} />
      <TextField label="Supplier or regulator reference" value={reference} onChange={(e) => setReference(e.target.value)} />
      <Typography variant="subtitle2" component="h3">What it covers</Typography>
      {scopes.map((s, i) => (
        <Stack key={i} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <SelectField label={`Scope ${i + 1}`} value={s.scopeType} options={SCOPE_TYPES} onChange={(v) => v && set(i, { scopeType: v })} />
          {['LOT_CODES', 'SERIALS'].includes(s.scopeType)
            ? <TextField size="small" label={s.scopeType === 'SERIALS' ? 'Serials (one a line)' : 'Lot codes (one a line)'} multiline minRows={2} fullWidth
                value={s.values} onChange={(e) => set(i, { values: e.target.value })} />
            : (
              <>
                <DateField label="From" value={s.dateFrom} onChange={(d) => set(i, { dateFrom: d })} />
                <DateField label="To" value={s.dateTo} onChange={(d) => set(i, { dateTo: d })} />
              </>
            )}
          {scopes.length > 1 && <IconButton aria-label={`Remove scope ${i + 1}`} onClick={() => setScopes(scopes.filter((_, j) => j !== i))}><DeleteIcon /></IconButton>}
        </Stack>
      ))}
      <Stack direction="row" spacing={1}>
        <Button onClick={() => setScopes([...scopes, blankScope()])}>Add a scope</Button>
        <Button variant="outlined" disabled={!ready} onClick={runPreview}>Preview</Button>
      </Stack>
      {preview && <TraceView trace={preview} />}
    </FormDialog>
  );
}

function CustomersTable({ recall, onChanged }: { recall: Recall; onChanged: () => void }) {
  const notify = useNotify();
  const { can } = useAuth();
  const [error, setError] = useState<unknown>(null);
  const update = async (c: RecallCustomer, body: object) => {
    setError(null);
    try { await api('PUT', `/api/recalls/${recall.id}/customers/${c.id}`, body); notify(`Updated ${c.customerName ?? 'the customer'}`); onChanged(); } catch (e) { setError(e); }
  };
  const open = ['ACTIVE', 'RECOVERING'].includes(recall.status) && can('MANAGE_QUALITY');
  return (
    <>
      <ErrorAlert error={error} onClose={() => setError(null)} />
      <DataTable label="Customers" rows={recall.customers} rowKey={(c) => c.id} empty="No customer received this stock."
        columns={[
          { id: 'customer', header: 'Customer', cell: (c) => c.customerName ?? '—' }, { id: 'order', header: 'Order', cell: (c) => c.orderNumber ?? '—' },
          { id: 'recovered', header: 'Recovered', cell: (c) => <Progress done={c.qtyRecovered} total={c.qtyShipped} of="units" /> },
          { id: 'rma', header: 'RMA', cell: (c) => c.rmaNumber ?? '—' }, { id: 'status', header: 'Status', cell: (c) => <StatusChip status={c.status} /> },
        ]}
        actions={open ? (c) => (
          <>
            {c.status === 'TO_NOTIFY' && <Button size="small" onClick={() => update(c, { notified: true })}>Notified</Button>}
            {!['RECOVERED', 'WRITTEN_OFF'].includes(c.status) && (
              <Button size="small" color="warning" onClick={() => update(c, { writtenOff: true, note: 'Written off: will not come back' })}>Write off</Button>
            )}
          </>
        ) : undefined} />
    </>
  );
}

function RecallDialog({ id, onClose, onEdit }: { id: number | null; onClose: () => void; onEdit: (r: Recall) => void }) {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const recall = useQuery({ queryKey: ['recall', id], enabled: !!id, queryFn: () => api<Recall>('GET', `/api/recalls/${id}`) });
  const trace = useQuery({ queryKey: ['recall-trace', id], enabled: !!id, queryFn: () => api<Trace>('GET', `/api/recalls/${id}/trace`) });
  const [force, setForce] = useState(false);
  const [note, setNote] = useState('');
  const [error, setError] = useState<unknown>(null);
  const r = recall.data;
  const refresh = () => { ['recall', 'recall-trace', 'recalls'].forEach((k) => queryClient.invalidateQueries({ queryKey: [k] })); };
  const status = async (to: string) => {
    if (to === 'ACTIVE' && !(await confirm({ title: `Activate ${r!.recallNumber}?`, confirmLabel: 'Activate recall', cancelLabel: 'Not yet',
      body: 'Every matching lot is held at once, in every warehouse it covers, and the affected warehouses are notified.' }))) return;
    setError(null);
    try {
      await api('PUT', `/api/recalls/${id}/status`, { status: to, force, note: note.trim() || undefined });
      notify(`${r!.recallNumber} is ${humanize(to === 'ACTIVE' ? 'activated' : 'closed')}`);
      refresh();
    } catch (e) { setError(e); }
  };
  const manage = can('MANAGE_QUALITY');
  return (
    <DetailDialog open={!!id} onClose={onClose} maxWidth="lg" title={r ? `${r.recallNumber} · ${r.sku}` : 'Recall'} status={r && <StatusChip status={r.status} />}
      actions={r && manage && (
        <>
          {r.status === 'DRAFT' && <Button onClick={() => onEdit(r)}>Edit</Button>}
          {r.status === 'DRAFT' && <Button variant="contained" color="error" onClick={() => status('ACTIVE')}>Activate</Button>}
          {['ACTIVE', 'RECOVERING'].includes(r.status) && <Button href={`/api/recalls/${r.id}/trace?format=csv`}>Trace CSV</Button>}
          {['ACTIVE', 'RECOVERING'].includes(r.status) && <Button variant="contained" onClick={() => status('CLOSED')}>Close</Button>}
        </>
      )}>
      <ErrorAlert error={error ?? recall.error} onClose={() => setError(null)} />
      {r && (
        <>
          <KeyValueList items={[
            { label: 'Reason', value: r.reason }, { label: 'Severity', value: humanize(r.severity) }, { label: 'Source', value: humanize(r.source) },
            { label: 'Stock becomes', value: humanize(r.disposition) }, { label: 'Covers', value: r.scopes.map(scopeLabel).join('; ') },
            { label: 'Warehouse', value: r.warehouseId ? `#${r.warehouseId}` : 'Every warehouse' },
            { label: 'Activated', value: r.openedAt ? <DateTime value={r.openedAt} warehouseId={r.warehouseId} /> : '—' }, { label: 'Reference', value: r.externalRef ?? '—' },
          ]} />
          {trace.data && <TraceView trace={trace.data} />}
          {r.status !== 'DRAFT' && <CustomersTable recall={r} onChanged={refresh} />}
          {manage && ['ACTIVE', 'RECOVERING'].includes(r.status) && (
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
              <FormControlLabel label="Close with customers still open" control={<Checkbox checked={force} onChange={(e) => setForce(e.target.checked)} />} />
              <TextField size="small" label="Closing note" value={note} onChange={(e) => setNote(e.target.value)} fullWidth />
            </Stack>
          )}
        </>
      )}
    </DetailDialog>
  );
}

const columns: Column<Recall>[] = [
  { id: 'recallNumber', header: 'Recall', sortable: true, cell: (r) => r.recallNumber },
  { id: 'sku', header: 'SKU', cell: (r) => `${r.sku}${r.itemName ? ` · ${r.itemName}` : ''}` },
  { id: 'severity', header: 'Severity', cell: (r) => humanize(r.severity) },
  { id: 'progress', header: 'Recovered', cell: (r) => (r.progress ? <Progress done={r.progress.recovered} total={r.progress.shipped} of="units" /> : '—') },
  { id: 'onHand', header: 'On hand', numeric: true, cell: (r) => r.progress?.onHand ?? 0 },
  { id: 'status', header: 'Status', cell: (r) => <StatusChip status={r.status} tone={['ACTIVE', 'RECOVERING'].includes(r.status) ? 'danger' : undefined} /> },
];

/** A banner while recalls are in force (item and lot views, the dashboard). */
export function RecallBanner({ lotId }: { lotId?: number }) {
  const recalls = useQuery({
    queryKey: ['recalls-in-force', lotId ?? 0],
    queryFn: () => (lotId ? api<Recall[]>('GET', `/api/lots/${lotId}/recalls`) : api<Recall[]>('GET', '/api/recalls').then((all) => all.filter((r) => ['ACTIVE', 'RECOVERING'].includes(r.status)))),
    staleTime: 60_000,
  });
  const list = recalls.data ?? [];
  if (!list.length) return null;
  return (
    <Alert severity="error" sx={{ mb: 2 }}>
      Recall in force: {list.map((r) => `${r.recallNumber} (${r.sku}, ${humanize(r.severity)})`).join('; ')}. Take recalled stock to quarantine.
    </Alert>
  );
}

/** Inventory → Recalls. */
export default function RecallsPage() {
  const notify = useNotify();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState<{ recall: Recall | null } | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const recalls = useQuery({ queryKey: ['recalls'], queryFn: () => api<Recall[]>('GET', '/api/recalls') });
  return (
    <Page>
      <PageHeader title="Recalls" subtitle="Stop recalled stock everywhere at once, find all of it, and follow its recovery to closure."
        actions={can('MANAGE_QUALITY') && <Button variant="contained" onClick={() => setEditing({ recall: null })}>New recall</Button>} />
      <Section>
        <DataTable label="Recalls" columns={columns} rows={recalls.data} rowKey={(r) => r.id} loading={recalls.isPending} error={recalls.error}
          onRetry={() => recalls.refetch()} onRowClick={(r) => setOpen(r.id)} rowLabel={(r) => `Open ${r.recallNumber}`}
          empty={{ title: 'No recalls.', children: 'A recall holds every lot it names, wherever it is.' }} />
      </Section>
      <RecallEditor open={!!editing} recall={editing?.recall} onClose={() => setEditing(null)}
        onDone={(r) => { notify(`Saved ${r.recallNumber}`); queryClient.invalidateQueries({ queryKey: ['recalls'] }); queryClient.invalidateQueries({ queryKey: ['recall', r.id] }); setOpen(r.id); }} />
      <RecallDialog id={open} onClose={() => setOpen(null)} onEdit={(r) => setEditing({ recall: r })} />
    </Page>
  );
}
