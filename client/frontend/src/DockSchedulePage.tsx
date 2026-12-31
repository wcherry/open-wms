/** Ship & Receive → Dock schedule (design.md §19.1): a day of docks against time with the
 * appointments on it; book, move (drag) and cancel; dock directions, hours and closures; and
 * the on-time and dock-use reports. Times are the warehouse's clock. */
import React, { useMemo, useState } from 'react';
import {
  Box, Button, Checkbox, Chip, FormControlLabel, IconButton, MenuItem, Paper, Select, Stack, Tab, Table, TableBody, TableCell, TableHead,
  TableRow, Tabs, TextField, Tooltip, Typography,
} from '@mui/material';
import { ChevronLeft, ChevronRight, Delete, Download } from '@mui/icons-material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import { download } from './ReportsPage';
import { humanize } from './ui/format';
import { toneOf } from './ui/status';
import { useAppTheme } from './theme';
import { addDays, localHHMM, localParts, localToday, zonedToUtc } from './zonedTime';
import type { Appointment, DockDayUse, DockHours, OnTimeReport, UnbookedLoad, WarehouseDockSettings } from './api-types';
import {
  DataTable, DateField, DetailDialog, ErrorAlert, FormDialog, Loading, NumberField, PageHeader, Section, SelectField, WarehouseSelect,
  formatDay, useConfirm, type Column, type RowKey,
} from './ui';

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const PX_PER_MIN = 1;
export const statusLabel = humanize;

/** "12 min late", "5 min early", "on time", or nothing before arrival. */
export function arrivalLabel(a: Pick<Appointment, 'arrival' | 'arrivalMinutes'>): string {
  if (!a.arrival || a.arrivalMinutes == null) return '';
  if (a.arrival === 'EARLY') return `${-a.arrivalMinutes} min early`;
  if (a.arrival === 'LATE') return `${a.arrivalMinutes} min late`;
  return 'on time';
}

/** Minutes after local midnight to snap a drop to, on the slot grid. */
export function snap(minutes: number, slot: number): number {
  return Math.max(0, Math.min(24 * 60 - slot, Math.round(minutes / slot) * slot));
}

const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;

// ------------------------------------------------------------------------------ dialogs

