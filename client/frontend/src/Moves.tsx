/** Moves and move tasks (design.md §16.5): moving a lot at once from the inventory dialog, and
 * the move and replenish task queue with asking for a move. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, MenuItem, Paper, Stack, Table, TableBody, TableCell,
  Link, TableHead, TableRow, TextField, ToggleButton, ToggleButtonGroup, Typography,
} from '@mui/material';
import { Link as RouterLink } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { MoveResult, MoveTask, MoveTaskDto } from './api-types';
import type { BaseProps } from './schema';

/** A lot to move. */
export type MovableLot = { id: number; sku: string; qty: number; palletId?: number };

const digits = (v: string) => v.replace(/\D/g, '');

/** Moves a lot (all or part) to the location scanned or typed, at once. */
export function MoveLotDialog({ lot, onClose, onDone }: { lot: MovableLot | null; onClose: () => void; onDone?: (r: MoveResult) => void }) {
  const [qty, setQty] = useState('');
  const [to, setTo] = useState('');
  const [toPallet, setToPallet] = useState('');
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  useEffect(() => { setQty(lot ? String(lot.qty) : ''); setTo(''); setToPallet(''); setNote(''); setError(''); }, [lot?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const n = Number(qty);
  const ok = !!lot && n > 0 && n <= lot.qty && to.trim() !== '';

  const save = async () => {
    if (!lot) return;
    setError('');
    try {
      const r = await api<MoveResult>('POST', '/api/inventory/moves', {
        lotId: lot.id, qty: n, toStorageScanCode: to.trim(), toPalletScanCode: toPallet.trim() || undefined, note: note.trim() || undefined,
      });
      onDone?.(r);
      onClose();
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Dialog open={!!lot} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Move lot {lot?.id} ({lot?.sku})</DialogTitle>
      <DialogContent>
        <Typography color="text.secondary" sx={{ mb: 2 }}>Part of a lot is split off onto a new pallet, or onto a pallet already in the destination.</Typography>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2}>
          <TextField label={`Quantity (of ${lot?.qty ?? 0})`} value={qty} onChange={(e) => setQty(digits(e.target.value))} />
          <TextField label="To location (scan code)" value={to} onChange={(e) => setTo(e.target.value)} autoFocus />
          {lot && n < lot.qty && <TextField label="Onto pallet (optional scan code)" value={toPallet} onChange={(e) => setToPallet(e.target.value)} />}
          <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!ok} onClick={save}>Move</Button>
      </DialogActions>
    </Dialog>
  );
}

function AskMoveDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (t: MoveTask) => void }) {
  const [what, setWhat] = useState<'lot' | 'pallet'>('lot');
  const [form, setForm] = useState<{ id: string; qty: string; to: string; priority: number; note: string }>({ id: '', qty: '', to: '', priority: 3, note: '' });
  const [error, setError] = useState('');
  useEffect(() => { if (open) { setForm({ id: '', qty: '', to: '', priority: 3, note: '' }); setError(''); } }, [open]);
  const save = async () => {
    setError('');
    const body: MoveTaskDto = {
      lotId: what === 'lot' ? Number(form.id) : undefined, palletId: what === 'pallet' ? Number(form.id) : undefined,
      qty: what === 'lot' && form.qty ? Number(form.qty) : undefined, toStorageId: form.to ? Number(form.to) : undefined,
      priority: form.priority, note: form.note.trim() || undefined,
    };
    try { onDone(await api<MoveTask>('POST', '/api/tasks/moves', body)); onClose(); } catch (e) { setError(errorMessage(e)); }
  };
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Ask for a move</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2} sx={{ mt: 1 }}>
          <ToggleButtonGroup exclusive size="small" value={what} onChange={(_, v) => v && setWhat(v)}>
            <ToggleButton value="lot">A lot</ToggleButton><ToggleButton value="pallet">A whole pallet</ToggleButton>
          </ToggleButtonGroup>
          <TextField label={what === 'lot' ? 'Lot id' : 'Pallet id'} value={form.id} onChange={(e) => setForm({ ...form, id: digits(e.target.value) })} />
          {what === 'lot' && <TextField label="Quantity (empty: the whole lot)" value={form.qty} onChange={(e) => setForm({ ...form, qty: digits(e.target.value) })} />}
          <TextField label="To location id (empty: the worker chooses)" value={form.to} onChange={(e) => setForm({ ...form, to: digits(e.target.value) })} />
          <TextField select label="Priority" value={form.priority} onChange={(e) => setForm({ ...form, priority: Number(e.target.value) })}>
            {[1, 2, 3, 4, 5].map((p) => <MenuItem key={p} value={p}>{p}{p === 1 ? ' (most urgent)' : ''}</MenuItem>)}
          </TextField>
          <TextField label="Note" value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!form.id} onClick={save}>Create task</Button>
      </DialogActions>
    </Dialog>
  );
}

