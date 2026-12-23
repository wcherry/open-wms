/** Group E reports (design.md §20): ABC analysis (§20.1) and space utilization (§20.2), with two
 * small SVG charts. Colors are the validated categorical slots 1 and 2, in each mode's own step. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, FormControl, InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell, TableHead, TableRow,
  TextField, ToggleButton, ToggleButtonGroup, Typography,
} from '@mui/material';
import { useTheme } from '@mui/material/styles';
import DownloadIcon from '@mui/icons-material/Download';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import type { AbcReport, SpaceDay, Utilization, VelocityPage, VelocityRow, VelocityRun } from './api-types';
import type { Warehouse } from './schema';

/** Series colors: categorical slot 1 (blue) and 2 (orange), light and dark steps. */
export function useSeries() {
  const dark = useTheme().palette.mode === 'dark';
  return dark ? ['#338ced', '#e76624'] : ['#257de0', '#f47230'];
}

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
  return (
    <FormControl size="small" sx={{ minWidth: 180 }}>
      <InputLabel id="space-warehouse">Warehouse</InputLabel>
      <Select labelId="space-warehouse" label="Warehouse" value={value || ''} onChange={(e) => onChange(Number(e.target.value))}>
        {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
      </Select>
    </FormControl>
  );
}

const W = 560, H = 220, PAD = { l: 40, r: 16, t: 12, b: 28 };
const px = (i: number, n: number) => PAD.l + (n <= 1 ? 0 : (i / (n - 1)) * (W - PAD.l - PAD.r));
const py = (pct: number) => PAD.t + (1 - pct / 100) * (H - PAD.t - PAD.b);

function Axes({ n, label }: { n: number; label: (i: number) => string }) {
  const theme = useTheme();
  const ink = theme.palette.text.secondary;
  const ticks = n <= 1 ? [0] : [0, Math.floor((n - 1) / 2), n - 1];
  return (
    <g fontSize={11} fill={ink}>
      {[0, 50, 100].map((p) => (
        <g key={p}>
          <line x1={PAD.l} x2={W - PAD.r} y1={py(p)} y2={py(p)} stroke={theme.palette.divider} />
          <text x={PAD.l - 6} y={py(p) + 4} textAnchor="end">{p}%</text>
        </g>
      ))}
      {ticks.map((i) => <text key={i} x={px(i, n)} y={H - 8} textAnchor="middle">{label(i)}</text>)}
    </g>
  );
}

/** Cumulative share of the basis by SKU rank, over shaded A/B/C bands. */
export function ParetoChart({ report }: { report: AbcReport }) {
  const [blue] = useSeries();
  const theme = useTheme();
  const [hover, setHover] = useState<number | null>(null);
  const pts = report.pareto;
  if (pts.length === 0) return <Typography color="text.secondary">Nothing picked in the window yet.</Typography>;
  const { aPct, bPct } = report.settings;
  const path = pts.map((p, i) => `${i ? 'L' : 'M'}${px(i, pts.length)},${py(p.cumulativePct)}`).join(' ');
  const h = hover == null ? null : pts[hover];
  return (
    <Box sx={{ position: 'relative', maxWidth: W }}>
      <svg viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label={`Pareto curve of ${pts.length} SKUs`}
        onMouseLeave={() => setHover(null)}
        onMouseMove={(e) => {
          const box = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
          const x = ((e.clientX - box.left) / box.width) * W;
          setHover(Math.max(0, Math.min(pts.length - 1, Math.round(((x - PAD.l) / (W - PAD.l - PAD.r)) * (pts.length - 1)))));
        }}>
        {/* Class bands by cumulative share: A below aPct, B to bPct */}
        <rect x={PAD.l} width={W - PAD.l - PAD.r} y={py(aPct)} height={py(0) - py(aPct)} fill={theme.palette.action.hover} />
        <g fontSize={11} fill={theme.palette.text.secondary}>
          <text x={W - PAD.r - 4} y={py(aPct / 2) + 4} textAnchor="end">A · to {aPct}%</text>
          <text x={W - PAD.r - 4} y={py((aPct + bPct) / 2) + 4} textAnchor="end">B · to {bPct}%</text>
          <text x={W - PAD.r - 4} y={py((bPct + 100) / 2) + 6} textAnchor="end">C</text>
        </g>
        <Axes n={pts.length} label={(i) => `#${pts[i].rank}`} />
        <path d={path} fill="none" stroke={blue} strokeWidth={2} strokeLinejoin="round" />
        {h && hover != null && (
          <g>
            <line x1={px(hover, pts.length)} x2={px(hover, pts.length)} y1={PAD.t} y2={py(0)} stroke={theme.palette.text.secondary} strokeDasharray="3 3" />
            <circle cx={px(hover, pts.length)} cy={py(h.cumulativePct)} r={4} fill={blue} stroke={theme.palette.background.paper} strokeWidth={2} />
          </g>
        )}
      </svg>
      <Typography variant="caption" color="text.secondary" sx={{ minHeight: 20, display: 'block' }}>
        {h ? `${h.sku} (rank ${h.rank}, class ${h.abcClass}): SKUs up to here take ${h.cumulativePct}%` : `Cumulative share of ${report.settings.basis.toLowerCase().replace('_', ' ')} by SKU rank`}
      </Typography>
    </Box>
  );
}