function AppointmentDialog({ appt, settings, onClose }: {
  appt: Appointment; settings: WarehouseDockSettings; onClose: (changed: boolean) => void;
}) {
  const confirm = useConfirm();
  const [error, setError] = useState<unknown>(null);
  const { can } = useAuth();
  const tz = settings.timeZone;
  const local = localParts(appt.startsAt, tz);
  const [time, setTime] = useState(localHHMM(appt.startsAt, tz));
  const [dockId, setDockId] = useState<number | null>(appt.dockId);
  const [minutes, setMinutes] = useState<number | null>(Math.round((Date.parse(appt.endsAt) - Date.parse(appt.startsAt)) / 60000));
  const [note, setNote] = useState(appt.note ?? '');
  const editable = appt.status === 'BOOKED' && can('MANAGE_OPERATIONS');
  const save = async () => {
    await api('PUT', `/api/dock-appointments/${appt.id}`, { startsAt: zonedToUtc(local.date, time, tz), dockId, minutes, note });
    onClose(true);
  };
  const cancel = async () => {
    if (!(await confirm({ title: `Cancel appointment ${appt.id}?`, confirmLabel: 'Cancel appointment', cancelLabel: 'Keep appointment',
      body: 'The dock is freed and the loads need a new appointment.' }))) return;
    try {
      await api('PUT', `/api/dock-appointments/${appt.id}/cancel`);
      onClose(true);
    } catch (e) { setError(e); }
  };
  const title = `Appointment ${appt.id} · ${statusLabel(appt.status)}`;
  const cancelButton = (appt.status === 'BOOKED' || appt.status === 'ARRIVED') && can('MANAGE_OPERATIONS')
    ? <Button color="error" onClick={cancel}>Cancel appointment</Button> : undefined;
  const body = (
    <>
      <ErrorAlert error={error} onClose={() => setError(null)} />
      <Typography variant="body2">
        {appt.carrierName ?? 'No carrier'} · {appt.reference ?? 'no reference'}{appt.bookedByCarrier ? ' · booked by the carrier' : ''}
        {appt.arrivedAt && ` · arrived ${localHHMM(appt.arrivedAt, tz)} (${arrivalLabel(appt)})`}
      </Typography>
      <Typography variant="body2">
        Loads: {appt.loads.map((l) => `${l.referenceNumber} (${l.id}, ${l.numberOfPallets ?? 0} pallets, ${statusLabel(l.status)})`).join(', ')}
      </Typography>
      <Stack direction="row" spacing={2} sx={{ mt: 1 }}>
        <TextField label={`Start (${tz})`} type="time" value={time} onChange={(e) => setTime(e.target.value)} disabled={!editable}
          slotProps={{ inputLabel: { shrink: true }, htmlInput: { 'aria-label': 'Start' } }} />
        <SelectField label="Dock" value={dockId} onChange={setDockId} disabled={!editable} size="medium" minWidth={120}
          options={settings.docks.map((d) => ({ value: d.dockId, label: d.name }))} />
        <NumberField label="Minutes" value={minutes} onChange={setMinutes} disabled={!editable} integer min={5} size="medium" />
      </Stack>
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} fullWidth disabled={!editable} />
    </>
  );
  return editable ? (
    <FormDialog open onClose={() => onClose(false)} title={title} submitLabel="Save appointment" onSubmit={save} closeOnSuccess={false}
      submitDisabled={!time || !minutes} destructive={cancelButton}>
      {body}
    </FormDialog>
  ) : (
    <DetailDialog open onClose={() => onClose(false)} maxWidth="sm" title={title} destructive={cancelButton}>
      <Stack spacing={2}>{body}</Stack>
    </DetailDialog>
  );
}

function BookDialog({ warehouseId, date, settings, onClose }: {
  warehouseId: number; date: string; settings: WarehouseDockSettings; onClose: (changed: boolean) => void;
}) {
  const loads = useQuery({
    queryKey: ['unbooked', warehouseId],
    queryFn: () => api<UnbookedLoad[]>('GET', `/api/dock-appointments/unbooked-loads?warehouseId=${warehouseId}`),
  });
  const [chosen, setChosen] = useState<Set<RowKey>>(new Set());
  const [time, setTime] = useState('08:00');
  const [dockId, setDockId] = useState<number | null>(null);
  const [minutes, setMinutes] = useState<number | null>(null);
  const tz = settings.timeZone;
  const book = async () => {
    await api('POST', '/api/dock-appointments', {
      warehouseId, loadIds: [...chosen], startsAt: zonedToUtc(date, time, tz), dockId, minutes,
    });
    onClose(true);
  };
  const columns: Column<UnbookedLoad>[] = [
    { id: 'referenceNumber', header: 'Load', cell: (l) => `${l.referenceNumber} (${l.id})` },
    { id: 'type', header: 'Direction', cell: (l) => (l.type === 'RECEIVING' ? 'inbound' : 'outbound') },
    { id: 'expectedDelivery', header: 'Expected', cell: (l) => `${formatDay(localParts(l.expectedDelivery, tz).date)} ${localHHMM(l.expectedDelivery, tz)}` },
    { id: 'numberOfPallets', header: 'Pallets', numeric: true, cell: (l) => l.numberOfPallets ?? 0 },
    { id: 'carrierName', header: 'Carrier', cell: (l) => l.carrierName ?? '—' },
  ];
  return (
    <FormDialog open onClose={() => onClose(false)} maxWidth="md" title={`Book a dock on ${formatDay(date)}`} submitLabel="Book appointment"
      onSubmit={book} submitDisabled={chosen.size === 0 || !time} closeOnSuccess={false}>
      <DataTable label="Loads without an appointment" columns={columns} rows={loads.data} rowKey={(l) => l.id} loading={loads.isPending}
        error={loads.error} rowLabel={(l) => `load ${l.referenceNumber}`} maxHeight={320} empty="Every open load has an appointment."
        selection={{ selected: chosen, onChange: setChosen }} />
      <Stack direction="row" spacing={2}>
        <TextField label={`Start (${tz})`} type="time" value={time} onChange={(e) => setTime(e.target.value)}
          slotProps={{ inputLabel: { shrink: true }, htmlInput: { 'aria-label': 'Start' } }} />
        <SelectField label="Dock" value={dockId} onChange={setDockId} none="First free" size="medium"
          options={settings.docks.map((d) => ({ value: d.dockId, label: `${d.name} (${d.direction.toLowerCase()})` }))} />
        <NumberField label="Minutes" helperText="Empty: from the loads" value={minutes} onChange={setMinutes} integer min={5} size="medium" />
      </Stack>
    </FormDialog>
  );
}

