/** Stock adjustments with reason codes (design.md §16.3): adjust a lot, approve or reject
 * large adjustments, edit the reasons, and the adjustments report. */
import React, { useEffect, useState } from 'react';
import { Box, Button, Checkbox, FormControlLabel, Stack, TextField, ToggleButton, ToggleButtonGroup, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import { localeSettings } from './locale';
import { addDays, localToday } from './zonedTime';
import type { Adjustment, AdjustmentReason, AdjustmentReportRow } from './api-types';
import {
  DataTable, DateField, DateTime, ErrorAlert, FormDialog, NumberField, PageHeader, Section, SelectField, StatusChip, WarehouseSelect,
  formatMoney, humanize, useNotify, type Column,
} from './ui';

const useReasons = (all = false) =>
  useQuery({ queryKey: ['adjustment-reasons', all], queryFn: () => api<AdjustmentReason[]>('GET', `/api/adjustment-reasons${all ? '?all=true' : ''}`) });
const signed = (n: number) => (n > 0 ? `+${n}` : String(n));
const money = (v?: number | null) => formatMoney(v);

export type AdjustableLot = { id: number; sku: string; qty: number; scanCode?: string | null };

/** Adjust one lot: add or remove a quantity, with a reason. */
export function AdjustLotDialog({ lot, onClose, onDone }: { lot: AdjustableLot | null; onClose: () => void; onDone?: (a: Adjustment) => void }) {
  const reasons = useReasons();
  const queryClient = useQueryClient();
  const [direction, setDirection] = useState<'OUT' | 'IN'>('OUT');
  const [qty, setQty] = useState<number | null>(null);
  const [reason, setReason] = useState<string | null>(null);
  const [note, setNote] = useState('');
  const [serials, setSerials] = useState('');
  useEffect(() => { setQty(null); setReason(null); setNote(''); setSerials(''); setDirection('OUT'); }, [lot?.id]);
  const choices = (reasons.data ?? []).filter((r) => r.direction === 'BOTH' || r.direction === direction);

  const save = async () => {
    if (!lot || !qty || !reason) return;
    const named = serials.split(/[\s,]+/).filter(Boolean);
    const a = await api<Adjustment>('POST', '/api/inventory/adjustments', { lotId: lot.id, qtyDelta: direction === 'IN' ? qty : -qty, reasonCode: reason, note: note.trim() || undefined,
      serials: named.length ? named : undefined });
    queryClient.invalidateQueries({ queryKey: ['adjustments'] });
    onDone?.(a);
  };

  return (
    <FormDialog open={!!lot} onClose={onClose} maxWidth="xs" title={`Adjust lot ${lot?.scanCode ?? lot?.id ?? ''}`} submitLabel="Adjust"
      onSubmit={save} submitDisabled={!qty || !reason}>
      <Typography color="text.secondary">{lot?.sku}: {lot?.qty} on hand</Typography>
      <ToggleButtonGroup exclusive size="small" value={direction} aria-label="Direction" onChange={(_, v) => { if (v) { setDirection(v); setReason(null); } }}>
        <ToggleButton value="OUT">Remove</ToggleButton>
        <ToggleButton value="IN">Add</ToggleButton>
      </ToggleButtonGroup>
      <NumberField label="Quantity (base units)" value={qty} onChange={setQty} integer min={1} required size="medium" />
      <SelectField label="Reason" value={reason} onChange={setReason} required size="medium"
        options={choices.map((r) => ({ value: r.code, label: `${r.code}: ${r.description}` }))} />
      <TextField label="Serials, if tracked" value={serials} onChange={(e) => setSerials(e.target.value)} multiline
        helperText="One for each unit added or removed. Not needed to remove the whole lot." />
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} multiline />
    </FormDialog>
  );
}

