import React, { useCallback, useEffect, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Alert, Box, Button, MenuItem, Select, Stack, TextField, Typography } from '@mui/material';
import type { Allocation, HistoryEntry, Load, LoadLine, PalletDto as Pallet, Pick, StorageLocation } from './api-types';
import { api, errorMessage } from './service';
import { ExtraPanel, ReceiptReportView, ReceivePanel } from './ReceiptParts';
import { LabelDialog } from './LabelParts';
import BarCode from './components/BarCode';
import { useAuth } from './auth';
import {
  DataTable, DateTime, DetailDialog, ErrorAlert, FormDialog, KeyValueList, LocationPicker, Section, StatusChip, formatDay, humanize, humanizeTitle, useConfirm, useNotify,
  type Column,
} from './ui';

/** Puts a picked pick's stock back in a location (KI-67): off the outbound pallet, stored again. */
export function PutBackDialog({ pick, loadId, warehouseId, onClose }: { pick: Pick | null; loadId: number; warehouseId: number; onClose: (done: boolean) => void }) {
  const notify = useNotify();
  const [location, setLocation] = useState<{ id: number | null; scanCode: string; name: string }>({ id: null, scanCode: '', name: '' });
  useEffect(() => { if (pick) setLocation({ id: null, scanCode: '', name: '' }); }, [pick]);
  const save = async () => {
    await api('PUT', `/api/loads/${loadId}/picks/${pick!.id}/unpick`, { toStorageScanCode: location.scanCode });
    notify(`Put ${pick!.qty} × ${pick!.sku} back in ${location.name}`);
    onClose(true);
  };
  return (
    <FormDialog open={pick !== null} onClose={() => onClose(false)} title={pick ? `Put back ${pick.qty} × ${pick.sku}` : ''}
      submitLabel="Put back" onSubmit={save} closeOnSuccess={false} submitDisabled={!location.scanCode}>
      <Typography variant="body2">
        It comes off pallet {pick?.palletScanCode ?? 'the outbound pallet'} onto a new pallet in the location you choose, and is stored again.
        The order no longer counts it as picked, so it can be picked again or cancelled.
      </Typography>
      <LocationPicker warehouseId={warehouseId} value={location.id} required size="medium" fullWidth label="Back to"
        onChange={(id, s) => setLocation({ id, scanCode: s?.scanCode ?? '', name: s?.name ?? '' })} />
    </FormDialog>
  );
}

interface LoadDetailsModalProps {
  value: Load | undefined;
  show: boolean;
  onClose: () => void;
  /** Called after anything on the load changed, so the list can refresh. */
  onChanged?: () => void;
}



/** What the floor does next with an inbound pallet. */
function palletStep(pallet: Pallet): 'RECEIVE' | 'PUTAWAY' | 'STORED' | 'EMPTY' {
  const lots = pallet.lots ?? [];
  if (lots.length === 0) return 'EMPTY';
  if (lots.some((l) => l.status === 'INCOMING')) return 'RECEIVE';
  if (lots.every((l) => l.status === 'STORED')) return 'STORED';
  return 'PUTAWAY';
}

/**
 * A load's details and the work on it: moving it through its lifecycle, receiving and putting
 * away pallets (receiving loads), and allocating and confirming FEFO picks (shipping loads).
 */