// ------------------------------------------------------------------------------ the day grid

const toMin = (hm: string) => { const [h, m] = hm.split(':').map(Number); return h * 60 + (m || 0); };

/**
 * The minutes of `date` (local, 0–1440) a dock takes no appointments (KI-102): outside its
 * weekly hours, counting last night's shift that runs past midnight, and in its closures.
 * Merged and sorted; empty when open all day.
 */
export function closedSpans(
  dock: Pick<WarehouseDockSettings['docks'][number], 'dockId' | 'hours'>, closures: WarehouseDockSettings['closures'], date: string, tz: string,
): { from: number; to: number; reason: string }[] {
  const weekday = (new Date(`${date}T00:00:00Z`).getUTCDay() + 6) % 7;
  const spans: { from: number; to: number; reason: string }[] = [];
  if (dock.hours.length > 0) {
    const open: [number, number][] = [];
    const today = dock.hours.find((h) => h.weekday === weekday);
    if (today) {
      const o = toMin(today.opens), c = toMin(today.closes);
      open.push(c <= o ? [o, 1440] : [o, c]);
    }
    const yesterday = dock.hours.find((h) => h.weekday === (weekday + 6) % 7);
    if (yesterday && toMin(yesterday.closes) <= toMin(yesterday.opens)) open.push([0, toMin(yesterday.closes)]);
    open.sort((a, b) => a[0] - b[0]);
    let at = 0;
    for (const [o, c] of open) {
      if (o > at) spans.push({ from: at, to: o, reason: 'Closed' });
      at = Math.max(at, c);
    }
    if (at < 1440) spans.push({ from: at, to: 1440, reason: 'Closed' });
  }
  for (const c of closures) {
    if (c.dockId !== 0 && c.dockId !== dock.dockId) continue;
    const s = localParts(c.startsAt, tz), e = localParts(c.endsAt, tz);
    if (s.date > date || e.date < date) continue;
    const from = s.date < date ? 0 : s.minutes, to = e.date > date ? 1440 : e.minutes;
    if (to > from) spans.push({ from, to, reason: c.reason ? `Closure: ${c.reason}` : 'Closure' });
  }
  spans.sort((a, b) => a.from - b.from);
  const merged: typeof spans = [];
  for (const s of spans) {
    const last = merged[merged.length - 1];
    if (last && s.from <= last.to) {
      last.to = Math.max(last.to, s.to);
      if (!last.reason.includes(s.reason)) last.reason = `${last.reason}; ${s.reason}`;
    } else merged.push({ ...s });
  }
  return merged;
}

