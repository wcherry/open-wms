/** People → Labor (design.md §21.2): who is doing what now, performance and utilization, and
 * the labor standards. Supervisors (MANAGE_WORKFORCE) see everyone and edit the standards; a
 * worker sees their own numbers only. */
import React, { useMemo, useState } from 'react';
import {
  Alert, Box, Button, Chip, FormControl, InputLabel, LinearProgress, MenuItem, Paper, Select, Stack, Tab, Table, TableBody, TableCell,
  TableHead, TableRow, Tabs, TextField, Tooltip, Typography,
} from '@mui/material';
import { Download } from '@mui/icons-material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage, fetchAll } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import { download } from './ReportsPage';
import { TASK_KINDS, age } from './TasksPage';
import type { LaborStandard, LaborStandards, LiveWorker, PerformanceReport, PerformanceRow } from './api-types';
import type { BaseProps, Warehouse } from './schema';

const kindLabel = (k: string) => (k === 'PUTAWAY' ? 'put away' : k.toLowerCase());

/** "1 h 5 min", "12 min" or "40 s" for a number of seconds. */
export function duration(seconds?: number | null): string {
  if (seconds == null) return '–';
  const s = Math.round(seconds);
  if (s < 60) return `${s} s`;
  const minutes = Math.round(s / 60);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${minutes % 60} min` : ''}`;
}

const pct = (v?: number | null) => (v == null ? '–' : `${v}%`);
const hours = (s?: number | null) => (s == null ? '–' : (s / 3600).toFixed(1));
const isoDay = (d: Date) => d.toISOString().slice(0, 10);

/** Performance as a bar: 100% (at standard) is the middle; green above, orange below. */
function PerformanceBar({ value }: { value?: number | null }) {
  if (value == null) return <>–</>;
  return (
    <Stack direction="row" spacing={1} sx={{ alignItems: 'center', minWidth: 120 }}>
      <LinearProgress variant="determinate" value={Math.min(100, value / 2)} color={value >= 100 ? 'success' : value >= 80 ? 'primary' : 'warning'}
        sx={{ flex: 1, height: 8, borderRadius: 4 }} aria-label={`Performance ${value}%`} />
      <Typography variant="body2" sx={{ width: 52, textAlign: 'right' }}>{value}%</Typography>
    </Stack>
  );
}

// ------------------------------------------------------------------------------ live

/** What the worker is doing, in words, with a colour for the chip. */
export function doing(w: LiveWorker): { label: string, color: 'default' | 'primary' | 'info' | 'warning' } {
  if (w.taskId) return { label: w.taskTitle ?? `${kindLabel(w.taskKind ?? '')} task ${w.taskId}`, color: 'primary' };
  if (w.activity) return { label: kindLabel(w.activity.activity), color: 'info' };
  if (w.idleMinutes != null) return { label: `idle ${duration(w.idleMinutes * 60)}`, color: 'warning' };
  return { label: 'not clocked in', color: 'default' };
}

