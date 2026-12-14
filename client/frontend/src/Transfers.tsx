/** Transfers between warehouses (design.md §16.5): list, create, start picking, ship, cancel. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, IconButton, MenuItem, Paper, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { Transfer, TransferChange, TransferDto } from './api-types';
import type { BaseProps, Warehouse } from './schema';

const when = (d?: string | null) => (d ? new Date(d).toLocaleDateString() : '–');

function NewTransferDialog({ open, warehouses, onClose, onDone }: { open: boolean; warehouses: Warehouse[]; onClose: () => void; onDone: (t: Transfer) => void }) {
  const blank = { from: 0, to: 0, expected: '', carrier: '', note: '', lines: [{ sku: '', qty: '' }] };
  const [form, setForm] = useState(blank);
  const [error, setError] = useState('');
  useEffect(() => { if (open) { setForm(blank); setError(''); } }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  const lines = form.lines.filter((l) => l.sku.trim() && Number(l.qty) > 0);
  const ready = form.from > 0 && form.to > 0 && form.from !== form.to && lines.length > 0;
  const setLine = (i: number, patch: Partial<{ sku: string; qty: string }>) => setForm({ ...form, lines: form.lines.map((l, j) => (j === i ? { ...l, ...patch } : l)) });

  const save = async () => {
    setError('');
    const body: TransferDto = {
      fromWarehouseId: form.from, toWarehouseId: form.to, expectedDate: form.expected ? new Date(form.expected).toISOString() : undefined,
      carrier: form.carrier.trim() || undefined, note: form.note.trim() || undefined, lines: lines.map((l) => ({ sku: l.sku.trim(), qty: Number(l.qty) })),
    };
    try { onDone(await api<Transfer>('POST', '/api/transfers', body)); onClose(); } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Dialog open={open} onClose={onClose} maxWidth="sm" fullWidth>
      <DialogTitle>New transfer</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2} sx={{ mt: 1 }}>
          <Stack direction="row" spacing={2}>
            {(['from', 'to'] as const).map((k) => (
              <TextField key={k} select fullWidth label={k === 'from' ? 'From warehouse' : 'To warehouse'} value={form[k] || ''} onChange={(e) => setForm({ ...form, [k]: Number(e.target.value) })}>
                {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
              </TextField>
            ))}
          </Stack>
          <Stack direction="row" spacing={2}>
            <TextField type="date" label="Expected" slotProps={{ inputLabel: { shrink: true } }} value={form.expected} onChange={(e) => setForm({ ...form, expected: e.target.value })} />
            <TextField label="Carrier" value={form.carrier} onChange={(e) => setForm({ ...form, carrier: e.target.value })} />
          </Stack>
          <Typography variant="subtitle2">Lines (base units)</Typography>
          {form.lines.map((l, i) => (
            <Stack key={i} direction="row" spacing={1}>
              <TextField size="small" label="SKU" value={l.sku} onChange={(e) => setLine(i, { sku: e.target.value })} />
              <TextField size="small" label="Quantity" value={l.qty} onChange={(e) => setLine(i, { qty: e.target.value.replace(/\D/g, '') })} />
              <IconButton aria-label="Remove line" onClick={() => setForm({ ...form, lines: form.lines.filter((_, j) => j !== i) })}><DeleteIcon /></IconButton>
            </Stack>
          ))}
          <Button sx={{ alignSelf: 'flex-start' }} onClick={() => setForm({ ...form, lines: [...form.lines, { sku: '', qty: '' }] })}>Add a line</Button>
          <TextField label="Note" value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!ready} onClick={save}>Create</Button>
      </DialogActions>
    </Dialog>
  );
}

const NEXT: Record<string, { status: string; label: string }[]> = {
  DRAFT: [{ status: 'PICKING', label: 'Start picking' }, { status: 'CANCELLED', label: 'Cancel' }],
  PICKING: [{ status: 'IN_TRANSIT', label: 'Ship' }, { status: 'CANCELLED', label: 'Cancel' }],
};

/** Inventory → Transfers. */
export default function TransfersPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState('');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const transfers = useQuery({ queryKey: ['transfers'], queryFn: () => api<Transfer[]>('GET', '/api/transfers') });

  const move = async (t: Transfer, status: string) => {
    setError('');
    try {
      const change = await api<TransferChange>('PUT', `/api/transfers/${t.id}/status`, { status });
      const short = change.shortages.map((s) => `${s.qty} ${s.sku}`).join(', ');
      setNotification(`Transfer ${t.id} is ${change.transfer.status.toLowerCase().replace('_', ' ')}${short ? `; short: ${short}` : ''}`);
      queryClient.invalidateQueries({ queryKey: ['transfers'] });
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Page>
      <PanelBar title="Transfers">
        {can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => setCreating(true)}>New transfer</Button>}
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        <Typography color="text.secondary" sx={{ mb: 2 }}>
          Picking makes a shipping load in the sending warehouse; shipping makes a receiving load in the other one, received like any other.
        </Typography>
        {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
        <Table size="small">
          <TableHead>
            <TableRow><TableCell>Transfer</TableCell><TableCell>From → to</TableCell><TableCell>Lines (picked / asked)</TableCell><TableCell>Expected</TableCell>
              <TableCell>Status</TableCell><TableCell>Loads</TableCell><TableCell /></TableRow>
          </TableHead>
          <TableBody>
            {(transfers.data ?? []).length === 0 && <TableRow><TableCell colSpan={7}>No transfers.</TableCell></TableRow>}
            {(transfers.data ?? []).map((t) => (
              <TableRow key={t.id}>
                <TableCell>{t.id}</TableCell>
                <TableCell>{t.fromWarehouseName} → {t.toWarehouseName}</TableCell>
                <TableCell>{t.lines.map((l) => `${l.sku}: ${l.picked} / ${l.qty}`).join('; ')}</TableCell>
                <TableCell>{when(t.expectedDate)} {t.overdue && <Chip size="small" color="error" label="late" />}</TableCell>
                <TableCell><Chip size="small" label={t.status.toLowerCase().replace('_', ' ')} color={t.status === 'RECEIVED' ? 'success' : t.status === 'CANCELLED' ? 'default' : 'info'} /></TableCell>
                <TableCell>{t.shippingLoadId ? `ship #${t.shippingLoadId}` : ''}{t.receivingLoadId ? `, receive #${t.receivingLoadId}` : ''}</TableCell>
                <TableCell>
                  {can('MANAGE_OPERATIONS') && (NEXT[t.status] ?? []).map((n) => (
                    <Button key={n.status} size="small" color={n.status === 'CANCELLED' ? 'inherit' : 'primary'} onClick={() => move(t, n.status)}>{n.label}</Button>
                  ))}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Paper>
      <NewTransferDialog open={creating} warehouses={warehouses.data ?? []} onClose={() => setCreating(false)}
        onDone={(t) => { setNotification(`Created transfer ${t.id}`); queryClient.invalidateQueries({ queryKey: ['transfers'] }); }} />
    </Page>
  );
}
