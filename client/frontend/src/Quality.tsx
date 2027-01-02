/** Holds, quarantine and QC (design.md §16.4): the holds list, placing and releasing holds,
 * the QC queue with its inspection form, past inspections, and the QC rules editor. */
import React, { useEffect, useState } from 'react';
import { Box, Button, Checkbox, Chip, FormControlLabel, Paper, Stack, Tab, Tabs, TextField, ToggleButton, ToggleButtonGroup, Typography } from '@mui/material';
import PhotoCameraIcon from '@mui/icons-material/PhotoCamera';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { Hold, HoldDto, QcInspection, QcPending, QcRule } from './api-types';
import {
  DataTable, DateTime, ErrorAlert, FormDialog, NumberField, PageHeader, Section, SelectField, StatusChip, WarehouseSelect,
  humanize, useConfirm, useNotify, type Column,
} from './ui';

export const HOLD_REASONS = ['DAMAGE', 'RECALL', 'CUSTOMER', 'INVESTIGATION', 'TEMPERATURE', 'QC_PENDING', 'QC_FAILED'];
const SCOPES: { value: string; label: string; needs: 'id' | 'sku' | 'code' }[] = [
  { value: 'LOT', label: 'One lot (id)', needs: 'id' },
  { value: 'PALLET', label: 'A pallet (id)', needs: 'id' },
  { value: 'LOCATION', label: 'A storage location (id)', needs: 'id' },
  { value: 'SKU', label: 'Every lot of a SKU', needs: 'sku' },
  { value: 'SKU_LOT_CODE', label: 'A SKU\'s lot code (recall)', needs: 'code' },
];
const words = (s: string) => humanize(s);

/** A lot's hold reasons, as small chips (inventory and lot views). */
export function HoldChips({ holds }: { holds?: string[] | null }) {
  if (!holds?.length) return null;
  return <>{holds.map((h) => <Chip key={h} size="small" color="warning" label={`Hold: ${words(h)}`} sx={{ mr: 0.5 }} />)}</>;
}

