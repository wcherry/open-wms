/**
 * The report library (agent_docs/design.md §22.2): every registered report with a form for its
 * parameters, the columns and sort to show, CSV or XLSX export, saved views (private or shared)
 * and email schedules of them.
 */
import React, { useEffect, useMemo, useState } from 'react';
import { useParams, useSearchParams } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Box, Button, Checkbox, FormControlLabel, List, ListItemButton, ListItemText, ListSubheader, Stack, Switch, TextField, Typography,
} from '@mui/material';
import DownloadIcon from '@mui/icons-material/Download';
import SaveIcon from '@mui/icons-material/Save';
import ScheduleIcon from '@mui/icons-material/Schedule';
import { api, errorMessage } from './service';
import type {
  ReportColumn, ReportInfo, ReportParam, ReportRecipient, ReportResult, ReportRun, ReportSchedule, ReportView,
} from './api-types';
import {
  DataTable, DetailDialog, EmptyState, ErrorAlert, FormDialog, Loading, SelectField, StatusChip, WarehouseSelect, formatDateTime, formatMoney,
  formatNumber, useConfirm, useNotify, type Column,
} from './ui';
import Page from './components/Page';
import { download } from './ReportsPage';

type Row = Record<string, unknown>;
type Values = Record<string, string>;

const RELATIVE = [
  { value: 'today', label: 'Today' }, { value: 'yesterday', label: 'Yesterday' }, { value: 'today-6', label: '6 days ago' },
  { value: 'today-29', label: '29 days ago' }, { value: 'week_start', label: 'Start of this week' }, { value: 'month_start', label: 'Start of this month' },
  { value: 'last_month_start', label: 'Start of last month' }, { value: 'last_month_end', label: 'End of last month' },
];

/** A cell, formatted by its column's kind. */
export function cellText(value: unknown, kind: string): string {
  if (value == null || value === '') return '—';
  if (typeof value === 'boolean') return value ? 'Yes' : 'No';
  if (typeof value === 'number') {
    if (kind === 'money') return formatMoney(value);
    if (kind === 'percent') return `${formatNumber(value, { maximumFractionDigits: 1 })}%`;
    if (kind === 'fraction') return `${formatNumber(value * 100, { maximumFractionDigits: 1 })}%`;
    if (kind === 'bool') return value ? 'Yes' : 'No';
    return formatNumber(value, { maximumFractionDigits: kind === 'int' ? 0 : 2 });
  }
  if (kind === 'datetime' && typeof value === 'string' && value.length > 10) return formatDateTime(value.includes('T') ? value : `${value.replace(' ', 'T')}Z`);
  return String(value);
}

const numeric = (kind: string) => ['int', 'number', 'money', 'percent', 'fraction'].includes(kind);

function query(values: Values, columns: string[], sort: string, desc: boolean) {
  const q = new URLSearchParams();
  Object.entries(values).forEach(([k, v]) => { if (v !== '') q.set(k, v); });
  if (columns.length) q.set('columns', columns.join(','));
  if (sort) { q.set('sort', sort); if (desc) q.set('desc', 'true'); }
  return q.toString();
}