const adjustmentColumns: Column<Adjustment>[] = [
  { id: 'when', header: 'When', cell: (a) => <DateTime value={a.postedAt ?? a.createdAt} />, sortValue: (a) => a.postedAt ?? a.createdAt ?? '' },
  { id: 'sku', header: 'SKU', sortable: true },
  { id: 'lot', header: 'Lot', cell: (a) => a.lotScanCode ?? a.lotId },
  { id: 'storageName', header: 'Location', cell: (a) => a.storageName ?? '—' },
  { id: 'change', header: 'Change', cell: (a) => <><b>{signed(a.qtyDelta)}</b> ({a.qtyBefore} → {a.qtyAfter ?? a.qtyBefore + a.qtyDelta})</> },
  { id: 'value', header: 'Value', numeric: true, cell: (a) => money(a.value) },
  { id: 'reason', header: 'Reason', cell: (a) => `${a.reasonCode}${a.note ? `: ${a.note}` : ''}` },
  { id: 'serials', header: 'Serials', cell: (a) => (a.serials.length > 5 ? `${a.serials.slice(0, 5).join(', ')} and ${a.serials.length - 5} more` : a.serials.join(', ')) },
  { id: 'by', header: 'By', cell: (a) => `${a.requestedByName ?? ''}${a.decidedByName ? ` / ${a.decidedByName}` : ''}` },
  { id: 'status', header: 'Status', cell: (a) => <StatusChip status={a.status} kind="adjustment" /> },
];

/** Adjustments waiting for approval, and the latest ones. */
export default function AdjustmentsPage() {
  const notify = useNotify();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [error, setError] = useState<unknown>(null);
  const pending = useQuery({ queryKey: ['adjustments', 'pending'], queryFn: () => api<Adjustment[]>('GET', '/api/inventory/adjustments?status=PENDING_APPROVAL') });
  const recent = useQuery({ queryKey: ['adjustments', 'all'], queryFn: () => api<Adjustment[]>('GET', '/api/inventory/adjustments') });

  const decide = async (a: Adjustment, approve: boolean) => {
    setError(null);
    try {
      await api('PUT', `/api/inventory/adjustments/${a.id}/${approve ? 'approve' : 'reject'}`, {});
      notify(`${approve ? 'Approved' : 'Rejected'} the ${a.sku} adjustment`);
      queryClient.invalidateQueries({ queryKey: ['adjustments'] });
    } catch (e) { setError(e); }
  };

  return (
    <Page>
      <PageHeader title="Adjustments" />
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <Stack spacing={2}>
        <Section title="Waiting for approval">
          <DataTable label="Adjustments waiting for approval" columns={adjustmentColumns} rows={pending.data} rowKey={(a) => a.id}
            loading={pending.isPending} error={pending.error} onRetry={() => pending.refetch()} empty="Nothing waiting for approval."
            actions={can('APPROVE_ADJUSTMENTS') ? (a) => (
              <Stack direction="row" spacing={1}>
                <Button size="small" variant="contained" onClick={() => decide(a, true)}>Approve</Button>
                <Button size="small" onClick={() => decide(a, false)}>Reject</Button>
              </Stack>
            ) : undefined} />
        </Section>
        <Section title="Latest">
          <DataTable label="Latest adjustments" columns={adjustmentColumns} rowKey={(a) => a.id} pageSize={25}
            rows={recent.data?.filter((a) => a.status !== 'PENDING_APPROVAL').slice(0, 100)}
            loading={recent.isPending} error={recent.error} onRetry={() => recent.refetch()} empty="No adjustments yet." />
        </Section>
      </Stack>
    </Page>
  );
}

