/** Ship & Receive → Dock schedule (design.md §19.1): a day of docks against time with the
 * appointments on it; book, move (drag) and cancel; dock directions, hours and closures; and
 * the on-time and dock-use reports. Times are the warehouse's clock. */
import React, { useEffect, useMemo, useState } from 'react';
import {
  Alert, Box, Button, Checkbox, Chip, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, FormControlLabel, IconButton,
  InputLabel, LinearProgress, MenuItem, Paper, Select, Stack, Tab, Table, TableBody, TableCell, TableHead, TableRow, Tabs, TextField,
  Tooltip, Typography,
} from '@mui/material';
import { ChevronLeft, ChevronRight, Delete, Download } from '@mui/icons-material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage, fetchAll } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import { download } from './ReportsPage';
import { addDays, localHHMM, localParts, localToday, zonedToUtc } from './zonedTime';
import type { Appointment, DockDayUse, DockHours, OnTimeReport, UnbookedLoad, WarehouseDockSettings } from './api-types';
import type { BaseProps, Warehouse } from './schema';

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const PX_PER_MIN = 1;
const STATUS_COLOR: Record<string, string> = {
  BOOKED: '#1976d2', ARRIVED: '#ed6c02', AT_DOCK: '#2e7d32', DONE: '#757575', NO_SHOW: '#d32f2f', CANCELLED: '#bdbdbd',
};

export const statusLabel = (s: string) => s.toLowerCase().replace('_', ' ');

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
  const [error, setError] = useState('');
  const { can } = useAuth();
  const tz = settings.timeZone;
  const local = localParts(appt.startsAt, tz);
  const [time, setTime] = useState(localHHMM(appt.startsAt, tz));
  const [dockId, setDockId] = useState(appt.dockId);
  const [minutes, setMinutes] = useState(String(Math.round((Date.parse(appt.endsAt) - Date.parse(appt.startsAt)) / 60000)));
  const [note, setNote] = useState(appt.note ?? '');
  const editable = appt.status === 'BOOKED' && can('MANAGE_OPERATIONS');
  const save = async () => {
    try {
      await api('PUT', `/api/dock-appointments/${appt.id}`, { startsAt: zonedToUtc(local.date, time, tz), dockId, minutes: Number(minutes), note });
      onClose(true);
    } catch (e) { setError(errorMessage(e)); }
  };
  const cancel = async () => {
    try {
      await api('PUT', `/api/dock-appointments/${appt.id}/cancel`);
      onClose(true);
    } catch (e) { setError(errorMessage(e)); }
  };
  return (
    <Dialog open onClose={() => onClose(false)} maxWidth="sm" fullWidth>
      <DialogTitle>Appointment {appt.id} · {statusLabel(appt.status)}</DialogTitle>
      <DialogContent>
        {error && <Alert severity="warning" sx={{ mb: 1 }}>{error}</Alert>}
        <Typography variant="body2" sx={{ mb: 1 }}>
          {appt.carrierName ?? 'No carrier'} · {appt.reference ?? 'no reference'}{appt.bookedByCarrier ? ' · booked by the carrier' : ''}
          {appt.arrivedAt && ` · arrived ${localHHMM(appt.arrivedAt, tz)} (${arrivalLabel(appt)})`}
        </Typography>
        <Typography variant="body2" sx={{ mb: 2 }}>
          Loads: {appt.loads.map((l) => `${l.referenceNumber} (${l.id}, ${l.numberOfPallets ?? 0} pallets, ${statusLabel(l.status)})`).join(', ')}
        </Typography>
        <Stack direction="row" spacing={2} sx={{ mb: 2 }}>
          <TextField label={`Start (${tz})`} type="time" value={time} onChange={(e) => setTime(e.target.value)} disabled={!editable}
            slotProps={{ inputLabel: { shrink: true }, htmlInput: { 'aria-label': 'Start' } }} />
          <FormControl sx={{ minWidth: 120 }} disabled={!editable}>
            <InputLabel id="appt-dock">Dock</InputLabel>
            <Select labelId="appt-dock" label="Dock" value={dockId} onChange={(e) => setDockId(Number(e.target.value))}>
              {settings.docks.map((d) => <MenuItem key={d.dockId} value={d.dockId}>{d.name}</MenuItem>)}
            </Select>
          </FormControl>
          <TextField label="Minutes" value={minutes} onChange={(e) => setMinutes(e.target.value)} disabled={!editable} sx={{ width: 100 }} />
        </Stack>
        <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} fullWidth disabled={!editable} />
      </DialogContent>
      <DialogActions>
        {(appt.status === 'BOOKED' || appt.status === 'ARRIVED') && can('MANAGE_OPERATIONS') && <Button color="error" onClick={cancel}>Cancel appointment</Button>}
        <Box sx={{ flex: 1 }} />
        <Button onClick={() => onClose(false)}>Close</Button>
        {editable && <Button variant="contained" onClick={save}>Save</Button>}
      </DialogActions>
    </Dialog>
  );
}

