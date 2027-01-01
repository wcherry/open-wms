/** People → Labor (design.md §21.2, §21.3): who is doing what now, performance and utilization,
 * the labor standards, and the plan (hours needed against scheduled per shift). Supervisors (MANAGE_WORKFORCE) see everyone and edit the standards; a
 * worker sees their own numbers only. */
import React, { useMemo, useState } from 'react';
import {
  Alert, Button, Chip, LinearProgress, Stack, Tab, Table, TableBody, TableCell, TableHead, TableRow, Tabs, TextField, Tooltip, Typography,
} from '@mui/material';
import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import { TASK_KINDS, age } from './TasksPage';
import type { LaborPlan, LaborStandard, LaborStandards, LiveWorker, PerformanceReport, PerformanceRow, ShiftPlan } from './api-types';
import { localeSettings } from './locale';
import { addDays, localToday } from './zonedTime';
import {
  DataTable, DateField, ErrorAlert, Loading, PageHeader, Section, SelectField, WarehouseSelect, formatDay, formatTime, type Column,
} from './ui';

const kindLabel = (k: string) => (k === 'PUTAWAY' ? 'put away' : k.toLowerCase());

/** "1 h 5 min", "12 min" or "40 s" for a number of seconds. */
export function duration(seconds?: number | null): string {
  if (seconds == null) return '—';
  const s = Math.round(seconds);
  if (s < 60) return `${s} s`;
  const minutes = Math.round(s / 60);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${minutes % 60} min` : ''}`;
}

const pct = (v?: number | null) => (v == null ? '—' : `${v}%`);
const hours = (s?: number | null) => (s == null ? '—' : (s / 3600).toFixed(1));

/** Performance as a bar: 100% (at standard) is the middle; green above, orange below. */
function PerformanceBar({ value }: { value?: number | null }) {
  if (value == null) return <>—</>;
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
  const workers = live.data ?? [];
  const idle = workers.filter((w) => w.idleMinutes != null).length;
  const columns: Column<LiveWorker>[] = [
    { id: 'name', header: 'Worker', sortable: true },
    { id: 'doing', header: 'Doing', cell: (w) => { const d = doing(w); return <Chip size="small" variant="outlined" color={d.color} label={d.label} />; } },
    { id: 'for', header: 'For', cell: (w) => {
      const since = w.taskId ? w.taskSince : w.activity?.startedAt;
      const over = w.taskId && w.taskSince && w.taskStandardSeconds != null && (now - new Date(w.taskSince).getTime()) / 1000 > w.taskStandardSeconds;
      return (
        <Typography variant="body2" component="span" sx={{ color: over ? 'error.main' : undefined }}>
          {since ? age(since, now) : ''}
          {w.taskId && w.taskStandardSeconds != null ? ` of ${duration(w.taskStandardSeconds)} standard` : ''}
        </Typography>
      );
    } },
    { id: 'clockedInAt', header: 'Clocked in', cell: (w) => formatTime(w.clockedInAt, warehouseId) },
    { id: 'tasks', header: 'Tasks today', numeric: true, sortable: true, sortValue: (w) => w.today.tasks, cell: (w) => w.today.tasks },
    { id: 'performance', header: 'Performance today', sortable: true, sortValue: (w) => w.today.performance ?? -1, cell: (w) => <PerformanceBar value={w.today.performance} /> },
    { id: 'utilization', header: 'Utilization', numeric: true, cell: (w) => pct(w.today.utilization) },
  ];
  return (
    <Section subtitle={live.data && `${workers.length} at work · ${workers.filter((w) => w.taskId).length} on a task · ${workers.filter((w) => w.activity).length} on indirect work · ${idle} idle`}>
      <DataTable label="Who is doing what" columns={columns} rows={live.data} rowKey={(w) => w.userId} loading={live.isPending}
        error={live.error} onRetry={() => live.refetch()} empty="Nobody is clocked in." />
    </Section>
  );
}

// ------------------------------------------------------------------------------ performance

const GROUPS = [
  { value: 'worker', label: 'Worker' },
  { value: 'team', label: 'Team (shift)' },
  { value: 'kind', label: 'Kind of work' },
  { value: 'day', label: 'Day' },
];

