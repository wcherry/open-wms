import React, { useEffect, useState } from 'react';
import { useWarehouses } from './queries';
import { Button, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { CycleCount, CycleCountLine, Storage, Warehouse } from './api-types';

/** A count with its lines (the server flattens the count into the object). */
type CycleCountDetail = CycleCount & { lines: CycleCountLine[] };
import { api } from './service';
import Page from './components/Page';
import { UnitSelect } from './ItemUnits';
import { localeSettings } from './locale';
import { localToday } from './zonedTime';
import {
  DataTable, DateField, DateTime, DetailDialog, ErrorAlert, FormDialog, Loading, PageHeader, SearchField, Section, SelectField, StatusChip,
  WarehouseSelect, formatDay, useConfirm, useNotify, type Column, type RowKey,
} from './ui';

const STATUSES = ['PENDING', 'COUNTED', 'CANCELLED'] as const;
const today = () => localToday(localeSettings().timeZone);

function CountStatus({ count }: { count: CycleCount }) {
  if (count.status === 'COUNTED') {
    return <StatusChip status="COUNTED" kind="count" tone={count.variances ? 'warning' : 'success'} label={count.variances ? `${count.variances} variances` : 'matched'} />;
  }
  return <StatusChip status={count.status} kind="count" />;
}

/** Picks locations of a warehouse to count, and the day. */
function ScheduleDialog({ show, onClose }: { show: boolean, onClose: (changed: boolean) => void }) {
  const notify = useNotify();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [chosen, setChosen] = useState<Set<RowKey>>(new Set());
  const [day, setDay] = useState<string | null>(today);
  const [search, setSearch] = useState('');
  const locations = useQuery({
    queryKey: ['storage', warehouseId],
    enabled: show && !!warehouseId,
    queryFn: () => api<Storage[]>('GET', `/api/warehouses/${warehouseId}/storage`),
  });
  useEffect(() => { if (show) { setChosen(new Set()); setSearch(''); setDay(today()); } }, [show]);
  const q = search.trim().toLowerCase();
  const shown = locations.data?.filter((l) => !q || `${l.name} ${l.scanCode}`.toLowerCase().includes(q));

  const save = async () => {
    const result = await api<{ created: number[], skipped: number[] }>('POST', '/api/cycle-counts', { warehouseId, storageIds: [...chosen], scheduledFor: day });
    notify(`Scheduled ${result.created.length} counts${result.skipped.length ? `; ${result.skipped.length} locations already had one` : ''}`);
    onClose(true);
  };

  return (
    <FormDialog open={show} onClose={() => onClose(false)} title="Schedule cycle counts" submitLabel={`Schedule ${chosen.size || ''} counts`.replace('  ', ' ')}
      onSubmit={save} submitDisabled={chosen.size === 0 || !day} closeOnSuccess={false}>
      <Stack direction="row" spacing={2}>
        <WarehouseSelect value={warehouseId} onChange={(id) => { setWarehouseId(id); setChosen(new Set()); }} pickFirst required size="medium" fullWidth />
        <DateField label="Count on" value={day} onChange={setDay} min={today()} required size="medium" />
      </Stack>
      <SearchField value={search} onChange={setSearch} label="Find a location" />
      <DataTable label="Locations to count" rows={shown} rowKey={(l) => l.id!} loading={!!warehouseId && locations.isPending} error={locations.error}
        rowLabel={(l) => l.name ?? l.scanCode ?? ''} maxHeight={320} empty="No locations match."
        selection={{ selected: chosen, onChange: setChosen }}
        columns={[
          { id: 'name', header: 'Location', sortable: true },
          { id: 'scanCode', header: 'Scan code' },
          { id: 'storageRegion', header: 'Region', cell: (l) => l.storageRegion ?? '' },
        ]} />
    </FormDialog>
  );
}

/** Enters the counted quantities for a pending count, or shows a finished one. */
function CountDialog({ countId, onClose }: { countId: number | null, onClose: (changed: boolean) => void, }) {
  const notify = useNotify();
  const confirm = useConfirm();
  const [counted, setCounted] = useState<Record<number, string>>({});
  const [units, setUnits] = useState<Record<number, string>>({});
  const [notes, setNotes] = useState('');
  const [serials, setSerials] = useState<Record<number, string>>({});
  const [error, setError] = useState<unknown>(null);
  const detail = useQuery({
    queryKey: ['cycle-count', countId],
    enabled: !!countId,
    queryFn: () => api<CycleCountDetail>('GET', `/api/cycle-counts/${countId}`),
  });

  useEffect(() => { setCounted({}); setUnits({}); setSerials({}); setNotes(''); setError(null); }, [countId]);

  if (!countId) return null;
  const d = detail.data;
  const pending = d?.status === 'PENDING';
  const complete = !!d && d.lines.every((l) => /^\d+$/.test(counted[l.lotId] ?? ''));

  const submit = async () => {
    if (!d) return;
    const result = await api<CycleCountDetail>('PUT', `/api/cycle-counts/${d.id}`, {
      lines: d.lines.map((l) => {
        const found = (serials[l.lotId] ?? '').split(/[\s,]+/).filter(Boolean);
        return { lotId: l.lotId, countedQty: Number(counted[l.lotId]), uom: units[l.lotId] || undefined, serials: found.length ? found : undefined };
      }),
      notes: notes.trim() || undefined,
    });
    notify(result.variances ? `Counted; ${result.variances} variances raised as an exception` : 'Counted; everything matched');
    onClose(true);
  };

  const cancel = async () => {
    if (!(await confirm({ title: `Cancel the count of ${d?.storageName ?? 'this location'}?`, confirmLabel: 'Cancel count', cancelLabel: 'Keep count',
      body: 'Nothing is recorded; schedule it again to count it later.' }))) return;
    try {
      await api('DELETE', `/api/cycle-counts/${countId}`);
      notify('Count cancelled');
      onClose(true);
    } catch (e) {
      setError(e);
    }
  };

  type Line = CycleCountDetail['lines'][number];
  const columns: Column<Line>[] = [
    { id: 'palletScanCode', header: 'Pallet', cell: (l) => l.palletScanCode ?? '—' },
    { id: 'sku', header: 'SKU' },
    { id: 'name', header: 'Item' },
    { id: 'expectedQty', header: 'Expected', numeric: true, cell: (l) => (pending ? '—' : l.expectedQty) },
    { id: 'countedQty', header: 'Counted', cell: (l) => (pending ? (
      <Stack direction="row" spacing={1}>
        <TextField size="small" sx={{ width: 100 }} slotProps={{ htmlInput: { inputMode: 'numeric', 'aria-label': `Counted for lot ${l.lotId}` } }}
          value={counted[l.lotId] ?? ''} onChange={(e) => setCounted({ ...counted, [l.lotId]: e.target.value.replace(/\D/g, '') })} />
        <UnitSelect sku={l.sku} value={units[l.lotId] ?? ''} onChange={(code) => setUnits({ ...units, [l.lotId]: code })} />
      </Stack>
    ) : (
      <Typography component="span" sx={{ fontWeight: l.countedQty != null && l.countedQty !== l.expectedQty ? 700 : 400 }}>{l.countedQty ?? '—'}</Typography>
    )) },
    // Only when something here is tracked from receipt: what was found says which units are gone.
    ...(d?.lines.some((l) => l.serialTracking === 'FULL') ? [{ id: 'serials', header: 'Serials found', cell: (l: Line) => (
      l.serialTracking !== 'FULL' ? '' : !pending ? l.serials.join(', ') : (
        <TextField size="small" multiline maxRows={4} placeholder="Needed if the count is off" value={serials[l.lotId] ?? ''}
          slotProps={{ htmlInput: { 'aria-label': `Serials found in lot ${l.lotId}` } }} onChange={(e) => setSerials({ ...serials, [l.lotId]: e.target.value })} />
      )) }] : []),
  ];

  const body = (
    <>
      {detail.isPending && <Loading label="Loading the count" />}
      <ErrorAlert error={error ?? detail.error} onRetry={detail.error ? () => detail.refetch() : undefined} sx={{ mb: 2 }} />
      {d && (
        <Stack spacing={2}>
          <Typography variant="body2" color="text.secondary">
            Scheduled for {formatDay(d.scheduledFor)}
            {d.countedByName ? ` · counted by ${d.countedByName}` : ''}
            {d.countedAt ? <> on <DateTime value={d.countedAt as unknown as string} warehouseId={d.warehouseId} /></> : ''}
            {pending ? ' · count what is on the shelf; the expected quantities show once the count is submitted' : ''}
          </Typography>
          <DataTable label="Lots in the location" columns={columns} rows={d.lines} rowKey={(l) => l.lotId}
            rowTone={(l) => (!pending && l.countedQty != null && l.countedQty !== l.expectedQty ? 'warning' : undefined)}
            empty="No stock is recorded here; submit an empty count to confirm." />
          {pending ? <TextField fullWidth size="small" label="Notes" value={notes} onChange={(e) => setNotes(e.target.value)} />
            : d.notes && <Typography>Notes: {d.notes}</Typography>}
        </Stack>
      )}
    </>
  );
  const title = <>Count {d?.storageName ?? ''} {d && <CountStatus count={d} />}</>;

  return pending ? (
    <FormDialog open onClose={() => onClose(false)} maxWidth="md" title={title} submitLabel="Submit count" onSubmit={submit} submitDisabled={!complete}
      closeOnSuccess={false} destructive={<Button color="error" onClick={cancel}>Cancel count</Button>}>
      {body}
    </FormDialog>
  ) : (
    <DetailDialog open onClose={() => onClose(false)} maxWidth="md" title={`Count ${d?.storageName ?? ''}`} status={d && <CountStatus count={d} />}>
      {body}
    </DetailDialog>
  );
}

/** Cycle counts: scheduled per location; variances become exceptions (design.md §14.6). */
export default function CycleCountsPage() {
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [status, setStatus] = useState<string | null>('PENDING');
  const [scheduling, setScheduling] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const warehouses = useWarehouses();
  const counts = useQuery({
    queryKey: ['cycle-counts', warehouseId, status],
    queryFn: () => api<CycleCount[]>('GET', `/api/cycle-counts?warehouseId=${warehouseId ?? 0}${status ? `&status=${status}` : ''}`),
  });
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['cycle-counts'] });

  const now = today();
  const warehouseName = (id: number) => warehouses.data?.find((w) => w.id === id)?.name ?? `Warehouse ${id}`;
  const columns: Column<CycleCount>[] = [
    { id: 'storageName', header: 'Location', sortable: true, cell: (c) => <>{c.storageName} <Typography component="span" variant="caption" color="text.secondary">{c.storageScanCode}</Typography></> },
    { id: 'warehouse', header: 'Warehouse', cell: (c) => warehouseName(c.warehouseId) },
    { id: 'scheduledFor', header: 'Scheduled', sortable: true, cell: (c) => formatDay(c.scheduledFor) },
    { id: 'status', header: 'Status', cell: (c) => <CountStatus count={c} /> },
    { id: 'countedByName', header: 'Counted by', cell: (c) => c.countedByName ?? '—' },
  ];

  return (
    <Page>
      <PageHeader title="Cycle counts"
        subtitle={<>Locations holding stock are scheduled automatically every <i>cycle_count_interval_days</i> (a setting; 0 turns it off).</>}
        actions={<Button variant="contained" onClick={() => setScheduling(true)}>Schedule counts</Button>}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <SelectField label="Status" value={status} onChange={setStatus} options={STATUSES} none="Any status" minWidth={140} />
      </PageHeader>
      <Section>
        <DataTable label="Cycle counts" columns={columns} rows={counts.data} rowKey={(c) => c.id} loading={counts.isPending} error={counts.error}
          onRetry={() => counts.refetch()} onRowClick={(c) => setOpen(c.id)} rowLabel={(c) => `count of ${c.storageName}`}
          rowTone={(c) => (c.status === 'PENDING' && c.scheduledFor <= now ? 'warning' : undefined)} pageSize={50}
          empty={{ title: 'No counts.', children: 'Schedule counts for the locations to check.' }} />
      </Section>
      <ScheduleDialog show={scheduling} onClose={(changed) => { setScheduling(false); if (changed) refresh(); }} />
      <CountDialog countId={open} onClose={(changed) => { setOpen(null); if (changed) { refresh(); queryClient.removeQueries({ queryKey: ['cycle-count'] }); } }} />
    </Page>
  );
}
