/** Kitting (design.md §16.9): kit work orders (plan, release, complete, cancel) and kits' bills
 * of materials. Component moves are on the Moves page and the handheld's Move tasks. */
import React, { useEffect, useState } from 'react';
import { Button, IconButton, Stack, ToggleButton, ToggleButtonGroup, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { Bom, KitWorkOrder, KitWorkOrderDto } from './api-types';
import {
  DataTable, DateField, ErrorAlert, FormDialog, ItemPicker, LocationPicker, NumberField, PageHeader, Section, StatusChip, WarehouseSelect,
  formatDay, humanize, useConfirm, useNotify, type Column,
} from './ui';

type BomLine = { componentSku: string | null; qty: number | null };

function BomDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (b: Bom) => void }) {
  const [kit, setKit] = useState<string | null>(null);
  const [lines, setLines] = useState<BomLine[]>([{ componentSku: null, qty: 1 }]);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => { if (open) { setKit(null); setLines([{ componentSku: null, qty: 1 }]); setError(null); } }, [open]);
  const load = async () => {
    setError(null);
    try {
      const b = await api<Bom>('GET', `/api/kits/${encodeURIComponent(kit!.trim())}/bom`);
      setLines(b.lines.map((l) => ({ componentSku: l.componentSku, qty: l.qty })));
    } catch (e) { setError(e); }
  };
  const save = async () => {
    onDone(await api<Bom>('PUT', `/api/kits/${encodeURIComponent(kit!.trim())}/bom`, {
      lines: lines.filter((l) => l.componentSku?.trim() && l.qty).map((l) => ({ componentSku: l.componentSku!.trim(), qty: l.qty })),
    }));
  };
  const set = (i: number, patch: Partial<BomLine>) => setLines(lines.map((l, j) => (j === i ? { ...l, ...patch } : l)));
  return (
    <FormDialog open={open} onClose={onClose} title="Bill of materials" submitLabel="Save bill of materials" onSubmit={save} error={error}
      submitDisabled={!kit?.trim() || !lines.some((l) => l.componentSku?.trim() && (l.qty ?? 0) > 0)}>
      <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
        <ItemPicker label="Kit SKU" value={kit} onChange={setKit} required size="medium" fullWidth />
        <Button onClick={load} disabled={!kit?.trim()}>Load current</Button>
      </Stack>
      <Typography variant="subtitle2" component="h3">Components (base units per kit). Saving makes a new version from now.</Typography>
      {lines.map((l, i) => (
        <Stack key={i} direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
          <ItemPicker label={`Component SKU, line ${i + 1}`} value={l.componentSku} onChange={(componentSku) => set(i, { componentSku })} fullWidth />
          <NumberField label="Per kit" value={l.qty} onChange={(qty) => set(i, { qty })} integer min={1} />
          <IconButton aria-label={`Remove component ${i + 1}`} onClick={() => setLines(lines.filter((_, j) => j !== i))}><DeleteIcon /></IconButton>
        </Stack>
      ))}
      <Button sx={{ alignSelf: 'flex-start' }} onClick={() => setLines([...lines, { componentSku: null, qty: 1 }])}>Add a component</Button>
    </FormDialog>
  );
}

type PlanForm = { warehouseId: number | null; direction: string; kitSku: string | null; qty: number | null; assemblyStorageId: number | null; lotId: number | null; dueAt: string | null };
const blankPlan: PlanForm = { warehouseId: null, direction: 'BUILD', kitSku: null, qty: 1, assemblyStorageId: null, lotId: null, dueAt: null };

function PlanDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (w: KitWorkOrder) => void }) {
  const [form, setForm] = useState<PlanForm>(blankPlan);
  useEffect(() => { if (open) setForm(blankPlan); }, [open]);
  const save = async () => {
    const body: KitWorkOrderDto = {
      warehouseId: form.warehouseId!, direction: form.direction, kitSku: form.kitSku!.trim(), qty: form.qty!, assemblyStorageId: form.assemblyStorageId!,
      lotId: form.direction === 'BREAK' ? form.lotId ?? undefined : undefined, dueAt: form.dueAt ? `${form.dueAt}T00:00:00` : undefined,
    };
    onDone(await api<KitWorkOrder>('POST', '/api/kit-work-orders', body));
  };
  const ready = !!form.warehouseId && !!form.kitSku?.trim() && !!form.qty && !!form.assemblyStorageId && (form.direction !== 'BREAK' || !!form.lotId);
  return (
    <FormDialog open={open} onClose={onClose} maxWidth="xs" title="Plan a kit work order" submitLabel="Plan work order" onSubmit={save} submitDisabled={!ready}>
      <ToggleButtonGroup exclusive size="small" value={form.direction} aria-label="Build or break" onChange={(_, v) => v && setForm({ ...form, direction: v })}>
        <ToggleButton value="BUILD">Build</ToggleButton><ToggleButton value="BREAK">Break</ToggleButton>
      </ToggleButtonGroup>
      <WarehouseSelect value={form.warehouseId} onChange={(warehouseId) => setForm({ ...form, warehouseId, assemblyStorageId: null })} pickFirst required size="medium" />
      <ItemPicker label="Kit SKU" value={form.kitSku} onChange={(kitSku) => setForm({ ...form, kitSku })} warehouseId={form.warehouseId ?? undefined} required size="medium" />
      <NumberField label="Kits" value={form.qty} onChange={(qty) => setForm({ ...form, qty })} integer min={1} required size="medium" />
      <LocationPicker label="Assembly location" warehouseId={form.warehouseId ?? 0} value={form.assemblyStorageId} required size="medium"
        onChange={(assemblyStorageId) => setForm({ ...form, assemblyStorageId })} filter={(l) => !['QUARANTINE', 'CROSS_DOCK'].includes(l.spaceType ?? '')} />
      {form.direction === 'BREAK' && <NumberField label="Kit lot id" value={form.lotId} onChange={(lotId) => setForm({ ...form, lotId })} integer min={1} required size="medium" />}
      <DateField label="Due" value={form.dueAt} onChange={(dueAt) => setForm({ ...form, dueAt })} size="medium" />
    </FormDialog>
  );
}