function DayView({ warehouseId, settings, setError }: { warehouseId: number; settings: WarehouseDockSettings; setError: (e: unknown) => void }) {
  const { status } = useAppTheme().tokens;
  const { can } = useAuth();
  const client = useQueryClient();
  const tz = settings.timeZone;
  const [date, setDate] = useState(localToday(tz));
  const [open, setOpen] = useState<Appointment | null>(null);
  const [booking, setBooking] = useState(false);
  const appts = useQuery({
    queryKey: ['appointments', warehouseId, date],
    queryFn: () => api<Appointment[]>('GET', `/api/dock-appointments?warehouseId=${warehouseId}&date=${date}`),
    refetchInterval: 60_000,
  });
  const refresh = () => client.invalidateQueries({ queryKey: ['appointments'] });
  const slot = 30;
  const move = async (id: number, dockId: number, minutes: number) => {
    setError(null);
    try {
      await api('PUT', `/api/dock-appointments/${id}`, { startsAt: zonedToUtc(date, hhmm(snap(minutes, slot)), tz), dockId });
      refresh();
    } catch (e) { setError(e); }
  };
  const list = (appts.data ?? []).filter((a) => a.status !== 'CANCELLED');
  const counts = list.reduce<Record<string, number>>((c, a) => ({ ...c, [a.status]: (c[a.status] ?? 0) + 1 }), {});
  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={1} sx={{ mb: 1, alignItems: 'center', flexWrap: 'wrap' }}>
        <IconButton aria-label="Previous day" onClick={() => setDate(addDays(date, -1))}><ChevronLeft /></IconButton>
        <DateField label="Day" value={date} onChange={(d) => d && setDate(d)} />
        <IconButton aria-label="Next day" onClick={() => setDate(addDays(date, 1))}><ChevronRight /></IconButton>
        <Button size="small" onClick={() => setDate(localToday(tz))}>Today</Button>
        <Typography variant="body2" color="text.secondary">
          {tz} · {list.length} appointments{Object.entries(counts).map(([s, n]) => ` · ${n} ${statusLabel(s)}`).join('')}
        </Typography>
        <Box sx={{ flex: 1 }} />
        {can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => setBooking(true)}>Book</Button>}
      </Stack>
      <ErrorAlert error={appts.error} onRetry={() => appts.refetch()} />
      <Box sx={{ overflowX: 'auto' }} tabIndex={0} role="region" aria-label="Dock schedule">
        <Box sx={{ position: 'relative', width: 120 + 24 * 60 * PX_PER_MIN }}>
          <Box sx={{ display: 'flex', ml: '120px', borderBottom: 1, borderColor: 'divider' }}>
            {Array.from({ length: 24 }, (_, h) => (
              <Box key={h} sx={{ width: 60 * PX_PER_MIN, fontSize: 11, color: 'text.secondary', borderLeft: 1, borderColor: 'divider', pl: 0.5 }}>{hhmm(h * 60)}</Box>
            ))}
          </Box>
          {settings.docks.map((d) => (
            <Box key={d.dockId} sx={{ display: 'flex', height: 48, borderBottom: 1, borderColor: 'divider' }}>
              <Box sx={{ width: 120, flexShrink: 0, px: 1, display: 'flex', alignItems: 'center', fontSize: 13 }}>
                {d.name} <Chip size="small" variant="outlined" sx={{ ml: 0.5 }} label={d.direction === 'BOTH' ? 'in/out' : d.direction === 'INBOUND' ? 'in' : 'out'} />
              </Box>
              <Box data-testid={`dock-row-${d.dockId}`} sx={{ position: 'relative', flex: 1, bgcolor: 'action.hover' }}
                onDragOver={(e) => e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  const id = Number(e.dataTransfer.getData('text/plain'));
                  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
                  if (id) move(id, d.dockId, (e.clientX - box.left) / PX_PER_MIN);
                }}>
                {closedSpans(d, settings.closures, date, tz).map((c) => (
                  <Box key={c.from} data-testid={`closed-${d.dockId}`} title={`${c.reason} ${hhmm(c.from)}–${hhmm(c.to % 1440)}`}
                    sx={{
                      position: 'absolute', top: 0, bottom: 0, left: c.from * PX_PER_MIN, width: (c.to - c.from) * PX_PER_MIN, pointerEvents: 'none',
                      backgroundImage: (t) => `repeating-linear-gradient(135deg, ${t.palette.action.disabledBackground} 0 6px, transparent 6px 12px)`,
                    }} />
                ))}
                {list.filter((a) => a.dockId === d.dockId).map((a) => {
                  const start = localParts(a.startsAt, tz);
                  const left = start.date < date ? 0 : start.minutes;
                  const width = Math.max(8, (Date.parse(a.endsAt) - Date.parse(a.startsAt)) / 60000) * PX_PER_MIN;
                  // The name starts with what the block shows, as speech input users say it (WCAG 2.5.3).
                  const shown = `${a.reference ?? `#${a.id}`} · ${a.carrierName ?? ''}`;
                  return (
                    <Tooltip key={a.id} title={`${localHHMM(a.startsAt, tz)}–${localHHMM(a.endsAt, tz)} · ${a.carrierName ?? 'no carrier'} · ${statusLabel(a.status)} ${arrivalLabel(a)}`}>
                      <Box role="button" tabIndex={0} aria-label={`${shown}, appointment ${a.id}`} draggable={a.status === 'BOOKED' && can('MANAGE_OPERATIONS')}
                        onDragStart={(e) => e.dataTransfer.setData('text/plain', String(a.id))}
                        onClick={() => setOpen(a)}
                        onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setOpen(a); } }}
                        sx={{
                          position: 'absolute', top: 4, bottom: 4, left: left * PX_PER_MIN, width, bgcolor: status[toneOf(a.status, 'appointment')].fill,
                          color: status[toneOf(a.status, 'appointment')].onFill, borderRadius: 1, px: 0.5, fontSize: 11, overflow: 'hidden', whiteSpace: 'nowrap', cursor: 'pointer',
                        }}>
                        {shown}
                      </Box>
                    </Tooltip>
                  );
                })}
              </Box>
            </Box>
          ))}
        </Box>
      </Box>
      {settings.docks.length === 0 && <Typography sx={{ mt: 1 }}>This warehouse has no docks.</Typography>}
      {open && <AppointmentDialog appt={open} settings={settings} onClose={(changed) => { setOpen(null); if (changed) refresh(); }} />}
      {booking && <BookDialog warehouseId={warehouseId} date={date} settings={settings}
        onClose={(changed) => { setBooking(false); if (changed) { refresh(); client.invalidateQueries({ queryKey: ['unbooked'] }); } }} />}
    </Paper>
  );
}

