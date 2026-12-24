/** Pick faces and replenishment (design.md §16.6): faces with their fill levels, the editor,
 * and Replenish now. REPLENISH tasks show on the Moves page. */
import React, { useEffect, useState } from 'react';
import { Box, Button, Chip, LinearProgress, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { FaceSuggestion, PickFace, PickFaceDto, ReplenishmentRun } from './api-types';
import {
  DataTable, DetailDialog, ErrorAlert, FormDialog, ItemPicker, LocationPicker, NumberField, PageHeader, Section, StatusChip, WarehouseSelect,
  useConfirm, useNotify, type Column, type RowKey,
} from './ui';

/** The face's fill between 0 and max, with min marked. */
export function FillBar({ face }: { face: PickFace }) {
  const pct = Math.max(0, Math.min(100, (face.available / face.maxQty) * 100));
  const low = face.available < face.minQty;
  return (
    <Box sx={{ position: 'relative', minWidth: 120 }}>
      <LinearProgress variant="determinate" value={pct} aria-label={`${face.available} of ${face.maxQty}`} color={low ? 'error' : 'success'} sx={{ height: 10, borderRadius: 1 }} />
      <Box sx={{ position: 'absolute', top: -2, bottom: -2, left: `${(face.minQty / face.maxQty) * 100}%`, borderLeft: '2px solid', borderColor: 'text.primary' }} />
    </Box>
  );
}

type FaceForm = { storageId: number | null; sku: string | null; min: number | null; max: number | null; uom: string; replenishUom: string };
const blankFace: FaceForm = { storageId: null, sku: null, min: null, max: null, uom: '', replenishUom: '' };

function FaceDialog({ open, warehouseId, face, onClose, onDone }: { open: boolean; warehouseId: number; face: PickFace | null; onClose: () => void; onDone: (f: PickFace) => void }) {
  const [form, setForm] = useState<FaceForm>(blankFace);
  useEffect(() => {
    if (!open) return;
    setForm(face ? { storageId: face.storageId, sku: face.sku, min: face.minQty, max: face.maxQty, uom: '', replenishUom: face.replenishUom ?? '' } : blankFace);
  }, [open, face]);
  const ready = !!form.storageId && !!form.sku?.trim() && !!form.max && (form.min ?? 0) <= form.max;
  const save = async () => {
    const body: PickFaceDto = {
      storageId: form.storageId!, sku: form.sku!.trim(), minQty: form.min ?? 0, maxQty: form.max!,
      uom: form.uom.trim() || undefined, replenishUom: form.replenishUom.trim() || undefined,
    };
    onDone(face ? await api<PickFace>('PUT', `/api/pick-faces/${face.id}`, body) : await api<PickFace>('POST', '/api/pick-faces', body));
  };
  const tooLow = form.min !== null && form.max !== null && form.min > form.max ? 'Min is more than max' : undefined;
  return (
    <FormDialog open={open} onClose={onClose} maxWidth="xs" title={face ? `Pick face ${face.storageName}` : 'New pick face'} submitLabel="Save pick face"
      onSubmit={save} submitDisabled={!ready}>
      <LocationPicker warehouseId={warehouseId} value={form.storageId} onChange={(storageId) => setForm({ ...form, storageId })} required size="medium"
        filter={(l) => !['QUARANTINE', 'CROSS_DOCK'].includes(l.spaceType ?? '')} />
      <ItemPicker label="SKU" value={form.sku} onChange={(sku) => setForm({ ...form, sku })} warehouseId={warehouseId} required size="medium" />
      <Stack direction="row" spacing={2}>
        <NumberField label="Min" value={form.min} onChange={(min) => setForm({ ...form, min })} integer min={0} error={tooLow} size="medium" />
        <NumberField label="Max" value={form.max} onChange={(max) => setForm({ ...form, max })} integer min={1} required size="medium" />
        <TextField label="In unit" placeholder="base" value={form.uom} onChange={(e) => setForm({ ...form, uom: e.target.value })} />
      </Stack>
      <TextField label="Refill in whole (unit, e.g. CASE)" value={form.replenishUom} onChange={(e) => setForm({ ...form, replenishUom: e.target.value })} />
    </FormDialog>
  );
}

/** Min and max from demand (design.md §20.1): pick which to apply. */
function SuggestionsDialog({ open, warehouseId, faces, onClose, onDone }: { open: boolean; warehouseId: number; faces: PickFace[]; onClose: () => void; onDone: (n: number) => void }) {
  const [picked, setPicked] = useState<Set<RowKey>>(new Set());
  const [error, setError] = useState('');
  const rows = useQuery({
    queryKey: ['face-suggestions', warehouseId],
    enabled: open && warehouseId > 0,
    queryFn: () => api<FaceSuggestion[]>('GET', `/api/velocity/face-suggestions?warehouseId=${warehouseId}`),
  });
  useEffect(() => {
    if (open && rows.data) setPicked(new Set(rows.data.filter((x) => x.suggestedMin !== x.minQty || x.suggestedMax !== x.maxQty).map((x) => x.faceId)));
  }, [open, rows.data]);
  useEffect(() => { if (open) setError(''); }, [open]);
  const apply = async () => {
    setError('');
    let n = 0;
    try {
      for (const s of (rows.data ?? []).filter((x) => picked.has(x.faceId))) {
        const f = faces.find((x) => x.id === s.faceId);
        await api('PUT', `/api/pick-faces/${s.faceId}`, { storageId: s.storageId, sku: s.sku, minQty: s.suggestedMin, maxQty: s.suggestedMax, replenishUom: f?.replenishUom ?? undefined } as PickFaceDto);
        n += 1;
      }
      onDone(n); onClose();
    } catch (e) { setError(`${n ? `Applied ${n}, then: ` : ''}${errorMessage(e)}`); }
  };
  return (
    <DetailDialog open={open} onClose={onClose} maxWidth="md" title="Min and max from demand" closeLabel="Cancel"
      actions={<Button variant="outlined" disabled={picked.size === 0} onClick={apply}>Apply {picked.size}</Button>}>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
        From each SKU's average daily picks in the ABC window: min covers face_min_days, max face_max_days, no more than fits in the location.
      </Typography>
      <ErrorAlert error={error || null} sx={{ mb: 1 }} />
      <DataTable label="Suggested min and max" rows={rows.data} rowKey={(s) => s.faceId} loading={rows.isPending} error={rows.error} rowLabel={(s) => s.storageName}
        empty="No suggestions: run the ABC analysis, and faces need picks in its window."
        selection={{ selected: picked, onChange: setPicked }}
        columns={[
          { id: 'storageName', header: 'Face' },
          { id: 'sku', header: 'SKU', cell: (s) => <>{s.sku} <Chip size="small" variant="outlined" label={s.abcClass} /></> },
          { id: 'avgDailyUnits', header: 'Per day', numeric: true },
          { id: 'min', header: 'Min now → suggested', numeric: true, cell: (s) => `${s.minQty} → ${s.suggestedMin}` },
          { id: 'max', header: 'Max now → suggested', numeric: true, cell: (s) => (
            <>{s.maxQty} → {s.suggestedMax}{s.capped && <Typography variant="caption" sx={{ display: 'block' }}>capped: {s.fitsUnits} fit</Typography>}</>
          ) },
        ]} />
    </DetailDialog>
  );
}

const faceColumns: Column<PickFace>[] = [
  { id: 'storageName', header: 'Face', sortable: true, cell: (f) => <>{f.storageName} <Typography component="span" variant="caption" color="text.secondary">{f.storageScanCode}</Typography></> },
  { id: 'sku', header: 'SKU', sortable: true, cell: (f) => `${f.sku}${f.itemName ? ` · ${f.itemName}` : ''}` },
  { id: 'fill', header: 'Fill (available / max)', sortValue: (f) => f.available / f.maxQty, sortable: true, cell: (f) => (
    <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}><FillBar face={f} /><span>{f.available} / {f.maxQty}</span></Stack>
  ) },
  { id: 'minQty', header: 'Min', numeric: true },
  { id: 'replenishUom', header: 'Refill unit', cell: (f) => f.replenishUom ?? 'base' },
  { id: 'task', header: 'Replenishment', cell: (f) => (f.taskId ? (
    <Stack direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
      <span>Task {f.taskId}: {f.taskQty}</span>{f.taskStatus && <StatusChip status={f.taskStatus} kind="task" />}
    </Stack>
  ) : f.available < f.minQty ? <StatusChip status="BELOW_MIN" tone="danger" label="below min" /> : '') },
];

