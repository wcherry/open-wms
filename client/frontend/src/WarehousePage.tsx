import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Dialog, DialogActions, DialogContent, DialogTitle, IconButton, Paper, Stack, Table, TableBody,
  TableCell, TableHead, TableRow, TextField, Typography, Link,
} from '@mui/material';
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

export default function WarehousePage({ setNotification }: BaseProps) {
  const nav = useNavigate();
  const { warehouseId } = useParams();
  const [warehouse, setWarehouse] = useState<Warehouse>({} as Warehouse);
  const [docks, setDocks] = useState<Dock[]>([]);
  const [layout, setLayout] = useState<WarehouseLayout | null>(null);
  const [size, setSize] = useState({ width: '', height: '' });
  const [dockForm, setDockForm] = useState<DockForm | null>(null);
  const [error, setError] = useState('');

  const refresh = async () => {
    try {
      const [d, l] = await Promise.all([
        api<Dock[]>('GET', `/api/warehouses/${warehouseId}/docks`),
        api<WarehouseLayout>('GET', `/api/warehouses/${warehouseId}/layout`),
      ]);
      setDocks(d);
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
        {layout && <FloorMap layout={layout} onSelectStorage={() => nav(`/warehouse/${warehouseId}/storage`)} />}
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