/** Performance and utilization; with `userId`, one worker's (the Workers dialog's Performance tab, KI-99). */
export function PerformanceView({ warehouseId, manage, userId }: { warehouseId: number, manage: boolean, userId?: number }) {
  const [today] = useState(() => localToday(localeSettings().timeZone));
  const [from, setFrom] = useState(addDays(today, -6));
  const [to, setTo] = useState(today);
  const [groupBy, setGroupBy] = useState(manage ? 'worker' : 'day');
  const query = `warehouseId=${warehouseId}&from=${from}&to=${to}&groupBy=${groupBy}${userId ? `&userId=${userId}` : ''}`;
  const report = useQuery({
    queryKey: ['labor', 'performance', query],
    queryFn: () => api<PerformanceReport>('GET', `/api/labor/performance?${query}`),
  });
  const byKind = groupBy === 'kind';
  const data = report.data;
  // The total goes last, in bold; the columns don't sort so it stays there.
  type Row = PerformanceRow & { total?: boolean };
  const rows: Row[] | undefined = data && (data.rows.length > 1 ? [...data.rows, { ...data.total, key: '__total', total: true }] : data.rows);
  const bold = (r: Row, v: React.ReactNode) => (r.total ? <strong>{v}</strong> : v);
  const columns: Column<Row>[] = [
    { id: 'label', header: GROUPS.find((g) => g.value === groupBy)?.label ?? '', cell: (r) => bold(r, byKind && !r.total ? kindLabel(r.label) : r.label) },
    { id: 'tasks', header: 'Tasks', numeric: true, cell: (r) => bold(r, r.tasks) },
    { id: 'units', header: 'Units', numeric: true, cell: (r) => bold(r, r.units) },
    { id: 'lines', header: 'Lines', numeric: true, cell: (r) => bold(r, r.lines) },
    { id: 'performance', header: 'Performance', cell: (r) => <PerformanceBar value={r.performance} /> },
    { id: 'utilization', header: 'Utilization', numeric: true, hide: byKind, cell: (r) => bold(r, pct(r.utilization)) },
    { id: 'unitsPerHour', header: 'Units / h', numeric: true, cell: (r) => bold(r, r.unitsPerHour ?? '—') },
    { id: 'direct', header: 'Task h', numeric: true, cell: (r) => bold(r, hours(r.directSeconds)) },
    { id: 'clocked', header: 'Clocked h', numeric: true, hide: byKind, cell: (r) => bold(r, hours(r.clockedSeconds)) },
    { id: 'indirect', header: 'Indirect h', numeric: true, hide: byKind, cell: (r) => bold(r, hours(r.indirectSeconds)) },
    { id: 'unaccounted', header: 'Unaccounted h', numeric: true, hide: byKind, cell: (r) => bold(r, hours(r.unaccountedSeconds)) },
    { id: 'errors', header: 'Errors', numeric: true, cell: (r) => (
      <Tooltip title={`${r.shorts} short, ${r.refusedScans} refused scans`}><span>{bold(r, r.shorts + r.refusedScans)}</span></Tooltip>
    ) },
  ];
  return (
    <Section subtitle="Performance: standard time earned ÷ time on tasks (100% is at standard). Utilization: time on tasks ÷ time clocked in. Days are UTC.">
      <Stack direction="row" spacing={2} sx={{ mb: 2, flexWrap: 'wrap', alignItems: 'center', rowGap: 1 }}>
        <DateField label="From" value={from} onChange={(d) => d && setFrom(d)} max={to} />
        <DateField label="To" value={to} onChange={(d) => d && setTo(d)} min={from} />
        <SelectField label="Group by" value={groupBy} onChange={(v) => v && setGroupBy(v)} minWidth={160}
          options={GROUPS.filter((g) => manage || (g.value !== 'worker' && g.value !== 'team'))} />
      </Stack>
      <DataTable label="Labor performance" columns={columns} rows={rows} rowKey={(r) => r.key} loading={report.isPending}
        error={report.error} onRetry={() => report.refetch()} empty="No work recorded in this period."
        csvHref={`/api/labor/performance?${query}&format=csv`} />
    </Section>
  );
}

// ------------------------------------------------------------------------------ standards

