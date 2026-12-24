/** Moves and move tasks (design.md §16.5): moving a lot at once from the inventory dialog, and
 * the move and replenish task queue with asking for a move. */
import React, { useEffect, useState } from 'react';
import { Chip, Link, TextField, ToggleButton, ToggleButtonGroup, Typography, Button } from '@mui/material';
import { Link as RouterLink } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { MoveResult, MoveTask, MoveTaskDto } from './api-types';
import { DataTable, ErrorAlert, FormDialog, NumberField, PageHeader, Section, SelectField, StatusChip, humanize, useConfirm, useNotify, type Column } from './ui';

/** A lot to move. */
export type MovableLot = { id: number; sku: string; qty: number; palletId?: number };

/** Moves a lot (all or part) to the location scanned or typed, at once. */
export function MoveLotDialog({ lot, onClose, onDone }: { lot: MovableLot | null; onClose: () => void; onDone?: (r: MoveResult) => void }) {
  const [qty, setQty] = useState<number | null>(null);
  const [to, setTo] = useState('');
  const [toPallet, setToPallet] = useState('');
  const [note, setNote] = useState('');
  useEffect(() => { setQty(lot ? lot.qty : null); setTo(''); setToPallet(''); setNote(''); }, [lot?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const ok = !!lot && !!qty && qty > 0 && qty <= lot.qty && to.trim() !== '';

  const save = async () => {
    if (!lot || !qty) return;
    const r = await api<MoveResult>('POST', '/api/inventory/moves', {
      lotId: lot.id, qty, toStorageScanCode: to.trim(), toPalletScanCode: toPallet.trim() || undefined, note: note.trim() || undefined,
    });
    onDone?.(r);
  };

  return (
    <FormDialog open={!!lot} onClose={onClose} maxWidth="xs" title={`Move lot ${lot?.id ?? ''} (${lot?.sku ?? ''})`} submitLabel="Move"
      onSubmit={save} submitDisabled={!ok}>
      <Typography color="text.secondary">Part of a lot is split off onto a new pallet, or onto a pallet already in the destination.</Typography>
      <NumberField label={`Quantity (of ${lot?.qty ?? 0})`} value={qty} onChange={setQty} integer min={1} max={lot?.qty} size="medium" />
      <TextField label="To location (scan code)" value={to} onChange={(e) => setTo(e.target.value)} />
      {lot && qty !== null && qty < lot.qty && <TextField label="Onto pallet (optional scan code)" value={toPallet} onChange={(e) => setToPallet(e.target.value)} />}
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} />
    </FormDialog>
  );
}

type AskForm = { id: number | null; qty: number | null; to: number | null; priority: number; note: string };
const blankAsk: AskForm = { id: null, qty: null, to: null, priority: 3, note: '' };

function AskMoveDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (t: MoveTask) => void }) {
  const [what, setWhat] = useState<'lot' | 'pallet'>('lot');
  const [form, setForm] = useState<AskForm>(blankAsk);
  useEffect(() => { if (open) setForm(blankAsk); }, [open]);
  const save = async () => {
    const body: MoveTaskDto = {
      lotId: what === 'lot' ? form.id ?? undefined : undefined, palletId: what === 'pallet' ? form.id ?? undefined : undefined,
      qty: what === 'lot' ? form.qty ?? undefined : undefined, toStorageId: form.to ?? undefined,
      priority: form.priority, note: form.note.trim() || undefined,
    };
    onDone(await api<MoveTask>('POST', '/api/tasks/moves', body));
  };
  return (
    <FormDialog open={open} onClose={onClose} maxWidth="xs" title="Ask for a move" submitLabel="Create task" onSubmit={save} submitDisabled={!form.id}>
      <ToggleButtonGroup exclusive size="small" value={what} aria-label="What to move" onChange={(_, v) => v && setWhat(v)}>
        <ToggleButton value="lot">A lot</ToggleButton><ToggleButton value="pallet">A whole pallet</ToggleButton>
      </ToggleButtonGroup>
      <NumberField label={what === 'lot' ? 'Lot id' : 'Pallet id'} value={form.id} onChange={(id) => setForm({ ...form, id })} integer min={1} required size="medium" />
      {what === 'lot' && <NumberField label="Quantity (empty: the whole lot)" value={form.qty} onChange={(qty) => setForm({ ...form, qty })} integer min={1} size="medium" />}
      <NumberField label="To location id (empty: the worker chooses)" value={form.to} onChange={(to) => setForm({ ...form, to })} integer min={1} size="medium" />
      <SelectField label="Priority" value={form.priority} onChange={(p) => p && setForm({ ...form, priority: p })} size="medium"
        options={[1, 2, 3, 4, 5].map((p) => ({ value: p, label: `${p}${p === 1 ? ' (most urgent)' : ''}` }))} />
      <TextField label="Note" value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} />
    </FormDialog>
  );
}