/** A date parameter: a fixed date, or a day worked out when it runs (what a schedule wants). */
function DateParam({ param, value, onChange }: { param: ReportParam; value: string; onChange: (v: string) => void }) {
  const relative = RELATIVE.some((r) => r.value === value) || /^today-\d+$/.test(value);
  return (
    <Stack direction="row" spacing={1}>
      <SelectField label={param.label} size="small" minWidth={170} value={relative ? (RELATIVE.some((r) => r.value === value) ? value : 'today-29') : 'fixed'}
        options={[...RELATIVE, { value: 'fixed', label: 'A date…' }]} onChange={(v) => onChange(v === 'fixed' ? new Date().toISOString().slice(0, 10) : v ?? param.default)} />
      {!relative && <TextField label={`${param.label} date`} size="small" type="date" value={value} onChange={(e) => onChange(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />}
    </Stack>
  );
}

function ParamField({ param, value, onChange }: { param: ReportParam; value: string; onChange: (v: string) => void }) {
  if (param.kind === 'date') return <DateParam param={param} value={value} onChange={onChange} />;
  if (param.kind === 'warehouse') {
    return <WarehouseSelect label={param.label} size="small" value={Number(value) || null} all={param.required ? undefined : 'All warehouses'} pickFirst={param.required}
      onChange={(id) => onChange(String(id ?? 0))} />;
  }
  if (param.kind === 'select') {
    return <SelectField label={param.label} size="small" minWidth={150} value={value} options={param.options.map((o) => ({ value: o, label: o[0].toUpperCase() + o.slice(1) }))}
      onChange={(v) => onChange(v ?? param.default)} />;
  }
  if (param.kind === 'bool') {
    return <FormControlLabel control={<Switch checked={value === 'true'} onChange={(e) => onChange(e.target.checked ? 'true' : 'false')} />} label={param.label} />;
  }
  return <TextField label={param.label} size="small" value={value} onChange={(e) => onChange(e.target.value)} />;
}

const defaults = (r: ReportInfo): Values => Object.fromEntries(r.params.map((p) => [p.key, p.default]));

/** The report's rows as a table, its columns formatted by kind. */
export function ResultTable({ result }: { result: ReportResult }) {
  const columns: Column<Row>[] = result.columns.map((c: ReportColumn) => ({
    id: c.key, header: c.label, numeric: numeric(c.kind), cell: (r) => cellText(r[c.key], c.kind),
    sortValue: (r) => (r[c.key] as string | number | null | undefined) ?? null,
  }));
  return <DataTable label={result.name} columns={columns} rows={result.rows as Row[]} rowKey={(r) => JSON.stringify(r)} empty="No rows for these parameters." pageSize={50} />;
}

function SaveViewDialog({ report, values, columns, sort, desc, view, onClose, onSaved }: {
  report: ReportInfo; values: Values; columns: string[]; sort: string; desc: boolean; view: ReportView | null; onClose: () => void; onSaved: (id: number) => void;
}) {
  const [name, setName] = useState(view?.mine ? view.name : report.name);
  const [shared, setShared] = useState(view?.mine ? view.shared : false);
  const body = { reportId: report.id, name, params: values, columns, sortColumn: sort || null, sortDesc: desc, shared };
  return (
    <FormDialog open title={view?.mine ? 'Update the view' : 'Save as a view'} submitLabel="Save view" submitDisabled={!name.trim()} onClose={onClose}
      onSubmit={async () => {
        if (view?.mine) { await api('PUT', `/api/report-views/${view.id}`, body); onSaved(view.id); }
        else { const r = await api<{ id: number }>('POST', '/api/report-views', body); onSaved(r.id); }
      }}>
      <Stack spacing={2}>
        <TextField label="Name" value={name} onChange={(e) => setName(e.target.value)} required autoFocus />
        <FormControlLabel control={<Checkbox checked={shared} onChange={(e) => setShared(e.target.checked)} />}
          label="Share with everyone (they see it only if they may run the report)" />
      </Stack>
    </FormDialog>
  );
}

const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];

export function ScheduleDialog({ view, schedule, onClose, onSaved }: { view: ReportView; schedule: ReportSchedule | null; onClose: () => void; onSaved: () => void }) {
  const [format, setFormat] = useState(schedule?.format ?? 'CSV');
  const [frequency, setFrequency] = useState(schedule?.frequency ?? 'WEEKLY');
  const [weekday, setWeekday] = useState(schedule?.weekday ?? 1);
  const [monthDay, setMonthDay] = useState(schedule?.monthDay ?? 1);
  const [runTime, setRunTime] = useState(schedule?.runTime ?? '07:00');
  const [warehouseId, setWarehouseId] = useState(schedule?.warehouseId ?? 0);
  const [recipients, setRecipients] = useState<number[]>(schedule?.recipients ?? []);
  const people = useQuery({ queryKey: ['report-recipients', view.reportId], queryFn: () => api<ReportRecipient[]>('GET', `/api/report-schedules/recipients?reportId=${view.reportId}`) });
  const body = { viewId: view.id, format, frequency, weekday, monthDay, runTime, warehouseId, recipients, active: true };
  return (
    <FormDialog open title={`Email "${view.name}"`} submitLabel={schedule ? 'Save schedule' : 'Schedule'} submitDisabled={recipients.length === 0} onClose={onClose}
      onSubmit={async () => { await (schedule ? api('PUT', `/api/report-schedules/${schedule.id}`, body) : api('POST', '/api/report-schedules', body)); onSaved(); }}>
      <Stack spacing={2}>
        <Stack direction="row" spacing={1}>
          <SelectField label="Every" value={frequency} options={[{ value: 'DAILY', label: 'Day' }, { value: 'WEEKLY', label: 'Week' }, { value: 'MONTHLY', label: 'Month' }]}
            onChange={(v) => setFrequency(v ?? 'WEEKLY')} minWidth={120} />
          {frequency === 'WEEKLY' && <SelectField label="On" value={weekday} options={WEEKDAYS.map((d, i) => ({ value: i + 1, label: d }))} onChange={(v) => setWeekday(v ?? 1)} minWidth={140} />}
          {frequency === 'MONTHLY' && <SelectField label="On day" value={monthDay} options={Array.from({ length: 28 }, (_, i) => ({ value: i + 1, label: String(i + 1) }))}
            onChange={(v) => setMonthDay(v ?? 1)} minWidth={100} />}
          <TextField label="At" type="time" value={runTime} onChange={(e) => setRunTime(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        </Stack>
        <Stack direction="row" spacing={1}>
          <WarehouseSelect label="Time zone of" value={warehouseId || null} onChange={(id) => setWarehouseId(id ?? 0)} all="The default time zone" />
          <SelectField label="As" value={format} options={['CSV', 'XLSX']} onChange={(v) => setFormat(v ?? 'CSV')} minWidth={100} />
        </Stack>
        <Box>
          <Typography variant="subtitle2">Send to</Typography>
          <Typography variant="caption" color="text.secondary">Only people who may run {view.reportName} get it; it runs with your permissions.</Typography>
          {!people.data ? <Loading label="Loading people" /> : (
            <Box sx={{ maxHeight: 220, overflow: 'auto' }}>
              {people.data.map((p) => (
                <Box key={p.id}>
                  <FormControlLabel disabled={!p.allowed || !p.hasEmail}
                    control={<Checkbox checked={recipients.includes(p.id)} onChange={(e) => setRecipients(e.target.checked ? [...recipients, p.id] : recipients.filter((r) => r !== p.id))} />}
                    label={`${p.name}${!p.hasEmail ? ' (no email address)' : !p.allowed ? ' (may not see this report)' : ''}`} />
                </Box>
              ))}
            </Box>
          )}
        </Box>
      </Stack>
    </FormDialog>
  );
}

/** The library: pick a report or a saved view, set it up, run, export, save, schedule. */
export function ReportLibrary() {
  const client = useQueryClient();
  const notify = useNotify();
  const confirm = useConfirm();
  const [params, setParams] = useSearchParams();
  const reports = useQuery({ queryKey: ['reports'], queryFn: () => api<ReportInfo[]>('GET', '/api/reports') });
  const views = useQuery({ queryKey: ['report-views'], queryFn: () => api<ReportView[]>('GET', '/api/report-views') });
  const reportId = params.get('report') ?? '';
  const viewId = Number(params.get('view') ?? 0);
  const view = views.data?.find((v) => v.id === viewId) ?? null;
  const report = reports.data?.find((r) => r.id === (view?.reportId ?? reportId)) ?? null;
  const [values, setValues] = useState<Values>({});
  const [columns, setColumns] = useState<string[]>([]);
  const [sort, setSort] = useState('');
  const [desc, setDesc] = useState(false);
  const [result, setResult] = useState<ReportResult | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [running, setRunning] = useState(false);
  const [dialog, setDialog] = useState<'save' | 'schedule' | null>(null);

  useEffect(() => {
    if (!report) return;
    setValues({ ...defaults(report), ...((view?.params ?? {}) as Values) });
    setColumns(view?.columns ?? []);
    setSort(view?.sortColumn ?? '');
    setDesc(view?.sortDesc ?? false);
    setResult(null);
    setError(null);
  }, [report?.id, view?.id]);

  const grouped = useMemo(() => {
    const g = new Map<string, ReportInfo[]>();
    (reports.data ?? []).forEach((r) => g.set(r.category, [...(g.get(r.category) ?? []), r]));
    return [...g.entries()];
  }, [reports.data]);

  const q = report ? query(values, columns, sort, desc) : '';
  const run = async () => {
    if (!report) return;
    setRunning(true);
    setError(null);
    try { setResult(await api<ReportResult>('GET', `/api/reports/${report.id}/run?${q}`)); } catch (e) { setError(e); } finally { setRunning(false); }
  };
  const exportAs = (format: 'csv' | 'xlsx') =>
    report && download(`/api/reports/${report.id}/run?${q}&format=${format}`, `${report.id.replace(/_/g, '-')}.${format}`).catch((e) => notify.error(errorMessage(e)));
  const pick = (next: { report?: string; view?: number }) => setParams({ tab: 'library', ...(next.view ? { view: String(next.view) } : { report: next.report ?? '' }) });
  const removeView = async (v: ReportView) => {
    if (!(await confirm({ title: `Delete the view "${v.name}"?`, body: 'Its email schedules stop too.', confirmLabel: 'Delete view' }))) return;
    await api('DELETE', `/api/report-views/${v.id}`).then(() => { notify.success('View deleted'); client.invalidateQueries({ queryKey: ['report-views'] }); pick({}); })
      .catch((e) => notify.error(errorMessage(e)));
  };

  if (reports.error) return <ErrorAlert error={reports.error} onRetry={() => reports.refetch()} />;
  if (!reports.data) return <Loading label="Loading the report library" />;
  return (
    <Stack direction={{ xs: 'column', md: 'row' }} spacing={2} sx={{ alignItems: 'flex-start' }}>
      <Box sx={{ width: { xs: '100%', md: 260 }, flexShrink: 0 }}>
        <List dense component="nav" aria-label="Reports" sx={{ maxHeight: 560, overflow: 'auto' }}>
          {(views.data ?? []).length > 0 && <ListSubheader component="div">Saved views</ListSubheader>}
          {(views.data ?? []).map((v) => (
            <ListItemButton key={`v${v.id}`} selected={v.id === viewId} onClick={() => pick({ view: v.id })}>
              <ListItemText primary={v.name} secondary={`${v.reportName}${v.shared ? ' · shared' : ''}${v.mine ? '' : ` · ${v.ownerName ?? 'someone else'}`}`} />
            </ListItemButton>
          ))}
          {grouped.map(([category, list]) => (
            <React.Fragment key={category}>
              <ListSubheader component="div">{category}</ListSubheader>
              {list.map((r) => (
                <ListItemButton key={r.id} selected={!view && r.id === reportId} onClick={() => pick({ report: r.id })}>
                  <ListItemText primary={r.name} />
                </ListItemButton>
              ))}
            </React.Fragment>
          ))}
        </List>
      </Box>
      <Box sx={{ flex: 1, minWidth: 0, width: '100%' }}>
        {!report ? <EmptyState title="Pick a report or a saved view" >Every report here can be filtered, sorted, exported as CSV or Excel, saved as a view and emailed on a schedule.</EmptyState> : (
          <Stack spacing={2}>
            <Box>
              <Typography variant="h6">{view ? view.name : report.name}</Typography>
              <Typography variant="body2" color="text.secondary">{view ? `${report.name}: ` : ''}{report.description}</Typography>
            </Box>
            <Stack direction="row" spacing={2} sx={{ flexWrap: 'wrap', rowGap: 2, alignItems: 'center' }}>
              {report.params.map((p) => <ParamField key={p.key} param={p} value={values[p.key] ?? p.default} onChange={(v) => setValues({ ...values, [p.key]: v })} />)}
            </Stack>
            <Stack direction="row" spacing={2} sx={{ flexWrap: 'wrap', rowGap: 2, alignItems: 'center' }}>
              <SelectField label="Sort by" size="small" minWidth={180} value={sort || null} none="As the report sorts"
                options={report.columns.map((c) => ({ value: c.key, label: c.label }))} onChange={(v) => setSort(v ?? '')} />
              <FormControlLabel control={<Switch checked={desc} disabled={!sort} onChange={(e) => setDesc(e.target.checked)} />} label="Highest first" />
            </Stack>
            <Box>
              <Typography variant="caption" color="text.secondary">Columns (none ticked: all of them, in order)</Typography>
              <Stack direction="row" sx={{ flexWrap: 'wrap' }}>
                {report.columns.map((c) => (
                  <FormControlLabel key={c.key} label={c.label} control={<Checkbox size="small" checked={columns.includes(c.key)}
                    onChange={(e) => setColumns(e.target.checked ? [...columns, c.key] : columns.filter((k) => k !== c.key))} />} />
                ))}
              </Stack>
            </Box>
            <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', rowGap: 1 }}>
              <Button variant="contained" onClick={run} disabled={running}>{running ? 'Running…' : 'Run'}</Button>
              <Button startIcon={<DownloadIcon />} onClick={() => exportAs('csv')}>CSV</Button>
              <Button startIcon={<DownloadIcon />} onClick={() => exportAs('xlsx')}>Excel</Button>
              <Button startIcon={<SaveIcon />} onClick={() => setDialog('save')}>{view?.mine ? 'Update view' : 'Save as view'}</Button>
              {view && <Button startIcon={<ScheduleIcon />} onClick={() => setDialog('schedule')}>Email on a schedule</Button>}
              {view?.mine && <Button color="error" onClick={() => removeView(view)}>Delete view</Button>}
            </Stack>
            <ErrorAlert error={error} />
            {result && <ResultTable result={result} />}
          </Stack>
        )}
      </Box>
      {dialog === 'save' && report && (
        <SaveViewDialog report={report} values={values} columns={columns} sort={sort} desc={desc} view={view} onClose={() => setDialog(null)}
          onSaved={(id) => { notify.success('View saved'); client.invalidateQueries({ queryKey: ['report-views'] }); pick({ view: id }); }} />
      )}
      {dialog === 'schedule' && view && (
        <ScheduleDialog view={view} schedule={null} onClose={() => setDialog(null)}
          onSaved={() => { notify.success('Report scheduled'); client.invalidateQueries({ queryKey: ['report-schedules'] }); }} />
      )}
    </Stack>
  );
}

const describe = (s: ReportSchedule) => {
  const when = s.frequency === 'DAILY' ? 'Every day' : s.frequency === 'WEEKLY' ? `Every ${WEEKDAYS[(s.weekday ?? 1) - 1]}` : `Day ${s.monthDay ?? 1} of each month`;
  return `${when} at ${s.runTime} (${s.timeZone})`;
};

const RUN_COLUMNS: Column<ReportRun>[] = [
  { id: 'ranAt', header: 'Ran', cell: (r) => (r.ranAt ? formatDateTime(r.ranAt) : '—') },
  { id: 'status', header: 'Status', cell: (r) => <StatusChip status={r.status} /> },
  { id: 'attempt', header: 'Try', numeric: true },
  { id: 'rowsCount', header: 'Rows', numeric: true },
  { id: 'sent', header: 'Sent to', numeric: true, cell: (r) => (JSON.parse(r.sentTo) as number[]).length },
  { id: 'skipped', header: 'Skipped', numeric: true, cell: (r) => (JSON.parse(r.skipped) as number[]).length },
  { id: 'error', header: 'Problem', cell: (r) => r.error ?? '' },
];

/** My report schedules: when each goes, to how many, how the last run went. */
export function ReportSchedules() {
  const client = useQueryClient();
  const notify = useNotify();
  const confirm = useConfirm();
  const schedules = useQuery({ queryKey: ['report-schedules'], queryFn: () => api<ReportSchedule[]>('GET', '/api/report-schedules') });
  const views = useQuery({ queryKey: ['report-views'], queryFn: () => api<ReportView[]>('GET', '/api/report-views') });
  const [runsOf, setRunsOf] = useState<ReportSchedule | null>(null);
  const [editing, setEditing] = useState<ReportSchedule | null>(null);
  const runs = useQuery({ queryKey: ['report-runs', runsOf?.id], enabled: runsOf != null, queryFn: () => api<ReportRun[]>('GET', `/api/report-schedules/${runsOf!.id}/runs`) });
  const refresh = () => client.invalidateQueries({ queryKey: ['report-schedules'] });
  const sendNow = (s: ReportSchedule) => api<ReportRun>('POST', `/api/report-schedules/${s.id}/send`)
    .then((r) => { (r.status === 'FAILED' ? notify.error : notify.success)(r.status === 'FAILED' ? `Not sent: ${r.error ?? 'failed'}` : `Sent (${r.status.toLowerCase()})`); refresh(); })
    .catch((e) => notify.error(errorMessage(e)));
  const stop = async (s: ReportSchedule) => {
    if (!(await confirm({ title: `Stop emailing "${s.viewName}"?`, confirmLabel: 'Stop schedule' }))) return;
    await api('DELETE', `/api/report-schedules/${s.id}`).then(() => { notify.success('Schedule stopped'); refresh(); }).catch((e) => notify.error(errorMessage(e)));
  };
  const columns: Column<ReportSchedule>[] = [
    { id: 'viewName', header: 'View' },
    { id: 'when', header: 'When', cell: describe },
    { id: 'format', header: 'As' },
    { id: 'recipients', header: 'To', numeric: true, cell: (s) => s.recipients.length },
    { id: 'nextRunAt', header: 'Next', cell: (s) => (s.active && s.nextRunAt ? formatDateTime(s.nextRunAt, s.warehouseId) : 'Stopped') },
    { id: 'lastStatus', header: 'Last run', cell: (s) => (s.lastStatus ? <StatusChip status={s.lastStatus} /> : '—') },
  ];
  const editView = editing ? views.data?.find((v) => v.id === editing.viewId) : undefined;
  return (
    <>
      {schedules.data && !schedules.data.some((s) => s.active) ? (
        <EmptyState title="No report schedules">Save a view in the report library, then choose "Email on a schedule".</EmptyState>
      ) : <DataTable label="Report schedules" columns={columns} rows={schedules.data?.filter((s) => s.active)} loading={schedules.isLoading} error={schedules.error}
        onRetry={() => schedules.refetch()} rowKey={(s) => s.id} rowLabel={(s) => `schedule of ${s.viewName}`} onRowClick={setRunsOf}
        empty={{ title: 'No report schedules', children: 'Save a view in the report library, then choose "Email on a schedule".' }}
        actions={(s) => (
          <Stack direction="row" spacing={1}>
            <Button size="small" onClick={() => sendNow(s)}>Send now</Button>
            <Button size="small" onClick={() => setEditing(s)} disabled={!views.data?.some((v) => v.id === s.viewId)}>Change</Button>
            <Button size="small" color="error" onClick={() => stop(s)}>Stop</Button>
          </Stack>
        )} />}
      {runsOf && (
        <DetailDialog open title={`Runs of "${runsOf.viewName}"`} onClose={() => setRunsOf(null)} maxWidth="md">
          <DataTable label="Runs" columns={RUN_COLUMNS} rows={runs.data} loading={runs.isLoading} error={runs.error} rowKey={(r) => r.id} empty="It hasn't run yet." />
        </DetailDialog>
      )}
      {editing && editView && <ScheduleDialog view={editView} schedule={editing} onClose={() => setEditing(null)} onSaved={() => { notify.success('Schedule saved'); refresh(); }} />}
    </>
  );
}

/** A report too big to email: the link in the email opens this, which downloads it once. */
export function ReportDownloadPage() {
  const { token = '' } = useParams();
  const [state, setState] = useState<'ready' | 'done' | string>('ready');
  return (
    <Page>
      <Stack spacing={2} sx={{ maxWidth: 520 }}>
        <Typography variant="h5">Download a report</Typography>
        <Typography variant="body2" color="text.secondary">A scheduled report too big to attach. It can be downloaded once, within 7 days of being sent.</Typography>
        {state === 'done' ? <Typography>Downloaded.</Typography> : (
          <Button variant="contained" startIcon={<DownloadIcon />} sx={{ alignSelf: 'flex-start' }}
            onClick={() => download(`/api/report-downloads/${encodeURIComponent(token)}`, 'report').then(() => setState('done')).catch((e) => setState(errorMessage(e)))}>
            Download
          </Button>
        )}
        {state !== 'ready' && state !== 'done' && <ErrorAlert error={state} />}
      </Stack>
    </Page>
  );
}
