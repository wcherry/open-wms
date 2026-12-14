/** Holds, quarantine and QC (design.md §16.4): the holds list, placing and releasing holds,
 * the QC queue with its inspection form, past inspections, and the QC rules editor. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Checkbox, Chip, Dialog, DialogActions, DialogContent, DialogTitle, FormControlLabel, MenuItem, Paper, Stack, Tab, Table,
  TableBody, TableCell, TableHead, TableRow, Tabs, TextField, ToggleButton, ToggleButtonGroup, Typography,
} from '@mui/material';
import PhotoCameraIcon from '@mui/icons-material/PhotoCamera';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { Hold, HoldDto, QcInspection, QcPending, QcRule } from './api-types';
import type { BaseProps } from './schema';

export const HOLD_REASONS = ['DAMAGE', 'RECALL', 'CUSTOMER', 'INVESTIGATION', 'TEMPERATURE', 'QC_PENDING', 'QC_FAILED'];
const SCOPES: { value: string; label: string; needs: 'id' | 'sku' | 'code' }[] = [
  { value: 'LOT', label: 'One lot (id)', needs: 'id' },
  { value: 'PALLET', label: 'A pallet (id)', needs: 'id' },
  { value: 'LOCATION', label: 'A storage location (id)', needs: 'id' },
  { value: 'SKU', label: 'Every lot of a SKU', needs: 'sku' },
  { value: 'SKU_LOT_CODE', label: 'A SKU\'s lot code (recall)', needs: 'code' },
];
const when = (d?: string | null) => (d ? new Date(d).toLocaleString() : '–');
const words = (s: string) => s.replace(/_/g, ' ').toLowerCase();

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
  const [error, setError] = useState('');
  useEffect(() => { if (open) { setForm({ ...blank, ...preset }); setError(''); } }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  const scope = SCOPES.find((s) => s.value === form.scopeType)!;
  const ready = scope.needs === 'id' ? !!form.scopeId : scope.needs === 'sku' ? !!form.sku?.trim() : !!form.sku?.trim() && !!form.lotCode?.trim();

  const save = async () => {
    setError('');
    try {
      const h = await api<Hold>('POST', '/api/inventory/holds', form);
      queryClient.invalidateQueries({ queryKey: ['holds'] });
      onDone?.(h);
      onClose();
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Place a hold</DialogTitle>
      <DialogContent>
        <Typography color="text.secondary" sx={{ mb: 2 }}>Held stock can't be allocated, picked, moved out of quarantine or shipped until the hold is released.</Typography>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2}>
          <TextField select label="Covers" value={form.scopeType} disabled={!!preset?.scopeType} onChange={(e) => setForm({ ...form, scopeType: e.target.value })}>
            {SCOPES.map((s) => <MenuItem key={s.value} value={s.value}>{s.label}</MenuItem>)}
          </TextField>
          {scope.needs === 'id' && (
            <TextField label="Id" value={form.scopeId ?? ''} disabled={!!preset?.scopeId} onChange={(e) => setForm({ ...form, scopeId: Number(e.target.value.replace(/\D/g, '')) || undefined })} />
          )}
          {scope.needs !== 'id' && <TextField label="SKU" value={form.sku ?? ''} onChange={(e) => setForm({ ...form, sku: e.target.value })} />}
          {scope.needs === 'code' && <TextField label="Lot code" value={form.lotCode ?? ''} onChange={(e) => setForm({ ...form, lotCode: e.target.value })} />}
          {scope.needs !== 'id' && (
            <TextField label="Warehouse id (empty: all warehouses)" value={form.warehouseId || ''} onChange={(e) => setForm({ ...form, warehouseId: Number(e.target.value.replace(/\D/g, '')) || undefined })} />
          )}
          <TextField select label="Reason" value={form.reason} onChange={(e) => setForm({ ...form, reason: e.target.value })}>
            {HOLD_REASONS.map((r) => <MenuItem key={r} value={r}>{words(r)}</MenuItem>)}
          </TextField>
          <TextField label="Note" value={form.note ?? ''} onChange={(e) => setForm({ ...form, note: e.target.value })} multiline />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" color="warning" disabled={!ready} onClick={save}>Place hold</Button>
      </DialogActions>
    </Dialog>
  );
}

function HoldsTab({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState('ACTIVE');
  const [placing, setPlacing] = useState(false);
  const [error, setError] = useState('');
  const holds = useQuery({ queryKey: ['holds', status], queryFn: () => api<Hold[]>('GET', `/api/inventory/holds?status=${status}`) });

  const release = async (h: Hold) => {
    setError('');
    try {
      await api('PUT', `/api/inventory/holds/${h.id}/release`, {});
      setNotification(`Released the hold on ${h.scopeLabel}`);
      queryClient.invalidateQueries({ queryKey: ['holds'] });
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Box>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <ToggleButtonGroup exclusive size="small" value={status} onChange={(_, v) => v && setStatus(v)}>
          <ToggleButton value="ACTIVE">Active</ToggleButton>
          <ToggleButton value="RELEASED">Released</ToggleButton>
        </ToggleButtonGroup>
        {can('MANAGE_QUALITY') && <Button variant="contained" color="warning" onClick={() => setPlacing(true)}>Place a hold</Button>}
      </Stack>
      {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>Covers</TableCell><TableCell>Reason</TableCell><TableCell>Stock</TableCell><TableCell>Note</TableCell><TableCell>Placed</TableCell>
            {status === 'RELEASED' && <TableCell>Released</TableCell>}<TableCell /></TableRow>
        </TableHead>
        <TableBody>
          {(holds.data ?? []).length === 0 && <TableRow><TableCell colSpan={7}>None.</TableCell></TableRow>}
          {(holds.data ?? []).map((h) => (
            <TableRow key={h.id}>
              <TableCell>{h.scopeLabel}{h.warehouseId === 0 && h.scopeType.startsWith('SKU') ? ' (all warehouses)' : ''}</TableCell>
              <TableCell><Chip size="small" color={h.status === 'ACTIVE' ? 'warning' : 'default'} label={words(h.reason)} /></TableCell>
              <TableCell>{h.status === 'ACTIVE' ? `${h.units} in ${h.lots} lots` : '–'}</TableCell>
              <TableCell>{h.note}</TableCell>
              <TableCell>{when(h.placedAt)}<br />{h.placedByName}</TableCell>
              {status === 'RELEASED' && <TableCell>{when(h.releasedAt)}<br />{h.releasedByName}{h.releaseNote ? `: ${h.releaseNote}` : ''}</TableCell>}
              <TableCell>{h.status === 'ACTIVE' && can('MANAGE_QUALITY') && <Button size="small" onClick={() => release(h)}>Release</Button>}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <PlaceHoldDialog open={placing} onClose={() => setPlacing(false)} onDone={(h) => setNotification(`Placed a hold on ${h.scopeLabel}: ${h.units} units`)} />
    </Box>
  );
}

/** The inspection form for one lot waiting for QC. */
export function InspectDialog({ lot, onClose, onDone }: { lot: QcPending | null; onClose: () => void; onDone?: (i: QcInspection) => void }) {
  const queryClient = useQueryClient();
  const [results, setResults] = useState<Record<string, boolean>>({});
  const [note, setNote] = useState('');
  const [rejectQty, setRejectQty] = useState('');
  const [photo, setPhoto] = useState<File | undefined>();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => { setResults({}); setNote(''); setRejectQty(''); setPhoto(undefined); setError(''); }, [lot?.lotId]);
  const answered = !!lot && lot.checklist.every((c) => results[c] !== undefined);
  const failed = !!lot && lot.checklist.some((c) => results[c] === false);

  const save = async () => {
    if (!lot) return;
    setBusy(true);
    setError('');
    try {
      const body = { lotId: lot.lotId, results: lot.checklist.map((item) => ({ item, passed: results[item] })), note: note.trim() || undefined,
        rejectQty: failed && lot.onFail === 'REJECT' && rejectQty ? Number(rejectQty) : undefined };
      let inspection = await api<QcInspection>('POST', '/api/qc/inspections', body);
      if (photo) inspection = await api<QcInspection>('PUT', `/api/qc/inspections/${inspection.id}/photo`, photo);
      queryClient.invalidateQueries({ queryKey: ['qc'] });
      queryClient.invalidateQueries({ queryKey: ['holds'] });
      onDone?.(inspection);
      onClose();
    } catch (e) { setError(errorMessage(e)); } finally { setBusy(false); }
  };

  return (
    <Dialog open={!!lot} onClose={onClose} maxWidth="sm" fullWidth>
      <DialogTitle>Inspect {lot?.sku} lot {lot?.lotScanCode ?? lot?.lotId}</DialogTitle>
      <DialogContent>
        <Typography color="text.secondary" sx={{ mb: 2 }}>
          Inspect {lot?.sampleQty} of {lot?.qty}{lot?.ruleName ? ` (rule "${lot.ruleName}")` : ''}. A failure {lot?.onFail === 'REJECT' ? 'removes the stock (QUALITY_REJECT)' : 'keeps the lot on hold'}.
        </Typography>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={1}>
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
            <TextField label={`Units to reject (empty: all ${lot.qty})`} value={rejectQty} onChange={(e) => setRejectQty(e.target.value.replace(/\D/g, ''))} />
          )}
          <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} multiline />
          <Button component="label" variant="outlined" startIcon={<PhotoCameraIcon />} sx={{ alignSelf: 'flex-start' }}>
            {photo ? photo.name : 'Attach a photo'}
            <input hidden type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => setPhoto(e.target.files?.[0])} />
          </Button>
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" color={failed ? 'error' : 'success'} disabled={!answered || busy} onClick={save}>{failed ? 'Record a fail' : 'Record a pass'}</Button>
      </DialogActions>
    </Dialog>
  );
}