/** Places a hold. `preset` fills in what it covers (e.g. a lot from the inventory dialog). */
export function PlaceHoldDialog({ open, preset, onClose, onDone }: { open: boolean; preset?: Partial<HoldDto>; onClose: () => void; onDone?: (h: Hold) => void }) {
  const queryClient = useQueryClient();
  const blank: HoldDto = { scopeType: 'LOT', reason: 'DAMAGE' };
  const [form, setForm] = useState<HoldDto>(blank);
  useEffect(() => { if (open) setForm({ ...blank, ...preset }); }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  const scope = SCOPES.find((s) => s.value === form.scopeType)!;
  const ready = scope.needs === 'id' ? !!form.scopeId : scope.needs === 'sku' ? !!form.sku?.trim() : !!form.sku?.trim() && !!form.lotCode?.trim();

  const save = async () => {
    const h = await api<Hold>('POST', '/api/inventory/holds', form);
    queryClient.invalidateQueries({ queryKey: ['holds'] });
    onDone?.(h);
  };

  return (
    <FormDialog open={open} onClose={onClose} maxWidth="xs" title="Place a hold" submitLabel="Place hold" onSubmit={save} submitDisabled={!ready}>
      <Typography color="text.secondary">Held stock can't be allocated, picked, moved out of quarantine or shipped until the hold is released.</Typography>
      <SelectField label="Covers" value={form.scopeType} disabled={!!preset?.scopeType} size="medium"
        onChange={(v) => v && setForm({ ...form, scopeType: v })} options={SCOPES.map((s) => ({ value: s.value, label: s.label }))} />
      {scope.needs === 'id' && (
        <NumberField label="Id" value={form.scopeId ?? null} disabled={!!preset?.scopeId} onChange={(v) => setForm({ ...form, scopeId: v ?? undefined })} integer min={1} required size="medium" />
      )}
      {scope.needs !== 'id' && <TextField label="SKU" value={form.sku ?? ''} onChange={(e) => setForm({ ...form, sku: e.target.value })} required />}
      {scope.needs === 'code' && <TextField label="Lot code" value={form.lotCode ?? ''} onChange={(e) => setForm({ ...form, lotCode: e.target.value })} required />}
      {scope.needs !== 'id' && (
        <WarehouseSelect value={form.warehouseId || null} onChange={(v) => setForm({ ...form, warehouseId: v ?? undefined })} all="All warehouses" size="medium" />
      )}
      <SelectField label="Reason" value={form.reason} onChange={(v) => v && setForm({ ...form, reason: v })} size="medium"
        options={HOLD_REASONS.map((r) => ({ value: r, label: humanize(r).replace(/^./, (c) => c.toUpperCase()) }))} />
      <TextField label="Note" value={form.note ?? ''} onChange={(e) => setForm({ ...form, note: e.target.value })} multiline />
    </FormDialog>
  );
}

function HoldsTab() {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState('ACTIVE');
  const [placing, setPlacing] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const holds = useQuery({ queryKey: ['holds', status], queryFn: () => api<Hold[]>('GET', `/api/inventory/holds?status=${status}`) });
  const manage = can('MANAGE_QUALITY');

  const release = async (h: Hold) => {
    if (!(await confirm({ title: `Release the hold on ${h.scopeLabel}?`, confirmLabel: 'Release', danger: false,
      body: `${h.units} units in ${h.lots} lots can be allocated, picked and shipped again.` }))) return;
    setError(null);
    try {
      await api('PUT', `/api/inventory/holds/${h.id}/release`, {});
      notify(`Released the hold on ${h.scopeLabel}`);
      queryClient.invalidateQueries({ queryKey: ['holds'] });
    } catch (e) { setError(e); }
  };

  const columns: Column<Hold>[] = [
    { id: 'scopeLabel', header: 'Covers', sortable: true, cell: (h) => `${h.scopeLabel}${h.warehouseId === 0 && h.scopeType.startsWith('SKU') ? ' (all warehouses)' : ''}` },
    { id: 'reason', header: 'Reason', cell: (h) => <StatusChip status={h.status} kind="hold" label={words(h.reason)} /> },
    { id: 'stock', header: 'Stock', cell: (h) => (h.status === 'ACTIVE' ? `${h.units} in ${h.lots} lots` : '—') },
    { id: 'note', header: 'Note', cell: (h) => h.note ?? '' },
    { id: 'placedAt', header: 'Placed', sortable: true, cell: (h) => <><DateTime value={h.placedAt} warehouseId={h.warehouseId} /><br />{h.placedByName}</> },
    { id: 'releasedAt', header: 'Released', hide: status !== 'RELEASED', cell: (h) => <><DateTime value={h.releasedAt} warehouseId={h.warehouseId} /><br />{h.releasedByName}{h.releaseNote ? `: ${h.releaseNote}` : ''}</> },
  ];

  return (
    <Box>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <ToggleButtonGroup exclusive size="small" value={status} aria-label="Which holds" onChange={(_, v) => v && setStatus(v)}>
          <ToggleButton value="ACTIVE">Active</ToggleButton>
          <ToggleButton value="RELEASED">Released</ToggleButton>
        </ToggleButtonGroup>
        <Box sx={{ flexGrow: 1 }} />
        {manage && <Button variant="contained" onClick={() => setPlacing(true)}>Place a hold</Button>}
      </Stack>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <DataTable label="Holds" columns={columns} rows={holds.data} rowKey={(h) => h.id} loading={holds.isPending} error={holds.error}
        onRetry={() => holds.refetch()} empty={status === 'ACTIVE' ? 'No stock is on hold.' : 'No released holds.'}
        actions={manage ? (h) => h.status === 'ACTIVE' && <Button size="small" onClick={() => release(h)}>Release</Button> : undefined} />
      <PlaceHoldDialog open={placing} onClose={() => setPlacing(false)} onDone={(h) => notify(`Placed a hold on ${h.scopeLabel}: ${h.units} units`)} />
    </Box>
  );
}

/** The inspection form for one lot waiting for QC. */
export function InspectDialog({ lot, onClose, onDone }: { lot: QcPending | null; onClose: () => void; onDone?: (i: QcInspection) => void }) {
  const queryClient = useQueryClient();
  const [results, setResults] = useState<Record<string, boolean>>({});
  const [note, setNote] = useState('');
  const [rejectQty, setRejectQty] = useState<number | null>(null);
  const [rejectSerials, setRejectSerials] = useState('');
  const [photo, setPhoto] = useState<File | undefined>();
  useEffect(() => { setResults({}); setNote(''); setRejectQty(null); setRejectSerials(''); setPhoto(undefined); }, [lot?.lotId]);
  const answered = !!lot && lot.checklist.every((c) => results[c] !== undefined);
  const failed = !!lot && lot.checklist.some((c) => results[c] === false);

  const save = async () => {
    if (!lot) return;
    const part = failed && lot.onFail === 'REJECT' && !!rejectQty && rejectQty < lot.qty;
    const serials = rejectSerials.split(/[\s,]+/).filter(Boolean);
    const body = { lotId: lot.lotId, results: lot.checklist.map((item) => ({ item, passed: results[item] })), note: note.trim() || undefined,
      rejectQty: failed && lot.onFail === 'REJECT' && rejectQty ? rejectQty : undefined,
      rejectSerials: part && serials.length ? serials : undefined };
    let inspection = await api<QcInspection>('POST', '/api/qc/inspections', body);
    if (photo) inspection = await api<QcInspection>('PUT', `/api/qc/inspections/${inspection.id}/photo`, photo);
    queryClient.invalidateQueries({ queryKey: ['qc'] });
    queryClient.invalidateQueries({ queryKey: ['holds'] });
    onDone?.(inspection);
  };

  return (
    <FormDialog open={!!lot} onClose={onClose} title={`Inspect ${lot?.sku ?? ''} lot ${lot?.lotScanCode ?? lot?.lotId ?? ''}`}
      submitLabel={failed ? 'Record a fail' : 'Record a pass'} onSubmit={save} submitDisabled={!answered}>
      <Typography color="text.secondary">
        Inspect {lot?.sampleQty} of {lot?.qty}{lot?.ruleName ? ` (rule "${lot.ruleName}")` : ''}. A failure {lot?.onFail === 'REJECT' ? 'removes the stock (QUALITY_REJECT)' : 'keeps the lot on hold'}.
      </Typography>
      {lot?.checklist.map((item) => (
        <Stack key={item} direction="row" spacing={2} sx={{ alignItems: 'center', justifyContent: 'space-between' }}>
          <Typography>{item}</Typography>
          <ToggleButtonGroup exclusive size="small" value={results[item] ?? null} onChange={(_, v) => v !== null && setResults({ ...results, [item]: v })} aria-label={item}>
            <ToggleButton value={true} color="success">Pass</ToggleButton>
            <ToggleButton value={false} color="error">Fail</ToggleButton>
          </ToggleButtonGroup>
        </Stack>
      ))}
      {failed && lot?.onFail === 'REJECT' && (
        <NumberField label={`Units to reject (empty: all ${lot.qty})`} value={rejectQty} onChange={setRejectQty} integer min={1} max={lot.qty} size="medium" />
      )}
      {failed && lot?.onFail === 'REJECT' && !!rejectQty && rejectQty < lot.qty && (
        <TextField label="Serials rejected, if tracked" value={rejectSerials} onChange={(e) => setRejectSerials(e.target.value)} multiline />
      )}
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} multiline />
      <Button component="label" variant="outlined" startIcon={<PhotoCameraIcon />} sx={{ alignSelf: 'flex-start' }}>
        {photo ? photo.name : 'Attach a photo'}
        <input hidden type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => setPhoto(e.target.files?.[0])} />
      </Button>
    </FormDialog>
  );
}

