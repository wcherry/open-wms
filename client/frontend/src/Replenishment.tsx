/** Pick faces and replenishment (design.md §16.6): faces with their fill levels, the editor,
 * and Replenish now. REPLENISH tasks show on the Moves page. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, LinearProgress, MenuItem, Paper, Stack, Table, TableBody,
  TableCell, TableHead, TableRow, TextField, Typography, Checkbox,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage, fetchAll } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { FaceSuggestion, PickFace, PickFaceDto, ReplenishmentRun } from './api-types';
import type { BaseProps, Storage, Warehouse } from './schema';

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

function FaceDialog({ open, warehouseId, face, onClose, onDone }: { open: boolean; warehouseId: number; face: PickFace | null; onClose: () => void; onDone: (f: PickFace) => void }) {
  const [form, setForm] = useState({ storageId: 0, sku: '', min: '', max: '', uom: '', replenishUom: '' });
  const [locations, setLocations] = useState<Storage[]>([]);
  const [error, setError] = useState('');
  useEffect(() => {
    if (!open) return;
    setError('');
    setForm(face ? { storageId: face.storageId, sku: face.sku, min: String(face.minQty), max: String(face.maxQty), uom: '', replenishUom: face.replenishUom ?? '' }
      : { storageId: 0, sku: '', min: '', max: '', uom: '', replenishUom: '' });
    if (warehouseId) fetchAll(`/api/warehouses/${warehouseId}/storage`).then((l: Storage[]) => setLocations(l.filter((s) => !['QUARANTINE', 'CROSS_DOCK'].includes(s.spaceType ?? ''))));
  }, [open, face, warehouseId]);
  const ready = form.storageId > 0 && form.sku.trim() && Number(form.max) > 0 && Number(form.min) <= Number(form.max);
  const save = async () => {
    setError('');
    const body: PickFaceDto = {
      storageId: form.storageId, sku: form.sku.trim(), minQty: Number(form.min || 0), maxQty: Number(form.max),
      uom: form.uom.trim() || undefined, replenishUom: form.replenishUom.trim() || undefined,
    };
    try {
      onDone(face ? await api<PickFace>('PUT', `/api/pick-faces/${face.id}`, body) : await api<PickFace>('POST', '/api/pick-faces', body));
      onClose();
    } catch (e) { setError(errorMessage(e)); }
  };
  const num = (k: 'min' | 'max') => (e: React.ChangeEvent<HTMLInputElement>) => setForm({ ...form, [k]: e.target.value.replace(/\D/g, '') });
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>{face ? `Pick face ${face.storageName}` : 'New pick face'}</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2} sx={{ mt: 1 }}>
          <TextField select label="Location" value={form.storageId || ''} onChange={(e) => setForm({ ...form, storageId: Number(e.target.value) })}>
            {locations.map((l) => <MenuItem key={l.id} value={l.id}>{l.name} ({l.scanCode})</MenuItem>)}
          </TextField>
          <TextField label="SKU" value={form.sku} onChange={(e) => setForm({ ...form, sku: e.target.value })} />
          <Stack direction="row" spacing={2}>
            <TextField label="Min" value={form.min} onChange={num('min')} />
            <TextField label="Max" value={form.max} onChange={num('max')} />
            <TextField label="In unit" placeholder="base" value={form.uom} onChange={(e) => setForm({ ...form, uom: e.target.value })} />
          </Stack>
          <TextField label="Refill in whole (unit, e.g. CASE)" value={form.replenishUom} onChange={(e) => setForm({ ...form, replenishUom: e.target.value })} />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!ready} onClick={save}>Save</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Min and max from demand (design.md §20.1): pick which to apply. */