/** The reasons editor (Settings). */
export function AdjustmentReasonsEditor() {
  const notify = useNotify();
  const reasons = useReasons(true);
  const queryClient = useQueryClient();
  const blank: AdjustmentReason = { code: '', description: '', direction: 'OUT', requiresApproval: false, active: true };
  const [form, setForm] = useState<AdjustmentReason>(blank);
  const [error, setError] = useState<unknown>(null);

  const save = async (r: AdjustmentReason) => {
    setError(null);
    try {
      await api('PUT', `/api/adjustment-reasons/${encodeURIComponent(r.code.trim())}`, r);
      notify(`Saved reason ${r.code.trim().toUpperCase()}`);
      setForm(blank);
      queryClient.invalidateQueries({ queryKey: ['adjustment-reasons'] });
    } catch (e) { setError(e); }
  };

  return (
    <Section title="Adjustment reasons" subtitle="Pick a reason to edit it, or fill in a new code.">
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      <DataTable label="Adjustment reasons" rows={reasons.data} rowKey={(r) => r.code} loading={reasons.isPending} error={reasons.error}
        onRowClick={setForm} rowLabel={(r) => `reason ${r.code}`} empty="No reasons yet."
        columns={[
          { id: 'code', header: 'Code', sortable: true },
          { id: 'description', header: 'Description' },
          { id: 'direction', header: 'Direction', cell: (r) => humanize(r.direction) },
          { id: 'requiresApproval', header: 'Always needs approval', cell: (r) => (r.requiresApproval ? 'yes' : '') },
          { id: 'active', header: 'Active', cell: (r) => (r.active ? 'yes' : 'retired') },
        ]} />
      <Stack direction="row" spacing={1} sx={{ mt: 2, alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
        <TextField size="small" label="Code" value={form.code} onChange={(e) => setForm({ ...form, code: e.target.value.toUpperCase() })} sx={{ width: 160 }} />
        <TextField size="small" label="Description" value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} sx={{ flexGrow: 1 }} />
        <SelectField label="Direction" value={form.direction} onChange={(v) => v && setForm({ ...form, direction: v })} minWidth={120}
          options={[{ value: 'OUT', label: 'Out' }, { value: 'IN', label: 'In' }, { value: 'BOTH', label: 'Both' }]} />
        <FormControlLabel control={<Checkbox checked={!!form.requiresApproval} onChange={(e) => setForm({ ...form, requiresApproval: e.target.checked })} />} label="Approval" />
        <FormControlLabel control={<Checkbox checked={form.active !== false} onChange={(e) => setForm({ ...form, active: e.target.checked })} />} label="Active" />
        <Button variant="contained" disabled={!form.code.trim() || !form.description.trim()} onClick={() => save(form)}>Save reason</Button>
      </Stack>
    </Section>
  );
}

/** Posted adjustments by reason, SKU and person (Reports). */
export function AdjustmentsReport() {
  const [today] = useState(() => localToday(localeSettings().timeZone));
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [start, setStart] = useState<string | null>(() => addDays(today, -30));
  const [end, setEnd] = useState<string | null>(today);
  const url = `/api/reports/adjustments?warehouseId=${warehouseId ?? 0}&startDate=${start ?? ''}&endDate=${end ?? ''}`;
  const rows = useQuery({ queryKey: ['adjustments', 'report', url], enabled: !!start && !!end, queryFn: () => api<AdjustmentReportRow[]>('GET', url) });
  const total = (rows.data ?? []).reduce((s, r) => s + (r.netValue ?? 0), 0);

  return (
    <Box>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <DateField label="From" value={start} onChange={setStart} max={end ?? undefined} />
        <DateField label="To" value={end} onChange={setEnd} min={start ?? undefined} />
      </Stack>
      <DataTable label="Adjustments by reason" rows={rows.data} rowKey={(r) => `${r.reasonCode}-${r.sku}-${r.userName}`} csvHref={`${url}&format=csv`}
        loading={rows.isFetching && !rows.data} error={rows.error} onRetry={() => rows.refetch()} empty="No adjustments posted in these days."
        columns={[
          { id: 'reasonCode', header: 'Reason', sortable: true },
          { id: 'sku', header: 'SKU', sortable: true },
          { id: 'itemName', header: 'Item' },
          { id: 'userName', header: 'By', sortable: true },
          { id: 'adjustments', header: 'Count', numeric: true },
          { id: 'unitsIn', header: 'In', numeric: true },
          { id: 'unitsOut', header: 'Out', numeric: true },
          { id: 'netUnits', header: 'Net', numeric: true, cell: (r) => signed(r.netUnits) },
          { id: 'netValue', header: 'Net value', numeric: true, cell: (r) => money(r.netValue), sortable: true },
        ]} />
      {(rows.data?.length ?? 0) > 0 && <Typography sx={{ mt: 1, textAlign: 'right' }}>Total net value: <b>{money(total)}</b></Typography>}
    </Box>
  );
}