function QcQueueTab() {
  const notify = useNotify();
  const [inspecting, setInspecting] = useState<QcPending | null>(null);
  const queue = useQuery({ queryKey: ['qc', 'pending'], queryFn: () => api<QcPending[]>('GET', '/api/qc/pending') });
  return (
    <Box>
      <DataTable label="QC queue" rows={queue.data} rowKey={(p) => p.holdId} loading={queue.isPending} error={queue.error} onRetry={() => queue.refetch()}
        empty="Nothing is waiting for QC." rowTone={(p) => (p.overdue ? 'danger' : undefined)}
        columns={[
          { id: 'waitingSince', header: 'Waiting since', sortable: true, cell: (p) => (
            <Stack direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
              <DateTime value={p.waitingSince} warehouseId={p.warehouseId} />{p.overdue && <StatusChip status="OVERDUE" tone="danger" label="overdue" />}
            </Stack>
          ) },
          { id: 'sku', header: 'SKU', cell: (p) => `${p.sku} ${p.itemName ?? ''}`.trim() },
          { id: 'lot', header: 'Lot', cell: (p) => p.lotScanCode ?? p.lotId },
          { id: 'palletScanCode', header: 'Pallet' },
          { id: 'storageName', header: 'Where', cell: (p) => p.storageName ?? 'not put away' },
          { id: 'sample', header: 'Sample', cell: (p) => `${p.sampleQty} of ${p.qty}` },
        ]}
        actions={(p) => <Button size="small" variant="contained" onClick={() => setInspecting(p)}>Inspect</Button>} />
      <InspectDialog lot={inspecting} onClose={() => setInspecting(null)}
        onDone={(i) => notify(i.result === 'PASS' ? `${i.sku} passed QC and is released` : `${i.sku} failed QC${i.adjustmentId ? ' and is being removed' : ' and stays on hold'}`)} />
    </Box>
  );
}