/** Inventory → Replenishment. */
export default function ReplenishmentPage() {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [editing, setEditing] = useState<PickFace | null | undefined>(undefined);
  const [error, setError] = useState<unknown>(null);
  const [suggesting, setSuggesting] = useState(false);
  const faces = useQuery({ queryKey: ['pick-faces', warehouseId], enabled: !!warehouseId, queryFn: () => api<PickFace[]>('GET', `/api/pick-faces?warehouseId=${warehouseId}`) });
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['pick-faces'] });
  const manage = can('MANAGE_OPERATIONS');

  const replenish = async () => {
    setError(null);
    try {
      const r = await api<ReplenishmentRun>('POST', '/api/replenishment/run', { warehouseId });
      const none = r.noReserve.map((f) => f.storageName).join(', ');
      notify(`Created ${r.created.length} replenishment task${r.created.length === 1 ? '' : 's'}${none ? `; no reserve for ${none}` : ''}`);
      refresh();
    } catch (e) { setError(e); }
  };
  const retire = async (f: PickFace) => {
    if (!(await confirm({ title: `Retire pick face ${f.storageName}?`, confirmLabel: 'Retire pick face', body: 'The location stays; it is no longer refilled from reserve.' }))) return;
    setError(null);
    try { await api('DELETE', `/api/pick-faces/${f.id}`); notify(`${f.storageName} is no longer a pick face`); refresh(); } catch (e) { setError(e); }
  };

  return (
    <Page>
      <PageHeader title="Replenishment"
        subtitle="Faces below min get a replenishment task from reserve (first to expire first); the tasks are on the Moves page and the handheld's Move tasks."
        actions={manage && (
          <>
            <Button onClick={() => setEditing(null)}>New pick face</Button>
            <Button onClick={() => setSuggesting(true)}>Suggest min/max</Button>
            <Button variant="contained" disabled={!warehouseId} onClick={replenish}>Replenish now</Button>
          </>
        )}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />
      </PageHeader>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <Section>
        <DataTable label="Pick faces" columns={faceColumns} rows={faces.data} rowKey={(f) => f.id} loading={!!warehouseId && faces.isPending}
          error={faces.error} onRetry={() => faces.refetch()} rowTone={(f) => (f.available < f.minQty && !f.taskId ? 'danger' : undefined)}
          empty={{ title: 'No pick faces.', children: manage ? 'Make a location a pick face to keep it filled from reserve.' : undefined }}
          actions={manage ? (f) => <><Button size="small" onClick={() => setEditing(f)}>Edit</Button><Button size="small" color="inherit" onClick={() => retire(f)}>Retire</Button></> : undefined} />
      </Section>
      <FaceDialog open={editing !== undefined} warehouseId={warehouseId ?? 0} face={editing ?? null} onClose={() => setEditing(undefined)}
        onDone={(f) => { notify(`Saved pick face ${f.storageName}`); refresh(); }} />
      <SuggestionsDialog open={suggesting} warehouseId={warehouseId ?? 0} faces={faces.data ?? []} onClose={() => setSuggesting(false)}
        onDone={(n) => { notify(`Updated ${n} pick face${n === 1 ? '' : 's'}`); refresh(); }} />
    </Page>
  );
}
