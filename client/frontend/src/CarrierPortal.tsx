/** The carrier portal (design.md §19.1): a carrier user's whole app. Their loads, booking a dock
 * time for them, and their appointments, in each warehouse's own time. No staff navigation. */
import React, { useState } from 'react';
import { AppBar, Box, Button, Stack, Tab, Tabs, TextField, Toolbar, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router';
import { api } from './service';
import { useAuth } from './auth';
import { addDays, localHHMM, localParts, localToday } from './zonedTime';
import { arrivalLabel } from './DockSchedulePage';
import type { Appointment, Availability, CarrierLoad } from './api-types';
import { DataTable, DateField, DetailDialog, ErrorAlert, StatusChip, formatDay, useConfirm, type Column, type RowKey } from './ui';

/** The free start times across docks, earliest first, each with the first dock that has it. */
export function freeTimes(a: Availability): { startsAt: string; dockId: number }[] {
  const seen = new Map<string, number>();
  for (const d of a.docks) for (const s of d.slots) if (!seen.has(s)) seen.set(s, d.dockId);
  return Array.from(seen.entries()).sort(([x], [y]) => Date.parse(x) - Date.parse(y)).map(([startsAt, dockId]) => ({ startsAt, dockId }));
}

const when = (iso: string, tz: string) => `${formatDay(localParts(iso, tz).date)} ${localHHMM(iso, tz)}`;

function BookDialog({ loads, appointment, onClose }: { loads: CarrierLoad[]; appointment?: Appointment; onClose: (changed: boolean) => void }) {
  const tz = loads[0].timeZone;
  const [date, setDate] = useState(appointment ? localParts(appointment.startsAt, tz).date : localParts(loads[0].expectedDelivery, tz).date);
  const [reference, setReference] = useState(appointment?.reference ?? '');
  const [error, setError] = useState<unknown>(null);
  const ids = loads.map((l) => l.id).join(',');
  const avail = useQuery({
    queryKey: ['carrier-availability', ids, date, appointment?.id],
    queryFn: () => api<Availability>('GET', `/api/carrier/availability?loadIds=${ids}&date=${date}${appointment ? `&exceptAppointment=${appointment.id}` : ''}`),
    retry: false,
  });
  const pick = async (startsAt: string, dockId: number) => {
    setError(null);
    try {
      if (appointment) await api('PUT', `/api/carrier/appointments/${appointment.id}`, { startsAt, dockId });
      else await api('POST', '/api/carrier/appointments', { loadIds: loads.map((l) => l.id), startsAt, dockId, reference: reference || null });
      onClose(true);
    } catch (e) { setError(e); }
  };
  const times = avail.data ? freeTimes(avail.data) : [];
  const today = localToday(tz);
  return (
    <DetailDialog open onClose={() => onClose(false)} maxWidth="sm" title={appointment ? `Move appointment ${appointment.id}` : 'Book a dock time'}>
      <Stack spacing={2}>
        <Typography variant="body2">
          {loads.map((l) => l.referenceNumber).join(', ')} at {loads[0].warehouseName} · times are {tz}
          {avail.data && ` · ${avail.data.minutes} minutes at the dock`}
        </Typography>
        <ErrorAlert error={error ?? avail.error} onClose={error ? () => setError(null) : undefined} />
        <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
          <Button size="small" onClick={() => setDate(addDays(date, -1))} disabled={date <= today}>Earlier day</Button>
          <DateField label="Day" value={date} onChange={(d) => d && setDate(d)} min={today} />
          <Button size="small" onClick={() => setDate(addDays(date, 1))}>Later day</Button>
        </Stack>
        {!appointment && <TextField size="small" label="Your reference (optional)" value={reference} onChange={(e) => setReference(e.target.value)} fullWidth />}
        {avail.data && times.length === 0 && <Typography>No free times that day.</Typography>}
        <Box role="group" aria-label="Free times" sx={{ display: 'flex', flexWrap: 'wrap', gap: 1 }}>
          {times.map((t) => <Button key={t.startsAt} variant="outlined" size="small" onClick={() => pick(t.startsAt, t.dockId)}>{localHHMM(t.startsAt, tz)}</Button>)}
        </Box>
      </Stack>
    </DetailDialog>
  );
}

function MyLoads({ loads, appointments, refresh }: { loads: CarrierLoad[]; appointments: Appointment[]; refresh: () => void }) {
  const [chosen, setChosen] = useState<Set<RowKey>>(new Set());
  const [booking, setBooking] = useState<{ loads: CarrierLoad[]; appointment?: Appointment } | null>(null);
  const selected = loads.filter((l) => chosen.has(l.id));
  const together = selected.length > 0 && selected.every((l) => l.warehouseId === selected[0].warehouseId && l.type === selected[0].type);
  const columns: Column<CarrierLoad>[] = [
    { id: 'referenceNumber', header: 'Load', sortable: true },
    { id: 'warehouseName', header: 'Warehouse', sortable: true },
    { id: 'type', header: 'Kind', cell: (l) => (l.type === 'RECEIVING' ? 'delivery' : 'pickup') },
    { id: 'numberOfPallets', header: 'Pallets', numeric: true, cell: (l) => l.numberOfPallets ?? 0 },
    { id: 'expectedDelivery', header: 'Expected', cell: (l) => when(l.expectedDelivery, l.timeZone) },
    { id: 'appointment', header: 'Appointment', cell: (l) => {
      const appt = appointments.find((a) => a.id === l.appointmentId);
      return l.appointmentStartsAt ? (
        <>{when(l.appointmentStartsAt, l.timeZone)} <StatusChip status={l.appointmentStatus} kind="appointment" />
          {appt?.status === 'BOOKED' && <Button size="small" onClick={() => setBooking({ loads: [l], appointment: appt })}>Move</Button>}</>
      ) : 'not booked';
    } },
  ];
  return (
    <>
      <Stack direction="row" spacing={1} sx={{ mb: 1, alignItems: 'center' }}>
        <Button variant="contained" disabled={!together} onClick={() => setBooking({ loads: selected })}>Book a time for {selected.length || ''} selected</Button>
        {selected.length > 0 && !together && <Typography variant="body2" color="text.secondary">Loads booked together must be at one warehouse, all pickups or all deliveries.</Typography>}
      </Stack>
      <DataTable label="Your loads" columns={columns} rows={loads} rowKey={(l) => l.id} rowLabel={(l) => l.referenceNumber}
        empty="No open loads for your company." selection={{ selected: chosen, onChange: setChosen, isSelectable: (l) => !l.appointmentId }} />
      {booking && <BookDialog loads={booking.loads} appointment={booking.appointment} onClose={(changed) => { setBooking(null); setChosen(new Set()); if (changed) refresh(); }} />}
    </>
  );
}

function MyAppointments({ appointments, refresh }: { appointments: Appointment[]; refresh: () => void }) {
  const confirm = useConfirm();
  const [error, setError] = useState<unknown>(null);
  const cancel = async (a: Appointment) => {
    if (!(await confirm({ title: `Cancel appointment ${a.id}?`, confirmLabel: 'Cancel appointment', cancelLabel: 'Keep appointment',
      body: 'The dock time is given up; book again to get another.' }))) return;
    setError(null);
    try { await api('PUT', `/api/carrier/appointments/${a.id}/cancel`); refresh(); } catch (e) { setError(e); }
  };
  return (
    <>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      <DataTable label="Your appointments" rows={appointments} rowKey={(a) => a.id} empty="No appointments."
        columns={[
          { id: 'startsAt', header: 'When', sortable: true, cell: (a) => { const tz = a.timeZone ?? 'UTC'; return `${when(a.startsAt, tz)}–${localHHMM(a.endsAt, tz)} (${tz})`; } },
          { id: 'warehouseName', header: 'Warehouse' },
          { id: 'dockName', header: 'Dock' },
          { id: 'loads', header: 'Loads', cell: (a) => a.loads.map((l) => l.referenceNumber).join(', ') },
          { id: 'status', header: 'Status', cell: (a) => <><StatusChip status={a.status} kind="appointment" /> {arrivalLabel(a)}</> },
        ]}
        actions={(a) => a.status === 'BOOKED' && <Button size="small" color="error" onClick={() => cancel(a)}>Cancel</Button>} />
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
          <Typography variant="h6" component="h1" sx={{ flex: 1 }}>Dock appointments</Typography>
          <Typography variant="body2" sx={{ mr: 2 }}>{session?.user.firstName} {session?.user.lastName}</Typography>
          <Button component={Link} to="/account">Password</Button>
          <Button component={Link} to="/logout">Sign out</Button>
        </Toolbar>
      </AppBar>
      <Box sx={{ p: 3 }}>
        <ErrorAlert error={error} sx={{ mb: 2 }} />
        <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 2 }}>
          <Tab label="My loads" /><Tab label="My appointments" />
        </Tabs>
        {tab === 0 && loads.data && <MyLoads loads={loads.data} appointments={appts.data ?? []} refresh={refresh} />}
        {tab === 1 && appts.data && <MyAppointments appointments={appts.data} refresh={refresh} />}
      </Box>
    </Box>
  );
}