function InspectionsTab() {
  const history = useQuery({ queryKey: ['qc', 'inspections'], queryFn: () => api<QcInspection[]>('GET', '/api/qc/inspections') });
  return (
    <DataTable label="Inspections" rows={history.data} rowKey={(i) => i.id} loading={history.isPending} error={history.error} onRetry={() => history.refetch()}
      empty="No inspections yet." pageSize={50}
      columns={[
        { id: 'inspectedAt', header: 'When', sortable: true, cell: (i) => <DateTime value={i.inspectedAt} warehouseId={i.warehouseId} /> },
        { id: 'sku', header: 'SKU', sortable: true },
        { id: 'lot', header: 'Lot', cell: (i) => i.lotScanCode ?? i.lotId },
        { id: 'result', header: 'Result', cell: (i) => <StatusChip status={i.result} /> },
        { id: 'checklist', header: 'Checklist', cell: (i) => `${i.results.map((r) => `${r.passed ? '✓' : '✗'} ${r.item}${r.note ? ` (${r.note})` : ''}`).join('; ')}${i.note ? ` · ${i.note}` : ''}` },
        { id: 'inspectedByName', header: 'By' },
        { id: 'photo', header: 'Photo', cell: (i) => (i.hasPhoto ? <a href={`/api/qc/inspections/${i.id}/photo`} target="_blank" rel="noreferrer">View photo</a> : '') },
      ]} />
  );
}

