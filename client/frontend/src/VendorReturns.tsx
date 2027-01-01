/** Return to vendor (design.md §18.3): held stock sent back to its supplier on a load of its own. */
import React, { useEffect, useState } from 'react';
import { Button, Checkbox, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { RtvCandidate, VendorReturn } from './api-types';
import type { CompanyDto as Company } from './api-types';

type Vendorish = Company & { isVendor?: boolean };
import {
  DataTable, DateTime, DetailDialog, ErrorAlert, FormDialog, KeyValueList, NumberField, PageHeader, Section, SelectField, StatusChip, WarehouseSelect,
  formatMoney, humanize, useConfirm, useNotify, type Column,
} from './ui';

function money(v?: number | null) {
  return v === null || v === undefined ? '—' : formatMoney(v);
}

/** Starts a vendor return from held stock of a warehouse. */
export function NewVendorReturnDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (v: VendorReturn) => void }) {
  const [warehouse, setWarehouse] = useState<number | null>(null);
  const [vendor, setVendor] = useState<number | null>(null);
  const [rmaNumber, setRmaNumber] = useState('');
  const [picked, setPicked] = useState<Set<number>>(new Set());
  useEffect(() => { if (open) { setWarehouse(null); setVendor(null); setRmaNumber(''); setPicked(new Set()); } }, [open]);
  const companies = useQuery({ queryKey: ['companies'], queryFn: () => api<Vendorish[]>('GET', '/api/companies'), enabled: open });
  const vendors = (companies.data ?? []).filter((c) => c.isVendor);
  const candidates = useQuery({
    queryKey: ['rtv-candidates', warehouse, vendor], enabled: open && !!warehouse,
    queryFn: () => api<RtvCandidate[]>('GET', `/api/vendor-returns/candidates?warehouseId=${warehouse}${vendor ? `&vendorId=${vendor}` : ''}`),
  });
  const toggle = (id: number) => { const next = new Set(picked); if (next.has(id)) next.delete(id); else next.add(id); setPicked(next); };
  const save = async () => {
    onDone(await api<VendorReturn>('POST', '/api/vendor-returns', {
      warehouseId: warehouse, vendorId: vendor, vendorRmaNumber: rmaNumber.trim() || undefined, lines: [...picked].map((lotId) => ({ lotId })),
    }));
  };
  return (
    <FormDialog open={open} onClose={onClose} title="New vendor return" submitLabel="Create vendor return" onSubmit={save} maxWidth="md"
      submitDisabled={!warehouse || !vendor || picked.size === 0}>
      <Stack direction="row" spacing={2}>
        <WarehouseSelect value={warehouse} onChange={setWarehouse} required size="medium" fullWidth />
        <SelectField label="Vendor" value={vendor} onChange={setVendor} required size="medium" fullWidth
          options={vendors.map((c) => ({ value: c.id!, label: c.name }))} />
      </Stack>
      <TextField label="The vendor's RMA number" value={rmaNumber} onChange={(e) => setRmaNumber(e.target.value)} />
      <Typography variant="subtitle2" component="h3">Held stock that can go back</Typography>
      <DataTable label="Candidates" rows={candidates.data} rowKey={(c) => c.lotId} loading={!!warehouse && candidates.isPending} error={candidates.error}
        empty={warehouse ? 'Nothing held here is waiting to go back.' : 'Choose a warehouse.'}
        columns={[
          { id: 'pick', header: 'Send', cell: (c) => <Checkbox checked={picked.has(c.lotId)} onChange={() => toggle(c.lotId)} slotProps={{ input: { 'aria-label': `Send lot ${c.lotId}` } }} /> },
          { id: 'sku', header: 'SKU', cell: (c) => c.sku }, { id: 'lot', header: 'Lot', cell: (c) => c.lotCode ?? `#${c.lotId}` },
          { id: 'qty', header: 'Qty', numeric: true, cell: (c) => c.qty },
          { id: 'reason', header: 'Held for', cell: (c) => <StatusChip status={c.holdReason} /> },
          { id: 'source', header: 'From', cell: (c) => c.sourceRef ?? '—' },
          { id: 'vendor', header: 'Vendor', cell: (c) => c.vendorName ?? '—' },
          { id: 'value', header: 'Value', numeric: true, cell: (c) => money(c.value) },
        ]} />
    </FormDialog>
  );
}

const NEXT: Record<string, { status: string; label: string }[]> = {
  DRAFT: [{ status: 'PICKING', label: 'Start picking' }, { status: 'CANCELLED', label: 'Cancel' }],
  PICKING: [{ status: 'SHIPPED', label: 'Ship' }, { status: 'CANCELLED', label: 'Cancel' }],
  SHIPPED: [{ status: 'CLOSED', label: 'Close with credit' }],
};

