import React, { useCallback, useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography, Select, MenuItem,
} from '@mui/material';
import { Allocation, HistoryEntry, Load, LoadLine, Pallet, Pick, StorageLocation } from './schema';
import { api, errorMessage } from './service';
import { ExtraPanel, ReceiptReportView, ReceivePanel } from './ReceiptParts';
import { LabelDialog } from './LabelParts';
import { formatShortDate, formatShortDateTime } from './helper';
import BarCode from './components/BarCode';

interface LoadDetailsModalProps {
  value: Load | undefined;
  show: boolean;
  onClose: () => void;
  /** Called after anything on the load changed, so the list can refresh. */
  onChanged?: () => void;
  setNotification: (message: string) => void;
}

const statusLabel = (status: string) => status.replace(/_/g, ' ').toLowerCase().replace(/^\w/, (c) => c.toUpperCase());

export function StatusChip({ status }: { status: string }) {
  const color = status === 'COMPLETED' ? 'success' : status === 'CANCELLED' ? 'default' : status === 'SCHEDULED' ? 'info' : 'warning';
  return <Chip size="small" color={color} label={statusLabel(status)} />;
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
export default function LoadDetailsModal({ value, show, onClose, onChanged, setNotification }: LoadDetailsModalProps) {
  const [load, setLoad] = useState<Load | undefined>(value);
  const [pallets, setPallets] = useState<Pallet[]>([]);
  const [lines, setLines] = useState<LoadLine[]>([]);
  const [picks, setPicks] = useState<Pick[]>([]);
  const [shortages, setShortages] = useState<Allocation['shortages']>([]);
  const [error, setError] = useState('');
  const [history, setHistory] = useState<HistoryEntry[] | null>(null);
  const [busy, setBusy] = useState(false);
  // Putaway in progress: the pallet, the suggested location and the scanned code.
  const [putaway, setPutaway] = useState<{ pallet: Pallet, suggestion?: StorageLocation, code: string } | null>(null);
  const [pickPallet, setPickPallet] = useState<Record<number, string>>({});
  // Serials of a serialized item, one per unit (design.md §16.8)
  const [pickSerials, setPickSerials] = useState<Record<number, string>>({});
  // Receiving a pallet, with counts if the quantity differs, or stock not on the ASN (design.md §19.2)
  const [receiving, setReceiving] = useState<Pallet | null>(null);
  const [extra, setExtra] = useState(false);
  // Labelling a pallet that arrived without a usable bar code (design.md §19.4)
  const [labelling, setLabelling] = useState<Pallet | null>(null);
  const [vendors, setVendors] = useState<{ id: number, name: string }[]>([]);

  const refresh = useCallback(async () => {
    if (!value) return;
    try {
      const [fresh, palletList] = await Promise.all([
        api<Load>('GET', `/api/loads/${value.id}`),
        api<Pallet[]>('GET', `/api/loads/${value.id}/pallets`),
      ]);
      setLoad(fresh);
      setPallets(palletList);
      if (fresh.type === 'SHIPPING') {
        const [lineList, pickList] = await Promise.all([
          api<LoadLine[]>('GET', `/api/loads/${value.id}/lines`),
          api<Pick[]>('GET', `/api/loads/${value.id}/picks`),
        ]);
        setLines(lineList);
        setPicks(pickList);
      }
    } catch (e) {
      setError(errorMessage(e));
    }
  }, [value]);

  useEffect(() => {
    if (show && value) {
      setLoad(value);
      setError('');
      setShortages([]);
      setPutaway(null);
      setReceiving(null);
      setExtra(false);
      setHistory(null);
      refresh();
      if (value.type === 'RECEIVING') {
        api<{ id: number, name: string }[]>('GET', '/api/companies?type=VENDOR').then((c) => setVendors(c ?? [])).catch(() => setVendors([]));
      }
    }
  }, [show, value, refresh]);

  /** Runs an action, shows its error if it fails, and refreshes the load. */
  const run = async (action: () => Promise<string | void>) => {
    setBusy(true);
    setError('');
    try {
      const message = await action();
      if (message) setNotification(message);
      await refresh();
      onChanged?.();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const moveTo = (status: string) =>
    run(async () => {
      await api('PUT', `/api/loads/${load!.id}/status`, { status });
      return `Load ${load!.id} is now ${statusLabel(status).toLowerCase()}`;
    });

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

  const cancelPick = (pick: Pick) =>
    run(async () => {
      await api('DELETE', `/api/loads/${load!.id}/picks/${pick.id}`);
      return `Cancelled the pick of ${pick.qty} × ${pick.sku}`;
    });

  if (!load) return null;
  const open = load.status !== 'COMPLETED' && load.status !== 'CANCELLED';

  return (
    <Dialog open={show} maxWidth="lg" fullWidth onClose={onClose}>
      <DialogTitle>
        <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
          <span>Load {String(load.id).padStart(6, '0')} · {load.type === 'SHIPPING' ? 'Shipping' : 'Receiving'}</span>
          <StatusChip status={load.status} />
        </Stack>
      </DialogTitle>
      <DialogContent dividers>
        <Stack direction="row" spacing={4} sx={{ mb: 2 }}>
          <Typography>Reference: <b>{load.referenceNumber || '–'}</b></Typography>
          <Typography>Dock: <b>{load.dockName ?? 'none'}</b></Typography>
          <Typography>Expected: <b>{formatShortDateTime(load.expectedDelivery)}</b></Typography>
          {load.actualDelivery && <Typography>Arrived: <b>{formatShortDateTime(load.actualDelivery)}</b></Typography>}
          {load.completedAt && <Typography>Completed: <b>{formatShortDateTime(load.completedAt)}</b></Typography>}
          {load.type === 'RECEIVING' && (open ? (
            <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
              <Typography>Vendor:</Typography>
              <Select size="small" variant="standard" value={load.vendorCompanyId ?? ''} displayEmpty disabled={busy}
                onChange={(e) => { const v = e.target.value as number | ''; setVendor(v === '' ? null : Number(v)); }} inputProps={{ 'aria-label': 'Vendor' }}>
                <MenuItem value="">None</MenuItem>
                {vendors.map((v) => <MenuItem key={v.id} value={v.id}>{v.name}</MenuItem>)}
              </Select>
            </Stack>
          ) : <Typography>Vendor: <b>{load.vendorName ?? 'none'}</b></Typography>)}
        </Stack>

        {load.nextStatuses?.length > 0 && (
          <Stack direction="row" spacing={1} sx={{ alignItems: 'center', mb: 2 }}>
            <Typography variant="body2" sx={{ mr: 1 }}>Move to:</Typography>
            {load.nextStatuses.map((status) => (
              <Button key={status} size="small" disabled={busy} variant={status === 'CANCELLED' ? 'outlined' : 'contained'}
                color={status === 'CANCELLED' ? 'error' : 'primary'} onClick={() => moveTo(status)}>
                {statusLabel(status)}
              </Button>
            ))}
          </Stack>
        )}

        {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}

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
            <Stack direction="row" sx={{ alignItems: 'center', mb: 1 }}>
              <Typography variant="h6" sx={{ flexGrow: 1 }}>Lines</Typography>
              {open && <Button variant="contained" disabled={busy} onClick={allocate}>Allocate stock (FEFO)</Button>}
            </Stack>
            <Table size="small" sx={{ mb: 2 }}>
              <TableHead><TableRow><TableCell>Order</TableCell><TableCell>SKU</TableCell><TableCell>Item</TableCell><TableCell>Qty</TableCell><TableCell>Allocated</TableCell><TableCell>Picked</TableCell></TableRow></TableHead>
              <TableBody>
                {lines.map((line) => (
                  <TableRow key={line.id}>
                    <TableCell>{line.orderNumber ?? '–'}</TableCell><TableCell>{line.sku}</TableCell><TableCell>{line.name}</TableCell><TableCell>{line.qty}</TableCell>
                    <TableCell>{line.allocated}</TableCell><TableCell>{line.picked}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
            {shortages.length > 0 && (
              <Alert severity="warning" sx={{ mb: 2 }}>
                Not enough stock: {shortages.map((s) => `${s.qty} × ${s.sku}`).join(', ')}
              </Alert>
            )}
            <Typography variant="h6">Pick list</Typography>
            <Table size="small" sx={{ mb: 2 }}>
              <TableHead>
                <TableRow>
                  <TableCell>SKU</TableCell><TableCell>Qty</TableCell><TableCell>Best by</TableCell><TableCell>From</TableCell>
                  <TableCell>Status</TableCell><TableCell>Task</TableCell><TableCell>Onto pallet</TableCell><TableCell />
                </TableRow>
              </TableHead>
              <TableBody>
                {picks.length === 0 && <TableRow><TableCell colSpan={8}>No picks yet: allocate stock to build the pick list.</TableCell></TableRow>}
                {picks.map((pick) => (
                  <TableRow key={pick.id} sx={{ opacity: pick.status === 'CANCELLED' ? 0.5 : 1 }}>
                    <TableCell>{pick.sku}</TableCell>
                    <TableCell>{pick.qty}</TableCell>
                    <TableCell>{formatShortDate(pick.itemBestByDate as Date)}</TableCell>
                    <TableCell>{pick.storageName ?? 'dock'} {pick.fromPalletScanCode ? `(${pick.fromPalletScanCode})` : ''}</TableCell>
                    <TableCell>{statusLabel(pick.status)}</TableCell>
                    <TableCell>{pick.taskStatus ? `${statusLabel(pick.taskStatus)}${pick.assignedToName ? ` (${pick.assignedToName})` : ''}` : '–'}</TableCell>
                    <TableCell>
                      {pick.status === 'PENDING' && open ? (
                        <>
                          <TextField size="small" placeholder="Scan pallet" value={pickPallet[pick.id] ?? ''}
                            onChange={(e) => setPickPallet({ ...pickPallet, [pick.id]: e.target.value })} />
                          <TextField size="small" placeholder="Serials, if tracked" value={pickSerials[pick.id] ?? ''}
                            onChange={(e) => setPickSerials({ ...pickSerials, [pick.id]: e.target.value })} />
                        </>
                      ) : pick.palletScanCode}
                    </TableCell>
                    <TableCell>
                      {pick.status === 'PENDING' && open && (
                        <Stack direction="row" spacing={1}>
                          <Button size="small" variant="contained" disabled={busy || !pickPallet[pick.id]} onClick={() => confirmPick(pick)}>Picked</Button>
                          <Button size="small" color="error" disabled={busy} onClick={() => cancelPick(pick)}>Cancel</Button>
                        </Stack>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </>
        )}

        <Stack direction="row" sx={{ alignItems: 'center' }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>Pallets</Typography>
          {load.type !== 'SHIPPING' && open && !extra && <Button size="small" disabled={busy} onClick={() => setExtra(true)}>Unexpected item</Button>}
        </Stack>
        <Table size="small">
          <TableHead>
            <TableRow><TableCell>Pallet</TableCell><TableCell>Lots</TableCell><TableCell>Status</TableCell><TableCell>Bar code</TableCell><TableCell /></TableRow>
          </TableHead>
          <TableBody>
            {pallets.length === 0 && <TableRow><TableCell colSpan={5}>No pallets yet.</TableCell></TableRow>}
            {pallets.map((pallet) => {
              const step = palletStep(pallet);
              return (
                <TableRow key={pallet.id}>
                  <TableCell>{pallet.scanCode}</TableCell>
                  <TableCell>{(pallet.lots ?? []).map((l) => `${l.itemQty} × ${l.sku}`).join(', ')}</TableCell>
                  <TableCell>{[...new Set((pallet.lots ?? []).map((l) => statusLabel(l.status)))].join(', ')}</TableCell>
                  <TableCell><BarCode uuid={pallet.scanCode} /></TableCell>
                  <TableCell>
                    {load.type !== 'SHIPPING' && (step === 'RECEIVE' || step === 'PUTAWAY') && (
                      <Button size="small" disabled={busy} onClick={() => setLabelling(pallet)}>Label</Button>
                    )}
                    {load.type !== 'SHIPPING' && open && step === 'RECEIVE' && (
                      <Button size="small" variant="contained" disabled={busy} onClick={() => { setPutaway(null); setReceiving(pallet); }}>Receive</Button>
                    )}
                    {load.type !== 'SHIPPING' && step === 'PUTAWAY' && (
                      <Button size="small" variant="contained" disabled={busy} onClick={() => startPutaway(pallet)}>Put away</Button>
                    )}
                  </TableCell>
                </TableRow>
              );
            })}
          </TableBody>
        </Table>

        {labelling && <LabelDialog loadId={load.id} pallet={labelling} onClose={() => setLabelling(null)} onLabelled={() => refresh()} />}

        <Stack direction="row" sx={{ alignItems: 'center', mt: 2 }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>History</Typography>
          {history == null && (
            <Button size="small" onClick={() => api<HistoryEntry[]>('GET', `/api/history/loads/${load.id}`).then(setHistory).catch((e) => setError(errorMessage(e)))}>
              Show changes
            </Button>
          )}
        </Stack>
        {history != null && (
          <Table size="small">
            <TableHead><TableRow><TableCell>When</TableCell><TableCell>Who</TableCell><TableCell>Change</TableCell><TableCell>Status</TableCell><TableCell>Details</TableCell></TableRow></TableHead>
            <TableBody>
              {history.map((h) => (
                <TableRow key={h.versionId}>
                  <TableCell>{h.versionAt ? formatShortDateTime(new Date(h.versionAt)) : ''}</TableCell>
                  <TableCell>{h.changedByName ?? (h.changedBy ? `User ${h.changedBy}` : 'System')}</TableCell>
                  <TableCell>{h.operation.toLowerCase()}</TableCell>
                  <TableCell>{h.status ? statusLabel(h.status) : ''}</TableCell>
                  <TableCell>{h.detail}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </DialogContent>
      <DialogActions>
        <Button onClick={() => window.open(`/reports?tab=manifest&loadId=${load.id}${load.type === 'SHIPPING' ? '&format=vics' : ''}`, '_blank')}>{load.type === 'SHIPPING' ? 'Print BOL' : 'Manifest'}</Button>
        {load.type === 'SHIPPING' && <Button onClick={() => window.open(`/reports?tab=packing&loadId=${load.id}`, '_blank')}>Packing lists</Button>}
        <Button variant="contained" onClick={onClose}>Close</Button>
      </DialogActions>
    </Dialog>
  );
}
