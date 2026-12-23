/** Inventory → Slotting (design.md §20.3): what slotting knows, runs that propose moves, choosing
 * which to make, and their progress as MOVE tasks; location heights and weights from CSV. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Checkbox, Chip, Dialog, DialogActions, DialogContent, DialogTitle, MenuItem, Paper, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { Coverage, AttributesImportResult, SlottingMove, SlottingRun } from './api-types';
import type { BaseProps, Warehouse } from './schema';

const STATUS_COLOR: Record<string, 'default' | 'info' | 'success' | 'warning'> = { PROPOSED: 'default', ACCEPTED: 'info', TASKED: 'info', DONE: 'success', SKIPPED: 'warning', REJECTED: 'default' };

function ImportDialog({ open, warehouseId, onClose, onDone }: { open: boolean; warehouseId: number; onClose: () => void; onDone: (n: number) => void }) {
  const [csv, setCsv] = useState('location,level_height,max_weight,slottable\n');
  const [errors, setErrors] = useState<string[]>([]);
  useEffect(() => { if (open) setErrors([]); }, [open]);
  const send = async () => {
    try {
      const r = await api<AttributesImportResult>('POST', '/api/slotting/location-attributes', { warehouseId, csv });
      if (r.errors.length) setErrors(r.errors); else { onDone(r.updated); onClose(); }
    } catch (e) { setErrors([errorMessage(e)]); }
  };
  return (
    <Dialog open={open} onClose={onClose} maxWidth="sm" fullWidth>
      <DialogTitle>Location heights and weights</DialogTitle>
      <DialogContent>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          A header with <code>location</code> (name or scan code) and any of <code>level_height</code>, <code>max_weight</code>, <code>slottable</code>, <code>pick_sequence</code>.
          An empty cell clears the value. Nothing changes if any line is wrong.
        </Typography>
        {errors.length > 0 && <Alert severity="error" sx={{ mb: 1 }}>{errors.map((e) => <div key={e}>{e}</div>)}</Alert>}
        <TextField multiline minRows={8} fullWidth value={csv} onChange={(e) => setCsv(e.target.value)} slotProps={{ htmlInput: { 'aria-label': 'CSV', style: { fontFamily: 'monospace' } } }} />
        <Button component="label" sx={{ mt: 1 }}>Load a file<input hidden type="file" accept=".csv,text/csv" onChange={(e) => e.target.files?.[0]?.text().then(setCsv)} /></Button>
      </DialogContent>
      <DialogActions><Button onClick={onClose}>Cancel</Button><Button variant="contained" onClick={send}>Import</Button></DialogActions>
    </Dialog>
  );
}

function CoverageCard({ c }: { c: Coverage }) {
  const share = (n: number, of: number) => `${n} of ${of}`;
  return (
    <Paper variant="outlined" sx={{ p: 2 }}>
      <Typography variant="subtitle2">What slotting knows</Typography>
      <Typography variant="body2">
        Travel cost by {c.costMode === 'MAP' ? 'map distance to the nearest outbound dock' : 'pick sequence'}, plus {c.settings.goldenZoneWeight} per unit of height outside
        the golden zone ({c.settings.goldenZoneMin}–{c.settings.goldenZoneMax}).
      </Typography>
      <Typography variant="body2" color="text.secondary">
        Locations with a cost {share(c.locationsWithCost, c.locations)}, a height {share(c.locationsWithHeight, c.locations)}, a size {share(c.locationsWithSize, c.locations)} ·
        items with a size {share(c.itemsWithSize, c.items)}, a weight {share(c.itemsWithWeight, c.items)} · {c.pickFaces} pick faces
        {!c.hasVelocity && ' · no ABC run yet'}
      </Typography>
    </Paper>
  );
}

function MovesTable({ run, selected, setSelected }: { run: SlottingRun; selected: Set<number>; setSelected: (s: Set<number>) => void }) {
  const draft = run.status === 'DRAFT';
  const leads = run.proposed.filter((m) => m.travelSaving > 0);
  const partner = (m: SlottingMove) => run.proposed.find((p) => p.id === m.swapWithMoveId);
  const toggle = (m: SlottingMove) => {
    const s = new Set(selected);
    if (s.has(m.id)) s.delete(m.id); else s.add(m.id);
    setSelected(s);
  };
  return (
    <Table size="small">
      <TableHead>
        <TableRow>
          {draft && <TableCell padding="checkbox"><Checkbox checked={leads.length > 0 && leads.every((m) => selected.has(m.id))}
            onChange={(e) => setSelected(new Set(e.target.checked ? leads.map((m) => m.id) : []))} slotProps={{ input: { 'aria-label': 'All moves' } }} /></TableCell>}
          <TableCell>SKU</TableCell><TableCell>From → to</TableCell><TableCell align="right">Travel</TableCell><TableCell align="right">Saving</TableCell>
          <TableCell>Why</TableCell><TableCell>Status</TableCell>
        </TableRow>
      </TableHead>
      <TableBody>
        {leads.length === 0 && <TableRow><TableCell colSpan={7}>No move would save enough: the fast movers are already well placed.</TableCell></TableRow>}
        {leads.map((m) => {
          const p = partner(m);
          return (
            <TableRow key={m.id}>
              {draft && <TableCell padding="checkbox"><Checkbox checked={selected.has(m.id)} onChange={() => toggle(m)} slotProps={{ input: { 'aria-label': `Accept ${m.sku}` } }} /></TableCell>}
              <TableCell>{m.sku} {m.abcClass && <Chip size="small" label={m.abcClass} />}{p && <Typography variant="caption" sx={{ display: "block" }}>swaps with {p.sku}</Typography>}</TableCell>
              <TableCell>{m.fromName} → {m.toName}{m.viaName && <Typography variant="caption" sx={{ display: "block" }}>through {m.viaName}</Typography>}</TableCell>
              <TableCell align="right">{m.fromCost} → {m.toCost}</TableCell>
              <TableCell align="right">{m.travelSaving}</TableCell>
              <TableCell sx={{ maxWidth: 360 }}><Typography variant="body2">{m.reason}</Typography>
                {m.skipReason && <Typography variant="caption" color="warning.main">Skipped: {m.skipReason}</Typography>}</TableCell>
              <TableCell>
                <Chip size="small" color={STATUS_COLOR[m.status] ?? 'default'} label={m.status.toLowerCase()} />
                {p && p.status !== m.status && <Chip size="small" sx={{ ml: 0.5 }} color={STATUS_COLOR[p.status] ?? 'default'} label={`${p.sku} ${p.status.toLowerCase()}`} />}
                {(m.openTasks > 0 || (p?.openTasks ?? 0) > 0) && <Typography variant="caption" sx={{ display: "block" }}>{m.openTasks + (p?.openTasks ?? 0)} task(s) open</Typography>}
              </TableCell>
            </TableRow>
          );
        })}
      </TableBody>
    </Table>
  );
}

/** Inventory → Slotting. */
export default function SlottingPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [scope, setScope] = useState('PICK_FACES');
  const [runId, setRunId] = useState(0);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState('');
  const manage = can('MANAGE_OPERATIONS');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  useEffect(() => { if (!warehouseId && warehouses.data?.length) setWarehouseId(warehouses.data[0].id); }, [warehouses.data, warehouseId]);
  const coverage = useQuery({ queryKey: ['slotting-coverage', warehouseId], enabled: warehouseId > 0, queryFn: () => api<Coverage>('GET', `/api/slotting/coverage?warehouseId=${warehouseId}`) });
  const runs = useQuery({ queryKey: ['slotting-runs', warehouseId], enabled: warehouseId > 0, queryFn: () => api<SlottingRun[]>('GET', `/api/slotting/runs?warehouseId=${warehouseId}`) });
  useEffect(() => { setRunId(runs.data?.[0]?.id ?? 0); }, [runs.data]);
  const run = useQuery({ queryKey: ['slotting-run', runId], enabled: runId > 0, queryFn: () => api<SlottingRun>('GET', `/api/slotting/runs/${runId}`) });
  const refresh = () => ['slotting-runs', 'slotting-run', 'slotting-coverage'].forEach((k) => queryClient.invalidateQueries({ queryKey: [k] }));

  const propose = async () => {
    setError('');
    try {
      const r = await api<SlottingRun>('POST', '/api/slotting/runs', { warehouseId, scope });
      setNotification(r.moves ? `Proposed ${r.moves} moves saving ${r.expectedSaving}` : 'Nothing worth moving');
      setSelected(new Set(r.proposed.filter((m) => m.travelSaving > 0).map((m) => m.id)));
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const apply = async () => {
    setError('');
    try {
      const r = await api<SlottingRun>('PUT', `/api/slotting/runs/${runId}/apply`, { moveIds: [...selected] });
      const skipped = r.proposed.filter((m) => m.status === 'SKIPPED').length;
      setNotification(`Applied: the moves are on the Moves page${skipped ? `; ${skipped} skipped, their stock changed` : ''}`);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const discard = async () => {
    setError('');
    try { await api('PUT', `/api/slotting/runs/${runId}/discard`); setNotification('Discarded the run'); refresh(); } catch (e) { setError(errorMessage(e)); }
  };
  const r = run.data;
  return (
    <Page>
      <PanelBar title="Slotting">
        <TextField select size="small" label="Warehouse" value={warehouseId || ''} onChange={(e) => setWarehouseId(Number(e.target.value))} sx={{ minWidth: 180 }}>
          {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
        </TextField>
        {manage && <>
          <TextField select size="small" label="Scope" value={scope} onChange={(e) => setScope(e.target.value)} sx={{ minWidth: 160 }}>
            <MenuItem value="PICK_FACES">Pick faces</MenuItem><MenuItem value="ALL">All locations</MenuItem>
          </TextField>
          <Button variant="contained" onClick={propose}>Propose moves</Button>
          <Button onClick={() => setImporting(true)}>Import heights & weights</Button>
        </>}
      </PanelBar>
      <Stack spacing={2}>
        {error && <Alert severity="error" onClose={() => setError('')}>{error}</Alert>}
        {coverage.data && <CoverageCard c={coverage.data} />}
        <Paper sx={{ p: 2 }}>
          <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 2, flexWrap: 'wrap' }}>
            <TextField select size="small" label="Run" value={runId || ''} onChange={(e) => setRunId(Number(e.target.value))} sx={{ minWidth: 260 }}>
              {(runs.data ?? []).map((x) => <MenuItem key={x.id} value={x.id}>#{x.id} · {new Date(x.createdAt).toLocaleString()} · {x.status.toLowerCase()}</MenuItem>)}
            </TextField>
            {r && <Typography variant="body2">
              {r.scope === 'ALL' ? 'All locations' : 'Pick faces'} · {r.moves} moves · saving {r.expectedSaving} · travel per pick {r.costBefore ?? '–'} → {r.costAfter ?? '–'}
              {r.goldenABefore != null && ` · A picks in the golden zone ${r.goldenABefore}% → ${r.goldenAAfter}%`}
              {r.status === 'APPLIED' && ` · ${r.movesDone} done, ${r.movesTasked} under way`}
            </Typography>}
            <Box sx={{ flex: 1 }} />
            {r?.status === 'DRAFT' && manage && <>
              <Button color="inherit" onClick={discard}>Discard</Button>
              <Button variant="contained" disabled={selected.size === 0} onClick={apply}>Apply {selected.size} move{selected.size === 1 ? '' : 's'}</Button>
            </>}
          </Stack>
          {r ? <MovesTable run={r} selected={selected} setSelected={setSelected} />
            : <Typography color="text.secondary">No runs yet. Slotting goes by velocity: run the ABC analysis (Reports → ABC analysis) first.</Typography>}
        </Paper>
      </Stack>
      <ImportDialog open={importing} warehouseId={warehouseId} onClose={() => setImporting(false)} onDone={(n) => { setNotification(`Updated ${n} locations`); refresh(); }} />
    </Page>
  );
}
