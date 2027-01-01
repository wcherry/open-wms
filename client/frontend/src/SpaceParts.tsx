/** Group E reports (design.md §20): ABC analysis (§20.1) and space utilization (§20.2), with two
 * small SVG charts. Colors are the validated categorical slots 1 and 2, in each mode's own step. */
import React, { useEffect, useState } from 'react';
import { Alert, Box, Button, Chip, MenuItem, Paper, Stack, TextField, ToggleButton, ToggleButtonGroup, Typography } from '@mui/material';
import { ParetoChart, TrendChart } from './ui/charts';
import DownloadIcon from '@mui/icons-material/Download';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import type { AbcReport, SpaceDay, Utilization, VelocityPage, VelocityRow, VelocityRun } from './api-types';
import type { Warehouse } from './api-types';
import { DataTable, ErrorAlert, SearchField, SelectField, StatusChip, formatDateTime, formatMoney, humanize, type Column } from './ui';

async function download(url: string, fileName: string) {
  const response = await window.fetch(url);
  if (!response.ok) throw new Error((await response.json().catch(() => null))?.message ?? response.statusText);
  const link = document.createElement('a');
  link.href = URL.createObjectURL(await response.blob());
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(link.href);
}

function WarehousePicker({ warehouses, value, onChange }: { warehouses: Warehouse[]; value: number; onChange: (id: number) => void }) {
  return <SelectField label="Warehouse" value={value || null} onChange={(v) => v && onChange(v)} options={warehouses.map((w) => ({ value: w.id, label: w.name }))} minWidth={180} />;
}

function ClassChip({ row, canLock, onChanged }: { row: VelocityRow; canLock: boolean; onChanged: (msg: string) => void }) {
  const [error, setError] = useState('');
  const set = async (abcClass: string | null) => {
    setError('');
    try {
      await api('PUT', `/api/velocity/${row.warehouseId}/${encodeURIComponent(row.sku)}/class`, { abcClass });
      onChanged(abcClass ? `${row.sku} is locked as ${abcClass}` : `${row.sku} goes by its computed class again`);
    } catch (e) { setError(errorMessage(e)); }
  };
  if (!canLock) return <Chip size="small" variant="outlined" label={row.abcClass + (row.classLocked ? ' (locked)' : '')} />;
  return (
    <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
      <TextField select size="small" value={row.classLocked ? row.abcClass : ''} sx={{ minWidth: 110 }}
        slotProps={{ select: { displayEmpty: true, inputProps: { 'aria-label': `Class of ${row.sku}` } } }}
        onChange={(e) => set(e.target.value === '' ? null : e.target.value)}>
        <MenuItem value="">{row.computedClass} (computed)</MenuItem>
        {['A', 'B', 'C', 'N'].map((c) => <MenuItem key={c} value={c}>{c} (locked)</MenuItem>)}
      </TextField>
      {error && <Typography color="error" variant="caption">{error}</Typography>}
    </Stack>
  );
}