// ------------------------------------------------------------------------------ dock hours

/** The hours editor's rows: a weekday open from–to, or closed. Empty list = around the clock. */
export function hoursRows(hours: DockHours[]): { open: boolean; opens: string; closes: string }[] {
  return WEEKDAYS.map((_, i) => {
    const h = hours.find((x) => x.weekday === i);
    return h ? { open: true, opens: h.opens, closes: h.closes } : { open: false, opens: '06:00', closes: '22:00' };
  });
}

function DockRow({ dock, onSaved, setError }: { dock: WarehouseDockSettings['docks'][number]; onSaved: () => void; setError: (e: unknown) => void }) {
  const { can } = useAuth();
  const [direction, setDirection] = useState(dock.direction);
  const [always, setAlways] = useState(dock.hours.length === 0);
  const [rows, setRows] = useState(hoursRows(dock.hours));
  const save = async () => {
    const hours = always ? [] : rows.map((r, i) => ({ weekday: i, opens: r.opens, closes: r.closes, open: r.open })).filter((r) => r.open)
      .map(({ weekday, opens, closes }) => ({ weekday, opens, closes }));
    try {
      await api('PUT', `/api/docks/${dock.dockId}/settings`, { direction, hours });
      onSaved();
    } catch (e) { setError(e); }
  };
  const disabled = !can('MANAGE_SETTINGS');
  return (
    <TableRow>
      <TableCell>{dock.name}</TableCell>
      <TableCell>
        <Select size="small" value={direction} onChange={(e) => setDirection(e.target.value)} disabled={disabled} inputProps={{ 'aria-label': `${dock.name} direction` }}>
          <MenuItem value="BOTH">In and out</MenuItem><MenuItem value="INBOUND">Inbound</MenuItem><MenuItem value="OUTBOUND">Outbound</MenuItem>
        </Select>
      </TableCell>
      <TableCell>
        <FormControlLabel control={<Checkbox checked={always} onChange={(e) => setAlways(e.target.checked)} disabled={disabled} />} label="Open around the clock" />
        {!always && (
          <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap' }}>
            {rows.map((r, i) => (
              <Box key={i} sx={{ border: 1, borderColor: 'divider', borderRadius: 1, p: 0.5, mb: 0.5 }}>
                <FormControlLabel sx={{ mr: 0 }} label={WEEKDAYS[i]} control={<Checkbox size="small" checked={r.open} disabled={disabled}
                  onChange={(e) => setRows(rows.map((x, j) => (j === i ? { ...x, open: e.target.checked } : x)))} />} />
                {r.open && (
                  <Stack direction="row" spacing={0.5}>
                    <TextField size="small" value={r.opens} sx={{ width: 76 }} disabled={disabled} slotProps={{ htmlInput: { 'aria-label': `${dock.name} ${WEEKDAYS[i]} opens` } }}
                      onChange={(e) => setRows(rows.map((x, j) => (j === i ? { ...x, opens: e.target.value } : x)))} />
                    <TextField size="small" value={r.closes} sx={{ width: 76 }} disabled={disabled} slotProps={{ htmlInput: { 'aria-label': `${dock.name} ${WEEKDAYS[i]} closes` } }}
                      onChange={(e) => setRows(rows.map((x, j) => (j === i ? { ...x, closes: e.target.value } : x)))} />
                  </Stack>
                )}
              </Box>
            ))}
          </Stack>
        )}
      </TableCell>
      <TableCell>{!disabled && <Button size="small" onClick={save} aria-label={`Save ${dock.name}`}>Save</Button>}</TableCell>
    </TableRow>
  );
}