function QcQueueTab({ setNotification }: BaseProps) {
  const [inspecting, setInspecting] = useState<QcPending | null>(null);
  const queue = useQuery({ queryKey: ['qc', 'pending'], queryFn: () => api<QcPending[]>('GET', '/api/qc/pending') });
  return (
    <Box>
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>Waiting since</TableCell><TableCell>SKU</TableCell><TableCell>Lot</TableCell><TableCell>Pallet</TableCell><TableCell>Where</TableCell>
            <TableCell>Sample</TableCell><TableCell /></TableRow>
        </TableHead>
        <TableBody>
          {(queue.data ?? []).length === 0 && <TableRow><TableCell colSpan={7}>Nothing is waiting for QC.</TableCell></TableRow>}
          {(queue.data ?? []).map((p) => (
            <TableRow key={p.holdId}>
              <TableCell>{when(p.waitingSince)} {p.overdue && <Chip size="small" color="error" label="overdue" />}</TableCell>
              <TableCell>{p.sku} {p.itemName}</TableCell><TableCell>{p.lotScanCode ?? p.lotId}</TableCell><TableCell>{p.palletScanCode}</TableCell>
              <TableCell>{p.storageName ?? 'not put away'}</TableCell><TableCell>{p.sampleQty} of {p.qty}</TableCell>
              <TableCell><Button size="small" variant="contained" onClick={() => setInspecting(p)}>Inspect</Button></TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <InspectDialog lot={inspecting} onClose={() => setInspecting(null)}
        onDone={(i) => setNotification(i.result === 'PASS' ? `${i.sku} passed QC and is released` : `${i.sku} failed QC${i.adjustmentId ? ' and is being removed' : ' and stays on hold'}`)} />
    </Box>
  );
}

function InspectionsTab() {
  const history = useQuery({ queryKey: ['qc', 'inspections'], queryFn: () => api<QcInspection[]>('GET', '/api/qc/inspections') });
  return (
    <Table size="small">
      <TableHead>
        <TableRow><TableCell>When</TableCell><TableCell>SKU</TableCell><TableCell>Lot</TableCell><TableCell>Result</TableCell><TableCell>Checklist</TableCell><TableCell>By</TableCell><TableCell>Photo</TableCell></TableRow>
      </TableHead>
      <TableBody>
        {(history.data ?? []).length === 0 && <TableRow><TableCell colSpan={7}>None yet.</TableCell></TableRow>}
        {(history.data ?? []).map((i) => (
          <TableRow key={i.id}>
            <TableCell>{when(i.inspectedAt)}</TableCell><TableCell>{i.sku}</TableCell><TableCell>{i.lotScanCode ?? i.lotId}</TableCell>
            <TableCell><Chip size="small" color={i.result === 'PASS' ? 'success' : 'error'} label={i.result.toLowerCase()} /></TableCell>
            <TableCell>{i.results.map((r) => `${r.passed ? '✓' : '✗'} ${r.item}${r.note ? ` (${r.note})` : ''}`).join('; ')}{i.note ? ` · ${i.note}` : ''}</TableCell>
            <TableCell>{i.inspectedByName}</TableCell>
            <TableCell>{i.hasPhoto && <a href={`/api/qc/inspections/${i.id}/photo`} target="_blank" rel="noreferrer">view</a>}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

function RulesTab({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const rules = useQuery({ queryKey: ['qc', 'rules'], queryFn: () => api<QcRule[]>('GET', '/api/qc-rules?all=true') });
  const blank: QcRule = { name: '', scopeType: 'SKU', sampleQty: 1, checklist: [], onFail: 'HOLD', active: true, warehouseId: 0 };
  const [form, setForm] = useState<QcRule>(blank);
  const [checklist, setChecklist] = useState('');
  const [error, setError] = useState('');
  const edit = (r: QcRule) => { setForm(r); setChecklist((r.checklist ?? []).join('\n')); };
  const byPct = form.samplePct != null;

  const save = async () => {
    setError('');
    try {
      const body = { ...form, checklist: checklist.split('\n').map((c) => c.trim()).filter(Boolean) };
      const saved = await api<QcRule>(form.id ? 'PUT' : 'POST', form.id ? `/api/qc-rules/${form.id}` : '/api/qc-rules', body);
      setNotification(`Saved QC rule ${saved.name}`);
      edit(blank);
      queryClient.invalidateQueries({ queryKey: ['qc', 'rules'] });
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Box>
      <Table size="small">
        <TableHead><TableRow><TableCell>Name</TableCell><TableCell>Applies to</TableCell><TableCell>Sample</TableCell><TableCell>Checklist</TableCell><TableCell>On fail</TableCell><TableCell>Active</TableCell></TableRow></TableHead>
        <TableBody>
          {(rules.data ?? []).length === 0 && <TableRow><TableCell colSpan={6}>No rules: receipts aren't inspected.</TableCell></TableRow>}
          {(rules.data ?? []).map((r) => (
            <TableRow key={r.id} hover sx={{ cursor: can('MANAGE_QUALITY') ? 'pointer' : undefined }} onClick={() => can('MANAGE_QUALITY') && edit(r)}>
              <TableCell>{r.name}</TableCell>
              <TableCell>{r.scopeType === 'SKU' ? `SKU ${r.sku}` : r.scopeType === 'VENDOR' ? `Vendor ${r.vendorName ?? r.vendorId}` : 'Everything'}{r.warehouseId ? ` (warehouse ${r.warehouseId})` : ''}</TableCell>
              <TableCell>{r.sampleQty != null ? `${r.sampleQty} units` : `${r.samplePct}%`}</TableCell>
              <TableCell>{(r.checklist ?? []).join('; ')}</TableCell><TableCell>{r.onFail?.toLowerCase()}</TableCell><TableCell>{r.active ? 'yes' : 'no'}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {can('MANAGE_QUALITY') && (
        <Paper variant="outlined" sx={{ p: 2, mt: 2 }}>
          <Typography variant="subtitle1" sx={{ mb: 1 }}>{form.id ? `Edit ${form.name}` : 'New rule'}</Typography>
          {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 1 }}>{error}</Alert>}
          <Stack direction="row" spacing={1} sx={{ mb: 1, flexWrap: 'wrap', rowGap: 1 }}>
            <TextField size="small" label="Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
            <TextField select size="small" label="Applies to" value={form.scopeType} onChange={(e) => setForm({ ...form, scopeType: e.target.value })} sx={{ width: 140 }}>
              <MenuItem value="SKU">A SKU</MenuItem><MenuItem value="VENDOR">A vendor</MenuItem><MenuItem value="ALL">Everything</MenuItem>
            </TextField>
            {form.scopeType === 'SKU' && <TextField size="small" label="SKU" value={form.sku ?? ''} onChange={(e) => setForm({ ...form, sku: e.target.value })} />}
            {form.scopeType === 'VENDOR' && <TextField size="small" label="Vendor (company id)" value={form.vendorId ?? ''} onChange={(e) => setForm({ ...form, vendorId: Number(e.target.value.replace(/\D/g, '')) || null })} />}
            <TextField select size="small" label="Sample by" value={byPct ? 'pct' : 'qty'} sx={{ width: 120 }}
              onChange={(e) => setForm(e.target.value === 'pct' ? { ...form, samplePct: 10, sampleQty: null } : { ...form, sampleQty: 1, samplePct: null })}>
              <MenuItem value="qty">Units</MenuItem><MenuItem value="pct">Percent</MenuItem>
            </TextField>
            <TextField size="small" label={byPct ? 'Percent' : 'Units'} sx={{ width: 100 }} value={(byPct ? form.samplePct : form.sampleQty) ?? ''}
              onChange={(e) => { const n = Number(e.target.value.replace(/\D/g, '')) || null; setForm(byPct ? { ...form, samplePct: n } : { ...form, sampleQty: n }); }} />
            <TextField select size="small" label="On fail" value={form.onFail ?? 'HOLD'} onChange={(e) => setForm({ ...form, onFail: e.target.value })} sx={{ width: 140 }}>
              <MenuItem value="HOLD">Keep on hold</MenuItem><MenuItem value="REJECT">Reject the stock</MenuItem>
            </TextField>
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
export default function QualityPage({ setNotification }: BaseProps) {
  const [tab, setTab] = useState('holds');
  return (
    <Page>
      <PanelBar title="Holds & QC">
        <Tabs value={tab} onChange={(_, t) => setTab(t)}>
          <Tab value="holds" label="Holds" />
          <Tab value="qc" label="QC queue" />
          <Tab value="inspections" label="Inspections" />
          <Tab value="rules" label="QC rules" />
        </Tabs>
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        {tab === 'holds' && <HoldsTab setNotification={setNotification} />}
        {tab === 'qc' && <QcQueueTab setNotification={setNotification} />}
        {tab === 'inspections' && <InspectionsTab />}
        {tab === 'rules' && <RulesTab setNotification={setNotification} />}
      </Paper>
    </Page>
  );
}
