import React, { useEffect, useState } from 'react';
import { Button, FormControlLabel, IconButton, Link, Stack, Switch, TextField, Tooltip, Typography } from '@mui/material';
import type { Utilization, YardSpot } from './api-types';
import DeleteIcon from '@mui/icons-material/Delete';
import EditIcon from '@mui/icons-material/Edit';
import type { DockView as Dock, WarehouseDto as Warehouse, WarehouseLayout } from './api-types';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link as RouterLink, useNavigate, useParams } from "react-router";
import { api } from './service';
import FloorMap from './FloorMap';
import Page from './components/Page';
import {
  DataTable, ErrorAlert, FormDialog, NumberField, PageHeader, Section, SelectField, humanize, useConfirm, useNotify, type Column,
} from './ui';

type Place = { mapX: number | null, mapY: number | null, mapWidth: number | null, mapHeight: number | null };
type DockForm = Place & { id?: number, name: string };
const place = (p?: Partial<Place> | null): Place => ({ mapX: p?.mapX ?? null, mapY: p?.mapY ?? null, mapWidth: p?.mapWidth ?? null, mapHeight: p?.mapHeight ?? null });
const toForm = (d?: Dock): DockForm => ({ id: d?.id, name: d?.name ?? '', ...place(d) });

type SpotForm = DockForm & { spotType: string, scanCode: string };
const toSpotForm = (s?: YardSpot): SpotForm => ({ id: s?.id, name: s?.name ?? '', spotType: s?.spotType ?? 'PARKING', scanCode: s?.scanCode ?? '', ...place(s) });

const SPOT_TYPES = [
  { value: 'STAGING', label: 'Staging (near the doors)' },
  { value: 'PARKING', label: 'Parking' },
  { value: 'DROP', label: 'Drop (trailers left by drivers)' },
];

/** "x, y (w × h)", or "Not placed". */
const position = (p: Partial<Place>) => (p.mapX != null ? `${p.mapX}, ${p.mapY} (${p.mapWidth} × ${p.mapHeight})` : 'Not placed');
/** All four map numbers or none. */
const placeOk = (p: Place) => { const n = [p.mapX, p.mapY, p.mapWidth, p.mapHeight].filter((v) => v != null).length; return n === 0 || n === 4; };

/** The four map numbers of a dock or yard spot. */
function PlaceFields<T extends Place>({ form, onChange }: { form: T, onChange: (f: T) => void }) {
  return (
    <Stack direction="row" spacing={1}>
      {(['mapX', 'mapY', 'mapWidth', 'mapHeight'] as const).map((field) => (
        <NumberField key={field} label={field.replace('map', '')} value={form[field]} min={0} onChange={(v) => onChange({ ...form, [field]: v })} />
      ))}
    </Stack>
  );
}