const NEXT: Record<string, { status: string; label: string }[]> = {
  PLANNED: [{ status: 'PICKING', label: 'Release' }, { status: 'CANCELLED', label: 'Cancel' }],
  PICKING: [{ status: 'CANCELLED', label: 'Cancel' }],
  BUILDING: [{ status: 'DONE', label: 'Complete' }, { status: 'CANCELLED', label: 'Cancel' }],
};

const columns: Column<KitWorkOrder>[] = [
  { id: 'id', header: 'Order', numeric: true, sortable: true },
  { id: 'dueAt', header: 'Due', sortable: true, cell: (w) => (w.dueAt ? formatDay(w.dueAt.slice(0, 10)) : '—') },
  { id: 'what', header: 'What', cell: (w) => `${w.direction === 'BUILD' ? 'Build' : 'Break'} ${w.qty} ${w.kitSku}` },
  { id: 'assemblyName', header: 'At' },
  { id: 'lines', header: 'Needed / there', cell: (w) => w.lines.map((l) => `${l.sku}: ${l.atAssembly} / ${l.needed}`).join('; ') },
  { id: 'moves', header: 'Moves', cell: (w) => `${w.tasksDone} done${w.tasksOpen ? `, ${w.tasksOpen} to do` : ''}` },
  { id: 'status', header: 'Status', cell: (w) => <StatusChip status={w.status} /> },
];

/** Inventory → Kitting. */
export default function KittingPage() {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [planning, setPlanning] = useState(false);
  const [editingBom, setEditingBom] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const orders = useQuery({ queryKey: ['kit-work-orders'], queryFn: () => api<KitWorkOrder[]>('GET', '/api/kit-work-orders') });
  const manage = can('MANAGE_OPERATIONS');
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['kit-work-orders'] });

  const move = async (w: KitWorkOrder, status: string) => {
    if (status === 'CANCELLED' && !(await confirm({ title: `Cancel kit work order ${w.id}?`, confirmLabel: 'Cancel work order', cancelLabel: 'Keep work order',
      body: 'Its open move tasks are cancelled; components already moved stay at the assembly location.' }))) return;
    setError(null);
    try {
      const done = await api<KitWorkOrder>('PUT', `/api/kit-work-orders/${w.id}/status`, { status });
      notify(`Kit work order ${w.id} is ${humanize(done.status)}`);
      refresh();
    } catch (e) { setError(e); }
  };

  return (
    <Page>
      <PageHeader title="Kitting"
        subtitle="Releasing makes move tasks that bring the components to the assembly location; when they are all there, the order is building and can be completed."
        actions={manage && (
          <>
            <Button onClick={() => setEditingBom(true)}>Bills of materials</Button>
            <Button variant="contained" onClick={() => setPlanning(true)}>Plan a work order</Button>
          </>
        )} />
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <Section>
        <DataTable label="Kit work orders" columns={columns} rows={orders.data} rowKey={(w) => w.id} loading={orders.isPending} error={orders.error}
          onRetry={() => orders.refetch()} empty={{ title: 'No kit work orders.', children: manage ? 'Plan one to build or break kits.' : undefined }}
          actions={(w) => (NEXT[w.status] ?? []).filter((n) => manage || n.status === 'DONE').map((n) => (
            <Button key={n.status} size="small" color={n.status === 'CANCELLED' ? 'error' : 'primary'} onClick={() => move(w, n.status)}>{n.label}</Button>
          ))} />
      </Section>
      <PlanDialog open={planning} onClose={() => setPlanning(false)} onDone={(w) => { notify(`Planned kit work order ${w.id}`); refresh(); }} />
      <BomDialog open={editingBom} onClose={() => setEditingBom(false)} onDone={(b) => notify(`Saved the bill of materials for ${b.kitSku}`)} />
    </Page>
  );
}
