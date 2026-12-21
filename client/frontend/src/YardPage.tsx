/**
 * The yard (design.md §19.3): every trailer on site, where it is, whether it is loaded and how
 * long it has waited, on a list and on the floor map; Move makes a yard move for the jockey.
 * The Dwell tab reports dwell and detention by carrier and month.
 */
import React, { useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, InputLabel, MenuItem, Paper, Select, Stack, Tab,
  Table, TableBody, TableCell, TableHead, TableRow, Tabs, TextField, Typography,
} from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps, Warehouse, WarehouseLayout } from './schema';
import { api, errorMessage } from './service';
import { formatDateTime } from './locale';
import FloorMap from './FloorMap';
import type { DwellRow, Yard, YardTrailer } from './api-types';

/** "3 h 05 min" */
export function hoursMinutes(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return h > 0 ? `${h} h ${String(m).padStart(2, '0')} min` : `${m} min`;
}

const STATE_COLOR: Record<string, 'default' | 'warning' | 'success'> = { EMPTY: 'default', PARTIAL: 'warning', LOADED: 'success' };

/** Choose where a trailer goes: a free dock or spot, and how urgent. */
export function MoveDialog({ yard, trailer, onClose, onDone }: { yard: Yard, trailer: YardTrailer, onClose: () => void, onDone: (message: string) => void }) {
  const [to, setTo] = useState('');
  const [priority, setPriority] = useState(3);
  const [error, setError] = useState('');
  const docks = yard.docks.filter((d) => d.trailerId == null);
  const spots = yard.spots.filter((s) => s.trailerId == null);
  const save = async () => {
    const [kind, id] = to.split(':');
    try {
      const r = await api<{ id: number, message: string }>('POST', '/api/yard/moves', {
        trailerId: trailer.id, priority, toDockId: kind === 'dock' ? Number(id) : null, toSpotId: kind === 'spot' ? Number(id) : null,
      });
      onDone(r.message);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <Dialog open onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Move trailer {trailer.trailerNumber}</DialogTitle>
      <DialogContent dividers>
        <Stack spacing={2}>
          <Typography variant="body2" color="text.secondary">Now at {trailer.location}. The move goes to the jockey&apos;s handheld.</Typography>
          <FormControl size="small" fullWidth>
            <InputLabel id="move-to">To</InputLabel>
            <Select labelId="move-to" label="To" value={to} onChange={(e) => setTo(e.target.value)}>
              {docks.map((d) => <MenuItem key={`d${d.id}`} value={`dock:${d.id}`}>Dock {d.name} ({d.direction.toLowerCase()})</MenuItem>)}
              {spots.map((s) => <MenuItem key={`s${s.id}`} value={`spot:${s.id}`}>Spot {s.name} ({s.spotType.toLowerCase()})</MenuItem>)}
            </Select>
          </FormControl>
          <FormControl size="small" fullWidth>
            <InputLabel id="move-priority">Priority</InputLabel>
            <Select labelId="move-priority" label="Priority" value={priority} onChange={(e) => setPriority(Number(e.target.value))}>
              {[1, 2, 3, 4, 5].map((p) => <MenuItem key={p} value={p}>{p}{p === 1 ? ' (most urgent)' : ''}</MenuItem>)}
            </Select>
          </FormControl>
          {docks.length + spots.length === 0 && <Alert severity="info">No dock or spot is free.</Alert>}
          {error && <Alert severity="error">{error}</Alert>}
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!to} onClick={save}>Make the move</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Correct a trailer's state, seal or note. */
function TrailerDialog({ trailer, onClose, onDone }: { trailer: YardTrailer, onClose: () => void, onDone: (message: string) => void }) {
  const [state, setState] = useState(trailer.state);
  const [seal, setSeal] = useState(trailer.sealNumber ?? '');
  const [note, setNote] = useState(trailer.note ?? '');
  const [error, setError] = useState('');
  const save = async () => {
    try {
      await api('PUT', `/api/yard/trailers/${trailer.id}`, { state, sealNumber: seal.trim() || null, note });
      onDone(`Saved trailer ${trailer.trailerNumber}`);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <Dialog open onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Trailer {trailer.trailerNumber}</DialogTitle>
      <DialogContent dividers>
        <Stack spacing={2}>
          <FormControl size="small" fullWidth>
            <InputLabel id="trailer-state">State</InputLabel>
            <Select labelId="trailer-state" label="State" value={state} onChange={(e) => setState(e.target.value)}>
              {['EMPTY', 'PARTIAL', 'LOADED'].map((s) => <MenuItem key={s} value={s}>{s.toLowerCase()}</MenuItem>)}
            </Select>
          </FormControl>
          <TextField size="small" label="Seal number" value={seal} onChange={(e) => setSeal(e.target.value)} />
          <TextField size="small" label="Note" value={note} onChange={(e) => setNote(e.target.value)} multiline />
          {error && <Alert severity="error">{error}</Alert>}
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" onClick={save}>Save</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Dwell and detention by carrier and month. */
export function DwellReport({ warehouseId }: { warehouseId: number }) {
  const today = new Date().toISOString().slice(0, 10);
  const [from, setFrom] = useState(new Date(Date.now() - 89 * 86_400_000).toISOString().slice(0, 10));
  const [to, setTo] = useState(today);
  const query = `/api/reports/yard-dwell?warehouseId=${warehouseId}&from=${from}&to=${to}`;
  const rows = useQuery({ queryKey: ['yard-dwell', query], queryFn: () => api<DwellRow[]>('GET', query), enabled: warehouseId > 0 });
  return (
    <Box>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <TextField size="small" type="date" label="From" value={from} onChange={(e) => setFrom(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField size="small" type="date" label="To" value={to} onChange={(e) => setTo(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <Button href={`${query}&format=csv`}>CSV</Button>
      </Stack>
      {rows.isError && <Alert severity="error">{errorMessage(rows.error)}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>Carrier</TableCell><TableCell>Month</TableCell><TableCell>Trailers</TableCell><TableCell>On site</TableCell>
            <TableCell>Average dwell (h)</TableCell><TableCell>Longest (h)</TableCell><TableCell>Detained</TableCell><TableCell>Detention (h)</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {rows.data?.length === 0 && <TableRow><TableCell colSpan={8}>No trailers arrived in these dates.</TableCell></TableRow>}
          {(rows.data ?? []).map((r) => (
            <TableRow key={`${r.carrierName}-${r.month}`}>
              <TableCell>{r.carrierName}</TableCell><TableCell>{r.month}</TableCell><TableCell>{r.trailers}</TableCell><TableCell>{r.onSite}</TableCell>
              <TableCell>{r.avgDwellHours}</TableCell><TableCell>{r.maxDwellHours}</TableCell><TableCell>{r.detained}</TableCell>
              <TableCell sx={r.detentionHours > 0 ? { color: 'error.main', fontWeight: 600 } : undefined}>{r.detentionHours}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Box>
  );
}

export default function YardPage({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [tab, setTab] = useState<'trailers' | 'dwell'>('trailers');
  const [moving, setMoving] = useState<YardTrailer | null>(null);
  const [editing, setEditing] = useState<YardTrailer | null>(null);
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const warehouse = warehouseId || warehouses.data?.[0]?.id || 0;
  const yard = useQuery({ queryKey: ['yard', warehouse], queryFn: () => api<Yard>('GET', `/api/yard?warehouseId=${warehouse}`), enabled: warehouse > 0, refetchInterval: 30_000 });
  const layout = useQuery({ queryKey: ['layout', warehouse], queryFn: () => api<WarehouseLayout>('GET', `/api/warehouses/${warehouse}/layout`), enabled: warehouse > 0 });
  const cancel = useMutation({
    mutationFn: (taskId: number) => api('PUT', `/api/tasks/${taskId}/cancel`),
    onSuccess: () => { setNotification('Cancelled the yard move'); queryClient.invalidateQueries({ queryKey: ['yard'] }); },
    onError: (e) => setNotification(errorMessage(e)),
  });
  const done = (message: string) => {
    setNotification(message);
    setMoving(null);
    setEditing(null);
    queryClient.invalidateQueries({ queryKey: ['yard'] });
  };
  const trailers = yard.data?.trailers ?? [];

  return (
    <Stack spacing={2} sx={{ m: 3, width: '100%', maxWidth: 1300 }}>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
        <Typography variant="h4" sx={{ flexGrow: 1 }}>Yard</Typography>
        <FormControl size="small" sx={{ minWidth: 220 }}>
          <InputLabel id="yard-warehouse">Warehouse</InputLabel>
          <Select labelId="yard-warehouse" label="Warehouse" value={warehouse || ''} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
      </Stack>
      <Tabs value={tab} onChange={(_, v) => setTab(v)}>
        <Tab value="trailers" label={`Trailers (${trailers.length})`} />
        <Tab value="dwell" label="Dwell and detention" />
      </Tabs>
      {yard.isError && <Alert severity="error">{errorMessage(yard.error)}</Alert>}
      {tab === 'trailers' && (
        <>
          <Paper sx={{ p: 2 }}>
            <Table size="small">
              <TableHead>
                <TableRow>
                  <TableCell>Trailer</TableCell><TableCell>Carrier</TableCell><TableCell>State</TableCell><TableCell>Where</TableCell><TableCell>Loads</TableCell>
                  <TableCell>Arrived</TableCell><TableCell>Waiting</TableCell><TableCell>Detention</TableCell><TableCell>Move</TableCell><TableCell />
                </TableRow>
              </TableHead>
              <TableBody>
                {trailers.length === 0 && <TableRow><TableCell colSpan={10}>No trailers on site. Trailers come in at the gate.</TableCell></TableRow>}
                {trailers.map((t) => (
                  <TableRow key={t.id} hover>
                    <TableCell>{t.trailerNumber}{t.departedVisitId ? <Chip size="small" label="Being collected" sx={{ ml: 1 }} /> : null}</TableCell>
                    <TableCell>{t.carrierName}</TableCell>
                    <TableCell><Chip size="small" color={STATE_COLOR[t.state] ?? 'default'} label={t.state.toLowerCase()} /></TableCell>
                    <TableCell>{t.location}</TableCell>
                    <TableCell>{t.loads.map((l) => <Chip key={l.id} size="small" sx={{ mr: 0.5 }} label={`${l.referenceNumber || `#${l.id}`} · ${l.status.toLowerCase().replace('_', ' ')}`} />)}</TableCell>
                    <TableCell>{formatDateTime(t.arrivedAt)}</TableCell>
                    <TableCell>{hoursMinutes(t.dwellMinutes)}</TableCell>
                    <TableCell sx={t.detentionMinutes > 0 ? { color: 'error.main', fontWeight: 600 } : undefined}>
                      {t.detentionMinutes > 0 ? hoursMinutes(t.detentionMinutes) : `${t.freeHours} h free`}
                    </TableCell>
                    <TableCell>
                      {t.moveTaskId
                        ? <>To {t.moveTo} <Button size="small" onClick={() => cancel.mutate(t.moveTaskId!)}>Cancel</Button></>
                        : <Button size="small" onClick={() => setMoving(t)}>Move</Button>}
                    </TableCell>
                    <TableCell><Button size="small" onClick={() => setEditing(t)}>Edit</Button></TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </Paper>
          <Paper sx={{ p: 2 }}>
            <Typography variant="h6" sx={{ mb: 1 }}>Map</Typography>
            <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
              Trailers are grey when empty, orange when partly loaded and green when loaded; a red outline is past its free time. Place yard spots on the Warehouses page.
            </Typography>
            {layout.data && yard.data && (
              <FloorMap layout={layout.data} yard={yard.data} onSelectTrailer={(id) => { const t = trailers.find((x) => x.id === id); if (t && !t.moveTaskId) setMoving(t); }} />
            )}
          </Paper>
        </>
      )}
      {tab === 'dwell' && <Paper sx={{ p: 2 }}><DwellReport warehouseId={warehouse} /></Paper>}
      {moving && yard.data && <MoveDialog yard={yard.data} trailer={moving} onClose={() => setMoving(null)} onDone={done} />}
      {editing && <TrailerDialog trailer={editing} onClose={() => setEditing(null)} onDone={done} />}
    </Stack>
  );
}