function DocksView({ warehouseId, settings, setError }: { warehouseId: number; settings: WarehouseDockSettings; setError: (e: unknown) => void }) {
  const { can } = useAuth();
  const confirm = useConfirm();
  const client = useQueryClient();
  const tz = settings.timeZone;
  const today = localToday(tz);
  const [closure, setClosure] = useState<{ dockId: number | null; from: string | null; fromTime: string; to: string | null; toTime: string; reason: string }>(
    { dockId: null, from: today, fromTime: '00:00', to: today, toTime: '23:59', reason: '' },
  );
  const refresh = () => client.invalidateQueries({ queryKey: ['dock-settings', warehouseId] });
  const add = async () => {
    if (!closure.from || !closure.to) return;
    try {
      await api('POST', `/api/warehouses/${warehouseId}/dock-closures`, {
        dockId: closure.dockId ?? 0, startsAt: zonedToUtc(closure.from, closure.fromTime, tz), endsAt: zonedToUtc(closure.to, closure.toTime, tz), reason: closure.reason,
      });
      refresh();
    } catch (e) { setError(e); }
  };
  const dockName = (id: number) => (id === 0 ? 'Every dock' : settings.docks.find((d) => d.dockId === id)?.name ?? `Dock ${id}`);
  const remove = async (c: WarehouseDockSettings['closures'][number]) => {
    if (!(await confirm({ title: `Remove the closure of ${dockName(c.dockId)}?`, confirmLabel: 'Remove closure', body: 'The dock takes appointments in those hours again.' }))) return;
    try { await api('DELETE', `/api/dock-closures/${c.id}`); refresh(); } catch (e) { setError(e); }
  };
  const when = (iso: string) => `${formatDay(localParts(iso, tz).date)} ${localHHMM(iso, tz)}`;
  return (
    <Stack spacing={2}>
      <Section title="Docks and hours" subtitle={`Which way each dock works, and when it takes appointments (${tz}). Closing at or before opening means the next morning.`}>
        {/* An editable grid: a form in every row, so a plain table rather than a DataTable. */}
        <Table size="small" aria-label="Docks and hours">
          <TableHead><TableRow><TableCell>Dock</TableCell><TableCell>Direction</TableCell><TableCell>Opening hours</TableCell><TableCell /></TableRow></TableHead>
          <TableBody>
            {settings.docks.map((d) => <DockRow key={`${d.dockId}-${d.direction}-${d.hours.length}`} dock={d} onSaved={refresh} setError={setError} />)}
          </TableBody>
        </Table>
      </Section>
      <Section title="Closures">
        <DataTable label="Dock closures" rows={settings.closures} rowKey={(c) => c.id} empty="No closures ahead."
          columns={[
            { id: 'dockId', header: 'Dock', cell: (c) => dockName(c.dockId) },
            { id: 'when', header: 'When', cell: (c) => `${when(c.startsAt)} – ${when(c.endsAt)}` },
            { id: 'reason', header: 'Reason', cell: (c) => c.reason ?? '' },
          ]}
          actions={can('MANAGE_SETTINGS') ? (c) => <IconButton size="small" aria-label={`Remove closure ${c.id}`} onClick={() => remove(c)}><Delete fontSize="small" /></IconButton> : undefined} />
        {can('MANAGE_SETTINGS') && (
          <Stack direction="row" spacing={1} sx={{ mt: 2, flexWrap: 'wrap', alignItems: 'center', rowGap: 1 }}>
            <SelectField label="Closure dock" value={closure.dockId} onChange={(dockId) => setClosure({ ...closure, dockId })} none="Every dock"
              options={settings.docks.map((d) => ({ value: d.dockId, label: d.name }))} />
            <DateField label="Closed from" value={closure.from} onChange={(from) => setClosure({ ...closure, from })} />
            <TextField size="small" type="time" label="At" value={closure.fromTime} onChange={(e) => setClosure({ ...closure, fromTime: e.target.value })} slotProps={{ inputLabel: { shrink: true } }} />
            <DateField label="Closed until" value={closure.to} onChange={(to) => setClosure({ ...closure, to })} min={closure.from ?? undefined} />
            <TextField size="small" type="time" label="At" value={closure.toTime} onChange={(e) => setClosure({ ...closure, toTime: e.target.value })} slotProps={{ inputLabel: { shrink: true } }} />
            <TextField size="small" label="Reason" value={closure.reason} onChange={(e) => setClosure({ ...closure, reason: e.target.value })} />
            <Button onClick={add} disabled={!closure.from || !closure.to}>Add closure</Button>
          </Stack>
        )}
      </Section>
    </Stack>
  );
}

