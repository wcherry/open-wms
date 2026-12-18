/** The carrier portal (design.md §19.1): a carrier user's whole app. Their loads, booking a dock
 * time for them, and their appointments, in each warehouse's own time. No staff navigation. */
import React, { useState } from 'react';
import {
  Alert, AppBar, Box, Button, Checkbox, Chip, Dialog, DialogActions, DialogContent, DialogTitle, Stack, Tab, Table, TableBody, TableCell,
  TableHead, TableRow, Tabs, TextField, Toolbar, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import { addDays, localHHMM, localParts, localToday } from './zonedTime';
import { arrivalLabel, statusLabel } from './DockSchedulePage';
import type { Appointment, Availability, CarrierLoad } from './api-types';

/** The free start times across docks, earliest first, each with the first dock that has it. */
export function freeTimes(a: Availability): { startsAt: string; dockId: number }[] {
  const seen = new Map<string, number>();
  for (const d of a.docks) for (const s of d.slots) if (!seen.has(s)) seen.set(s, d.dockId);
  return Array.from(seen.entries()).sort(([x], [y]) => Date.parse(x) - Date.parse(y)).map(([startsAt, dockId]) => ({ startsAt, dockId }));
}

const when = (iso: string, tz: string) => `${localParts(iso, tz).date} ${localHHMM(iso, tz)}`;

function BookDialog({ loads, appointment, onClose }: { loads: CarrierLoad[]; appointment?: Appointment; onClose: (changed: boolean) => void }) {
  const tz = loads[0].timeZone;
  const [date, setDate] = useState(appointment ? localParts(appointment.startsAt, tz).date : localParts(loads[0].expectedDelivery, tz).date);
  const [reference, setReference] = useState(appointment?.reference ?? '');
  const [error, setError] = useState('');
  const ids = loads.map((l) => l.id).join(',');
  const avail = useQuery({
    queryKey: ['carrier-availability', ids, date, appointment?.id],
    queryFn: () => api<Availability>('GET', `/api/carrier/availability?loadIds=${ids}&date=${date}${appointment ? `&exceptAppointment=${appointment.id}` : ''}`),
    retry: false,
  });
  const pick = async (startsAt: string, dockId: number) => {
    setError('');
    try {
      if (appointment) await api('PUT', `/api/carrier/appointments/${appointment.id}`, { startsAt, dockId });
      else await api('POST', '/api/carrier/appointments', { loadIds: loads.map((l) => l.id), startsAt, dockId, reference: reference || null });
      onClose(true);
    } catch (e) { setError(errorMessage(e)); }
  };
  const times = avail.data ? freeTimes(avail.data) : [];
  return (
    <Dialog open onClose={() => onClose(false)} maxWidth="sm" fullWidth>
      <DialogTitle>{appointment ? `Move appointment ${appointment.id}` : 'Book a dock time'}</DialogTitle>
      <DialogContent>
        <Typography variant="body2" sx={{ mb: 1 }}>
          {loads.map((l) => l.referenceNumber).join(', ')} at {loads[0].warehouseName} · times are {tz}
          {avail.data && ` · ${avail.data.minutes} minutes at the dock`}
        </Typography>
        {error && <Alert severity="warning" sx={{ mb: 1 }}>{error}</Alert>}
        {avail.error && <Alert severity="warning" sx={{ mb: 1 }}>{errorMessage(avail.error)}</Alert>}
        <Stack direction="row" spacing={1} sx={{ mb: 2, alignItems: 'center' }}>
          <Button size="small" onClick={() => setDate(addDays(date, -1))} disabled={date <= localToday(tz)}>Earlier day</Button>
          <TextField type="date" size="small" value={date} onChange={(e) => e.target.value && setDate(e.target.value)} slotProps={{ htmlInput: { 'aria-label': 'Day' } }} />
          <Button size="small" onClick={() => setDate(addDays(date, 1))}>Later day</Button>
        </Stack>
        {!appointment && <TextField size="small" label="Your reference (optional)" value={reference} onChange={(e) => setReference(e.target.value)} sx={{ mb: 2 }} fullWidth />}
        {avail.data && times.length === 0 && <Typography>No free times that day.</Typography>}
        <Box sx={{ display: 'flex', flexWrap: 'wrap', gap: 1 }}>
          {times.map((t) => <Button key={t.startsAt} variant="outlined" size="small" onClick={() => pick(t.startsAt, t.dockId)}>{localHHMM(t.startsAt, tz)}</Button>)}
        </Box>
      </DialogContent>
      <DialogActions><Button onClick={() => onClose(false)}>Close</Button></DialogActions>
    </Dialog>
  );
}

function MyLoads({ loads, appointments, refresh }: { loads: CarrierLoad[]; appointments: Appointment[]; refresh: () => void }) {
  const [chosen, setChosen] = useState<number[]>([]);
  const [booking, setBooking] = useState<{ loads: CarrierLoad[]; appointment?: Appointment } | null>(null);
  const selected = loads.filter((l) => chosen.includes(l.id));
  const together = selected.length > 0 && selected.every((l) => l.warehouseId === selected[0].warehouseId && l.type === selected[0].type);
  return (
    <>
      <Stack direction="row" spacing={1} sx={{ mb: 1, alignItems: 'center' }}>
        <Button variant="contained" disabled={!together} onClick={() => setBooking({ loads: selected })}>Book a time for {selected.length || ''} selected</Button>
        {selected.length > 0 && !together && <Typography variant="body2" color="text.secondary">Loads booked together must be at one warehouse, all pickups or all deliveries.</Typography>}
      </Stack>
      <Table size="small">
        <TableHead><TableRow><TableCell /><TableCell>Load</TableCell><TableCell>Warehouse</TableCell><TableCell>Kind</TableCell><TableCell>Pallets</TableCell><TableCell>Expected</TableCell><TableCell>Appointment</TableCell></TableRow></TableHead>
        <TableBody>
          {loads.length === 0 && <TableRow><TableCell colSpan={7}>No open loads for your company.</TableCell></TableRow>}
          {loads.map((l) => {
            const appt = appointments.find((a) => a.id === l.appointmentId);
            return (
              <TableRow key={l.id}>
                <TableCell padding="checkbox">
                  {!l.appointmentId && <Checkbox checked={chosen.includes(l.id)} slotProps={{ input: { 'aria-label': `Select ${l.referenceNumber}` } }}
                    onChange={() => setChosen((c) => (c.includes(l.id) ? c.filter((x) => x !== l.id) : [...c, l.id]))} />}
                </TableCell>
                <TableCell>{l.referenceNumber}</TableCell>
                <TableCell>{l.warehouseName}</TableCell>
                <TableCell>{l.type === 'RECEIVING' ? 'delivery' : 'pickup'}</TableCell>
                <TableCell>{l.numberOfPallets ?? 0}</TableCell>
                <TableCell>{when(l.expectedDelivery, l.timeZone)}</TableCell>
                <TableCell>
                  {l.appointmentStartsAt ? (
                    <>{when(l.appointmentStartsAt, l.timeZone)} <Chip size="small" label={statusLabel(l.appointmentStatus ?? '')} />
                      {appt?.status === 'BOOKED' && <Button size="small" onClick={() => setBooking({ loads: [l], appointment: appt })}>Move</Button>}</>
                  ) : 'not booked'}
                </TableCell>
              </TableRow>
            );
          })}
        </TableBody>
      </Table>
      {booking && <BookDialog loads={booking.loads} appointment={booking.appointment} onClose={(changed) => { setBooking(null); setChosen([]); if (changed) refresh(); }} />}
    </>
  );
}

function MyAppointments({ appointments, refresh }: { appointments: Appointment[]; refresh: () => void }) {
  const [error, setError] = useState('');
  const cancel = async (id: number) => {
    setError('');
    try { await api('PUT', `/api/carrier/appointments/${id}/cancel`); refresh(); } catch (e) { setError(errorMessage(e)); }
  };
  return (
    <>
      {error && <Alert severity="warning" sx={{ mb: 1 }}>{error}</Alert>}
      <Table size="small">
        <TableHead><TableRow><TableCell>When</TableCell><TableCell>Warehouse</TableCell><TableCell>Dock</TableCell><TableCell>Loads</TableCell><TableCell>Status</TableCell><TableCell /></TableRow></TableHead>
        <TableBody>
          {appointments.length === 0 && <TableRow><TableCell colSpan={6}>No appointments.</TableCell></TableRow>}
          {appointments.map((a) => {
            const tz = a.timeZone ?? 'UTC';
            return (
              <TableRow key={a.id}>
                <TableCell>{when(a.startsAt, tz)}–{localHHMM(a.endsAt, tz)} ({tz})</TableCell>
                <TableCell>{a.warehouseName}</TableCell>
                <TableCell>{a.dockName}</TableCell>
                <TableCell>{a.loads.map((l) => l.referenceNumber).join(', ')}</TableCell>
                <TableCell>{statusLabel(a.status)} {arrivalLabel(a)}</TableCell>
                <TableCell>{a.status === 'BOOKED' && <Button size="small" color="error" onClick={() => cancel(a.id)}>Cancel</Button>}</TableCell>
              </TableRow>
            );
          })}
        </TableBody>
      </Table>
    </>
  );
}

export default function CarrierPortal() {
  const { session } = useAuth();
  const client = useQueryClient();
  const [tab, setTab] = useState(0);
  const loads = useQuery({ queryKey: ['carrier-loads'], queryFn: () => api<CarrierLoad[]>('GET', '/api/carrier/loads') });
  const appts = useQuery({ queryKey: ['carrier-appointments'], queryFn: () => api<Appointment[]>('GET', '/api/carrier/appointments') });
  const refresh = () => {
    client.invalidateQueries({ queryKey: ['carrier-loads'] });
    client.invalidateQueries({ queryKey: ['carrier-appointments'] });
  };
  const error = loads.error ?? appts.error;
  return (
    <Box>
      <AppBar position="static" color="default" elevation={1}>
        <Toolbar>
          <Typography variant="h6" sx={{ flex: 1 }}>Dock appointments</Typography>
          <Typography variant="body2" sx={{ mr: 2 }}>{session?.user.firstName} {session?.user.lastName}</Typography>
          <Button component={Link} to="/account">Password</Button>
          <Button component={Link} to="/logout">Sign out</Button>
        </Toolbar>
      </AppBar>
      <Box sx={{ p: 3 }}>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{errorMessage(error)}</Alert>}
        <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 2 }}>
          <Tab label="My loads" /><Tab label="My appointments" />
        </Tabs>
        {tab === 0 && loads.data && <MyLoads loads={loads.data} appointments={appts.data ?? []} refresh={refresh} />}
        {tab === 1 && appts.data && <MyAppointments appointments={appts.data} refresh={refresh} />}
      </Box>
    </Box>
  );
}