function BookDialog({ warehouseId, date, settings, onClose }: {
  warehouseId: number; date: string; settings: WarehouseDockSettings; onClose: (changed: boolean) => void;
}) {
  const loads = useQuery({
    queryKey: ['unbooked', warehouseId],
    queryFn: () => api<UnbookedLoad[]>('GET', `/api/dock-appointments/unbooked-loads?warehouseId=${warehouseId}`),
  });
  const [chosen, setChosen] = useState<number[]>([]);
  const [time, setTime] = useState('08:00');
  const [dockId, setDockId] = useState<number | ''>('');
  const [minutes, setMinutes] = useState('');
  const [message, setMessage] = useState('');
  const book = async () => {
    try {
      await api('POST', '/api/dock-appointments', {
        warehouseId, loadIds: chosen, startsAt: zonedToUtc(date, time, settings.timeZone),
        dockId: dockId === '' ? null : dockId, minutes: minutes ? Number(minutes) : null,
      });
      onClose(true);
    } catch (e) { setMessage(errorMessage(e)); }
  };
  const toggle = (id: number) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));
  return (
    <Dialog open onClose={() => onClose(false)} maxWidth="md" fullWidth>
      <DialogTitle>Book a dock on {date}</DialogTitle>
      <DialogContent>
        {message && <Alert severity="warning" sx={{ mb: 1 }}>{message}</Alert>}
        {!loads.data ? <LinearProgress /> : (
          <Table size="small" sx={{ mb: 2 }}>
            <TableHead><TableRow><TableCell /><TableCell>Load</TableCell><TableCell>Type</TableCell><TableCell>Expected</TableCell><TableCell>Pallets</TableCell><TableCell>Carrier</TableCell></TableRow></TableHead>
            <TableBody>
              {loads.data.length === 0 && <TableRow><TableCell colSpan={6}>Every open load has an appointment.</TableCell></TableRow>}
              {loads.data.map((l) => (
                <TableRow key={l.id} hover onClick={() => toggle(l.id)} sx={{ cursor: 'pointer' }}>
                  <TableCell padding="checkbox"><Checkbox checked={chosen.includes(l.id)} slotProps={{ input: { 'aria-label': `Load ${l.referenceNumber}` } }} /></TableCell>
                  <TableCell>{l.referenceNumber} ({l.id})</TableCell>
                  <TableCell>{l.type === 'RECEIVING' ? 'inbound' : 'outbound'}</TableCell>
                  <TableCell>{localParts(l.expectedDelivery, settings.timeZone).date} {localHHMM(l.expectedDelivery, settings.timeZone)}</TableCell>
                  <TableCell>{l.numberOfPallets ?? 0}</TableCell>
                  <TableCell>{l.carrierName ?? '–'}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        <Stack direction="row" spacing={2}>
          <TextField label={`Start (${settings.timeZone})`} type="time" value={time} onChange={(e) => setTime(e.target.value)}
            slotProps={{ inputLabel: { shrink: true }, htmlInput: { 'aria-label': 'Start' } }} />
          <FormControl sx={{ minWidth: 160 }}>
            <InputLabel id="book-dock">Dock</InputLabel>
            <Select labelId="book-dock" label="Dock" value={dockId} onChange={(e) => { const v = e.target.value as number | ''; setDockId(v === '' ? '' : Number(v)); }}>
              <MenuItem value="">First free</MenuItem>
              {settings.docks.map((d) => <MenuItem key={d.dockId} value={d.dockId}>{d.name} ({d.direction.toLowerCase()})</MenuItem>)}
            </Select>
          </FormControl>
          <TextField label="Minutes" placeholder="from the loads" value={minutes} onChange={(e) => setMinutes(e.target.value)} sx={{ width: 140 }} />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onClose(false)}>Close</Button>
        <Button variant="contained" disabled={chosen.length === 0} onClick={book}>Book</Button>
      </DialogActions>
    </Dialog>
  );
}

// ------------------------------------------------------------------------------ the day grid

function DayView({ warehouseId, settings, setError }: { warehouseId: number; settings: WarehouseDockSettings; setError: (e: string) => void }) {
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
    setError('');
    try {
      await api('PUT', `/api/dock-appointments/${id}`, { startsAt: zonedToUtc(date, hhmm(snap(minutes, slot)), tz), dockId });
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const list = (appts.data ?? []).filter((a) => a.status !== 'CANCELLED');
  const counts = list.reduce<Record<string, number>>((c, a) => ({ ...c, [a.status]: (c[a.status] ?? 0) + 1 }), {});
  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={1} sx={{ mb: 1, alignItems: 'center', flexWrap: 'wrap' }}>
        <IconButton aria-label="Previous day" onClick={() => setDate(addDays(date, -1))}><ChevronLeft /></IconButton>
        <TextField type="date" size="small" value={date} onChange={(e) => e.target.value && setDate(e.target.value)} slotProps={{ htmlInput: { 'aria-label': 'Day' } }} />
        <IconButton aria-label="Next day" onClick={() => setDate(addDays(date, 1))}><ChevronRight /></IconButton>
        <Button size="small" onClick={() => setDate(localToday(tz))}>Today</Button>
        <Typography variant="body2" color="text.secondary">
          {tz} · {list.length} appointments{Object.entries(counts).map(([s, n]) => ` · ${n} ${statusLabel(s)}`).join('')}
        </Typography>
        <Box sx={{ flex: 1 }} />
        {can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => setBooking(true)}>Book</Button>}
      </Stack>
      {appts.error && <Alert severity="error">{errorMessage(appts.error)}</Alert>}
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
                {d.name} <Chip size="small" sx={{ ml: 0.5 }} label={d.direction === 'BOTH' ? 'in/out' : d.direction === 'INBOUND' ? 'in' : 'out'} />
              </Box>
              <Box data-testid={`dock-row-${d.dockId}`} sx={{ position: 'relative', flex: 1, bgcolor: 'action.hover' }}
                onDragOver={(e) => e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  const id = Number(e.dataTransfer.getData('text/plain'));
                  const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
                  if (id) move(id, d.dockId, (e.clientX - box.left) / PX_PER_MIN);
                }}>
                {list.filter((a) => a.dockId === d.dockId).map((a) => {
                  const start = localParts(a.startsAt, tz);
                  const left = start.date < date ? 0 : start.minutes;
                  const width = Math.max(8, (Date.parse(a.endsAt) - Date.parse(a.startsAt)) / 60000) * PX_PER_MIN;
                  return (
                    <Tooltip key={a.id} title={`${localHHMM(a.startsAt, tz)}–${localHHMM(a.endsAt, tz)} · ${a.carrierName ?? 'no carrier'} · ${statusLabel(a.status)} ${arrivalLabel(a)}`}>
                      <Box role="button" aria-label={`Appointment ${a.id}`} draggable={a.status === 'BOOKED' && can('MANAGE_OPERATIONS')}
                        onDragStart={(e) => e.dataTransfer.setData('text/plain', String(a.id))}
                        onClick={() => setOpen(a)}
                        sx={{
                          position: 'absolute', top: 4, bottom: 4, left: left * PX_PER_MIN, width, bgcolor: STATUS_COLOR[a.status] ?? 'grey.500',
                          color: '#fff', borderRadius: 1, px: 0.5, fontSize: 11, overflow: 'hidden', whiteSpace: 'nowrap', cursor: 'pointer',
                        }}>
                        {a.reference ?? `#${a.id}`} · {a.carrierName ?? ''}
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

function DockRow({ dock, onSaved, setError }: { dock: WarehouseDockSettings['docks'][number]; onSaved: () => void; setError: (e: string) => void }) {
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
    } catch (e) { setError(errorMessage(e)); }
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

function DocksView({ warehouseId, settings, setError }: { warehouseId: number; settings: WarehouseDockSettings; setError: (e: string) => void }) {
  const { can } = useAuth();
  const client = useQueryClient();
  const tz = settings.timeZone;
  const today = localToday(tz);
  const [closure, setClosure] = useState({ dockId: 0, from: today, fromTime: '00:00', to: today, toTime: '23:59', reason: '' });
  const refresh = () => client.invalidateQueries({ queryKey: ['dock-settings', warehouseId] });
  const add = async () => {
    try {
      await api('POST', `/api/warehouses/${warehouseId}/dock-closures`, {
        dockId: closure.dockId, startsAt: zonedToUtc(closure.from, closure.fromTime, tz), endsAt: zonedToUtc(closure.to, closure.toTime, tz), reason: closure.reason,
      });
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const remove = async (id: number) => {
    try { await api('DELETE', `/api/dock-closures/${id}`); refresh(); } catch (e) { setError(errorMessage(e)); }
  };
  const dockName = (id: number) => (id === 0 ? 'Every dock' : settings.docks.find((d) => d.dockId === id)?.name ?? `Dock ${id}`);
  return (
    <Paper sx={{ p: 2 }}>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
        Which way each dock works, and when it takes appointments ({tz}). Closing at or before opening means the next morning.
      </Typography>
      <Table size="small">
        <TableHead><TableRow><TableCell>Dock</TableCell><TableCell>Direction</TableCell><TableCell>Opening hours</TableCell><TableCell /></TableRow></TableHead>
        <TableBody>
          {settings.docks.map((d) => <DockRow key={`${d.dockId}-${d.direction}-${d.hours.length}`} dock={d} onSaved={refresh} setError={setError} />)}
        </TableBody>
      </Table>
      <Typography variant="h6" sx={{ mt: 3 }}>Closures</Typography>
      <Table size="small">
        <TableBody>
          {settings.closures.length === 0 && <TableRow><TableCell>No closures ahead.</TableCell></TableRow>}
          {settings.closures.map((c) => (
            <TableRow key={c.id}>
              <TableCell>{dockName(c.dockId)}</TableCell>
              <TableCell>{localParts(c.startsAt, tz).date} {localHHMM(c.startsAt, tz)} – {localParts(c.endsAt, tz).date} {localHHMM(c.endsAt, tz)}</TableCell>
              <TableCell>{c.reason}</TableCell>
              <TableCell>{can('MANAGE_SETTINGS') && <IconButton size="small" aria-label={`Remove closure ${c.id}`} onClick={() => remove(c.id)}><Delete fontSize="small" /></IconButton>}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {can('MANAGE_SETTINGS') && (
        <Stack direction="row" spacing={1} sx={{ mt: 1, flexWrap: 'wrap', alignItems: 'center' }}>
          <Select size="small" value={closure.dockId} onChange={(e) => setClosure({ ...closure, dockId: Number(e.target.value) })} inputProps={{ 'aria-label': 'Closure dock' }}>
            <MenuItem value={0}>Every dock</MenuItem>
            {settings.docks.map((d) => <MenuItem key={d.dockId} value={d.dockId}>{d.name}</MenuItem>)}
          </Select>
          <TextField size="small" type="date" value={closure.from} onChange={(e) => setClosure({ ...closure, from: e.target.value })} slotProps={{ htmlInput: { 'aria-label': 'Closed from' } }} />
          <TextField size="small" type="time" value={closure.fromTime} onChange={(e) => setClosure({ ...closure, fromTime: e.target.value })} />
          <Typography>to</Typography>
          <TextField size="small" type="date" value={closure.to} onChange={(e) => setClosure({ ...closure, to: e.target.value })} slotProps={{ htmlInput: { 'aria-label': 'Closed until' } }} />
          <TextField size="small" type="time" value={closure.toTime} onChange={(e) => setClosure({ ...closure, toTime: e.target.value })} />
          <TextField size="small" label="Reason" value={closure.reason} onChange={(e) => setClosure({ ...closure, reason: e.target.value })} />
          <Button onClick={add}>Add closure</Button>
        </Stack>
      )}
    </Paper>
  );
}

// ------------------------------------------------------------------------------ reports

function ReportsView({ warehouseId, settings }: { warehouseId: number; settings: WarehouseDockSettings }) {
  const today = localToday(settings.timeZone);
  const [from, setFrom] = useState(addDays(today, -27));
  const [to, setTo] = useState(today);
  const [groupBy, setGroupBy] = useState('carrier');
  const q = `warehouseId=${warehouseId}&from=${from}&to=${to}`;
  const onTime = useQuery({ queryKey: ['on-time', q, groupBy], queryFn: () => api<OnTimeReport>('GET', `/api/reports/appointments?${q}&groupBy=${groupBy}`) });
  const use = useQuery({
    queryKey: ['dock-use', warehouseId, to],
    queryFn: () => api<DockDayUse[]>('GET', `/api/reports/dock-utilization?warehouseId=${warehouseId}&from=${addDays(to, -6)}&to=${to}`),
  });
  const days = useMemo(() => Array.from(new Set((use.data ?? []).map((r) => r.date))), [use.data]);
  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={1} sx={{ mb: 1, alignItems: 'center' }}>
        <TextField size="small" type="date" label="From" value={from} onChange={(e) => setFrom(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField size="small" type="date" label="To" value={to} onChange={(e) => setTo(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <Select size="small" value={groupBy} onChange={(e) => setGroupBy(e.target.value)} inputProps={{ 'aria-label': 'Group by' }}>
          <MenuItem value="carrier">By carrier</MenuItem><MenuItem value="vendor">By vendor</MenuItem><MenuItem value="week">By week</MenuItem>
        </Select>
        <Button size="small" startIcon={<Download />} onClick={() => download(`/api/reports/appointments?${q}&groupBy=${groupBy}&format=csv`, `on-time-${from}-to-${to}.csv`)}>CSV</Button>
      </Stack>
      <Typography variant="h6">On-time arrivals</Typography>
      {onTime.data && (
        <Table size="small">
          <TableHead><TableRow>
            <TableCell /><TableCell align="right">Appointments</TableCell><TableCell align="right">Early</TableCell><TableCell align="right">On time</TableCell>
            <TableCell align="right">Late</TableCell><TableCell align="right">No-show</TableCell><TableCell align="right">On time %</TableCell>
          </TableRow></TableHead>
          <TableBody>
            {[...onTime.data.rows, onTime.data.total].map((r) => (
              <TableRow key={r.key} sx={r.key === 'total' ? { '& td': { fontWeight: 700 } } : undefined}>
                <TableCell>{r.label}</TableCell><TableCell align="right">{r.appointments}</TableCell><TableCell align="right">{r.early}</TableCell>
                <TableCell align="right">{r.onTime}</TableCell><TableCell align="right">{r.late}</TableCell><TableCell align="right">{r.noShow}</TableCell>
                <TableCell align="right">{r.onTimePct == null ? '–' : `${r.onTimePct}%`}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
      <Typography variant="h6" sx={{ mt: 3 }}>Dock use, the week to {to}</Typography>
      {use.data && (
        <Table size="small">
          <TableHead><TableRow><TableCell>Dock</TableCell>{days.map((d) => <TableCell key={d} align="right">{d.slice(5)}</TableCell>)}</TableRow></TableHead>
          <TableBody>
            {settings.docks.map((dock) => (
              <TableRow key={dock.dockId}>
                <TableCell>{dock.name}</TableCell>
                {days.map((day) => {
                  const r = use.data!.find((x) => x.dockId === dock.dockId && x.date === day);
                  return <TableCell key={day} align="right">{r?.utilization == null ? 'closed' : `${r.utilization}%`}</TableCell>;
                })}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </Paper>
  );
}

// ------------------------------------------------------------------------------ the page

export default function DockSchedulePage({ setNotification }: BaseProps) {
  const [warehouseId, setWarehouseId] = useState(0);
  const [tab, setTab] = useState(0);
  const [error, setError] = useState('');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => fetchAll('/api/warehouses') as Promise<Warehouse[]> });
  useEffect(() => {
    if (!warehouseId && warehouses.data?.length) setWarehouseId(warehouses.data[0].id);
  }, [warehouses.data, warehouseId]);
  const settings = useQuery({
    queryKey: ['dock-settings', warehouseId],
    queryFn: () => api<WarehouseDockSettings>('GET', `/api/warehouses/${warehouseId}/dock-settings`),
    enabled: warehouseId > 0,
  });
  void setNotification;
  return (
    <Page>
      <PanelBar title="Dock schedule">
        <FormControl size="small" sx={{ minWidth: 180 }}>
          <InputLabel id="dock-warehouse">Warehouse</InputLabel>
          <Select labelId="dock-warehouse" label="Warehouse" value={warehouseId || ''} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
      </PanelBar>
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 1 }}>
        <Tab label="Schedule" /><Tab label="Docks and hours" /><Tab label="Reports" />
      </Tabs>
      {!settings.data ? <LinearProgress /> : (
        <>
          {tab === 0 && <DayView warehouseId={warehouseId} settings={settings.data} setError={setError} />}
          {tab === 1 && <DocksView warehouseId={warehouseId} settings={settings.data} setError={setError} />}
          {tab === 2 && <ReportsView warehouseId={warehouseId} settings={settings.data} />}
        </>
      )}
    </Page>
  );
}