const LIVE = 'OPEN,ASSIGNED,IN_PROGRESS';

/** Inventory → Moves: the move and replenish task queue. */
export default function MovesPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState(LIVE);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState('');
  const tasks = useQuery({ queryKey: ['move-tasks', status], queryFn: () => api<MoveTask[]>('GET', `/api/tasks/moves?status=${status}`) });
  const cancel = async (t: MoveTask) => {
    setError('');
    try {
      await api('PUT', `/api/tasks/${t.id}/cancel`);
      setNotification(`Cancelled move task ${t.id}`);
      queryClient.invalidateQueries({ queryKey: ['move-tasks'] });
    } catch (e) { setError(errorMessage(e)); }
  };
  return (
    <Page>
      <PanelBar title="Moves">
        <ToggleButtonGroup exclusive size="small" value={status} onChange={(_, v) => v && setStatus(v)}>
          <ToggleButton value={LIVE}>To do</ToggleButton>
          <ToggleButton value="DONE,CANCELLED">Finished</ToggleButton>
        </ToggleButtonGroup>
        {can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => setAsking(true)}>Ask for a move</Button>}
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        <Typography color="text.secondary" sx={{ mb: 2 }}>Workers get these from "Get next task" on the handheld. Moves done there at once don't appear here. All floor work is on the <Link component={RouterLink} to="/tasks">Tasks board</Link>.</Typography>
        {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
        <Box sx={{ overflowX: 'auto' }}>
          <Table size="small">
            <TableHead>
              <TableRow><TableCell>Task</TableCell><TableCell>Kind</TableCell><TableCell>What</TableCell><TableCell>From</TableCell><TableCell>To</TableCell>
                <TableCell>Priority</TableCell><TableCell>Status</TableCell><TableCell>Who</TableCell><TableCell /></TableRow>
            </TableHead>
            <TableBody>
              {(tasks.data ?? []).length === 0 && <TableRow><TableCell colSpan={9}>None.</TableCell></TableRow>}
              {(tasks.data ?? []).map((t) => (
                <TableRow key={t.id}>
                  <TableCell>{t.id}</TableCell>
                  <TableCell><Chip size="small" label={t.kind.toLowerCase()} color={t.kind === 'REPLENISH' ? 'info' : 'default'} /></TableCell>
                  <TableCell>{t.lotId ? `${t.qty ?? ''} ${t.sku ?? ''} (lot ${t.lotScanCode ?? t.lotId})` : `Pallet ${t.palletScanCode}`}</TableCell>
                  <TableCell>{t.fromStorageName}</TableCell><TableCell>{t.toStorageName ?? 'worker chooses'}</TableCell>
                  <TableCell>{t.priority}</TableCell><TableCell>{t.status.toLowerCase().replace('_', ' ')}</TableCell><TableCell>{t.assignedToName}</TableCell>
                  <TableCell>{can('MANAGE_OPERATIONS') && LIVE.includes(t.status) && <Button size="small" onClick={() => cancel(t)}>Cancel</Button>}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Box>
      </Paper>
      <AskMoveDialog open={asking} onClose={() => setAsking(false)}
        onDone={(t) => { setNotification(`Created move task ${t.id}`); queryClient.invalidateQueries({ queryKey: ['move-tasks'] }); }} />
    </Page>
  );
}
