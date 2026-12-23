import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, IconButton, InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody,
  TableCell, TableHead, TableRow, TextField, Typography, Link, FormControlLabel, Switch,
} from '@mui/material';
import type { Utilization, YardSpot } from './api-types';
import DeleteIcon from '@mui/icons-material/Delete';
import EditIcon from '@mui/icons-material/Edit';
import { BaseProps, Dock, Warehouse, WarehouseLayout } from './schema';
import { Link as RouterLink, useNavigate, useParams } from "react-router";
import { api, errorMessage, fetchOne } from './service';
import Title from './components/Title';
import FloorMap from './FloorMap';
import Page from './components/Page';

type DockForm = { id?: number, name: string, mapX: string, mapY: string, mapWidth: string, mapHeight: string };
const toForm = (d?: Dock): DockForm => ({
  id: d?.id, name: d?.name ?? '',
  mapX: d?.mapX?.toString() ?? '', mapY: d?.mapY?.toString() ?? '', mapWidth: d?.mapWidth?.toString() ?? '', mapHeight: d?.mapHeight?.toString() ?? '',
});
const num = (v: string) => (v.trim() === '' ? null : Number(v));

type SpotForm = DockForm & { spotType: string, scanCode: string };
const toSpotForm = (s?: YardSpot): SpotForm => ({
  id: s?.id, name: s?.name ?? '', spotType: s?.spotType ?? 'PARKING', scanCode: s?.scanCode ?? '',
  mapX: s?.mapX?.toString() ?? '', mapY: s?.mapY?.toString() ?? '', mapWidth: s?.mapWidth?.toString() ?? '', mapHeight: s?.mapHeight?.toString() ?? '',
});

