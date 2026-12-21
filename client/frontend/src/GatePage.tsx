/**
 * Gate check-in (design.md §15.7): a kiosk form for trucks arriving at a warehouse, and the
 * trucks on site, to check out when they leave.
 */
import React, { useState } from 'react';
import {
  Alert, Autocomplete, Button, Chip, FormControl, FormControlLabel, InputLabel, MenuItem, Paper, Select, Stack, Switch,
  Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps, Warehouse } from './schema';
import { api, errorMessage } from './service';
import { formatDateTime } from './locale';
import type { Carrier, CheckInDto, CheckInResponse, GateVisit, Yard } from './api-types';

const EMPTY = { plateNumber: '', trailerNumber: '', sealNumber: '', driverName: '', driverPhone: '', driverLicense: '', driverLicenseState: '', references: '', notes: '', hook: '' };

export default function GatePage({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number>(0);
  const [form, setForm] = useState({ ...EMPTY });
  const [carrier, setCarrier] = useState<Carrier | string | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [result, setResult] = useState<CheckInResponse | null>(null);

  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const carriers = useQuery({ queryKey: ['carriers'], queryFn: () => api<Carrier[]>('GET', '/api/carriers') });
  const warehouse = warehouseId || warehouses.data?.[0]?.id || 0;
  const visits = useQuery({
    queryKey: ['gate-visits', warehouse, showAll],
    queryFn: () => api<GateVisit[]>('GET', `/api/gate/visits?warehouseId=${warehouse}${showAll ? '&all=true' : ''}`),
    enabled: warehouse > 0,
    refetchInterval: 30_000,
  });
  // Trailers in the yard a truck can take away (a hook; design.md §19.3)
  const yard = useQuery({ queryKey: ['yard', warehouse], queryFn: () => api<Yard>('GET', `/api/yard?warehouseId=${warehouse}`), enabled: warehouse > 0 });
  const hookable = (yard.data?.trailers ?? []).filter((t) => !t.departedVisitId);

  const checkIn = useMutation({
    mutationFn: (dto: CheckInDto) => api<CheckInResponse>('POST', '/api/gate/check-in', dto),
    onSuccess: (res) => {
      setResult(res);
      setNotification(res.message);
      setForm({ ...EMPTY });
      setCarrier(null);
      queryClient.invalidateQueries({ queryKey: ['gate-visits'] });
      queryClient.invalidateQueries({ queryKey: ['yard'] });
    },
  });
  const checkOut = useMutation({
    mutationFn: ({ id, drop }: { id: number, drop: boolean }) => api<GateVisit>('PUT', `/api/gate/visits/${id}/check-out`, { dropTrailer: drop }),
    onSuccess: (v, { drop }) => {
      setNotification(drop ? `Checked out ${v.plateNumber ?? ''}; trailer ${v.trailerNumber ?? ''} stays in the yard` : `Checked out ${v.plateNumber ?? ''}`);
      queryClient.invalidateQueries({ queryKey: ['gate-visits'] });
      queryClient.invalidateQueries({ queryKey: ['yard'] });
    },
    onError: (e) => setNotification(errorMessage(e)),
  });

  const field = (name: keyof typeof EMPTY, label: string, extra: Partial<React.ComponentProps<typeof TextField>> = {}) => (
    <TextField label={label} value={form[name]} onChange={(e) => setForm({ ...form, [name]: e.target.value })} size="small" fullWidth {...extra} />
  );

  const submit = () => {
    setResult(null);
    const references = form.references.split(/[,\s]+/).map((r) => r.trim()).filter(Boolean);
    checkIn.mutate({
      warehouseId: warehouse,
      plateNumber: form.plateNumber,
      trailerNumber: form.trailerNumber || null,
      sealNumber: form.sealNumber || null,
      driverName: form.driverName,
      driverPhone: form.driverPhone || null,
      driverLicense: form.driverLicense || null,
      driverLicenseState: form.driverLicenseState || null,
      carrierCompanyId: typeof carrier === 'object' && carrier ? carrier.id : null,
      carrierName: typeof carrier === 'string' && carrier.trim() ? carrier.trim() : null,
      referenceNumbers: references,
      notes: form.notes || null,
      hookTrailerNumber: form.hook || null,
    });
  };

  return (
    <Stack spacing={2} sx={{ m: 3, width: '100%', maxWidth: 1100 }}>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
        <Typography variant="h4" sx={{ flexGrow: 1 }}>Gate</Typography>
        <FormControl size="small" sx={{ minWidth: 220 }}>
          <InputLabel id="gate-warehouse">Warehouse</InputLabel>
          <Select labelId="gate-warehouse" label="Warehouse" value={warehouse || ''} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
      </Stack>

      <Paper sx={{ p: 2 }}>
        <Typography variant="h6" sx={{ mb: 2 }}>Check a truck in</Typography>
        <Stack spacing={2}>
          <Stack direction="row" spacing={2}>
            {field('plateNumber', 'Plate number', { required: true, slotProps: { htmlInput: { 'data-testid': 'plate' } } })}
            {field('trailerNumber', 'Trailer / container number')}
            {field('sealNumber', 'Seal number')}
          </Stack>
          <Stack direction="row" spacing={2}>
            {field('driverName', 'Driver name', { required: true, slotProps: { htmlInput: { 'data-testid': 'driver' } } })}
            {field('driverPhone', 'Driver phone')}
            {field('driverLicense', 'License number')}
            {field('driverLicenseState', 'State', { sx: { maxWidth: 100 }, slotProps: { htmlInput: { maxLength: 2 } } })}
          </Stack>
          <Stack direction="row" spacing={2}>
            <Autocomplete
              freeSolo
              fullWidth
              size="small"
              options={carriers.data ?? []}
              getOptionLabel={(c) => (typeof c === 'string' ? c : c.name)}
              value={carrier}
              onChange={(_, v) => setCarrier(v)}
              onInputChange={(_, v, reason) => { if (reason === 'input') setCarrier(v); }}
              renderInput={(params) => <TextField {...params} label="Carrier" />}
            />
            {field('references', 'Load references (PO, BOL or ASN numbers)', { helperText: 'Separate several with commas' })}
          </Stack>
          <Stack direction="row" spacing={2}>
            <FormControl size="small" fullWidth>
              <InputLabel id="gate-hook">Take a trailer from the yard</InputLabel>
              <Select labelId="gate-hook" label="Take a trailer from the yard" value={form.hook} onChange={(e) => setForm({ ...form, hook: e.target.value })}>
                <MenuItem value=""><em>None</em></MenuItem>
                {hookable.map((t) => <MenuItem key={t.id} value={t.trailerNumber}>{t.trailerNumber} · {t.location}{t.carrierName ? ` · ${t.carrierName}` : ''}</MenuItem>)}
              </Select>
            </FormControl>
            {field('notes', 'Notes')}
          </Stack>
          {checkIn.isError && <Alert severity="error">{errorMessage(checkIn.error)}</Alert>}
          {result && <Alert severity="success">{result.message}</Alert>}
          {result?.trailer && (
            <Chip sx={{ alignSelf: 'flex-start' }} color={result.trailer.dockId ? 'success' : 'default'} label={`Trailer ${result.trailer.trailerNumber}: ${result.trailer.location}`} />
          )}
          {result?.appointment && (
            <Chip
              sx={{ alignSelf: 'flex-start' }}
              color={result.appointment.arrival === 'ON_TIME' ? 'success' : result.appointment.arrival === 'UNSCHEDULED' ? 'default' : 'warning'}
              label={result.appointment.appointmentId
                ? `Appointment ${result.appointment.appointmentId}${result.appointment.dockName ? ` at dock ${result.appointment.dockName}` : ''}: ${result.appointment.arrival.toLowerCase().replace('_', ' ')}`
                : 'No dock appointment'}
            />
          )}
          <Stack direction="row">
            <Button variant="contained" onClick={submit} disabled={checkIn.isPending || !form.plateNumber.trim() || !form.driverName.trim() || !warehouse}>
              Check in
            </Button>
          </Stack>
        </Stack>
      </Paper>

      <Paper sx={{ p: 2 }}>
        <Stack direction="row" sx={{ alignItems: 'center', mb: 1 }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>{showAll ? 'Last 7 days' : 'On site'}</Typography>
          <FormControlLabel control={<Switch checked={showAll} onChange={(e) => setShowAll(e.target.checked)} />} label="Include checked out" />
        </Stack>
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell>Plate</TableCell><TableCell>Trailer</TableCell><TableCell>Carrier</TableCell><TableCell>Driver</TableCell>
              <TableCell>Loads</TableCell><TableCell>In</TableCell><TableCell>Out</TableCell><TableCell />
            </TableRow>
          </TableHead>
          <TableBody>
            {(visits.data ?? []).map((v) => (
              <TableRow key={v.id}>
                <TableCell>{v.plateNumber}</TableCell>
                <TableCell>{v.trailerNumber}</TableCell>
                <TableCell>{v.carrierName}</TableCell>
                <TableCell>{v.driverName}{v.driverPhone ? ` · ${v.driverPhone}` : ''}</TableCell>
                <TableCell>{v.loadIds.map((id) => <Chip key={id} size="small" label={`#${id}`} sx={{ mr: 0.5 }} />)}</TableCell>
                <TableCell>{formatDateTime(v.checkedInAt)}</TableCell>
                <TableCell>{formatDateTime(v.checkedOutAt)}</TableCell>
                <TableCell>
                  {v.status === 'CHECKED_IN' && <Button size="small" onClick={() => checkOut.mutate({ id: v.id, drop: false })}>Check out</Button>}
                  {v.status === 'CHECKED_IN' && v.trailerNumber && (
                    <Button size="small" title="The driver leaves without the trailer: it stays in the yard" onClick={() => checkOut.mutate({ id: v.id, drop: true })}>
                      Drop trailer
                    </Button>
                  )}
                </TableCell>
              </TableRow>
            ))}
            {visits.data?.length === 0 && (
              <TableRow><TableCell colSpan={8}><Typography color="text.secondary">No trucks {showAll ? 'in the last 7 days' : 'on site'}</Typography></TableCell></TableRow>
            )}
          </TableBody>
        </Table>
      </Paper>
    </Stack>
  );
}