const LIVE = 'OPEN,ASSIGNED,IN_PROGRESS';

const columns: Column<MoveTask>[] = [
  { id: 'id', header: 'Task', numeric: true, sortable: true },
  { id: 'kind', header: 'Kind', cell: (t) => <Chip size="small" variant="outlined" label={humanize(t.kind)} /> },
  { id: 'what', header: 'What', cell: (t) => (t.lotId ? `${t.qty ?? ''} ${t.sku ?? ''} (lot ${t.lotScanCode ?? t.lotId})` : `Pallet ${t.palletScanCode}`) },
  { id: 'fromStorageName', header: 'From' },
  { id: 'toStorageName', header: 'To', cell: (t) => t.toStorageName ?? 'worker chooses' },
  { id: 'priority', header: 'Priority', numeric: true, sortable: true },
  { id: 'status', header: 'Status', cell: (t) => <StatusChip status={t.status} kind="task" /> },
  { id: 'assignedToName', header: 'Who', cell: (t) => t.assignedToName ?? '' },
];

/** Inventory → Moves: the move and replenish task queue. */
export default function MovesPage() {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState(LIVE);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const tasks = useQuery({ queryKey: ['move-tasks', status], queryFn: () => api<MoveTask[]>('GET', `/api/tasks/moves?status=${status}`) });
  const manage = can('MANAGE_OPERATIONS');
  const cancel = async (t: MoveTask) => {
    if (!(await confirm({ title: `Cancel move task ${t.id}?`, confirmLabel: 'Cancel task', cancelLabel: 'Keep task', body: 'Nothing moves; ask again to move it later.' }))) return;
    setError(null);
    try {
      await api('PUT', `/api/tasks/${t.id}/cancel`);
      notify(`Cancelled move task ${t.id}`);
      queryClient.invalidateQueries({ queryKey: ['move-tasks'] });
    } catch (e) { setError(e); }
  };
  return (
    <Page>
      <PageHeader title="Moves"
        subtitle={<>Workers get these from "Get next task" on the handheld. Moves done there at once don't appear here. All floor work is on the <Link component={RouterLink} to="/tasks">Tasks board</Link>.</>}
        actions={manage && <Button variant="contained" onClick={() => setAsking(true)}>Ask for a move</Button>}>
        <ToggleButtonGroup exclusive size="small" value={status} aria-label="Which tasks" onChange={(_, v) => v && setStatus(v)}>
          <ToggleButton value={LIVE}>To do</ToggleButton>
          <ToggleButton value="DONE,CANCELLED">Finished</ToggleButton>
        </ToggleButtonGroup>
      </PageHeader>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <Section>
        <DataTable label="Move tasks" columns={columns} rows={tasks.data} rowKey={(t) => t.id} loading={tasks.isPending} error={tasks.error}
          onRetry={() => tasks.refetch()} empty={status === LIVE ? 'No moves to do.' : 'No finished moves.'}
          actions={manage ? (t) => LIVE.includes(t.status) && <Button size="small" onClick={() => cancel(t)}>Cancel</Button> : undefined} />
      </Section>
      <AskMoveDialog open={asking} onClose={() => setAsking(false)}
        onDone={(t) => { notify(`Created move task ${t.id}`); queryClient.invalidateQueries({ queryKey: ['move-tasks'] }); }} />
    </Page>
  );
}