function RulesTab() {
  const notify = useNotify();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const rules = useQuery({ queryKey: ['qc', 'rules'], queryFn: () => api<QcRule[]>('GET', '/api/qc-rules?all=true') });
  const blank: QcRule = { name: '', scopeType: 'SKU', sampleQty: 1, checklist: [], onFail: 'HOLD', active: true, warehouseId: 0 };
  const [form, setForm] = useState<QcRule>(blank);
  const [checklist, setChecklist] = useState('');
  const [error, setError] = useState<unknown>(null);
  const edit = (r: QcRule) => { setForm(r); setChecklist((r.checklist ?? []).join('\n')); };
  const byPct = form.samplePct != null;

  const save = async () => {
    setError(null);
    try {
      const body = { ...form, checklist: checklist.split('\n').map((c) => c.trim()).filter(Boolean) };
      const saved = await api<QcRule>(form.id ? 'PUT' : 'POST', form.id ? `/api/qc-rules/${form.id}` : '/api/qc-rules', body);
      notify(`Saved QC rule ${saved.name}`);
      edit(blank);
      queryClient.invalidateQueries({ queryKey: ['qc', 'rules'] });
    } catch (e) { setError(e); }
  };

  return (
    <Box>
      <DataTable label="QC rules" rows={rules.data} rowKey={(r) => r.id ?? r.name} loading={rules.isPending} error={rules.error}
        empty="No rules: receipts aren't inspected." onRowClick={can('MANAGE_QUALITY') ? edit : undefined} rowLabel={(r) => `rule ${r.name}`}
        columns={[
          { id: 'name', header: 'Name', sortable: true },
          { id: 'scope', header: 'Applies to', cell: (r) => `${r.scopeType === 'SKU' ? `SKU ${r.sku}` : r.scopeType === 'VENDOR' ? `Vendor ${r.vendorName ?? r.vendorId}` : 'Everything'}${r.warehouseId ? ` (warehouse ${r.warehouseId})` : ''}` },
          { id: 'sample', header: 'Sample', cell: (r) => (r.sampleQty != null ? `${r.sampleQty} units` : `${r.samplePct}%`) },
          { id: 'checklist', header: 'Checklist', cell: (r) => (r.checklist ?? []).join('; ') },
          { id: 'context', header: 'Checks', cell: (r) => (r.context === 'RETURN' ? 'customer returns' : 'receipts') },
          { id: 'onFail', header: 'On fail', cell: (r) => (r.onFail === 'REJECT' ? 'reject the stock' : 'keep on hold') },
          { id: 'active', header: 'Active', cell: (r) => (r.active ? 'yes' : 'no') },
        ]} />
      {can('MANAGE_QUALITY') && (
        <Paper variant="outlined" sx={{ p: 2, mt: 2 }}>
          <Typography variant="subtitle1" component="h2" sx={{ mb: 1 }}>{form.id ? `Edit ${form.name}` : 'New rule'}</Typography>
          <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
          <Stack direction="row" spacing={1} sx={{ mb: 1, flexWrap: 'wrap', rowGap: 1 }}>
            <TextField size="small" label="Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
            <SelectField label="Applies to" value={form.scopeType} onChange={(v) => v && setForm({ ...form, scopeType: v })} minWidth={140}
              options={[{ value: 'SKU', label: 'A SKU' }, { value: 'VENDOR', label: 'A vendor' }, { value: 'ALL', label: 'Everything' }]} />
            {form.scopeType === 'SKU' && <TextField size="small" label="SKU" value={form.sku ?? ''} onChange={(e) => setForm({ ...form, sku: e.target.value })} />}
            {form.scopeType === 'VENDOR' && <NumberField label="Vendor (company id)" value={form.vendorId ?? null} onChange={(vendorId) => setForm({ ...form, vendorId })} integer min={1} />}
            <SelectField label="Sample by" value={byPct ? 'pct' : 'qty'} minWidth={120}
              onChange={(v) => setForm(v === 'pct' ? { ...form, samplePct: 10, sampleQty: null } : { ...form, sampleQty: 1, samplePct: null })}
              options={[{ value: 'qty', label: 'Units' }, { value: 'pct', label: 'Percent' }]} />
            <NumberField label={byPct ? 'Percent' : 'Units'} value={(byPct ? form.samplePct : form.sampleQty) ?? null} integer min={1} max={byPct ? 100 : undefined}
              onChange={(n) => setForm(byPct ? { ...form, samplePct: n } : { ...form, sampleQty: n })} />
            <SelectField label="On fail" value={form.onFail ?? 'HOLD'} onChange={(v) => v && setForm({ ...form, onFail: v })} minWidth={140}
              options={[{ value: 'HOLD', label: 'Keep on hold' }, { value: 'REJECT', label: 'Reject the stock' }]} />
            <SelectField label="Checks" value={form.context ?? 'RECEIPT'} onChange={(v) => v && setForm({ ...form, context: v })} minWidth={140}
              options={[{ value: 'RECEIPT', label: 'Receipts' }, { value: 'RETURN', label: 'Customer returns' }]} />
            <FormControlLabel control={<Checkbox checked={form.active !== false} onChange={(e) => setForm({ ...form, active: e.target.checked })} />} label="Active" />
          </Stack>
          <TextField label="Checklist (one item a line)" value={checklist} onChange={(e) => setChecklist(e.target.value)} multiline minRows={3} fullWidth />
          <Stack direction="row" spacing={1} sx={{ mt: 1 }}>
            <Button variant="contained" disabled={!form.name.trim() || !checklist.trim()} onClick={save}>Save rule</Button>
            {form.id && <Button onClick={() => edit(blank)}>New rule instead</Button>}
          </Stack>
        </Paper>
      )}
    </Box>
  );
}

/** Inventory → Holds & QC. */
export default function QualityPage() {
  const [tab, setTab] = useState('holds');
  return (
    <Page>
      <PageHeader title="Holds & QC">
        <Tabs value={tab} onChange={(_, t) => setTab(t)}>
          <Tab value="holds" label="Holds" />
          <Tab value="qc" label="QC queue" />
          <Tab value="inspections" label="Inspections" />
          <Tab value="rules" label="QC rules" />
        </Tabs>
      </PageHeader>
      <Section>
        {tab === 'holds' && <HoldsTab />}
        {tab === 'qc' && <QcQueueTab />}
        {tab === 'inspections' && <InspectionsTab />}
        {tab === 'rules' && <RulesTab />}
      </Section>
    </Page>
  );
}