function VendorReturnDialog({ v, onClose, onChanged }: { v: VendorReturn | null; onClose: () => void; onChanged: () => void }) {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const [credit, setCredit] = useState<number | null>(null);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => { setCredit(null); setError(null); }, [v]);
  if (!v) return null;
  const move = async (status: string) => {
    if (status === 'CANCELLED' && !(await confirm({ title: `Cancel ${v.rtvNumber}?`, confirmLabel: 'Cancel vendor return', cancelLabel: 'Keep it',
      body: 'Its pending picks are cancelled; the stock stays on hold.' }))) return;
    setError(null);
    try {
      await api('PUT', `/api/vendor-returns/${v.id}/status`, { status, creditAmount: status === 'CLOSED' ? credit ?? undefined : undefined });
      notify(`${v.rtvNumber} is ${humanize(status)}`);
      onChanged();
    } catch (e) { setError(e); }
  };
  const allowed = (NEXT[v.status] ?? []).filter((n) => (['PICKING', 'SHIPPED'].includes(n.status) ? can('FLOOR_WORK') || can('MANAGE_RETURNS') : can('MANAGE_RETURNS')));
  return (
    <DetailDialog open onClose={onClose} maxWidth="md" title={`${v.rtvNumber} · ${v.vendorName ?? ''}`} status={<StatusChip status={v.status} />}
      actions={allowed.filter((n) => n.status !== 'CANCELLED').map((n) => (
        <Button key={n.status} variant="contained" onClick={() => move(n.status)} disabled={n.status === 'CLOSED' && credit === null}>{n.label}</Button>
      ))}
      destructive={allowed.some((n) => n.status === 'CANCELLED') && <Button color="error" onClick={() => move('CANCELLED')}>Cancel</Button>}>
      <ErrorAlert error={error} onClose={() => setError(null)} />
      <KeyValueList items={[
        { label: "Vendor's RMA", value: v.vendorRmaNumber ?? '—', mono: true }, { label: 'Load', value: v.loadId ? `#${v.loadId}` : '—' },
        { label: 'Units', value: v.qty }, { label: 'Value', value: money(v.value) },
        { label: 'Shipped', value: v.shippedAt ? <DateTime value={v.shippedAt} warehouseId={v.warehouseId} /> : '—' }, { label: 'Credit', value: money(v.creditAmount) },
      ]} />
      <DataTable label="Lines" rows={v.lines} rowKey={(l) => l.id} empty="No lines."
        columns={[
          { id: 'sku', header: 'SKU', cell: (l) => l.sku }, { id: 'lot', header: 'Lot', cell: (l) => l.lotCode ?? `#${l.lotId}` },
          { id: 'qty', header: 'Qty', numeric: true, cell: (l) => l.qty }, { id: 'reason', header: 'Reason', cell: (l) => humanize(l.reason) },
          { id: 'where', header: 'Where', cell: (l) => l.storageName ?? '—' },
          { id: 'pick', header: 'Pick', cell: (l) => (l.pickStatus ? <StatusChip status={l.pickStatus} /> : '—') },
          { id: 'serials', header: 'Serials', cell: (l) => l.serials.join(', ') },
        ]} />
      {v.status === 'SHIPPED' && can('MANAGE_RETURNS') && (
        <NumberField label="Credit from the vendor" value={credit} min={0} onChange={setCredit} />
      )}
    </DetailDialog>
  );
}

const columns: Column<VendorReturn>[] = [
  { id: 'rtvNumber', header: 'Vendor return', sortable: true, cell: (v) => v.rtvNumber },
  { id: 'vendor', header: 'Vendor', cell: (v) => v.vendorName ?? '—' },
  { id: 'qty', header: 'Units', numeric: true, cell: (v) => v.qty },
  { id: 'value', header: 'Value', numeric: true, cell: (v) => money(v.value) },
  { id: 'status', header: 'Status', cell: (v) => <StatusChip status={v.status} /> },
  { id: 'credit', header: 'Credit', numeric: true, cell: (v) => money(v.creditAmount) },
];

/** Inventory → Vendor returns. */
export default function VendorReturnsPage() {
  const notify = useNotify();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [creating, setCreating] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const list = useQuery({ queryKey: ['vendor-returns'], queryFn: () => api<VendorReturn[]>('GET', '/api/vendor-returns') });
  const current = list.data?.find((v) => v.id === open) ?? null;
  return (
    <Page>
      <PageHeader title="Vendor returns" subtitle="Rejected, refurbish-failed, recalled or returned stock going back to its vendor, picked onto a load of its own."
        actions={can('MANAGE_RETURNS') && <Button variant="contained" onClick={() => setCreating(true)}>New vendor return</Button>} />
      <Section>
        <DataTable label="Vendor returns" columns={columns} rows={list.data} rowKey={(v) => v.id} loading={list.isPending} error={list.error}
          onRetry={() => list.refetch()} onRowClick={(v) => setOpen(v.id)} rowLabel={(v) => `Open ${v.rtvNumber}`}
          empty={{ title: 'No vendor returns.', children: 'Stock dispositioned for return to its vendor waits here.' }} />
      </Section>
      <NewVendorReturnDialog open={creating} onClose={() => setCreating(false)}
        onDone={(v) => { notify(`Started ${v.rtvNumber}`); queryClient.invalidateQueries({ queryKey: ['vendor-returns'] }); setOpen(v.id); }} />
      <VendorReturnDialog v={current} onClose={() => setOpen(null)} onChanged={() => queryClient.invalidateQueries({ queryKey: ['vendor-returns'] })} />
    </Page>
  );
}