export default function WarehousePage() {
  const notify = useNotify();
  const confirm = useConfirm();
  const nav = useNavigate();
  const queryClient = useQueryClient();
  const { warehouseId } = useParams();
  const base = `/api/warehouses/${warehouseId}`;
  const warehouse = useQuery({ queryKey: ['warehouse', warehouseId], queryFn: () => api<Warehouse>('GET', `${base}?embed=address`) });
  const docks = useQuery({ queryKey: ['docks', warehouseId], queryFn: () => api<Dock[]>('GET', `${base}/docks`) });
  const layout = useQuery({ queryKey: ['layout', warehouseId], queryFn: () => api<WarehouseLayout>('GET', `${base}/layout`) });
  const spots = useQuery({ queryKey: ['yard-spots', warehouseId], queryFn: () => api<YardSpot[]>('GET', `${base}/yard-spots`) });
  const [size, setSize] = useState<{ width: number | null, height: number | null } | null>(null);
  const [byVolume, setByVolume] = useState(false);
  const cube = useQuery({
    queryKey: ['utilization', 'location', warehouseId],
    enabled: byVolume,
    queryFn: () => api<Utilization>('GET', `/api/space/utilization?warehouseId=${warehouseId}&groupBy=location`),
    select: (u) => new Map(u.locations.map((l) => [l.storageId, l.cubeCapacity ? Math.round((l.cubeUsed * 1000) / l.cubeCapacity) / 10 : null])),
  });
  const [dockForm, setDockForm] = useState<DockForm | null>(null);
  const [spotForm, setSpotForm] = useState<SpotForm | null>(null);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => setSize(null), [warehouseId]);
  const width = size?.width ?? layout.data?.layoutWidth ?? null;
  const height = size?.height ?? layout.data?.layoutHeight ?? null;

  const refresh = () => ['docks', 'layout', 'yard-spots'].forEach((k) => queryClient.invalidateQueries({ queryKey: [k, warehouseId] }));
  /** For buttons on the page: the error shows above the sections. */
  const run = async (work: () => Promise<unknown>, message: string) => {
    try {
      await work();
      notify(message);
      setError(null);
      refresh();
    } catch (e) {
      setError(e);
    }
  };

  // In a dialog: an error throws, and the dialog shows it.
  const saveDock = async () => {
    const f = dockForm!;
    const body = { name: f.name.trim(), ...place(f) };
    await (f.id ? api('PUT', `${base}/docks/${f.id}`, body) : api('POST', `${base}/docks`, body));
    notify(f.id ? `Saved dock ${body.name}` : `Added dock ${body.name}`);
    refresh();
  };
  const saveSpot = async () => {
    const f = spotForm!;
    const body = { name: f.name.trim(), spotType: f.spotType, scanCode: f.scanCode.trim() || null, ...place(f) };
    await (f.id ? api('PUT', `${base}/yard-spots/${f.id}`, body) : api('POST', `${base}/yard-spots`, body));
    notify(f.id ? `Saved yard spot ${body.name}` : `Added yard spot ${body.name}`);
    refresh();
  };
  const removeDock = async (d: Dock) => {
    if (await confirm({ title: `Remove dock ${d.name}?`, confirmLabel: 'Remove dock', cancelLabel: 'Keep dock' })) run(() => api('DELETE', `${base}/docks/${d.id}`), `Removed dock ${d.name}`);
  };
  const removeSpot = async (s: YardSpot) => {
    if (await confirm({ title: `Remove yard spot ${s.name}?`, confirmLabel: 'Remove spot', cancelLabel: 'Keep spot' })) {
      run(() => api('DELETE', `${base}/yard-spots/${s.id}`), `Removed yard spot ${s.name}`);
    }
  };
  const saveSize = () => run(() => api('PUT', `${base}/layout`, { layoutWidth: width, layoutHeight: height }), 'Saved the floor size');

  const dockColumns: Column<Dock>[] = [
    { id: 'name', header: 'Name', sortable: true },
    { id: 'openLoads', header: 'Open loads', numeric: true },
    { id: 'place', header: 'Map position', cell: position },
  ];
  const spotColumns: Column<YardSpot>[] = [
    { id: 'name', header: 'Name', sortable: true },
    { id: 'spotType', header: 'Type', sortable: true, cell: (s) => humanize(s.spotType) },
    { id: 'scanCode', header: 'Scan code', cell: (s) => s.scanCode ?? s.name },
    { id: 'trailerNumber', header: 'Trailer', cell: (s) => s.trailerNumber ?? '' },
    { id: 'place', header: 'Map position', cell: position },
  ];

  const address = warehouse.data?.address;
  const editor = <Link component={RouterLink} to={`/warehouse/${warehouseId}/layout`}>layout editor</Link>;
  return (
    <Page>
      <PageHeader title={warehouse.data?.name ?? 'Warehouse'}
        subtitle={address ? [address.street1, address.street2, address.city, address.state, address.postalCode].filter(Boolean).join(', ') : undefined}
        actions={<>
          <Button onClick={() => nav(`/warehouse/${warehouseId}/layout`)}>Layout</Button>
          <Button variant="contained" onClick={() => nav(`/warehouse/${warehouseId}/storage`)}>View storage</Button>
        </>} />
      <ErrorAlert error={error ?? warehouse.error ?? docks.error ?? layout.error ?? spots.error} onClose={error ? () => setError(null) : undefined} sx={{ mb: 2 }} />
      <Stack spacing={2}>
        <Section title="Floor map"
          subtitle={layout.data?.layoutVersionId
            ? <>This map is drawn from the published layout. Change it in the {editor}.</>
            : <>Place storage spaces on the map from their storage page (map X, Y, width and height); place docks below. Or draw the whole floor in the {editor}.</>}
          actions={<>
            <NumberField label="Width" value={width} min={1} onChange={(v) => setSize({ width: v, height })} />
            <NumberField label="Height" value={height} min={1} onChange={(v) => setSize({ width, height: v })} />
            <Button onClick={saveSize} disabled={!width || !height}>Save size</Button>
          </>}>
          <FormControlLabel label="Fill by volume used" control={<Switch checked={byVolume} onChange={(e) => setByVolume(e.target.checked)} />} />
          {layout.data && <FloorMap layout={layout.data} cube={byVolume ? cube.data ?? new Map() : undefined} onSelectStorage={() => nav(`/warehouse/${warehouseId}/storage`)} />}
        </Section>

        <Section title="Docks" actions={<Button variant="contained" onClick={() => setDockForm(toForm())}>Add dock</Button>}>
          <DataTable label="Docks" columns={dockColumns} rows={docks.data} rowKey={(d) => d.id!} loading={docks.isPending}
            empty="No docks. Loads can't be given a dock until one is added."
            actions={(d) => (
              <>
                <IconButton aria-label={`Edit dock ${d.name}`} onClick={() => setDockForm(toForm(d))}><EditIcon /></IconButton>
                <Tooltip title={d.openLoads > 0 ? 'Move or finish its loads first' : 'Remove'}>
                  <span><IconButton aria-label={`Remove dock ${d.name}`} disabled={d.openLoads > 0} onClick={() => removeDock(d)}><DeleteIcon /></IconButton></span>
                </Tooltip>
              </>
            )} />
        </Section>

        <Section title="Yard spots" actions={<Button variant="contained" onClick={() => setSpotForm(toSpotForm())}>Add yard spot</Button>}
          subtitle="Where trailers wait. Arriving trailers go to a staging spot first, then parking, then drop; the jockey scans a spot's code (its name when not set) to confirm a move.">
          <DataTable label="Yard spots" columns={spotColumns} rows={spots.data} rowKey={(s) => s.id} loading={spots.isPending}
            empty="No yard spots. Trailers that can't go to a dock are recorded without a place."
            actions={(s) => (
              <>
                <IconButton aria-label={`Edit yard spot ${s.name}`} onClick={() => setSpotForm(toSpotForm(s))}><EditIcon /></IconButton>
                <Tooltip title={s.trailerId != null ? 'Move its trailer first' : 'Remove'}>
                  <span><IconButton aria-label={`Remove yard spot ${s.name}`} disabled={s.trailerId != null} onClick={() => removeSpot(s)}><DeleteIcon /></IconButton></span>
                </Tooltip>
              </>
            )} />
        </Section>
      </Stack>

      {spotForm && (
        <FormDialog open onClose={() => setSpotForm(null)} maxWidth="xs" title={spotForm.id ? 'Edit yard spot' : 'Add yard spot'} submitLabel="Save yard spot"
          onSubmit={saveSpot} submitDisabled={!spotForm.name.trim() || !placeOk(spotForm)}>
          <TextField label="Name" required value={spotForm.name} slotProps={{ htmlInput: { maxLength: 32 } }} onChange={(e) => setSpotForm({ ...spotForm, name: e.target.value })} />
          <SelectField label="Type" value={spotForm.spotType} onChange={(v) => setSpotForm({ ...spotForm, spotType: v ?? 'PARKING' })} options={SPOT_TYPES} size="medium" fullWidth />
          <TextField label="Scan code (optional)" value={spotForm.scanCode} onChange={(e) => setSpotForm({ ...spotForm, scanCode: e.target.value })} />
          <Typography variant="body2" color="text.secondary">Map position (optional; all four or none). The yard may lie outside the floor.</Typography>
          <PlaceFields form={spotForm} onChange={setSpotForm} />
        </FormDialog>
      )}

      {dockForm && (
        <FormDialog open onClose={() => setDockForm(null)} maxWidth="xs" title={dockForm.id ? 'Edit dock' : 'Add dock'} submitLabel="Save dock"
          onSubmit={saveDock} submitDisabled={!dockForm.name.trim() || !placeOk(dockForm)}>
          <TextField label="Name" required value={dockForm.name} slotProps={{ htmlInput: { maxLength: 12 } }} onChange={(e) => setDockForm({ ...dockForm, name: e.target.value })} />
          <Typography variant="body2" color="text.secondary">Map position (optional; all four or none)</Typography>
          <PlaceFields form={dockForm} onChange={setDockForm} />
        </FormDialog>
      )}
    </Page>
  );
}