/** Daily % of positions and % of cube used. */
export function TrendChart({ days }: { days: SpaceDay[] }) {
  const [blue, orange] = useSeries();
  const theme = useTheme();
  const [hover, setHover] = useState<number | null>(null);
  if (days.length === 0) return <Typography color="text.secondary">No snapshots yet: one is taken each day.</Typography>;
  const line = (get: (d: SpaceDay) => number | null | undefined) =>
    days.map((d, i) => ({ i, v: get(d) })).filter((p) => p.v != null).map((p, k) => `${k ? 'L' : 'M'}${px(p.i, days.length)},${py(Math.min(100, p.v as number))}`).join(' ');
  const h = hover == null ? null : days[hover];
  return (
    <Box sx={{ maxWidth: W }}>
      <Stack direction="row" spacing={2} sx={{ mb: 0.5 }}>
        {[['Positions', blue], ['Cube', orange]].map(([label, c]) => (
          <Stack key={label} direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
            <Box sx={{ width: 14, height: 2, bgcolor: c }} /><Typography variant="caption">{label} used</Typography>
          </Stack>
        ))}
      </Stack>
      <svg viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label="Space used over time" onMouseLeave={() => setHover(null)}
        onMouseMove={(e) => {
          const box = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
          const x = ((e.clientX - box.left) / box.width) * W;
          setHover(Math.max(0, Math.min(days.length - 1, Math.round(((x - PAD.l) / (W - PAD.l - PAD.r)) * (days.length - 1)))));
        }}>
        <Axes n={days.length} label={(i) => days[i].snapshotOn.slice(5)} />
        <path d={line((d) => d.positionsPct)} fill="none" stroke={blue} strokeWidth={2} strokeLinejoin="round" />
        <path d={line((d) => d.cubePct)} fill="none" stroke={orange} strokeWidth={2} strokeLinejoin="round" />
        {h && hover != null && <line x1={px(hover, days.length)} x2={px(hover, days.length)} y1={PAD.t} y2={py(0)} stroke={theme.palette.text.secondary} strokeDasharray="3 3" />}
      </svg>
      <Typography variant="caption" color="text.secondary" sx={{ minHeight: 20, display: 'block' }}>
        {h ? `${h.snapshotOn}: positions ${h.positionsPct ?? '–'}%, cube ${h.cubePct ?? '–'}%` : 'Daily snapshots'}
      </Typography>
    </Box>
  );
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
  if (!canLock) return <Chip size="small" label={row.abcClass + (row.classLocked ? ' (locked)' : '')} />;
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
  return (
    <Stack spacing={2}>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center', flexWrap: 'wrap' }}>
        <WarehousePicker warehouses={warehouses} value={warehouseId} onChange={setWarehouseId} />
        {manage && <Button variant="contained" onClick={run}>Run now</Button>}
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/velocity?${q}&format=csv`, `abc-${warehouseId}.csv`).catch((e) => setError(errorMessage(e)))}>CSV</Button>
        {r && <Typography variant="body2" color="text.secondary">
          By {r.settings.basis.toLowerCase().replace('_', ' ')} over {r.settings.windowDays} days · A to {r.settings.aPct}%, B to {r.settings.bPct}%
          {r.computedAt ? ` · computed ${new Date(r.computedAt).toLocaleString()}` : ' · not computed yet'}
        </Typography>}
      </Stack>
      {message && <Alert severity="success" onClose={() => setMessage('')}>{message}</Alert>}
      {error && <Alert severity="error" onClose={() => setError('')}>{error}</Alert>}
      {r && (
        <Stack direction={{ xs: 'column', md: 'row' }} spacing={3}>
          <Box sx={{ flex: 1 }}><ParetoChart report={r} /></Box>
          <Table size="small" sx={{ flex: 1, alignSelf: 'flex-start' }}>
            <TableHead><TableRow><TableCell>Class</TableCell><TableCell align="right">SKUs</TableCell><TableCell align="right">Pick lines</TableCell>
              <TableCell align="right">Units</TableCell>{money && <TableCell align="right">Value</TableCell>}</TableRow></TableHead>
            <TableBody>
              {r.classes.map((c) => (
                <TableRow key={c.abcClass}>
                  <TableCell>{c.abcClass}</TableCell><TableCell align="right">{c.skus}</TableCell>
                  <TableCell align="right">{c.pickLines} ({c.shareOfLines}%)</TableCell><TableCell align="right">{c.units} ({c.shareOfUnits}%)</TableCell>
                  {money && <TableCell align="right">{c.value?.toLocaleString(undefined, { style: 'currency', currency: 'USD' }) ?? '–'}</TableCell>}
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Stack>
      )}
      {r && r.changes.length > 0 && (
        <Typography variant="body2">Class changes: {r.changes.slice(0, 20).map((c) => `${c.sku} ${c.oldClass ?? '–'}→${c.newClass}`).join(', ')}{r.changes.length > 20 ? ` and ${r.changes.length - 20} more` : ''}</Typography>
      )}
      <Stack direction="row" spacing={2}>
        <TextField select size="small" label="Class" value={cls} onChange={(e) => setCls(e.target.value)} sx={{ minWidth: 100 }}>
          <MenuItem value="">All</MenuItem>{['A', 'B', 'C', 'N'].map((c) => <MenuItem key={c} value={c}>{c}</MenuItem>)}
        </TextField>
        <TextField size="small" label="SKU" value={sku} onChange={(e) => setSku(e.target.value)} />
      </Stack>
      <Table size="small">
        <TableHead><TableRow><TableCell>Rank</TableCell><TableCell>SKU</TableCell><TableCell>Class</TableCell><TableCell align="right">Pick lines</TableCell>
          <TableCell align="right">Units</TableCell><TableCell align="right">Orders</TableCell><TableCell align="right">Per day</TableCell>
          {money && <TableCell align="right">Value</TableCell>}</TableRow></TableHead>
        <TableBody>
          {(rows.data?.rows ?? []).length === 0 && <TableRow><TableCell colSpan={8}>No SKUs ranked{r?.computedAt ? '' : ': run the analysis'}.</TableCell></TableRow>}
          {(rows.data?.rows ?? []).map((v) => (
            <TableRow key={v.sku}>
              <TableCell>{v.rank || '–'}</TableCell>
              <TableCell>{v.sku}{v.itemName ? ` · ${v.itemName}` : ''}</TableCell>
              <TableCell><ClassChip row={v} canLock={manage} onChanged={(m) => { setMessage(m); refresh(); }} /></TableCell>
              <TableCell align="right">{v.pickLines}</TableCell><TableCell align="right">{v.units}</TableCell>
              <TableCell align="right">{v.orders}</TableCell><TableCell align="right">{v.avgDailyUnits}</TableCell>
              {money && <TableCell align="right">{v.value ?? '–'}</TableCell>}
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {rows.data && rows.data.total > rows.data.rows.length && <Typography variant="caption" color="text.secondary">First {rows.data.rows.length} of {rows.data.total}; the CSV has them all.</Typography>}
    </Stack>
  );
}

const pctText = (v?: number | null) => v == null ? '–' : `${v}%`;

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
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/space/utilization?warehouseId=${warehouseId}&groupBy=${groupBy}&format=csv`, `space-${warehouseId}.csv`).catch((e) => setError(errorMessage(e)))}>CSV</Button>
        {can('MANAGE_SETTINGS') && <Button onClick={snapshot}>Take snapshot now</Button>}
      </Stack>
      {message && <Alert severity="success" onClose={() => setMessage('')}>{message}</Alert>}
      {error && <Alert severity="error" onClose={() => setError('')}>{error}</Alert>}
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
      <Table size="small">
        <TableHead><TableRow><TableCell>{groupBy === 'type' ? 'Type' : groupBy === 'location' ? 'Location' : 'Region'}</TableCell>
          <TableCell align="right">Locations (empty)</TableCell><TableCell align="right">Positions</TableCell><TableCell align="right">Cube</TableCell>
          <TableCell align="right">Weight</TableCell><TableCell align="right">Size unknown</TableCell></TableRow></TableHead>
        <TableBody>
          {(u?.groups ?? []).map((g) => (
            <TableRow key={g.key ?? ''} hover={groupBy === 'region'} sx={{ cursor: groupBy === 'region' ? 'pointer' : undefined }}
              selected={groupBy === 'region' && region === (g.key ?? '')} onClick={() => groupBy === 'region' && setRegion(region === (g.key ?? '') ? '' : g.key ?? '')}>
              <TableCell>{g.key || '(none)'}</TableCell>
              <TableCell align="right">{g.locations} ({g.locationsEmpty})</TableCell>
              <TableCell align="right">{g.positionsUsed} / {g.positionsCapacity} · {pctText(g.positionsPct)} {full(g.positionsPct) && <Chip size="small" color="warning" label="nearly full" />}</TableCell>
              <TableCell align="right">{pctText(g.cubePct)} {full(g.cubePct) && <Chip size="small" color="warning" label="nearly full" />}</TableCell>
              <TableCell align="right">{g.weightUsed}{g.weightUnknownUnits ? ` (+${g.weightUnknownUnits} units unknown)` : ''}</TableCell>
              <TableCell align="right">{g.locationsUnknownSize} loc · {g.cubeUnknownUnits} units</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <Typography variant="subtitle2">Space used over 90 days{region ? ` · ${region}` : ' · whole warehouse'}{groupBy === 'region' ? ' (click a region to see its own)' : ''}</Typography>
      <TrendChart days={history.data ?? []} />
    </Stack>
  );
}