export default function LoadDetailsModal({ value, show, onClose, onChanged }: LoadDetailsModalProps) {
  const notify = useNotify();
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const id = value?.id;
  const active = show && !!value;
  const loadQuery = useQuery({ queryKey: ['load', id], enabled: active, queryFn: () => api<Load>('GET', `/api/loads/${id}`) });
  const load: Load | undefined = loadQuery.data ?? value;
  const shippingLoad = active && load?.type === 'SHIPPING';
  const pallets = useQuery({ queryKey: ['load', id, 'pallets'], enabled: active, queryFn: () => api<Pallet[]>('GET', `/api/loads/${id}/pallets`) }).data ?? [];
  const linesQuery = useQuery({ queryKey: ['load', id, 'lines'], enabled: shippingLoad, queryFn: () => api<LoadLine[]>('GET', `/api/loads/${id}/lines`) });
  const picksQuery = useQuery({ queryKey: ['load', id, 'picks'], enabled: shippingLoad, queryFn: () => api<Pick[]>('GET', `/api/loads/${id}/picks`) });
  const lines = linesQuery.data ?? [];
  const picks = picksQuery.data ?? [];
  const [shortages, setShortages] = useState<Allocation['shortages']>([]);
  const [error, setError] = useState('');
  const [history, setHistory] = useState<HistoryEntry[] | null>(null);
  const [busy, setBusy] = useState(false);
  // Putaway in progress: the pallet, the suggested location and the scanned code.
  const [putaway, setPutaway] = useState<{ pallet: Pallet, suggestion?: StorageLocation, code: string } | null>(null);
  const [pickPallet, setPickPallet] = useState<Record<number, string>>({});
  // A picked pick being put back (KI-67)
  const [puttingBack, setPuttingBack] = useState<Pick | null>(null);
  const { can } = useAuth();
  // Serials of a serialized item, one per unit (design.md §16.8)
  const [pickSerials, setPickSerials] = useState<Record<number, string>>({});
  // Receiving a pallet, with counts if the quantity differs, or stock not on the ASN (design.md §19.2)
  const [receiving, setReceiving] = useState<Pallet | null>(null);
  const [extra, setExtra] = useState(false);
  // Labelling a pallet that arrived without a usable bar code (design.md §19.4)
  const [labelling, setLabelling] = useState<Pallet | null>(null);
  const vendors = useQuery({
    queryKey: ['companies', 'VENDOR'], enabled: active && value?.type === 'RECEIVING',
    queryFn: () => api<{ id: number, name: string }[]>('GET', '/api/companies?type=VENDOR'),
  }).data ?? [];

  /** Reloads the load and everything on it. */
  const refresh = useCallback(() => queryClient.invalidateQueries({ queryKey: ['load', id] }), [queryClient, id]);

  useEffect(() => {
    if (show && value) {
      setError('');
      setShortages([]);
      setPutaway(null);
      setReceiving(null);
      setExtra(false);
      setHistory(null);
      refresh();
    }
  }, [show, value, refresh]);

  /** Runs an action, shows its error if it fails, and refreshes the load. */
  const run = async (action: () => Promise<string | void>) => {
    setBusy(true);
    setError('');
    try {
      const message = await action();
      if (message) notify(message);
      await refresh();
      onChanged?.();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const moveTo = async (status: string) => {
    if (status === 'CANCELLED' && !(await confirm({
      title: `Cancel load ${load!.id}?`, confirmLabel: 'Cancel load', cancelLabel: 'Keep load',
      body: "Its open picks and tasks are cancelled and its dock is freed. This can't be undone.",
    }))) return;
    return run(async () => {
      await api('PUT', `/api/loads/${load!.id}/status`, { status });
      return `Load ${load!.id} is now ${humanize(status)}`;
    });
  };

  /** After a receipt or an extra: show what happened and refresh. */
  const received = (message: string) =>
    run(async () => {
      setReceiving(null);
      setExtra(false);
      return message;
    });

  const setVendor = (vendorCompanyId: number | null) =>
    run(async () => {
      await api('PUT', `/api/loads/${load!.id}/vendor`, { vendorCompanyId });
      return vendorCompanyId ? 'Vendor set' : 'Vendor cleared';
    });

  const startPutaway = async (pallet: Pallet) => {
    setError('');
    try {
      const suggestion = await api<StorageLocation>('GET', `/api/pallets/${pallet.id}/putaway`);
      setPutaway({ pallet, suggestion, code: suggestion.scanCode });
    } catch (e) {
      // No location fits: let the user scan one anyway, and show why.
      setPutaway({ pallet, code: '' });
      setError(errorMessage(e));
    }
  };

  const confirmPutaway = () =>
    run(async () => {
      const result = await api<{ storage: StorageLocation }>('PUT', `/api/pallets/${putaway!.pallet.id}/putaway`, { storageScanCode: putaway!.code });
      setPutaway(null);
      return `Pallet ${putaway!.pallet.scanCode} stored in ${result.storage.name}`;
    });

  const allocate = () =>
    run(async () => {
      const allocation = await api<Allocation>('POST', `/api/loads/${load!.id}/picks`);
      setShortages(allocation.shortages);
      return `Allocated ${allocation.picks.length} picks`;
    });

  const confirmPick = (pick: Pick) =>
    run(async () => {
      const serials = (pickSerials[pick.id] ?? '').split(/[\s,]+/).filter(Boolean);
      await api('PUT', `/api/loads/${load!.id}/picks/${pick.id}`, { palletScanCode: pickPallet[pick.id] ?? '', serials });
      return `Picked ${pick.qty} × ${pick.sku}`;
    });

  const cancelPick = async (pick: Pick) => {
    if (!(await confirm({ title: `Cancel the pick of ${pick.qty} × ${pick.sku}?`, confirmLabel: 'Cancel pick', cancelLabel: 'Keep pick',
      body: 'The stock is no longer held for this load. Allocate again to pick it.' }))) return;
    return run(async () => {
      await api('DELETE', `/api/loads/${load!.id}/picks/${pick.id}`);
      return `Cancelled the pick of ${pick.qty} × ${pick.sku}`;
    });
  };

  if (!load) return null;
  const open = load.status !== 'COMPLETED' && load.status !== 'CANCELLED';
  const pickColumns: Column<Pick>[] = [
    { id: 'sku', header: 'SKU' },
    { id: 'qty', header: 'Qty', numeric: true },
    { id: 'bestBy', header: 'Best by', cell: (p) => formatDay(p.itemBestByDate as unknown as string) },
    { id: 'from', header: 'From', cell: (p) => `${p.storageName ?? 'dock'}${p.fromPalletScanCode ? ` (${p.fromPalletScanCode})` : ''}` },
    { id: 'status', header: 'Status', cell: (p) => <StatusChip status={p.status} /> },
    { id: 'task', header: 'Task', cell: (p) => (p.taskStatus ? `${humanizeTitle(p.taskStatus)}${p.assignedToName ? ` (${p.assignedToName})` : ''}` : '—') },
    { id: 'onto', header: 'Onto pallet', cell: (p) => (p.status === 'PENDING' && open ? (
      <Stack spacing={0.5}>
        <TextField size="small" placeholder="Scan pallet" value={pickPallet[p.id] ?? ''} slotProps={{ htmlInput: { 'aria-label': `Pallet for the pick of ${p.sku}` } }}
          onChange={(e) => setPickPallet({ ...pickPallet, [p.id]: e.target.value })} />
        <TextField size="small" placeholder="Serials, if tracked" value={pickSerials[p.id] ?? ''} slotProps={{ htmlInput: { 'aria-label': `Serials for the pick of ${p.sku}` } }}
          onChange={(e) => setPickSerials({ ...pickSerials, [p.id]: e.target.value })} />
      </Stack>
    ) : p.palletScanCode) },
  ];

  return (
    <DetailDialog open={show} onClose={onClose}
      title={`Load ${String(load.id).padStart(6, '0')} · ${load.type === 'SHIPPING' ? 'Shipping' : 'Receiving'}`}
      status={<StatusChip status={load.status} kind="load" />}
      actions={(
        <>
          <Button onClick={() => window.open(`/reports?tab=manifest&loadId=${load.id}${load.type === 'SHIPPING' ? '&format=vics' : ''}`, '_blank')}>{load.type === 'SHIPPING' ? 'Print BOL' : 'Manifest'}</Button>
          {load.type === 'SHIPPING' && <Button onClick={() => window.open(`/reports?tab=packing&loadId=${load.id}`, '_blank')}>Packing lists</Button>}
        </>
      )}>
        <Box sx={{ mb: 2 }}>
          <KeyValueList columns={3} items={[
            { label: 'Reference', value: load.referenceNumber },
            { label: 'Dock', value: load.dockName ?? 'none' },
            { label: 'Expected', value: <DateTime value={load.expectedDelivery as unknown as string} warehouseId={load.warehouseId} /> },
            { label: 'Arrived', value: load.actualDelivery ? <DateTime value={load.actualDelivery as unknown as string} warehouseId={load.warehouseId} /> : null },
            { label: 'Completed', value: load.completedAt ? <DateTime value={load.completedAt as unknown as string} warehouseId={load.warehouseId} /> : null },
            ...(load.type === 'RECEIVING' ? [{ label: 'Vendor', value: open ? (
              <Select size="small" variant="standard" value={load.vendorCompanyId ?? ''} displayEmpty disabled={busy}
                onChange={(e) => { const v = e.target.value as number | ''; setVendor(v === '' ? null : Number(v)); }} inputProps={{ 'aria-label': 'Vendor' }}>
                <MenuItem value="">None</MenuItem>
                {vendors.map((v) => <MenuItem key={v.id} value={v.id}>{v.name}</MenuItem>)}
              </Select>
            ) : (load.vendorName ?? 'none') }] : []),
          ]} />
        </Box>

        {(load.nextStatuses ?? []).length > 0 && (
          <Stack direction="row" spacing={1} sx={{ alignItems: 'center', mb: 2 }}>
            <Typography variant="body2" sx={{ mr: 1 }}>Move to:</Typography>
            {(load.nextStatuses ?? []).map((status) => (
              <Button key={status} size="small" disabled={busy} variant={status === 'CANCELLED' ? 'outlined' : 'contained'}
                color={status === 'CANCELLED' ? 'error' : 'primary'} onClick={() => moveTo(status)}>
                {humanizeTitle(status)}
              </Button>
            ))}
          </Stack>
        )}

        <ErrorAlert error={error || loadQuery.error || null} onClose={() => setError('')} sx={{ mb: 2 }} />

        {receiving && (
          <ReceivePanel key={receiving.id} load={load} pallet={receiving} onDone={received} onCancel={() => setReceiving(null)} />
        )}
        {extra && <ExtraPanel load={load} onDone={received} onCancel={() => setExtra(false)} />}

        {load.type === 'RECEIVING' && load.status === 'COMPLETED' && <ReceiptReportView loadId={load.id} onChanged={onChanged} />}

        {putaway && (
          <Box sx={{ p: 2, mb: 2, border: 1, borderColor: 'divider', borderRadius: 1 }}>
            <Typography variant="subtitle1">Put away pallet {putaway.pallet.scanCode}</Typography>
            {putaway.suggestion && (
              <Typography variant="body2" sx={{ mb: 1 }}>
                Suggested: <b>{putaway.suggestion.name}</b> ({putaway.suggestion.scanCode}
                {putaway.suggestion.storageRegion ? `, ${putaway.suggestion.storageRegion}` : ''}
                {putaway.suggestion.temperature != null ? `, ${putaway.suggestion.temperature}°` : ''}),
                {' '}{putaway.suggestion.occupied} of {putaway.suggestion.capacity} pallets used
              </Typography>
            )}
            <Stack direction="row" spacing={1}>
              <TextField size="small" label="Scan storage location" value={putaway.code} autoFocus
                onChange={(e) => setPutaway({ ...putaway, code: e.target.value })}
                onKeyDown={(e) => { if (e.key === 'Enter' && putaway.code) confirmPutaway(); }} />
              <Button variant="contained" disabled={busy || !putaway.code} onClick={confirmPutaway}>Confirm</Button>
              <Button onClick={() => setPutaway(null)}>Cancel</Button>
            </Stack>
          </Box>
        )}

        {load.type === 'SHIPPING' && (
          <>
            <Section plain title="Lines" actions={open && <Button variant="contained" disabled={busy} onClick={allocate}>Allocate stock (FEFO)</Button>}>
              <DataTable label="Load lines" rowKey={(l) => l.id} rows={lines} empty="No lines: add orders to the load."
                columns={[
                  { id: 'orderNumber', header: 'Order', cell: (l) => l.orderNumber ?? '—' },
                  { id: 'sku', header: 'SKU' },
                  { id: 'name', header: 'Item' },
                  { id: 'qty', header: 'Qty', numeric: true },
                  { id: 'allocated', header: 'Allocated', numeric: true },
                  { id: 'picked', header: 'Picked', numeric: true },
                ]} />
            </Section>
            {shortages.length > 0 && (
              <Alert severity="warning" sx={{ mb: 2 }}>
                Not enough stock: {shortages.map((s) => `${s.qty} × ${s.sku}`).join(', ')}
              </Alert>
            )}
            <Box sx={{ my: 2 }}>
            <Section plain title="Pick list">
              <DataTable label="Pick list" rowKey={(p) => p.id} rows={picks} empty="No picks yet: allocate stock to build the pick list."
                columns={pickColumns}
                actions={load.status !== 'COMPLETED' ? (pick) => (open && pick.status === 'PENDING' ? (
                  <Stack direction="row" spacing={1}>
                    <Button size="small" variant="contained" disabled={busy || !pickPallet[pick.id]} onClick={() => confirmPick(pick)}>Picked</Button>
                    <Button size="small" color="error" disabled={busy} onClick={() => cancelPick(pick)}>Cancel</Button>
                  </Stack>
                ) : pick.status === 'PICKED' && can('MANAGE_OPERATIONS') ? (
                  <Button size="small" disabled={busy} onClick={() => setPuttingBack(pick)}>Put back</Button>
                ) : null) : undefined} />
              <PutBackDialog pick={puttingBack} loadId={load.id!} warehouseId={load.warehouseId ?? 0}
                onClose={(done) => { setPuttingBack(null); if (done) { refresh(); onChanged?.(); } }} />
            </Section>
            </Box>
          </>
        )}

        <Section plain title="Pallets" actions={load.type !== 'SHIPPING' && open && !extra && <Button size="small" disabled={busy} onClick={() => setExtra(true)}>Unexpected item</Button>}>
          <DataTable label="Pallets" rowKey={(p) => p.id ?? p.scanCode} rows={pallets} empty="No pallets yet."
            columns={[
              { id: 'scanCode', header: 'Pallet' },
              { id: 'lots', header: 'Lots', cell: (p) => (p.lots ?? []).map((l) => `${l.itemQty} × ${l.sku}`).join(', ') },
              { id: 'status', header: 'Status', cell: (p) => [...new Set((p.lots ?? []).map((l) => humanize(l.status)))].join(', ') },
              { id: 'barcode', header: 'Bar code', cell: (p) => <BarCode uuid={p.scanCode} /> },
            ]}
            actions={load.type !== 'SHIPPING' ? (pallet) => {
              const step = palletStep(pallet);
              return (
                <>
                  {(step === 'RECEIVE' || step === 'PUTAWAY') && <Button size="small" disabled={busy} onClick={() => setLabelling(pallet)}>Label</Button>}
                  {open && step === 'RECEIVE' && <Button size="small" variant="contained" disabled={busy} onClick={() => { setPutaway(null); setReceiving(pallet); }}>Receive</Button>}
                  {step === 'PUTAWAY' && <Button size="small" variant="contained" disabled={busy} onClick={() => startPutaway(pallet)}>Put away</Button>}
                </>
              );
            } : undefined} />
        </Section>

        {labelling && <LabelDialog loadId={load.id} pallet={{ id: labelling.id!, scanCode: labelling.scanCode }} onClose={() => setLabelling(null)} onLabelled={() => refresh()} />}

        <Box sx={{ mt: 2 }}>
        <Section plain title="History" actions={history == null && (
          <Button size="small" onClick={() => api<HistoryEntry[]>('GET', `/api/history/loads/${load.id}`).then(setHistory).catch((e) => setError(errorMessage(e)))}>
            Show changes
          </Button>
        )}>
          {history != null && (
            <DataTable label="Load history" rowKey={(h) => h.versionId} rows={history} empty="No changes recorded."
              columns={[
                { id: 'versionAt', header: 'When', cell: (h) => <DateTime value={h.versionAt} warehouseId={h.warehouseId} /> },
                { id: 'who', header: 'Who', cell: (h) => h.changedByName ?? (h.changedBy ? `User ${h.changedBy}` : 'System') },
                { id: 'operation', header: 'Change', cell: (h) => humanize(h.operation) },
                { id: 'status', header: 'Status', cell: (h) => (h.status ? <StatusChip status={h.status} kind="load" /> : '') },
                { id: 'detail', header: 'Details', cell: (h) => h.detail ?? '' },
              ]} />
          )}
        </Section>
        </Box>
    </DetailDialog>
  );
}
