/** Transfers between warehouses (design.md §16.5): list, create, start picking, ship, cancel. */
import React, { useEffect, useState } from 'react';
import { Button, IconButton, Stack, TextField, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { Transfer, TransferChange, TransferDto } from './api-types';
import {
  DataTable, DateField, ErrorAlert, FormDialog, ItemPicker, NumberField, PageHeader, Section, StatusChip, WarehouseSelect,
  formatDay, humanize, useConfirm, useNotify, type Column,
} from './ui';

type Line = { sku: string | null; qty: number | null };
type Form = { from: number | null; to: number | null; expected: string | null; carrier: string; note: string; lines: Line[] };
const blank = (): Form => ({ from: null, to: null, expected: null, carrier: '', note: '', lines: [{ sku: null, qty: null }] });

function NewTransferDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (t: Transfer) => void }) {
  const [form, setForm] = useState<Form>(blank);
  useEffect(() => { if (open) setForm(blank()); }, [open]);
  const lines = form.lines.filter((l) => l.sku?.trim() && (l.qty ?? 0) > 0);
  const same = !!form.from && form.from === form.to;
  const ready = !!form.from && !!form.to && !same && lines.length > 0;
  const setLine = (i: number, patch: Partial<Line>) => setForm({ ...form, lines: form.lines.map((l, j) => (j === i ? { ...l, ...patch } : l)) });

  const save = async () => {
    const body: TransferDto = {
      fromWarehouseId: form.from!, toWarehouseId: form.to!,
      // A calendar day: midnight UTC, as the server stores it.
      expectedDate: form.expected ? `${form.expected}T00:00:00.000Z` : undefined,
      carrier: form.carrier.trim() || undefined, note: form.note.trim() || undefined, lines: lines.map((l) => ({ sku: l.sku!.trim(), qty: l.qty! })),
    };
    onDone(await api<Transfer>('POST', '/api/transfers', body));
  };

  return (
    <FormDialog open={open} onClose={onClose} title="New transfer" submitLabel="Create transfer" onSubmit={save} submitDisabled={!ready}>
      <Stack direction="row" spacing={2}>
        <WarehouseSelect label="From warehouse" value={form.from} onChange={(from) => setForm({ ...form, from })} required size="medium" fullWidth />
        <WarehouseSelect label="To warehouse" value={form.to} onChange={(to) => setForm({ ...form, to })} required size="medium" fullWidth
          error={same ? 'Pick a different warehouse' : undefined} />
      </Stack>
      <Stack direction="row" spacing={2}>
        <DateField label="Expected" value={form.expected} onChange={(expected) => setForm({ ...form, expected })} size="medium" />
        <TextField label="Carrier" value={form.carrier} onChange={(e) => setForm({ ...form, carrier: e.target.value })} />
      </Stack>
      <Typography variant="subtitle2" component="h3">Lines (base units)</Typography>
      {form.lines.map((l, i) => (
        <Stack key={i} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <ItemPicker label={`SKU, line ${i + 1}`} value={l.sku} onChange={(sku) => setLine(i, { sku })} warehouseId={form.from ?? undefined} fullWidth />
          <NumberField label="Quantity" value={l.qty} onChange={(qty) => setLine(i, { qty })} integer min={1} />
          <IconButton aria-label={`Remove line ${i + 1}`} onClick={() => setForm({ ...form, lines: form.lines.filter((_, j) => j !== i) })}><DeleteIcon /></IconButton>
        </Stack>
      ))}
      <Button sx={{ alignSelf: 'flex-start' }} onClick={() => setForm({ ...form, lines: [...form.lines, { sku: null, qty: null }] })}>Add a line</Button>
      <TextField label="Note" value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} />
    </FormDialog>
  );
}

const NEXT: Record<string, { status: string; label: string }[]> = {
  DRAFT: [{ status: 'PICKING', label: 'Start picking' }, { status: 'CANCELLED', label: 'Cancel' }],
  PICKING: [{ status: 'IN_TRANSIT', label: 'Ship' }, { status: 'CANCELLED', label: 'Cancel' }],
};

const columns: Column<Transfer>[] = [
  { id: 'id', header: 'Transfer', numeric: true, sortable: true },
  { id: 'route', header: 'From → to', cell: (t) => `${t.fromWarehouseName} → ${t.toWarehouseName}` },
  { id: 'lines', header: 'Lines (picked / asked)', cell: (t) => t.lines.map((l) => `${l.sku}: ${l.picked} / ${l.qty}`).join('; ') },
  { id: 'expectedDate', header: 'Expected', sortable: true, cell: (t) => (
    <Stack direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
      <span>{t.expectedDate ? formatDay(t.expectedDate.slice(0, 10)) : '—'}</span>
      {t.overdue && <StatusChip status="LATE" tone="danger" label="late" />}
    </Stack>
  ) },
  { id: 'status', header: 'Status', cell: (t) => <StatusChip status={t.status} /> },
  { id: 'loads', header: 'Loads', cell: (t) => [t.shippingLoadId && `ship #${t.shippingLoadId}`, t.receivingLoadId && `receive #${t.receivingLoadId}`].filter(Boolean).join(', ') },
];

/** Inventory → Transfers. */
export default function TransfersPage() {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const transfers = useQuery({ queryKey: ['transfers'], queryFn: () => api<Transfer[]>('GET', '/api/transfers') });
  const manage = can('MANAGE_OPERATIONS');

  const move = async (t: Transfer, status: string) => {
    if (status === 'CANCELLED' && !(await confirm({ title: `Cancel transfer ${t.id}?`, confirmLabel: 'Cancel transfer', cancelLabel: 'Keep transfer',
      body: "Its picks are cancelled and nothing ships. This can't be undone." }))) return;
    setError(null);
    try {
      const change = await api<TransferChange>('PUT', `/api/transfers/${t.id}/status`, { status });
      const short = change.shortages.map((s) => `${s.qty} ${s.sku}`).join(', ');
      notify(`Transfer ${t.id} is ${humanize(change.transfer.status)}${short ? `; short: ${short}` : ''}`);
      queryClient.invalidateQueries({ queryKey: ['transfers'] });
    } catch (e) { setError(e); }
  };

  return (
    <Page>
      <PageHeader title="Transfers"
        subtitle="Picking makes a shipping load in the sending warehouse; shipping makes a receiving load in the other one, received like any other."
        actions={manage && <Button variant="contained" onClick={() => setCreating(true)}>New transfer</Button>} />
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <Section>
        <DataTable label="Transfers" columns={columns} rows={transfers.data} rowKey={(t) => t.id} loading={transfers.isPending} error={transfers.error}
          onRetry={() => transfers.refetch()} rowTone={(t) => (t.overdue ? 'danger' : undefined)}
          empty={{ title: 'No transfers.', children: manage ? 'Move stock between warehouses with a new transfer.' : undefined }}
          actions={manage ? (t) => (NEXT[t.status] ?? []).map((n) => (
            <Button key={n.status} size="small" color={n.status === 'CANCELLED' ? 'error' : 'primary'} onClick={() => move(t, n.status)}>{n.label}</Button>
          )) : undefined} />
      </Section>
      <NewTransferDialog open={creating} onClose={() => setCreating(false)}
        onDone={(t) => { notify(`Created transfer ${t.id}`); queryClient.invalidateQueries({ queryKey: ['transfers'] }); }} />
    </Page>
  );
}