/** Reports → ABC analysis. */
export function AbcReportView({ warehouses }: { warehouses: Warehouse[] }) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [cls, setCls] = useState('');
  const [sku, setSku] = useState('');
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  useEffect(() => { if (!warehouseId && warehouses.length) setWarehouseId(warehouses[0].id); }, [warehouses, warehouseId]);
  const report = useQuery({ queryKey: ['abc-report', warehouseId], enabled: warehouseId > 0, queryFn: () => api<AbcReport>('GET', `/api/velocity/report?warehouseId=${warehouseId}`) });
  const q = `warehouseId=${warehouseId}${cls ? `&class=${cls}` : ''}${sku.trim() ? `&sku=${encodeURIComponent(sku.trim())}` : ''}`;
  const rows = useQuery({ queryKey: ['velocity', q], enabled: warehouseId > 0, queryFn: () => api<VelocityPage>('GET', `/api/velocity?${q}`) });
  const refresh = () => { queryClient.invalidateQueries({ queryKey: ['abc-report'] }); queryClient.invalidateQueries({ queryKey: ['velocity'] }); };
  const manage = can('MANAGE_OPERATIONS');
  const money = can('VIEW_FINANCIALS');
  const run = async () => {
    setError('');
    try {
      const r = await api<VelocityRun>('POST', '/api/velocity/run', { warehouseId });
      setMessage(`Ranked ${r.skus} SKUs: ${r.a} A, ${r.b} B, ${r.c} C, ${r.n} N; ${r.changed} changed class`);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const r = report.data;
  const velocityColumns: Column<VelocityRow>[] = [
    { id: 'rank', header: 'Rank', numeric: true, cell: (v) => v.rank || '—' },
    { id: 'sku', header: 'SKU', cell: (v) => `${v.sku}${v.itemName ? ` · ${v.itemName}` : ''}` },
    { id: 'abcClass', header: 'Class', cell: (v) => <ClassChip row={v} canLock={manage} onChanged={(m) => { setMessage(m); refresh(); }} /> },
    { id: 'pickLines', header: 'Pick lines', numeric: true },
    { id: 'units', header: 'Units', numeric: true },
    { id: 'orders', header: 'Orders', numeric: true },
    { id: 'avgDailyUnits', header: 'Per day', numeric: true },
    { id: 'value', header: 'Value', numeric: true, hide: !money, cell: (v) => (v.value == null ? '—' : formatMoney(v.value)) },
  ];
  return (
    <Stack spacing={2}>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center', flexWrap: 'wrap' }}>
        <WarehousePicker warehouses={warehouses} value={warehouseId} onChange={setWarehouseId} />
        {manage && <Button variant="contained" onClick={run}>Run now</Button>}
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/velocity?${q}&format=csv`, `abc-${warehouseId}.csv`).catch((e) => setError(errorMessage(e)))}>Download CSV</Button>
        {r && <Typography variant="body2" color="text.secondary">
          By {humanize(r.settings.basis)} over {r.settings.windowDays} days · A to {r.settings.aPct}%, B to {r.settings.bPct}%
          {r.computedAt ? ` · computed ${formatDateTime(r.computedAt, r.warehouseId)}` : ' · not computed yet'}
        </Typography>}
      </Stack>
      {message && <Alert severity="success" onClose={() => setMessage('')}>{message}</Alert>}
      <ErrorAlert error={error || null} onClose={() => setError('')} />
      {r && (
        <Stack direction={{ xs: 'column', md: 'row' }} spacing={3}>
          <Box sx={{ flex: 1 }}><ParetoChart basis={humanize(r.settings.basis)}
            points={r.pareto.map((p) => ({ rank: p.rank, label: p.sku, cumulativePct: p.cumulativePct, group: p.abcClass }))}
            bands={[{ label: 'A', upToPct: r.settings.aPct }, { label: 'B', upToPct: r.settings.bPct }]} /></Box>
          <Box sx={{ flex: 1, alignSelf: 'flex-start' }}>
            <DataTable label="ABC classes" rows={r.classes} rowKey={(c) => c.abcClass} empty="No classes yet: run the analysis."
              columns={[
                { id: 'abcClass', header: 'Class' },
                { id: 'skus', header: 'SKUs', numeric: true },
                { id: 'pickLines', header: 'Pick lines', numeric: true, cell: (c) => `${c.pickLines} (${c.shareOfLines}%)` },
                { id: 'units', header: 'Units', numeric: true, cell: (c) => `${c.units} (${c.shareOfUnits}%)` },
                { id: 'value', header: 'Value', numeric: true, hide: !money, cell: (c) => formatMoney(c.value) },
              ]} />
          </Box>
        </Stack>
      )}
      {r && r.changes.length > 0 && (
        <Typography variant="body2">Class changes: {r.changes.slice(0, 20).map((c) => `${c.sku} ${c.oldClass ?? '—'}→${c.newClass}`).join(', ')}{r.changes.length > 20 ? ` and ${r.changes.length - 20} more` : ''}</Typography>
      )}
      <Stack direction="row" spacing={2}>
        <SelectField label="Class" value={cls || null} onChange={(v) => setCls(v ?? '')} options={['A', 'B', 'C', 'N']} none="All classes" minWidth={120} />
        <SearchField label="SKU" value={sku} onChange={setSku} />
      </Stack>
      <DataTable label="SKUs by velocity" columns={velocityColumns} rows={rows.data?.rows} rowKey={(v) => v.sku} loading={rows.isPending && warehouseId > 0}
        error={rows.error} onRetry={() => rows.refetch()} empty={`No SKUs ranked${r?.computedAt ? '' : ': run the analysis'}.`} />
      {rows.data && rows.data.total > rows.data.rows.length && <Typography variant="caption" color="text.secondary">First {rows.data.rows.length} of {rows.data.total}; the CSV has them all.</Typography>}
    </Stack>
  );
}

const pctText = (v?: number | null) => v == null ? '—' : `${v}%`;

/** Reports → Space utilization. */
export function SpaceReportView({ warehouses }: { warehouses: Warehouse[] }) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [groupBy, setGroupBy] = useState('region');
  const [region, setRegion] = useState('');
  const [error, setError] = useState('');
  const [message, setMessage] = useState('');
  useEffect(() => { if (!warehouseId && warehouses.length) setWarehouseId(warehouses[0].id); }, [warehouses, warehouseId]);
  const util = useQuery({ queryKey: ['space', warehouseId, groupBy], enabled: warehouseId > 0,
    queryFn: () => api<Utilization>('GET', `/api/space/utilization?warehouseId=${warehouseId}&groupBy=${groupBy}`) });
  const history = useQuery({ queryKey: ['space-history', warehouseId, region], enabled: warehouseId > 0,
    queryFn: () => api<SpaceDay[]>('GET', `/api/space/history?warehouseId=${warehouseId}&days=90${region ? `&region=${encodeURIComponent(region)}` : ''}`) });
  const snapshot = async () => {
    setError('');
    try {
      const r = await api<{ rows: number; alerts: number }>('POST', '/api/space/snapshot', { warehouseId });
      setMessage(`Took today's snapshot${r.alerts ? `; ${r.alerts} region${r.alerts === 1 ? ' is' : 's are'} nearly full` : ''}`);
      queryClient.invalidateQueries({ queryKey: ['space-history'] });
    } catch (e) { setError(errorMessage(e)); }
  };
  const u = util.data;
  const full = (p?: number | null) => u && p != null && p >= u.alertPct;
  return (
    <Stack spacing={2}>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center', flexWrap: 'wrap' }}>
        <WarehousePicker warehouses={warehouses} value={warehouseId} onChange={setWarehouseId} />
        <ToggleButtonGroup size="small" exclusive value={groupBy} onChange={(_, v) => v && setGroupBy(v)}>
          <ToggleButton value="region">Region</ToggleButton><ToggleButton value="type">Type</ToggleButton><ToggleButton value="location">Location</ToggleButton>
        </ToggleButtonGroup>
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/space/utilization?warehouseId=${warehouseId}&groupBy=${groupBy}&format=csv`, `space-${warehouseId}.csv`).catch((e) => setError(errorMessage(e)))}>Download CSV</Button>
        {can('MANAGE_SETTINGS') && <Button onClick={snapshot}>Take snapshot now</Button>}
      </Stack>
      {message && <Alert severity="success" onClose={() => setMessage('')}>{message}</Alert>}
      <ErrorAlert error={error || null} onClose={() => setError('')} />
      {u && (
        <Paper variant="outlined" sx={{ p: 2 }}>
          <Typography>
            Positions {u.total.positionsUsed} of {u.total.positionsCapacity} ({pctText(u.total.positionsPct)}) · cube {pctText(u.total.cubePct)} · {u.total.locationsEmpty} of {u.total.locations} locations empty
          </Typography>
          {(u.total.locationsUnknownSize > 0 || u.total.cubeUnknownUnits > 0) && (
            <Typography variant="body2" color="text.secondary">
              Left out of cube: {u.total.locationsUnknownSize} location{u.total.locationsUnknownSize === 1 ? '' : 's'} without a size, {u.total.cubeUnknownUnits} units without one.
            </Typography>
          )}
        </Paper>
      )}
      <DataTable label="Space by group" rows={u?.groups} rowKey={(g) => g.key ?? ''} loading={util.isPending && warehouseId > 0} error={util.error}
        onRetry={() => util.refetch()} empty="No locations."
        onRowClick={groupBy === 'region' ? (g) => setRegion(region === (g.key ?? '') ? '' : g.key ?? '') : undefined}
        rowLabel={(g) => `region ${g.key || '(none)'}`} isCurrent={(g) => groupBy === 'region' && region !== '' && region === (g.key ?? '')}
        columns={[
          { id: 'key', header: groupBy === 'type' ? 'Type' : groupBy === 'location' ? 'Location' : 'Region', cell: (g) => g.key || '(none)' },
          { id: 'locations', header: 'Locations (empty)', numeric: true, cell: (g) => `${g.locations} (${g.locationsEmpty})` },
          { id: 'positions', header: 'Positions', numeric: true, cell: (g) => (
            <>{g.positionsUsed} / {g.positionsCapacity} · {pctText(g.positionsPct)} {full(g.positionsPct) && <StatusChip status="NEARLY_FULL" tone="warning" label="nearly full" />}</>
          ) },
          { id: 'cube', header: 'Cube', numeric: true, cell: (g) => <>{pctText(g.cubePct)} {full(g.cubePct) && <StatusChip status="NEARLY_FULL" tone="warning" label="nearly full" />}</> },
          { id: 'weight', header: 'Weight', numeric: true, cell: (g) => `${g.weightUsed}${g.weightUnknownUnits ? ` (+${g.weightUnknownUnits} units unknown)` : ''}` },
          { id: 'unknown', header: 'Size unknown', numeric: true, cell: (g) => `${g.locationsUnknownSize} loc · ${g.cubeUnknownUnits} units` },
        ]} />
      <Typography variant="subtitle2">Space used over 90 days{region ? ` · ${region}` : ' · whole warehouse'}{groupBy === 'region' ? ' (click a region to see its own)' : ''}</Typography>
      <TrendChart title="Space used over time" empty="No snapshots yet: one is taken each day."
        dates={(history.data ?? []).map((d) => d.snapshotOn)}
        series={[{ label: 'Positions used', values: (history.data ?? []).map((d) => d.positionsPct) }, { label: 'Cube used', values: (history.data ?? []).map((d) => d.cubePct) }]} />
    </Stack>
  );
}