function SuggestionsDialog({ open, warehouseId, faces, onClose, onDone }: { open: boolean; warehouseId: number; faces: PickFace[]; onClose: () => void; onDone: (n: number) => void }) {
  const [rows, setRows] = useState<FaceSuggestion[] | null>(null);
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [error, setError] = useState('');
  useEffect(() => {
    if (!open) return;
    setRows(null); setError('');
    api<FaceSuggestion[]>('GET', `/api/velocity/face-suggestions?warehouseId=${warehouseId}`)
      .then((s) => { setRows(s); setPicked(new Set(s.filter((x) => x.suggestedMin !== x.minQty || x.suggestedMax !== x.maxQty).map((x) => x.faceId))); })
      .catch((e) => setError(errorMessage(e)));
  }, [open, warehouseId]);
  const apply = async () => {
    setError('');
    let n = 0;
    try {
      for (const s of (rows ?? []).filter((x) => picked.has(x.faceId))) {
        const f = faces.find((x) => x.id === s.faceId);
        await api('PUT', `/api/pick-faces/${s.faceId}`, { storageId: s.storageId, sku: s.sku, minQty: s.suggestedMin, maxQty: s.suggestedMax, replenishUom: f?.replenishUom ?? undefined } as PickFaceDto);
        n += 1;
      }
      onDone(n); onClose();
    } catch (e) { setError(`${n ? `Applied ${n}, then: ` : ''}${errorMessage(e)}`); }
  };
  return (
    <Dialog open={open} onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle>Min and max from demand</DialogTitle>
      <DialogContent>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          From each SKU's average daily picks in the ABC window: min covers face_min_days, max face_max_days, no more than fits in the location.
        </Typography>
        {error && <Alert severity="error" sx={{ mb: 1 }}>{error}</Alert>}
        {rows && rows.length === 0 && <Typography>No suggestions: run the ABC analysis, and faces need picks in its window.</Typography>}
        {rows && rows.length > 0 && (
          <Table size="small">
            <TableHead><TableRow><TableCell padding="checkbox" /><TableCell>Face</TableCell><TableCell>SKU</TableCell><TableCell align="right">Per day</TableCell>
              <TableCell align="right">Min now → suggested</TableCell><TableCell align="right">Max now → suggested</TableCell></TableRow></TableHead>
            <TableBody>
              {rows.map((s) => (
                <TableRow key={s.faceId}>
                  <TableCell padding="checkbox"><Checkbox checked={picked.has(s.faceId)} slotProps={{ input: { 'aria-label': `Apply ${s.storageName}` } }}
                    onChange={() => { const p = new Set(picked); if (p.has(s.faceId)) p.delete(s.faceId); else p.add(s.faceId); setPicked(p); }} /></TableCell>
                  <TableCell>{s.storageName}</TableCell>
                  <TableCell>{s.sku} <Chip size="small" label={s.abcClass} /></TableCell>
                  <TableCell align="right">{s.avgDailyUnits}</TableCell>
                  <TableCell align="right">{s.minQty} → {s.suggestedMin}</TableCell>
                  <TableCell align="right">{s.maxQty} → {s.suggestedMax}{s.capped && <Typography variant="caption" sx={{ display: "block" }}>capped: {s.fitsUnits} fit</Typography>}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={picked.size === 0} onClick={apply}>Apply {picked.size}</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Inventory → Replenishment. */
export default function ReplenishmentPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [editing, setEditing] = useState<PickFace | null | undefined>(undefined);
  const [error, setError] = useState('');
  const [suggesting, setSuggesting] = useState(false);
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  useEffect(() => { if (!warehouseId && warehouses.data?.length) setWarehouseId(warehouses.data[0].id); }, [warehouses.data, warehouseId]);
  const faces = useQuery({ queryKey: ['pick-faces', warehouseId], enabled: warehouseId > 0, queryFn: () => api<PickFace[]>('GET', `/api/pick-faces?warehouseId=${warehouseId}`) });
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['pick-faces'] });
  const manage = can('MANAGE_OPERATIONS');

  const replenish = async () => {
    setError('');
    try {
      const r = await api<ReplenishmentRun>('POST', '/api/replenishment/run', { warehouseId });
      const none = r.noReserve.map((f) => f.storageName).join(', ');
      setNotification(`Created ${r.created.length} replenishment task${r.created.length === 1 ? '' : 's'}${none ? `; no reserve for ${none}` : ''}`);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const retire = async (f: PickFace) => {
    setError('');
    try { await api('DELETE', `/api/pick-faces/${f.id}`); setNotification(`${f.storageName} is no longer a pick face`); refresh(); } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Page>
      <PanelBar title="Replenishment">
        <TextField select size="small" label="Warehouse" value={warehouseId || ''} onChange={(e) => setWarehouseId(Number(e.target.value))} sx={{ minWidth: 180 }}>
          {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
        </TextField>
        {manage && <Button onClick={() => setEditing(null)}>New pick face</Button>}
        {manage && <Button onClick={() => setSuggesting(true)}>Suggest min/max</Button>}
        {manage && <Button variant="contained" onClick={replenish}>Replenish now</Button>}
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        <Typography color="text.secondary" sx={{ mb: 2 }}>
          Faces below min get a replenishment task from reserve (first to expire first); the tasks are on the Moves page and the handheld's Move tasks.
        </Typography>
        {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
        <Table size="small">
          <TableHead>
            <TableRow><TableCell>Face</TableCell><TableCell>SKU</TableCell><TableCell>Fill (available / max)</TableCell><TableCell>Min</TableCell>
              <TableCell>Refill unit</TableCell><TableCell>Replenishment</TableCell><TableCell /></TableRow>
          </TableHead>
          <TableBody>
            {(faces.data ?? []).length === 0 && <TableRow><TableCell colSpan={7}>No pick faces.</TableCell></TableRow>}
            {(faces.data ?? []).map((f) => (
              <TableRow key={f.id}>
                <TableCell>{f.storageName} <Typography component="span" variant="caption" color="text.secondary">{f.storageScanCode}</Typography></TableCell>
                <TableCell>{f.sku}{f.itemName ? ` · ${f.itemName}` : ''}</TableCell>
                <TableCell><Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}><FillBar face={f} /><span>{f.available} / {f.maxQty}</span></Stack></TableCell>
                <TableCell>{f.minQty}</TableCell>
                <TableCell>{f.replenishUom ?? 'base'}</TableCell>
                <TableCell>{f.taskId ? <Chip size="small" color="info" label={`task ${f.taskId}: ${f.taskQty} ${f.taskStatus?.toLowerCase()}`} /> : f.available < f.minQty ? <Chip size="small" color="error" label="below min" /> : ''}</TableCell>
                <TableCell>{manage && <><Button size="small" onClick={() => setEditing(f)}>Edit</Button><Button size="small" color="inherit" onClick={() => retire(f)}>Retire</Button></>}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Paper>
      <FaceDialog open={editing !== undefined} warehouseId={warehouseId} face={editing ?? null} onClose={() => setEditing(undefined)}
        onDone={(f) => { setNotification(`Saved pick face ${f.storageName}`); refresh(); }} />
      <SuggestionsDialog open={suggesting} warehouseId={warehouseId} faces={faces.data ?? []} onClose={() => setSuggesting(false)}
        onDone={(n) => { setNotification(`Updated ${n} pick face${n === 1 ? '' : 's'}`); refresh(); }} />
    </Page>
  );
}