type Draft = { baseSeconds: string, perUnitSeconds: string, perLineSeconds: string, perDistanceSeconds: string };
const FIELDS: [keyof Draft, string][] = [['baseSeconds', 'Base s'], ['perUnitSeconds', 's / unit'], ['perLineSeconds', 's / line'], ['perDistanceSeconds', 's / metre']];

function StandardRow({ kind, standard, warehouseId, onSaved, setError }: {
  kind: string, standard?: LaborStandard, warehouseId: number, onSaved: () => void, setError: (e: unknown) => void,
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
  }).then(() => { setError(null); onSaved(); }).catch(setError);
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
        <Chip size="small" variant="outlined" color={standard?.source === 'ENGINEERED' ? 'primary' : 'default'}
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

function StandardsView({ warehouseId }: { warehouseId: number }) {
  const client = useQueryClient();
  const [error, setError] = useState<unknown>(null);
  const standards = useQuery({
    queryKey: ['labor', 'standards', warehouseId],
    queryFn: () => api<LaborStandards>('GET', `/api/labor/standards?warehouseId=${warehouseId}`),
  });
  if (standards.error) return <ErrorAlert error={standards.error} onRetry={() => standards.refetch()} />;
  if (!standards.data) return <Loading label="Loading the standards" />;
  const inUse = (k: string) => standards.data.inUse.find((s) => s.kind === k);
  return (
    <Section subtitle="How long a task should take: base + per unit + per line + per metre walked. A standard you enter (engineered) is used over the historical
        one, the median time of recent tasks (setting labor_history_days), refreshed weekly. Tasks already done keep the standard they were done under.">
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      {/* An editable grid (a field in every cell), so a plain table rather than DataTable. */}
      <Table size="small" aria-label="Labor standards">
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
    </Section>
  );
}

// ------------------------------------------------------------------------------ plan

/** A shift with `extra` workers added (or taken away, negative): the what-if. */
export function withExtra(s: ShiftPlan, extra: number): ShiftPlan {
  const workers = Math.max(0, s.workers + extra);
  const scheduledHours = Math.round(workers * s.hoursPerWorker * 100) / 100;
  return { ...s, workers, scheduledHours, gapHours: Math.round((scheduledHours - s.neededHours) * 100) / 100, gapPeople: workers - s.peopleNeeded };
}

const signed = (v: number, unit = '') => `${v > 0 ? '+' : ''}${v}${unit}`;

