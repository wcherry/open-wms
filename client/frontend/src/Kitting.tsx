/** Kitting (design.md §16.9): kit work orders (plan, release, complete, cancel) and kits' bills
 * of materials. Component moves are on the Moves page and the handheld's Move tasks. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, IconButton, MenuItem, Paper, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, ToggleButton, ToggleButtonGroup, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage, fetchAll } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { Bom, KitWorkOrder, KitWorkOrderDto } from './api-types';
import type { BaseProps, Storage, Warehouse } from './schema';

const digits = (v: string) => v.replace(/\D/g, '');

function BomDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (b: Bom) => void }) {
  const [kit, setKit] = useState('');
  const [lines, setLines] = useState<{ componentSku: string; qty: string }[]>([{ componentSku: '', qty: '1' }]);
  const [error, setError] = useState('');
  useEffect(() => { if (open) { setKit(''); setLines([{ componentSku: '', qty: '1' }]); setError(''); } }, [open]);
  const load = async () => {
    setError('');
    try {
      const b = await api<Bom>('GET', `/api/kits/${encodeURIComponent(kit.trim())}/bom`);
      setLines(b.lines.map((l) => ({ componentSku: l.componentSku, qty: String(l.qty) })));
    } catch (e) { setError(errorMessage(e)); }
  };
  const save = async () => {
    setError('');
    try {
      onDone(await api<Bom>('PUT', `/api/kits/${encodeURIComponent(kit.trim())}/bom`, {
        lines: lines.filter((l) => l.componentSku.trim()).map((l) => ({ componentSku: l.componentSku.trim(), qty: Number(l.qty) })),
      }));
      onClose();
    } catch (e) { setError(errorMessage(e)); }
  };
  const set = (i: number, patch: Partial<{ componentSku: string; qty: string }>) => setLines(lines.map((l, j) => (j === i ? { ...l, ...patch } : l)));
  return (
    <Dialog open={open} onClose={onClose} maxWidth="sm" fullWidth>
      <DialogTitle>Bill of materials</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack direction="row" spacing={1} sx={{ mt: 1, mb: 2 }}>
          <TextField label="Kit SKU" value={kit} onChange={(e) => setKit(e.target.value)} />
          <Button onClick={load} disabled={!kit.trim()}>Load current</Button>
        </Stack>
        <Typography variant="subtitle2">Components (base units per kit). Saving makes a new version from now.</Typography>
        {lines.map((l, i) => (
          <Stack key={i} direction="row" spacing={1} sx={{ mt: 1 }}>
            <TextField size="small" label="Component SKU" value={l.componentSku} onChange={(e) => set(i, { componentSku: e.target.value })} />
            <TextField size="small" label="Per kit" value={l.qty} onChange={(e) => set(i, { qty: digits(e.target.value) })} />
            <IconButton aria-label="Remove component" onClick={() => setLines(lines.filter((_, j) => j !== i))}><DeleteIcon /></IconButton>
          </Stack>
        ))}
        <Button sx={{ mt: 1 }} onClick={() => setLines([...lines, { componentSku: '', qty: '1' }])}>Add a component</Button>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!kit.trim() || !lines.some((l) => l.componentSku.trim() && Number(l.qty) > 0)} onClick={save}>Save</Button>
      </DialogActions>
    </Dialog>
  );
}

function PlanDialog({ open, warehouses, onClose, onDone }: { open: boolean; warehouses: Warehouse[]; onClose: () => void; onDone: (w: KitWorkOrder) => void }) {
  const blank = { warehouseId: 0, direction: 'BUILD', kitSku: '', qty: '1', assemblyStorageId: 0, lotId: '', dueAt: '' };
  const [form, setForm] = useState(blank);
  const [locations, setLocations] = useState<Storage[]>([]);
  const [error, setError] = useState('');
  useEffect(() => { if (open) { setForm(blank); setError(''); } }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (form.warehouseId) fetchAll(`/api/warehouses/${form.warehouseId}/storage`).then(setLocations); }, [form.warehouseId]);
  const save = async () => {
    setError('');
    const body: KitWorkOrderDto = {
      warehouseId: form.warehouseId, direction: form.direction, kitSku: form.kitSku.trim(), qty: Number(form.qty), assemblyStorageId: form.assemblyStorageId,
      lotId: form.direction === 'BREAK' ? Number(form.lotId) : undefined, dueAt: form.dueAt ? `${form.dueAt}T00:00:00` : undefined,
    };
    try { onDone(await api<KitWorkOrder>('POST', '/api/kit-work-orders', body)); onClose(); } catch (e) { setError(errorMessage(e)); }
  };
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Plan a kit work order</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2} sx={{ mt: 1 }}>
          <ToggleButtonGroup exclusive size="small" value={form.direction} onChange={(_, v) => v && setForm({ ...form, direction: v })}>
            <ToggleButton value="BUILD">Build</ToggleButton><ToggleButton value="BREAK">Break</ToggleButton>
          </ToggleButtonGroup>
          <TextField select label="Warehouse" value={form.warehouseId || ''} onChange={(e) => setForm({ ...form, warehouseId: Number(e.target.value), assemblyStorageId: 0 })}>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </TextField>
          <TextField label="Kit SKU" value={form.kitSku} onChange={(e) => setForm({ ...form, kitSku: e.target.value })} />
          <TextField label="Kits" value={form.qty} onChange={(e) => setForm({ ...form, qty: digits(e.target.value) })} />
          <TextField select label="Assembly location" value={form.assemblyStorageId || ''} onChange={(e) => setForm({ ...form, assemblyStorageId: Number(e.target.value) })}>
            {locations.filter((l) => !['QUARANTINE', 'CROSS_DOCK'].includes(l.spaceType ?? '')).map((l) => <MenuItem key={l.id} value={l.id}>{l.name} ({l.scanCode})</MenuItem>)}
          </TextField>
          {form.direction === 'BREAK' && <TextField label="Kit lot id" value={form.lotId} onChange={(e) => setForm({ ...form, lotId: digits(e.target.value) })} />}
          <TextField type="date" label="Due" slotProps={{ inputLabel: { shrink: true } }} value={form.dueAt} onChange={(e) => setForm({ ...form, dueAt: e.target.value })} />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!form.warehouseId || !form.kitSku.trim() || !Number(form.qty) || !form.assemblyStorageId} onClick={save}>Plan</Button>
      </DialogActions>
    </Dialog>
  );
}

const NEXT: Record<string, { status: string; label: string }[]> = {
  PLANNED: [{ status: 'PICKING', label: 'Release' }, { status: 'CANCELLED', label: 'Cancel' }],
  PICKING: [{ status: 'CANCELLED', label: 'Cancel' }],
  BUILDING: [{ status: 'DONE', label: 'Complete' }, { status: 'CANCELLED', label: 'Cancel' }],
};

/** Inventory → Kitting. */
export default function KittingPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [planning, setPlanning] = useState(false);
  const [editingBom, setEditingBom] = useState(false);
  const [error, setError] = useState('');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const orders = useQuery({ queryKey: ['kit-work-orders'], queryFn: () => api<KitWorkOrder[]>('GET', '/api/kit-work-orders') });
  const manage = can('MANAGE_OPERATIONS');
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['kit-work-orders'] });

  const move = async (w: KitWorkOrder, status: string) => {
    setError('');
    try {
      const done = await api<KitWorkOrder>('PUT', `/api/kit-work-orders/${w.id}/status`, { status });
      setNotification(`Kit work order ${w.id} is ${done.status.toLowerCase()}`);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Page>
      <PanelBar title="Kitting">
        {manage && <Button onClick={() => setEditingBom(true)}>Bills of materials</Button>}
        {manage && <Button variant="contained" onClick={() => setPlanning(true)}>Plan a work order</Button>}
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        <Typography color="text.secondary" sx={{ mb: 2 }}>
          Releasing makes move tasks that bring the components to the assembly location; when they are all there, the order is building and can be completed.
        </Typography>
        {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
        <Table size="small">
          <TableHead>
            <TableRow><TableCell>Order</TableCell><TableCell>What</TableCell><TableCell>At</TableCell><TableCell>Needed / there</TableCell>
              <TableCell>Moves</TableCell><TableCell>Status</TableCell><TableCell /></TableRow>
          </TableHead>
          <TableBody>
            {(orders.data ?? []).length === 0 && <TableRow><TableCell colSpan={7}>No kit work orders.</TableCell></TableRow>}
            {(orders.data ?? []).map((w) => (
              <TableRow key={w.id}>
                <TableCell>{w.id}{w.dueAt ? ` · due ${new Date(w.dueAt).toLocaleDateString()}` : ''}</TableCell>
                <TableCell>{w.direction === 'BUILD' ? 'Build' : 'Break'} {w.qty} {w.kitSku}</TableCell>
                <TableCell>{w.assemblyName}</TableCell>
                <TableCell>{w.lines.map((l) => `${l.sku}: ${l.atAssembly} / ${l.needed}`).join('; ')}</TableCell>
                <TableCell>{w.tasksDone} done{w.tasksOpen ? `, ${w.tasksOpen} to do` : ''}</TableCell>
                <TableCell><Chip size="small" label={w.status.toLowerCase()} color={w.status === 'DONE' ? 'success' : w.status === 'BUILDING' ? 'info' : 'default'} /></TableCell>
                <TableCell>
                  {(NEXT[w.status] ?? []).filter((n) => manage || n.status === 'DONE').map((n) => (
                    <Button key={n.status} size="small" color={n.status === 'CANCELLED' ? 'inherit' : 'primary'} onClick={() => move(w, n.status)}>{n.label}</Button>
                  ))}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Paper>
      <PlanDialog open={planning} warehouses={warehouses.data ?? []} onClose={() => setPlanning(false)}
        onDone={(w) => { setNotification(`Planned kit work order ${w.id}`); refresh(); }} />
      <BomDialog open={editingBom} onClose={() => setEditingBom(false)} onDone={(b) => setNotification(`Saved the bill of materials for ${b.kitSku}`)} />
    </Page>
  );
}