export default function WarehousePage({ setNotification }: BaseProps) {
  const nav = useNavigate();
  const { warehouseId } = useParams();
  const [warehouse, setWarehouse] = useState<Warehouse>({} as Warehouse);
  const [docks, setDocks] = useState<Dock[]>([]);
  const [layout, setLayout] = useState<WarehouseLayout | null>(null);
  const [size, setSize] = useState({ width: '', height: '' });
  const [byVolume, setByVolume] = useState(false);
  const [cube, setCube] = useState<Map<number, number | null>>(new Map());
  const [dockForm, setDockForm] = useState<DockForm | null>(null);
  const [spots, setSpots] = useState<YardSpot[]>([]);
  const [spotForm, setSpotForm] = useState<SpotForm | null>(null);
  const [error, setError] = useState('');

  const refresh = async () => {
    try {
      const [d, l, s] = await Promise.all([
        api<Dock[]>('GET', `/api/warehouses/${warehouseId}/docks`),
        api<WarehouseLayout>('GET', `/api/warehouses/${warehouseId}/layout`),
        api<YardSpot[]>('GET', `/api/warehouses/${warehouseId}/yard-spots`),
      ]);
      setDocks(d);
      setSpots(s);
      setLayout(l);
      setSize({ width: l.layoutWidth?.toString() ?? '', height: l.layoutHeight?.toString() ?? '' });
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  useEffect(() => {
    fetchOne(`/api/warehouses/${warehouseId}?embed=address`).then(setWarehouse);
    refresh();
  }, [warehouseId]);

  const run = async (work: () => Promise<unknown>, message: string) => {
    try {
      await work();
      setNotification(message);
      setError('');
      await refresh();
      return true;
    } catch (e) {
      setError(errorMessage(e));
      return false;
    }
  };

  const saveDock = async () => {
    if (!dockForm) return;
    const body = { name: dockForm.name.trim(), mapX: num(dockForm.mapX), mapY: num(dockForm.mapY), mapWidth: num(dockForm.mapWidth), mapHeight: num(dockForm.mapHeight) };
    const ok = await run(
      () => (dockForm.id ? api('PUT', `/api/warehouses/${warehouseId}/docks/${dockForm.id}`, body) : api('POST', `/api/warehouses/${warehouseId}/docks`, body)),
      dockForm.id ? `Saved dock ${body.name}` : `Added dock ${body.name}`,
    );
    if (ok) setDockForm(null);
  };

  const saveSpot = async () => {
    if (!spotForm) return;
    const body = {
      name: spotForm.name.trim(), spotType: spotForm.spotType, scanCode: spotForm.scanCode.trim() || null,
      mapX: num(spotForm.mapX), mapY: num(spotForm.mapY), mapWidth: num(spotForm.mapWidth), mapHeight: num(spotForm.mapHeight),
    };
    const ok = await run(
      () => (spotForm.id ? api('PUT', `/api/warehouses/${warehouseId}/yard-spots/${spotForm.id}`, body) : api('POST', `/api/warehouses/${warehouseId}/yard-spots`, body)),
      spotForm.id ? `Saved yard spot ${body.name}` : `Added yard spot ${body.name}`,
    );
    if (ok) setSpotForm(null);
  };

  const saveSize = () =>
    run(() => api('PUT', `/api/warehouses/${warehouseId}/layout`, { layoutWidth: Number(size.width), layoutHeight: Number(size.height) }), 'Saved the floor size');

  const address = warehouse.address;
  return (
    <Page>
    <Paper>
      <Title>{warehouse.name}</Title>
      <Stack direction="row" spacing={2} sx={{ p: 2, alignItems: 'center' }}>
        <Typography sx={{ flexGrow: 1 }}>
          {address ? [address.street1, address.street2, address.city, address.state, address.postalCode].filter(Boolean).join(', ') : ''}
        </Typography>
        <Button onClick={() => nav(`/warehouse/${warehouseId}/layout`)}>Layout</Button>
        <Button variant="contained" onClick={() => nav(`/warehouse/${warehouseId}/storage`)}>View storage</Button>
      </Stack>
      {error && <Alert severity="error" sx={{ mx: 2, mb: 2 }} onClose={() => setError('')}>{error}</Alert>}

      <Box sx={{ p: 2, borderTop: 1, borderColor: 'divider' }}>
        <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 1 }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>Floor map</Typography>
          <TextField size="small" label="Width" type="number" sx={{ width: 110 }} value={size.width} onChange={(e) => setSize({ ...size, width: e.target.value })} />
          <TextField size="small" label="Height" type="number" sx={{ width: 110 }} value={size.height} onChange={(e) => setSize({ ...size, height: e.target.value })} />
          <Button onClick={saveSize} disabled={!size.width || !size.height}>Save size</Button>
        </Stack>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          {layout?.layoutVersionId
            ? <>This map is drawn from the published layout. Change it in the <Link component={RouterLink} to={`/warehouse/${warehouseId}/layout`}>layout editor</Link>.</>
            : <>Place storage spaces on the map from their storage page (map X, Y, width and height); place docks below. Or draw the whole floor in the <Link component={RouterLink} to={`/warehouse/${warehouseId}/layout`}>layout editor</Link>.</>}
        </Typography>
        <FormControlLabel label="Fill by volume used" control={<Switch checked={byVolume} onChange={(e) => {
          setByVolume(e.target.checked);
          if (e.target.checked) api<Utilization>('GET', `/api/space/utilization?warehouseId=${warehouseId}&groupBy=location`)
            .then((u) => setCube(new Map(u.locations.map((l) => [l.storageId, l.cubeCapacity ? Math.round((l.cubeUsed * 1000) / l.cubeCapacity) / 10 : null]))));
        }} />} />
        {layout && <FloorMap layout={layout} cube={byVolume ? cube : undefined} onSelectStorage={() => nav(`/warehouse/${warehouseId}/storage`)} />}
      </Box>

      <Box sx={{ p: 2, borderTop: 1, borderColor: 'divider' }}>
        <Stack direction="row" sx={{ alignItems: 'center', mb: 1 }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>Docks</Typography>
          <Button variant="contained" onClick={() => setDockForm(toForm())}>Add dock</Button>
        </Stack>
        <Table size="small">
          <TableHead><TableRow><TableCell>Name</TableCell><TableCell>Open loads</TableCell><TableCell>Map position</TableCell><TableCell /></TableRow></TableHead>
          <TableBody>
            {docks.length === 0 && <TableRow><TableCell colSpan={4}>No docks. Loads can't be given a dock until one is added.</TableCell></TableRow>}
            {docks.map((d) => (
              <TableRow key={d.id}>
                <TableCell>{d.name}</TableCell>
                <TableCell>{d.openLoads}</TableCell>
                <TableCell>{d.mapX != null ? `${d.mapX}, ${d.mapY} (${d.mapWidth} × ${d.mapHeight})` : 'Not placed'}</TableCell>
                <TableCell align="right">
                  <IconButton aria-label={`Edit dock ${d.name}`} onClick={() => setDockForm(toForm(d))}><EditIcon /></IconButton>
                  <IconButton aria-label={`Remove dock ${d.name}`} disabled={d.openLoads > 0} title={d.openLoads > 0 ? 'Move or finish its loads first' : 'Remove'}
                    onClick={() => run(() => api('DELETE', `/api/warehouses/${warehouseId}/docks/${d.id}`), `Removed dock ${d.name}`)}>
                    <DeleteIcon />
                  </IconButton>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Box>

      <Box sx={{ p: 2, borderTop: 1, borderColor: 'divider' }}>
        <Stack direction="row" sx={{ alignItems: 'center', mb: 1 }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>Yard spots</Typography>
          <Button variant="contained" onClick={() => setSpotForm(toSpotForm())}>Add yard spot</Button>
        </Stack>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          Where trailers wait. Arriving trailers go to a staging spot first, then parking, then drop; the jockey scans a spot&apos;s code (its name when not set) to confirm a move.
        </Typography>
        <Table size="small">
          <TableHead><TableRow><TableCell>Name</TableCell><TableCell>Type</TableCell><TableCell>Scan code</TableCell><TableCell>Trailer</TableCell><TableCell>Map position</TableCell><TableCell /></TableRow></TableHead>
          <TableBody>
            {spots.length === 0 && <TableRow><TableCell colSpan={6}>No yard spots. Trailers that can&apos;t go to a dock are recorded without a place.</TableCell></TableRow>}
            {spots.map((s) => (
              <TableRow key={s.id}>
                <TableCell>{s.name}</TableCell>
                <TableCell>{s.spotType.toLowerCase()}</TableCell>
                <TableCell>{s.scanCode ?? s.name}</TableCell>
                <TableCell>{s.trailerNumber ?? ''}</TableCell>
                <TableCell>{s.mapX != null ? `${s.mapX}, ${s.mapY} (${s.mapWidth} × ${s.mapHeight})` : 'Not placed'}</TableCell>
                <TableCell align="right">
                  <IconButton aria-label={`Edit yard spot ${s.name}`} onClick={() => setSpotForm(toSpotForm(s))}><EditIcon /></IconButton>
                  <IconButton aria-label={`Remove yard spot ${s.name}`} disabled={s.trailerId != null} title={s.trailerId != null ? 'Move its trailer first' : 'Remove'}
                    onClick={() => run(() => api('DELETE', `/api/warehouses/${warehouseId}/yard-spots/${s.id}`), `Removed yard spot ${s.name}`)}>
                    <DeleteIcon />
                  </IconButton>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Box>

      <Dialog open={spotForm != null} onClose={() => setSpotForm(null)} maxWidth="xs" fullWidth>
        <DialogTitle>{spotForm?.id ? 'Edit yard spot' : 'Add yard spot'}</DialogTitle>
        {spotForm && (
          <DialogContent dividers>
            <Stack spacing={2}>
              <TextField label="Name" value={spotForm.name} slotProps={{ htmlInput: { maxLength: 32 } }} onChange={(e) => setSpotForm({ ...spotForm, name: e.target.value })} />
              <FormControl fullWidth>
                <InputLabel id="spot-type">Type</InputLabel>
                <Select labelId="spot-type" label="Type" value={spotForm.spotType} onChange={(e) => setSpotForm({ ...spotForm, spotType: e.target.value })}>
                  <MenuItem value="STAGING">Staging (near the doors)</MenuItem>
                  <MenuItem value="PARKING">Parking</MenuItem>
                  <MenuItem value="DROP">Drop (trailers left by drivers)</MenuItem>
                </Select>
              </FormControl>
              <TextField label="Scan code (optional)" value={spotForm.scanCode} onChange={(e) => setSpotForm({ ...spotForm, scanCode: e.target.value })} />
              <Typography variant="body2" color="text.secondary">Map position (optional; all four or none). The yard may lie outside the floor.</Typography>
              <Stack direction="row" spacing={1}>
                {(['mapX', 'mapY', 'mapWidth', 'mapHeight'] as const).map((field) => (
                  <TextField key={field} size="small" type="number" label={field.replace('map', '')} value={spotForm[field]}
                    onChange={(e) => setSpotForm({ ...spotForm, [field]: e.target.value })} />
                ))}
              </Stack>
            </Stack>
          </DialogContent>
        )}
        <DialogActions>
          <Button onClick={() => setSpotForm(null)}>Cancel</Button>
          <Button variant="contained" disabled={!spotForm?.name.trim()} onClick={saveSpot}>Save</Button>
        </DialogActions>
      </Dialog>

      <Dialog open={dockForm != null} onClose={() => setDockForm(null)} maxWidth="xs" fullWidth>
        <DialogTitle>{dockForm?.id ? 'Edit dock' : 'Add dock'}</DialogTitle>
        {dockForm && (
          <DialogContent dividers>
            <Stack spacing={2}>
              <TextField label="Name" value={dockForm.name} slotProps={{ htmlInput: { maxLength: 12 } }} onChange={(e) => setDockForm({ ...dockForm, name: e.target.value })} />
              <Typography variant="body2" color="text.secondary">Map position (optional; all four or none)</Typography>
              <Stack direction="row" spacing={1}>
                {(['mapX', 'mapY', 'mapWidth', 'mapHeight'] as const).map((field) => (
                  <TextField key={field} size="small" type="number" label={field.replace('map', '')} value={dockForm[field]}
                    onChange={(e) => setDockForm({ ...dockForm, [field]: e.target.value })} />
                ))}
              </Stack>
            </Stack>
          </DialogContent>
        )}
        <DialogActions>
          <Button onClick={() => setDockForm(null)}>Cancel</Button>
          <Button variant="contained" disabled={!dockForm?.name.trim()} onClick={saveDock}>Save</Button>
        </DialogActions>
      </Dialog>
    </Paper>
    </Page>
  );
}
