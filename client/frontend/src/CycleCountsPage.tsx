import React, { useEffect, useState } from 'react';
import {
  Alert, Button, Checkbox, Chip, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, FormControlLabel, FormGroup,
  InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { BaseProps, CycleCount, CycleCountDetail, Storage, Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { formatShortDateTime } from './helper';
import PanelBar from './components/PanelBar';
import Page from './components/Page';
import { UnitSelect } from './ItemUnits';

const STATUSES = ['PENDING', 'COUNTED', 'CANCELLED', 'ALL'];

function StatusChip({ count }: { count: CycleCount }) {
  if (count.status === 'COUNTED') {
    return <Chip size="small" color={count.variances ? 'warning' : 'success'} label={count.variances ? `${count.variances} variances` : 'Matched'} />;
  }
  return <Chip size="small" color={count.status === 'PENDING' ? 'info' : 'default'} label={count.status.toLowerCase()} />;
}

/** Picks locations of a warehouse to count, and the day. */
function ScheduleDialog({ show, warehouses, onClose, setNotification }: {
  show: boolean, warehouses: Warehouse[], onClose: (changed: boolean) => void, setNotification: (m: string) => void,
}) {
  const [warehouseId, setWarehouseId] = useState(0);
  const [locations, setLocations] = useState<Storage[]>([]);
  const [chosen, setChosen] = useState<number[]>([]);
  const [day, setDay] = useState(new Date().toISOString().slice(0, 10));
  const [error, setError] = useState('');

  useEffect(() => {
    if (show) {
      setWarehouseId(warehouses[0]?.id ?? 0);
      setChosen([]);
      setError('');
    }
  }, [show, warehouses]);

  useEffect(() => {
    if (warehouseId) fetchAll(`/api/warehouses/${warehouseId}/storage`).then(setLocations);
  }, [warehouseId]);

  const save = async () => {
    try {
      const result = await api<{ created: number[], skipped: number[] }>('POST', '/api/cycle-counts', { warehouseId, storageIds: chosen, scheduledFor: day });
      setNotification(`Scheduled ${result.created.length} counts${result.skipped.length ? `; ${result.skipped.length} locations already had one` : ''}`);
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <Dialog open={show} maxWidth="sm" fullWidth onClose={() => onClose(false)}>
      <DialogTitle>Schedule cycle counts</DialogTitle>
      <DialogContent dividers>
        <Stack spacing={2} sx={{ mt: 1 }}>
          <Stack direction="row" spacing={2}>
            <FormControl fullWidth>
              <InputLabel id="count-warehouse">Warehouse</InputLabel>
              <Select labelId="count-warehouse" label="Warehouse" value={warehouseId || ''} onChange={(e) => { setWarehouseId(Number(e.target.value)); setChosen([]); }}>
                {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
              </Select>
            </FormControl>
            <TextField type="date" label="Count on" value={day} onChange={(e) => setDay(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
          </Stack>
          <Stack direction="row" spacing={1}>
            <Button size="small" onClick={() => setChosen(locations.map((l) => l.id!))}>All</Button>
            <Button size="small" onClick={() => setChosen([])}>None</Button>
          </Stack>
          <FormGroup>
            {locations.map((l) => (
              <FormControlLabel key={l.id} label={`${l.name} (${l.scanCode})`} control={
                <Checkbox checked={chosen.includes(l.id!)} onChange={(e) => setChosen(e.target.checked ? [...chosen, l.id!] : chosen.filter((id) => id !== l.id))} />
              } />
            ))}
          </FormGroup>
          {error && <Alert severity="error">{error}</Alert>}
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onClose(false)}>Cancel</Button>
        <Button variant="contained" disabled={chosen.length === 0} onClick={save}>Schedule {chosen.length || ''}</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Enters the counted quantities for a pending count, or shows a finished one. */
function CountDialog({ countId, onClose, setNotification }: { countId: number | null, onClose: (changed: boolean) => void, setNotification: (m: string) => void }) {
  const [detail, setDetail] = useState<CycleCountDetail | null>(null);
  const [counted, setCounted] = useState<Record<number, string>>({});
  const [units, setUnits] = useState<Record<number, string>>({});
  const [notes, setNotes] = useState('');
  const [error, setError] = useState('');

  useEffect(() => {
    setDetail(null);
    setCounted({});
    setUnits({});
    setNotes('');
    setError('');
    if (countId) api<CycleCountDetail>('GET', `/api/cycle-counts/${countId}`).then(setDetail).catch((e) => setError(errorMessage(e)));
  }, [countId]);

  if (!countId) return null;
  const pending = detail?.status === 'PENDING';
  const complete = !!detail && detail.lines.every((l) => /^\d+$/.test(counted[l.lotId] ?? ''));

  const submit = async () => {
    if (!detail) return;
    try {
      const result = await api<CycleCountDetail>('PUT', `/api/cycle-counts/${detail.id}`, {
        lines: detail.lines.map((l) => ({ lotId: l.lotId, countedQty: Number(counted[l.lotId]), uom: units[l.lotId] || undefined })),
        notes: notes.trim() || undefined,
      });
      setNotification(result.variances ? `Counted; ${result.variances} variances raised as an exception` : 'Counted; everything matched');
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const cancel = async () => {
    try {
      await api('DELETE', `/api/cycle-counts/${countId}`);
      setNotification('Count cancelled');
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <Dialog open maxWidth="md" fullWidth onClose={() => onClose(false)}>
      <DialogTitle>Count {detail?.storageName ?? ''} {detail && <StatusChip count={detail} />}</DialogTitle>
      <DialogContent dividers>
        {detail && (
          <>
            <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
              Scheduled for {detail.scheduledFor}
              {detail.countedByName ? ` · counted by ${detail.countedByName}` : ''}
              {detail.countedAt ? ` on ${formatShortDateTime(new Date(detail.countedAt))}` : ''}
              {pending ? ' · count what is on the shelf; the expected quantities show once the count is submitted' : ''}
            </Typography>
            <Table size="small">
              <TableHead><TableRow><TableCell>Pallet</TableCell><TableCell>SKU</TableCell><TableCell>Item</TableCell><TableCell>Expected</TableCell><TableCell>Counted</TableCell></TableRow></TableHead>
              <TableBody>
                {detail.lines.length === 0 && <TableRow><TableCell colSpan={5}>No stock is recorded here; submit an empty count to confirm.</TableCell></TableRow>}
                {detail.lines.map((l) => {
                  const off = l.countedQty != null && l.countedQty !== l.expectedQty;
                  return (
                    <TableRow key={l.lotId}>
                      <TableCell>{l.palletScanCode ?? '–'}</TableCell>
                      <TableCell>{l.sku}</TableCell>
                      <TableCell>{l.name}</TableCell>
                      <TableCell>{pending ? '–' : l.expectedQty}</TableCell>
                      <TableCell>
                        {pending ? (
                          <Stack direction="row" spacing={1}>
                            <TextField size="small" sx={{ width: 100 }} slotProps={{ htmlInput: { inputMode: 'numeric', 'aria-label': `Counted for lot ${l.lotId}` } }}
                              value={counted[l.lotId] ?? ''} onChange={(e) => setCounted({ ...counted, [l.lotId]: e.target.value.replace(/\D/g, '') })} />
                            <UnitSelect sku={l.sku} value={units[l.lotId] ?? ''} onChange={(code) => setUnits({ ...units, [l.lotId]: code })} />
                          </Stack>
                        ) : <Typography sx={{ color: off ? 'warning.main' : undefined, fontWeight: off ? 700 : 400 }}>{l.countedQty ?? '–'}</Typography>}
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
            {pending ? <TextField fullWidth size="small" sx={{ mt: 2 }} label="Notes" value={notes} onChange={(e) => setNotes(e.target.value)} />
              : detail.notes && <Typography sx={{ mt: 2 }}>Notes: {detail.notes}</Typography>}
          </>
        )}
        {error && <Alert severity="error" sx={{ mt: 2 }}>{error}</Alert>}
      </DialogContent>
      <DialogActions>
        {pending && <Button color="error" onClick={cancel}>Cancel count</Button>}
        <Button onClick={() => onClose(false)}>Close</Button>
        {pending && <Button variant="contained" disabled={!complete} onClick={submit}>Submit count</Button>}
      </DialogActions>
    </Dialog>
  );
}

/** Cycle counts: scheduled per location; variances become exceptions (design.md §14.6). */
export default function CycleCountsPage(props: BaseProps) {
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [warehouseId, setWarehouseId] = useState(0);
  const [status, setStatus] = useState('PENDING');
  const [counts, setCounts] = useState<CycleCount[]>([]);
  const [scheduling, setScheduling] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [error, setError] = useState('');

  const refresh = () => api<CycleCount[]>('GET', `/api/cycle-counts?warehouseId=${warehouseId}${status === 'ALL' ? '' : `&status=${status}`}`)
    .then(setCounts)
    .catch((e) => setError(errorMessage(e)));

  useEffect(() => { fetchAll('/api/warehouses').then(setWarehouses); }, []);
  useEffect(() => { refresh(); }, [warehouseId, status]);

  const today = new Date().toISOString().slice(0, 10);
  const warehouseName = (id: number) => warehouses.find((w) => w.id === id)?.name ?? `Warehouse ${id}`;

  return (
    <Page>
      <PanelBar title="Cycle Counts">
        <FormControl size="small" sx={{ minWidth: 180, mr: 2 }}>
          <InputLabel id="cc-warehouse">Warehouse</InputLabel>
          <Select labelId="cc-warehouse" label="Warehouse" value={warehouseId} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            <MenuItem value={0}>All</MenuItem>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
        <FormControl size="small" sx={{ minWidth: 140, mr: 2 }}>
          <InputLabel id="cc-status">Status</InputLabel>
          <Select labelId="cc-status" label="Status" value={status} onChange={(e) => setStatus(e.target.value)}>
            {STATUSES.map((s) => <MenuItem key={s} value={s}>{s.toLowerCase()}</MenuItem>)}
          </Select>
        </FormControl>
        <Button variant="contained" onClick={() => setScheduling(true)}>Schedule counts</Button>
      </PanelBar>
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}
      <Paper sx={{ p: 2 }}>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          Locations holding stock are scheduled automatically every <i>cycle_count_interval_days</i> (a setting; 0 turns it off).
        </Typography>
        <Table size="small">
          <TableHead><TableRow><TableCell>Location</TableCell><TableCell>Warehouse</TableCell><TableCell>Scheduled</TableCell><TableCell>Status</TableCell><TableCell>Counted by</TableCell></TableRow></TableHead>
          <TableBody>
            {counts.length === 0 && <TableRow><TableCell colSpan={5}>No counts.</TableCell></TableRow>}
            {counts.map((c) => (
              <TableRow key={c.id} hover sx={{ cursor: 'pointer' }} onClick={() => setOpen(c.id)}>
                <TableCell>{c.storageName} <Typography component="span" variant="caption" color="text.secondary">{c.storageScanCode}</Typography></TableCell>
                <TableCell>{warehouseName(c.warehouseId)}</TableCell>
                <TableCell sx={{ color: c.status === 'PENDING' && c.scheduledFor <= today ? 'warning.main' : undefined }}>{c.scheduledFor}</TableCell>
                <TableCell><StatusChip count={c} /></TableCell>
                <TableCell>{c.countedByName ?? '–'}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Paper>
      <ScheduleDialog show={scheduling} warehouses={warehouses} setNotification={props.setNotification}
        onClose={(changed) => { setScheduling(false); if (changed) refresh(); }} />
      <CountDialog countId={open} setNotification={props.setNotification} onClose={(changed) => { setOpen(null); if (changed) refresh(); }} />
    </Page>
  );
}
