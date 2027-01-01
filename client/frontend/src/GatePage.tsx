/**
 * Gate check-in (design.md §15.7): a kiosk form for trucks arriving at a warehouse, and the
 * trucks on site, to check out when they leave.
 */
import React, { useState } from 'react';
import { Alert, Autocomplete, Button, Chip, FormControlLabel, Stack, Switch, TextField } from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import Page from './components/Page';
import type { Carrier, CheckInDto, CheckInResponse, GateVisit, Yard } from './api-types';
import { DataTable, DateTime, ErrorAlert, PageHeader, Section, SelectField, WarehouseSelect, humanize, useNotify, type Column } from './ui';

const EMPTY = { plateNumber: '', trailerNumber: '', sealNumber: '', driverName: '', driverPhone: '', driverLicense: '', driverLicenseState: '', references: '', notes: '', hook: '' };

export default function GatePage() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [form, setForm] = useState({ ...EMPTY });
  const [carrier, setCarrier] = useState<Carrier | string | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [result, setResult] = useState<CheckInResponse | null>(null);

  const carriers = useQuery({ queryKey: ['carriers'], queryFn: () => api<Carrier[]>('GET', '/api/carriers') });
  const warehouse = warehouseId ?? 0;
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
      notify(res.message);
      setForm({ ...EMPTY });
      setCarrier(null);
      queryClient.invalidateQueries({ queryKey: ['gate-visits'] });
      queryClient.invalidateQueries({ queryKey: ['yard'] });
    },
  });
  const checkOut = useMutation({
    mutationFn: ({ id, drop }: { id: number, drop: boolean }) => api<GateVisit>('PUT', `/api/gate/visits/${id}/check-out`, { dropTrailer: drop }),
    onSuccess: (v, { drop }) => {
      notify(drop ? `Checked out ${v.plateNumber ?? ''}; trailer ${v.trailerNumber ?? ''} stays in the yard` : `Checked out ${v.plateNumber ?? ''}`);
      queryClient.invalidateQueries({ queryKey: ['gate-visits'] });
      queryClient.invalidateQueries({ queryKey: ['yard'] });
    },
    onError: (e) => notify.error(errorMessage(e)),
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

  const columns: Column<GateVisit>[] = [
    { id: 'plateNumber', header: 'Plate', sortable: true },
    { id: 'trailerNumber', header: 'Trailer', cell: (v) => v.trailerNumber ?? '' },
    { id: 'carrierName', header: 'Carrier', sortable: true, cell: (v) => v.carrierName ?? '' },
    { id: 'driver', header: 'Driver', cell: (v) => `${v.driverName}${v.driverPhone ? ` · ${v.driverPhone}` : ''}` },
    { id: 'loads', header: 'Loads', cell: (v) => v.loadIds.map((id) => <Chip key={id} size="small" variant="outlined" label={`#${id}`} sx={{ mr: 0.5 }} />) },
    { id: 'checkedInAt', header: 'In', sortable: true, cell: (v) => <DateTime value={v.checkedInAt} warehouseId={v.warehouseId} /> },
    { id: 'checkedOutAt', header: 'Out', cell: (v) => <DateTime value={v.checkedOutAt} warehouseId={v.warehouseId} /> },
  ];

  return (
    <Page>
      <PageHeader title="Gate">
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />
      </PageHeader>
      <Stack spacing={2}>
        <Section title="Check a truck in">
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
              <SelectField label="Take a trailer from the yard" value={form.hook || null} onChange={(v) => setForm({ ...form, hook: v ?? '' })} none="None" fullWidth
                options={hookable.map((t) => ({ value: t.trailerNumber, label: `${t.trailerNumber} · ${t.location}${t.carrierName ? ` · ${t.carrierName}` : ''}` }))} />
              {field('notes', 'Notes')}
            </Stack>
            <ErrorAlert error={checkIn.error} />
            {result && <Alert severity="success">{result.message}</Alert>}
            {result?.trailer && (
              <Chip sx={{ alignSelf: 'flex-start' }} variant="outlined" color={result.trailer.dockId ? 'success' : 'default'} label={`Trailer ${result.trailer.trailerNumber}: ${result.trailer.location}`} />
            )}
            {result?.appointment && (
              <Chip
                sx={{ alignSelf: 'flex-start' }}
                variant="outlined"
                color={result.appointment.arrival === 'ON_TIME' ? 'success' : result.appointment.arrival === 'UNSCHEDULED' ? 'default' : 'warning'}
                label={result.appointment.appointmentId
                  ? `Appointment ${result.appointment.appointmentId}${result.appointment.dockName ? ` at dock ${result.appointment.dockName}` : ''}: ${humanize(result.appointment.arrival)}`
                  : 'No dock appointment'}
              />
            )}
            <Stack direction="row">
              <Button variant="contained" onClick={submit} disabled={checkIn.isPending || !form.plateNumber.trim() || !form.driverName.trim() || !warehouse}>
                Check in
              </Button>
            </Stack>
          </Stack>
        </Section>

        <Section title={showAll ? 'Last 7 days' : 'On site'}
          actions={<FormControlLabel control={<Switch checked={showAll} onChange={(e) => setShowAll(e.target.checked)} />} label="Include checked out" />}>
          <DataTable label={showAll ? 'Trucks in the last 7 days' : 'Trucks on site'} columns={columns} rows={visits.data} rowKey={(v) => v.id}
            loading={visits.isPending && warehouse > 0} error={visits.error} onRetry={() => visits.refetch()}
            empty={`No trucks ${showAll ? 'in the last 7 days' : 'on site'}.`}
            actions={(v) => v.status === 'CHECKED_IN' && (
              <>
                <Button size="small" onClick={() => checkOut.mutate({ id: v.id, drop: false })}>Check out</Button>
                {v.trailerNumber && (
                  <Button size="small" title="The driver leaves without the trailer: it stays in the yard" onClick={() => checkOut.mutate({ id: v.id, drop: true })}>
                    Drop trailer
                  </Button>
                )}
              </>
            )} />
        </Section>
      </Stack>
    </Page>
  );
}