function LiveView({ warehouseId }: { warehouseId: number }) {
  const live = useQuery({
    queryKey: ['labor', 'live', warehouseId],
    queryFn: () => api<LiveWorker[]>('GET', `/api/labor/live?warehouseId=${warehouseId}`),
    refetchInterval: 30_000,
  });
  const now = Date.now();
  if (live.error) return <Alert severity="error">{errorMessage(live.error)}</Alert>;
  if (!live.data) return <LinearProgress />;
  const workers = live.data;
  const idle = workers.filter((w) => w.idleMinutes != null).length;
  return (
    <Paper sx={{ p: 2 }}>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
        {workers.length} at work · {workers.filter((w) => w.taskId).length} on a task · {workers.filter((w) => w.activity).length} on indirect work · {idle} idle
      </Typography>
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>Worker</TableCell><TableCell>Doing</TableCell><TableCell>For</TableCell><TableCell>Clocked in</TableCell>
            <TableCell align="right">Tasks today</TableCell><TableCell>Performance today</TableCell><TableCell align="right">Utilization</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {workers.length === 0 && <TableRow><TableCell colSpan={7}>Nobody is clocked in.</TableCell></TableRow>}
          {workers.map((w) => {
            const d = doing(w);
            const since = w.taskId ? w.taskSince : w.activity?.startedAt;
            const over = w.taskId && w.taskSince && w.taskStandardSeconds != null && (now - new Date(w.taskSince).getTime()) / 1000 > w.taskStandardSeconds;
            return (
              <TableRow key={w.userId}>
                <TableCell>{w.name}</TableCell>
                <TableCell><Chip size="small" color={d.color} label={d.label} /></TableCell>
                <TableCell sx={{ color: over ? 'error.main' : undefined }}>
                  {since ? age(since, now) : ''}
                  {w.taskId && w.taskStandardSeconds != null ? ` of ${duration(w.taskStandardSeconds)} standard` : ''}
                </TableCell>
                <TableCell>{w.clockedInAt ? new Date(w.clockedInAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '–'}</TableCell>
                <TableCell align="right">{w.today.tasks}</TableCell>
                <TableCell><PerformanceBar value={w.today.performance} /></TableCell>
                <TableCell align="right">{pct(w.today.utilization)}</TableCell>
              </TableRow>
            );
          })}
        </TableBody>
      </Table>
    </Paper>
  );
}

// ------------------------------------------------------------------------------ performance

const GROUPS = [
  { value: 'worker', label: 'Worker' },
  { value: 'team', label: 'Team (shift)' },
  { value: 'kind', label: 'Kind of work' },
  { value: 'day', label: 'Day' },
];

function PerformanceView({ warehouseId, manage, setError }: { warehouseId: number, manage: boolean, setError: (e: string) => void }) {
  const today = new Date();
  const [from, setFrom] = useState(isoDay(new Date(today.getTime() - 6 * 86_400_000)));
  const [to, setTo] = useState(isoDay(today));
  const [groupBy, setGroupBy] = useState(manage ? 'worker' : 'day');
  const query = `warehouseId=${warehouseId}&from=${from}&to=${to}&groupBy=${groupBy}`;
  const report = useQuery({
    queryKey: ['labor', 'performance', query],
    queryFn: () => api<PerformanceReport>('GET', `/api/labor/performance?${query}`),
  });
  const byKind = groupBy === 'kind';
  const row = (r: PerformanceRow, total = false) => (
    <TableRow key={r.key} sx={total ? { '& td': { fontWeight: 700 } } : undefined}>
      <TableCell>{groupBy === 'kind' && !total ? kindLabel(r.label) : r.label}</TableCell>
      <TableCell align="right">{r.tasks}</TableCell>
      <TableCell align="right">{r.units}</TableCell>
      <TableCell align="right">{r.lines}</TableCell>
      <TableCell><PerformanceBar value={r.performance} /></TableCell>
      {!byKind && <TableCell align="right">{pct(r.utilization)}</TableCell>}
      <TableCell align="right">{r.unitsPerHour ?? '–'}</TableCell>
      <TableCell align="right">{hours(r.directSeconds)}</TableCell>
      {!byKind && <TableCell align="right">{hours(r.clockedSeconds)}</TableCell>}
      {!byKind && <TableCell align="right">{hours(r.indirectSeconds)}</TableCell>}
      {!byKind && <TableCell align="right">{hours(r.unaccountedSeconds)}</TableCell>}
      <TableCell align="right">
        <Tooltip title={`${r.shorts} short, ${r.refusedScans} refused scans`}><span>{r.shorts + r.refusedScans}</span></Tooltip>
      </TableCell>
    </TableRow>
  );
  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={2} useFlexGap sx={{ mb: 2, flexWrap: 'wrap', alignItems: 'center' }}>
        <TextField size="small" type="date" label="From" value={from} onChange={(e) => setFrom(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField size="small" type="date" label="To" value={to} onChange={(e) => setTo(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <FormControl size="small" sx={{ minWidth: 160 }}>
          <InputLabel id="group-by">Group by</InputLabel>
          <Select labelId="group-by" label="Group by" value={groupBy} onChange={(e) => setGroupBy(e.target.value)}>
            {GROUPS.filter((g) => manage || g.value !== 'worker' && g.value !== 'team').map((g) => <MenuItem key={g.value} value={g.value}>{g.label}</MenuItem>)}
          </Select>
        </FormControl>
        <Button startIcon={<Download />} onClick={() => download(`/api/labor/performance?${query}&format=csv`, `labor-${groupBy}-${from}-to-${to}.csv`)
          .catch((e) => setError(errorMessage(e)))}>CSV</Button>
        <Typography variant="caption" color="text.secondary" sx={{ flex: 1, minWidth: 240 }}>
          Performance: standard time earned ÷ time on tasks (100% is at standard). Utilization: time on tasks ÷ time clocked in. Days are UTC.
        </Typography>
      </Stack>
      {report.error && <Alert severity="error">{errorMessage(report.error)}</Alert>}
      {!report.data ? <LinearProgress /> : (
        <Box sx={{ overflowX: 'auto' }}>
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>{GROUPS.find((g) => g.value === groupBy)?.label}</TableCell>
                <TableCell align="right">Tasks</TableCell><TableCell align="right">Units</TableCell><TableCell align="right">Lines</TableCell>
                <TableCell>Performance</TableCell>
                {!byKind && <TableCell align="right">Utilization</TableCell>}
                <TableCell align="right">Units / h</TableCell>
                <TableCell align="right">Task h</TableCell>
                {!byKind && <TableCell align="right">Clocked h</TableCell>}
                {!byKind && <TableCell align="right">Indirect h</TableCell>}
                {!byKind && <TableCell align="right">Unaccounted h</TableCell>}
                <TableCell align="right">Errors</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {report.data.rows.length === 0 && <TableRow><TableCell colSpan={12}>No work recorded in this period.</TableCell></TableRow>}
              {report.data.rows.map((r) => row(r))}
              {report.data.rows.length > 1 && row(report.data.total, true)}
            </TableBody>
          </Table>
        </Box>
      )}
    </Paper>
  );
}

// ------------------------------------------------------------------------------ standards

type Draft = { baseSeconds: string, perUnitSeconds: string, perLineSeconds: string, perDistanceSeconds: string };
const FIELDS: [keyof Draft, string][] = [['baseSeconds', 'Base s'], ['perUnitSeconds', 's / unit'], ['perLineSeconds', 's / line'], ['perDistanceSeconds', 's / metre']];

function StandardRow({ kind, standard, warehouseId, onSaved, setError }: {
  kind: string, standard?: LaborStandard, warehouseId: number, onSaved: () => void, setError: (e: string) => void,
}) {
  const initial = (s?: LaborStandard): Draft => ({
    baseSeconds: String(s?.baseSeconds ?? 0), perUnitSeconds: String(s?.perUnitSeconds ?? 0),
    perLineSeconds: String(s?.perLineSeconds ?? 0), perDistanceSeconds: String(s?.perDistanceSeconds ?? 0),
  });
  const [draft, setDraft] = useState<Draft>(initial(standard));
  React.useEffect(() => setDraft(initial(standard)), [standard?.id]);
  const changed = FIELDS.some(([f]) => Number(draft[f]) !== (standard?.[f] ?? 0));
  const save = (clear: boolean) => api('PUT', '/api/labor/standards', {
    warehouseId, kind, clear, ...Object.fromEntries(FIELDS.map(([f]) => [f, Number(draft[f]) || 0])),
  }).then(() => { setError(''); onSaved(); }).catch((e) => setError(errorMessage(e)));
  const engineered = standard?.source === 'ENGINEERED' && standard.warehouseId === warehouseId;
  return (
    <TableRow>
      <TableCell>{kindLabel(kind)}</TableCell>
      {FIELDS.map(([f, label]) => (
        <TableCell key={f}>
          <TextField size="small" type="number" value={draft[f]} onChange={(e) => setDraft({ ...draft, [f]: e.target.value })}
            slotProps={{ htmlInput: { min: 0, step: 'any', 'aria-label': `${kindLabel(kind)} ${label}` } }} sx={{ width: 96 }} />
        </TableCell>
      ))}
      <TableCell>
        <Chip size="small" color={standard?.source === 'ENGINEERED' ? 'primary' : 'default'}
          label={!standard ? 'none' : standard.source === 'ENGINEERED' ? 'engineered'
            : standard.samples > 0 ? `historical, ${standard.samples} tasks` : 'starting point'} />
        {standard && standard.warehouseId === 0 && warehouseId !== 0 && <Typography variant="caption" color="text.secondary"> all warehouses</Typography>}
      </TableCell>
      <TableCell>
        <Button size="small" disabled={!changed} onClick={() => save(false)}>Save</Button>
        {engineered && <Button size="small" color="warning" onClick={() => save(true)}>Use historical</Button>}
      </TableCell>
    </TableRow>
  );
}

function StandardsView({ warehouseId, setError }: { warehouseId: number, setError: (e: string) => void }) {
  const client = useQueryClient();
  const standards = useQuery({
    queryKey: ['labor', 'standards', warehouseId],
    queryFn: () => api<LaborStandards>('GET', `/api/labor/standards?warehouseId=${warehouseId}`),
  });
  if (!standards.data) return <LinearProgress />;
  const inUse = (k: string) => standards.data.inUse.find((s) => s.kind === k);
  return (
    <Paper sx={{ p: 2 }}>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
        How long a task should take: base + per unit + per line + per metre walked. A standard you enter (engineered) is used over the historical
        one, the median time of recent tasks (setting labor_history_days), refreshed weekly. Tasks already done keep the standard they were done under.
      </Typography>
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>Kind</TableCell>{FIELDS.map(([f, label]) => <TableCell key={f}>{label}</TableCell>)}<TableCell>In use</TableCell><TableCell />
          </TableRow>
        </TableHead>
        <TableBody>
          {TASK_KINDS.map((k) => (
            <StandardRow key={k} kind={k} standard={inUse(k)} warehouseId={warehouseId} setError={setError}
              onSaved={() => client.invalidateQueries({ queryKey: ['labor'] })} />
          ))}
        </TableBody>
      </Table>
    </Paper>
  );
}

// ------------------------------------------------------------------------------ the page

export default function LaborPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const manage = can('MANAGE_WORKFORCE');
  const [tab, setTab] = useState(0);
  const [warehouseId, setWarehouseId] = useState(0);
  const [error, setError] = useState('');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => fetchAll('/api/warehouses') as Promise<Warehouse[]> });
  const tabs = useMemo(() => (manage ? ['Live', 'Performance', 'Standards'] : ['My performance']), [manage]);
  const current = tabs[Math.min(tab, tabs.length - 1)];
  void setNotification;
  return (
    <Page>
      <PanelBar title="Labor">
        <FormControl size="small" sx={{ minWidth: 180 }}>
          <InputLabel id="labor-warehouse">Warehouse</InputLabel>
          <Select labelId="labor-warehouse" label="Warehouse" value={warehouseId} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            <MenuItem value={0}>{current === 'Standards' ? 'All warehouses' : 'All'}</MenuItem>
            {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
      </PanelBar>
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}
      <Tabs value={Math.min(tab, tabs.length - 1)} onChange={(_, v) => setTab(v)} sx={{ mb: 1 }}>
        {tabs.map((t) => <Tab key={t} label={t} />)}
      </Tabs>
      {current === 'Live' && <LiveView warehouseId={warehouseId} />}
      {(current === 'Performance' || current === 'My performance') && <PerformanceView warehouseId={warehouseId} manage={manage} setError={setError} />}
      {current === 'Standards' && <StandardsView warehouseId={warehouseId} setError={setError} />}
    </Page>
  );
}
