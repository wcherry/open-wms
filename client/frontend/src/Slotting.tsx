/** Inventory → Slotting (design.md §20.3): what slotting knows, runs that propose moves, choosing
 * which to make, and their progress as MOVE tasks; location heights and weights from CSV. */
import React, { useEffect, useState } from 'react';
import {
  Box, Button, Chip, MenuItem, Paper, Stack, TextField, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { Coverage, AttributesImportResult, SlottingMove, SlottingRun } from './api-types';
import type { Warehouse } from './schema';
import { CsvImportDialog, DataTable, EmptyState, ErrorAlert, Loading, StatusChip, formatDateTime, humanize, useConfirm, useNotify, PageHeader, type Column, type RowKey } from './ui';

function ImportDialog({ open, warehouseId, onClose, onDone }: { open: boolean; warehouseId: number; onClose: () => void; onDone: (n: number) => void }) {
  return (
    <CsvImportDialog open={open} onClose={onClose} title="Location heights and weights" header="location,level_height,max_weight,slottable"
      description={<>A header with <code>location</code> (name or scan code) and any of <code>level_height</code>, <code>max_weight</code>, <code>slottable</code>, <code>pick_sequence</code>.
        An empty cell clears the value. Nothing changes if any line is wrong.</>}
      onImport={async (csv) => {
        const r = await api<AttributesImportResult>('POST', '/api/slotting/location-attributes', { warehouseId, csv });
        if (!r.errors.length) onDone(r.updated);
        return r.errors;
      }} />
  );
}

function CoverageCard({ c }: { c: Coverage }) {
  const share = (n: number, of: number) => `${n} of ${of}`;
  return (
    <Paper variant="outlined" sx={{ p: 2 }}>
      <Typography variant="subtitle2" component="h2">What slotting knows</Typography>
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

function MovesTable({ run, selected, setSelected }: { run: SlottingRun; selected: Set<RowKey>; setSelected: (s: Set<RowKey>) => void }) {
  const draft = run.status === 'DRAFT';
  const leads = run.proposed.filter((m) => m.travelSaving > 0);
  const partner = (m: SlottingMove) => run.proposed.find((p) => p.id === m.swapWithMoveId);
  const columns: Column<SlottingMove>[] = [
    { id: 'sku', header: 'SKU', cell: (m) => {
      const p = partner(m);
      return <>{m.sku} {m.abcClass && <Chip size="small" variant="outlined" label={m.abcClass} />}{p && <Typography variant="caption" sx={{ display: 'block' }}>swaps with {p.sku}</Typography>}</>;
    } },
    { id: 'route', header: 'From → to', cell: (m) => <>{m.fromName} → {m.toName}{m.viaName && <Typography variant="caption" sx={{ display: 'block' }}>through {m.viaName}</Typography>}</> },
    { id: 'travel', header: 'Travel', numeric: true, cell: (m) => `${m.fromCost} → ${m.toCost}` },
    { id: 'travelSaving', header: 'Saving', numeric: true, sortable: true },
    { id: 'reason', header: 'Why', cell: (m) => (
      <Box sx={{ maxWidth: 360 }}>
        <Typography variant="body2">{m.reason}</Typography>
        {m.skipReason && <Typography variant="caption" color="warning.main">Skipped: {m.skipReason}</Typography>}
      </Box>
    ) },
    { id: 'status', header: 'Status', cell: (m) => {
      const p = partner(m);
      return (
        <>
          <StatusChip status={m.status} kind="slotting" />
          {p && p.status !== m.status && <StatusChip sx={{ ml: 0.5 }} status={p.status} kind="slotting" label={`${p.sku} ${humanize(p.status)}`} />}
          {(m.openTasks > 0 || (p?.openTasks ?? 0) > 0) && <Typography variant="caption" sx={{ display: 'block' }}>{m.openTasks + (p?.openTasks ?? 0)} task(s) open</Typography>}
        </>
      );
    } },
  ];
  return (
    <DataTable label="Proposed moves" columns={columns} rows={leads} rowKey={(m) => m.id} rowLabel={(m) => `move of ${m.sku}`}
      empty={{ title: 'No move would save enough: the fast movers are already well placed.' }}
      selection={draft ? { selected, onChange: setSelected } : undefined} />
  );
}

/** Inventory → Slotting. */
export default function SlottingPage() {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [scope, setScope] = useState('PICK_FACES');
  const [runId, setRunId] = useState(0);
  const [selected, setSelected] = useState<Set<RowKey>>(new Set());
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const notify = useNotify();
  const confirm = useConfirm();
  const manage = can('MANAGE_OPERATIONS');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  useEffect(() => { if (!warehouseId && warehouses.data?.length) setWarehouseId(warehouses.data[0].id); }, [warehouses.data, warehouseId]);
  const coverage = useQuery({ queryKey: ['slotting-coverage', warehouseId], enabled: warehouseId > 0, queryFn: () => api<Coverage>('GET', `/api/slotting/coverage?warehouseId=${warehouseId}`) });
  const runs = useQuery({ queryKey: ['slotting-runs', warehouseId], enabled: warehouseId > 0, queryFn: () => api<SlottingRun[]>('GET', `/api/slotting/runs?warehouseId=${warehouseId}`) });
  useEffect(() => { setRunId(runs.data?.[0]?.id ?? 0); }, [runs.data]);
  const run = useQuery({ queryKey: ['slotting-run', runId], enabled: runId > 0, queryFn: () => api<SlottingRun>('GET', `/api/slotting/runs/${runId}`) });
  const refresh = () => ['slotting-runs', 'slotting-run', 'slotting-coverage'].forEach((k) => queryClient.invalidateQueries({ queryKey: [k] }));

  const propose = async () => {
    setError(null);
    try {
      const r = await api<SlottingRun>('POST', '/api/slotting/runs', { warehouseId, scope });
      notify.success(r.moves ? `Proposed ${r.moves} moves saving ${r.expectedSaving}` : 'Nothing worth moving');
      setSelected(new Set(r.proposed.filter((m) => m.travelSaving > 0).map((m) => m.id)));
      refresh();
    } catch (e) { setError(e); }
  };
  const apply = async () => {
    setError(null);
    try {
      const r = await api<SlottingRun>('PUT', `/api/slotting/runs/${runId}/apply`, { moveIds: [...selected] });
      const skipped = r.proposed.filter((m) => m.status === 'SKIPPED').length;
      notify.success(`Applied: the moves are on the Moves page${skipped ? `; ${skipped} skipped, their stock changed` : ''}`);
      refresh();
    } catch (e) { setError(e); }
  };
  const discard = async () => {
    const yes = await confirm({ title: `Discard run #${runId}?`, confirmLabel: 'Discard run', body: 'Its proposed moves are dropped; nothing has moved yet. Propose again to get a new run.' });
    if (!yes) return;
    setError(null);
    try { await api('PUT', `/api/slotting/runs/${runId}/discard`); notify.success('Discarded the run'); refresh(); } catch (e) { setError(e); }
  };
  const r = run.data;
  return (
    <Page>
      <PageHeader title="Slotting">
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
      </PageHeader>
      <Stack spacing={2}>
        <ErrorAlert error={error} onClose={() => setError(null)} />
        <ErrorAlert title="Couldn't load the slotting runs" error={runs.error} onRetry={() => runs.refetch()} />
        {coverage.data && <CoverageCard c={coverage.data} />}
        <Paper sx={{ p: 2 }}>
          <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 2, flexWrap: 'wrap' }}>
            <TextField select size="small" label="Run" value={runId || ''} onChange={(e) => setRunId(Number(e.target.value))} sx={{ minWidth: 260 }}>
              {(runs.data ?? []).map((x) => <MenuItem key={x.id} value={x.id}>#{x.id} · {formatDateTime(x.createdAt)} · {humanize(x.status)}</MenuItem>)}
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
            : runs.isPending || run.isFetching ? <Loading label="Loading the run" />
            : <EmptyState title="No slotting runs yet.">Slotting goes by velocity: run the ABC analysis (Reports → ABC analysis) first, then propose moves.</EmptyState>}
        </Paper>
      </Stack>
      <ImportDialog open={importing} warehouseId={warehouseId} onClose={() => setImporting(false)} onDone={(n) => { notify.success(`Updated ${n} locations`); refresh(); }} />
    </Page>
  );
}