function PlanView({ warehouseId }: { warehouseId: number }) {
  const [utilization, setUtilization] = useState('');
  const [extra, setExtra] = useState<Record<number, number>>({});
  const u = Number(utilization);
  const valid = utilization === '' || (u >= 5 && u <= 100);
  const query = `warehouseId=${warehouseId}${utilization && valid ? `&utilization=${u}` : ''}`;
  const plan = useQuery({
    queryKey: ['labor', 'plan', query],
    queryFn: () => api<LaborPlan>('GET', `/api/labor/plan?${query}`),
    refetchInterval: 5 * 60_000,
    placeholderData: keepPreviousData,
  });
  if (plan.error) return <ErrorAlert error={plan.error} onRetry={() => plan.refetch()} />;
  if (!plan.data) return <Loading label="Loading the plan" />;
  const p = plan.data;
  const shifts = p.shifts.map((s) => withExtra(s, extra[s.id] ?? 0));
  const adjust = (id: number, by: number) => setExtra((e) => ({ ...e, [id]: (e[id] ?? 0) + by }));
  const label = (s: ShiftPlan) => `${s.date} shift ${s.number}`;
  const columns: Column<ShiftPlan>[] = [
    { id: 'date', header: 'Day', cell: (s) => formatDay(s.date, { weekday: 'short', month: 'numeric', day: 'numeric' }) },
    { id: 'number', header: 'Shift' },
    { id: 'kinds', header: 'Work', cell: (s) => (
      <Stack direction="row" spacing={0.5} sx={{ flexWrap: 'wrap', rowGap: 0.5 }}>
        {s.kinds.map((k) => (
          <Tooltip key={k.kind} title={`${k.tasks} tasks, ${k.units} units known; usually ${k.baselineHours} h; ${k.ableWorkers} scheduled may do it`}>
            <Chip size="small" variant="outlined" color={k.tasks > 0 && k.ableWorkers === 0 ? 'warning' : 'default'}
              label={`${kindLabel(k.kind)} ${Math.max(k.requiredHours, k.baselineHours)} h`} />
          </Tooltip>
        ))}
      </Stack>
    ) },
    { id: 'requiredHours', header: 'Known h', numeric: true },
    { id: 'baselineHours', header: 'Usual h', numeric: true },
    { id: 'neededHours', header: 'Needed h', numeric: true },
    { id: 'workers', header: 'Workers', align: 'center', cell: (s) => (
      <Stack direction="row" sx={{ alignItems: 'center', justifyContent: 'center', whiteSpace: 'nowrap' }}>
        <Button size="small" sx={{ minWidth: 28 }} aria-label={`Fewer workers ${label(s)}`} onClick={() => adjust(s.id, -1)} disabled={s.workers === 0}>−</Button>
        {s.workers}
        <Button size="small" sx={{ minWidth: 28 }} aria-label={`More workers ${label(s)}`} onClick={() => adjust(s.id, 1)}>+</Button>
      </Stack>
    ) },
    { id: 'scheduledHours', header: 'Scheduled h', numeric: true },
    { id: 'peopleNeeded', header: 'People needed', numeric: true },
    { id: 'gap', header: 'Gap', numeric: true, cell: (s) => (
      <Typography component="output" variant="body2" aria-label={`Gap ${label(s)}`} sx={{ color: s.gapPeople < 0 ? 'error.main' : 'success.main', fontWeight: 600 }}>
        {signed(s.gapPeople)} ({signed(s.gapHours, ' h')})
      </Typography>
    ) },
  ];
  return (
    <Section>
      <Stack direction="row" spacing={2} sx={{ mb: 1, flexWrap: 'wrap', alignItems: 'center' }}>
        <TextField size="small" label="Utilization %" value={utilization} onChange={(e) => setUtilization(e.target.value)} error={!valid}
          placeholder={String(p.utilization)} helperText={valid ? undefined : '5 to 100'} sx={{ width: 140 }} slotProps={{ htmlInput: { 'aria-label': 'Utilization %' } }} />
        <Typography variant="body2" color="text.secondary" sx={{ flex: 1, minWidth: 240 }}>
          Planning at {p.utilization}% utilization{p.historicalUtilization != null && ` (the last four weeks: ${p.historicalUtilization}%)`}; {p.breakMinutes} min break a shift.
          Known work at the standards; "usual" is the same shift on the last four same weekdays. Use + and − to try more or fewer workers.
        </Typography>
        {Object.keys(extra).length > 0 && <Button size="small" onClick={() => setExtra({})}>Reset workers</Button>}
      </Stack>
      {p.unplacedHours > 0 && <Alert severity="warning" sx={{ mb: 1 }}>{p.unplacedHours} h of known work falls in no scheduled shift.</Alert>}
      <DataTable label="Labor plan by shift" columns={columns} rows={shifts} rowKey={(s) => s.id} empty="No shifts scheduled in these days."
        rowTone={(s) => (s.gapPeople < 0 ? 'warning' : undefined)} />
    </Section>
  );
}

// ------------------------------------------------------------------------------ the page

export default function LaborPage() {
  const { can } = useAuth();
  const manage = can('MANAGE_WORKFORCE');
  const [tab, setTab] = useState(0);
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const tabs = useMemo(() => (manage ? ['Live', 'Performance', 'Plan', 'Standards'] : ['My performance']), [manage]);
  const current = tabs[Math.min(tab, tabs.length - 1)];
  const wid = warehouseId ?? 0;
  return (
    <Page>
      <PageHeader title="Labor">
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
      </PageHeader>
      <Tabs value={Math.min(tab, tabs.length - 1)} onChange={(_, v) => setTab(v)} sx={{ mb: 1 }}>
        {tabs.map((t) => <Tab key={t} label={t} />)}
      </Tabs>
      {current === 'Live' && <LiveView warehouseId={wid} />}
      {(current === 'Performance' || current === 'My performance') && <PerformanceView warehouseId={wid} manage={manage} />}
      {current === 'Plan' && <PlanView warehouseId={wid} />}
      {current === 'Standards' && <StandardsView warehouseId={wid} />}
    </Page>
  );
}