// ------------------------------------------------------------------------------ reports

function ReportsView({ warehouseId, settings }: { warehouseId: number; settings: WarehouseDockSettings }) {
  const today = localToday(settings.timeZone);
  const [from, setFrom] = useState<string | null>(addDays(today, -27));
  const [to, setTo] = useState<string | null>(today);
  const [groupBy, setGroupBy] = useState<string | null>('carrier');
  const [error, setError] = useState<unknown>(null);
  const q = `warehouseId=${warehouseId}&from=${from}&to=${to}`;
  const ready = !!from && !!to;
  const onTime = useQuery({ queryKey: ['on-time', q, groupBy], enabled: ready, queryFn: () => api<OnTimeReport>('GET', `/api/reports/appointments?${q}&groupBy=${groupBy}`) });
  const use = useQuery({
    queryKey: ['dock-use', warehouseId, to],
    enabled: !!to,
    queryFn: () => api<DockDayUse[]>('GET', `/api/reports/dock-utilization?warehouseId=${warehouseId}&from=${addDays(to!, -6)}&to=${to}`),
  });
  const days = useMemo(() => Array.from(new Set((use.data ?? []).map((r) => r.date))), [use.data]);
  type OnTimeRow = OnTimeReport['rows'][number];
  const onTimeColumns: Column<OnTimeRow>[] = [
    { id: 'label', header: groupBy === 'week' ? 'Week' : groupBy === 'vendor' ? 'Vendor' : 'Carrier', cell: (r) => (r.key === 'total' ? <b>{r.label}</b> : r.label) },
    { id: 'appointments', header: 'Appointments', numeric: true },
    { id: 'early', header: 'Early', numeric: true },
    { id: 'onTime', header: 'On time', numeric: true },
    { id: 'late', header: 'Late', numeric: true },
    { id: 'noShow', header: 'No-show', numeric: true },
    { id: 'onTimePct', header: 'On time %', numeric: true, cell: (r) => (r.onTimePct == null ? '—' : `${r.onTimePct}%`) },
  ];
  type Dock = WarehouseDockSettings['docks'][number];
  const useColumns: Column<Dock>[] = [
    { id: 'name', header: 'Dock' },
    ...days.map((day) => ({
      id: day, header: formatDay(day), numeric: true,
      cell: (dock: Dock) => { const r = use.data!.find((x) => x.dockId === dock.dockId && x.date === day); return r?.utilization == null ? 'closed' : `${r.utilization}%`; },
    })),
  ];
  return (
    <Stack spacing={2}>
      <Stack direction="row" spacing={1} sx={{ alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
        <DateField label="From" value={from} onChange={setFrom} max={to ?? undefined} />
        <DateField label="To" value={to} onChange={setTo} min={from ?? undefined} />
        <SelectField label="Group by" value={groupBy} onChange={(v) => v && setGroupBy(v)}
          options={[{ value: 'carrier', label: 'By carrier' }, { value: 'vendor', label: 'By vendor' }, { value: 'week', label: 'By week' }]} />
        <Button size="small" startIcon={<Download />} disabled={!ready}
          onClick={() => download(`/api/reports/appointments?${q}&groupBy=${groupBy}&format=csv`, `on-time-${from}-to-${to}.csv`).catch(setError)}>CSV</Button>
      </Stack>
      <ErrorAlert error={error} onClose={() => setError(null)} />
      <Section title="On-time arrivals">
        <DataTable label="On-time arrivals" columns={onTimeColumns} rowKey={(r) => r.key} loading={onTime.isPending && ready} error={onTime.error}
          onRetry={() => onTime.refetch()} empty="No appointments in these days."
          rows={onTime.data && [...onTime.data.rows, onTime.data.total]} />
      </Section>
      <Section title={`Dock use, the week to ${to ? formatDay(to) : ''}`}>
        <DataTable label="Dock use" columns={useColumns} rows={use.data ? settings.docks : undefined} rowKey={(d) => d.dockId}
          loading={use.isPending && !!to} error={use.error} onRetry={() => use.refetch()} empty="This warehouse has no docks." />
      </Section>
    </Stack>
  );
}

// ------------------------------------------------------------------------------ the page

export default function DockSchedulePage() {
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [tab, setTab] = useState(0);
  const [error, setError] = useState<unknown>(null);
  const settings = useQuery({
    queryKey: ['dock-settings', warehouseId],
    queryFn: () => api<WarehouseDockSettings>('GET', `/api/warehouses/${warehouseId}/dock-settings`),
    enabled: !!warehouseId,
  });
  return (
    <Page>
      <PageHeader title="Dock schedule">
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />
      </PageHeader>
      <ErrorAlert error={error ?? settings.error} onClose={error ? () => setError(null) : undefined} onRetry={settings.error ? () => settings.refetch() : undefined} sx={{ mb: 2 }} />
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 1 }}>
        <Tab label="Schedule" /><Tab label="Docks and hours" /><Tab label="Reports" />
      </Tabs>
      {!settings.data ? (!settings.error && <Loading label="Loading the docks" />) : (
        <>
          {tab === 0 && <DayView warehouseId={warehouseId!} settings={settings.data} setError={setError} />}
          {tab === 1 && <DocksView warehouseId={warehouseId!} settings={settings.data} setError={setError} />}
          {tab === 2 && <ReportsView warehouseId={warehouseId!} settings={settings.data} />}
        </>
      )}
    </Page>
  );
}
