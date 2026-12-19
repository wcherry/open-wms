import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Checkbox, Chip, FormControl, FormControlLabel, InputLabel, MenuItem, Select, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { alpha, type Theme } from '@mui/material/styles';
import PrintIcon from '@mui/icons-material/Print';
import DownloadIcon from '@mui/icons-material/Download';
import type { ExtraResult, LotCountDto, ReceiptReport, VendorAccuracy } from './api-types';
import { Load, Pallet, Warehouse } from './schema';
import { api, errorMessage } from './service';
import { formatShortDateTime } from './helper';
import { download } from './ReportsPage';

/** One lot's count while it is being typed: strings, so a field can be empty. */
export type CountRow = { lotId: number, sku: string, expected: number, received: string, damaged: string, reason: string, note: string };

/** The rows for a pallet's incoming lots, each starting at what was expected. */
export function countRows(pallet: Pallet): CountRow[] {
  return (pallet.lots ?? [])
    .filter((l) => l.status === 'INCOMING')
    .map((l) => ({ lotId: l.id, sku: l.sku, expected: l.itemQty, received: String(l.itemQty), damaged: '0', reason: '', note: '' }));
}

/** The counts to send: every lot, as numbers; an empty field is 0. */
export function countsToSend(rows: CountRow[]): LotCountDto[] {
  return rows.map((r) => ({
    lotId: r.lotId,
    qtyReceived: Number(r.received || 0),
    qtyDamaged: Number(r.damaged || 0),
    damageReason: r.reason.trim() || null,
    note: r.note.trim() || null,
  }));
}

/** What is wrong with the counts before they are sent, if anything. */
export function countProblem(rows: CountRow[]): string | null {
  for (const r of rows) {
    const received = Number(r.received || 0);
    const damaged = Number(r.damaged || 0);
    if (!Number.isInteger(received) || !Number.isInteger(damaged) || received < 0 || damaged < 0) return `${r.sku}: counts are whole numbers, 0 or more`;
    if (damaged > 0 && !r.reason.trim()) return `${r.sku}: say why ${damaged} are damaged`;
  }
  return null;
}

/**
 * Receiving a pallet (design.md §19.2): as expected, or with "Quantity differs" ticked, the good
 * and damaged units counted per lot. A photo of the pallet can go with it.
 */
export function ReceivePanel({ load, pallet, onDone, onCancel }: {
  load: Load, pallet: Pallet, onDone: (message: string) => void, onCancel: () => void,
}) {
  const [differs, setDiffers] = useState(false);
  const [rows, setRows] = useState<CountRow[]>(() => countRows(pallet));
  const [photo, setPhoto] = useState<File | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const set = (i: number, patch: Partial<CountRow>) => setRows(rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));

  const confirm = async () => {
    const problem = differs ? countProblem(rows) : null;
    if (problem) {
      setError(problem);
      return;
    }
    setBusy(true);
    setError('');
    try {
      const result = await api<{ message: string }>('PUT', `/api/loads/${load.id}/receive/${pallet.id}`, differs ? { lots: countsToSend(rows) } : undefined);
      if (photo) await api('PUT', `/api/loads/${load.id}/receive/${pallet.id}/photo`, photo);
      onDone(`Pallet ${pallet.scanCode}: ${result.message.toLowerCase()}${photo ? ', with a photo' : ''}`);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Box sx={{ p: 2, mb: 2, border: 1, borderColor: 'divider', borderRadius: 1 }}>
      <Typography variant="subtitle1">Receive pallet {pallet.scanCode}</Typography>
      {error && <Alert severity="error" sx={{ my: 1 }} onClose={() => setError('')}>{error}</Alert>}
      <FormControlLabel control={<Checkbox checked={differs} onChange={(e) => setDiffers(e.target.checked)} />} label="Quantity differs" />
      {differs ? (
        <Table size="small" sx={{ mb: 1 }}>
          <TableHead>
            <TableRow><TableCell>SKU</TableCell><TableCell>Expected</TableCell><TableCell>Received (good)</TableCell><TableCell>Damaged</TableCell><TableCell>Damage reason</TableCell><TableCell>Note</TableCell></TableRow>
          </TableHead>
          <TableBody>
            {rows.map((r, i) => (
              <TableRow key={r.lotId}>
                <TableCell>{r.sku}</TableCell>
                <TableCell>{r.expected}</TableCell>
                <TableCell><TextField size="small" type="number" value={r.received} onChange={(e) => set(i, { received: e.target.value })} slotProps={{ htmlInput: { min: 0, 'aria-label': `Received ${r.sku}` } }} sx={{ width: 100 }} /></TableCell>
                <TableCell><TextField size="small" type="number" value={r.damaged} onChange={(e) => set(i, { damaged: e.target.value })} slotProps={{ htmlInput: { min: 0, 'aria-label': `Damaged ${r.sku}` } }} sx={{ width: 90 }} /></TableCell>
                <TableCell><TextField size="small" value={r.reason} disabled={Number(r.damaged || 0) === 0} placeholder="e.g. Crushed" onChange={(e) => set(i, { reason: e.target.value })} slotProps={{ htmlInput: { maxLength: 64, 'aria-label': `Damage reason ${r.sku}` } }} /></TableCell>
                <TableCell><TextField size="small" value={r.note} onChange={(e) => set(i, { note: e.target.value })} slotProps={{ htmlInput: { maxLength: 512, 'aria-label': `Note ${r.sku}` } }} /></TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      ) : (
        <Typography variant="body2" sx={{ mb: 1 }}>{rows.map((r) => `${r.expected} × ${r.sku}`).join(', ')} received as expected.</Typography>
      )}
      <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
        <Button component="label" size="small">
          {photo ? `Photo: ${photo.name}` : 'Add a photo'}
          <input hidden type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => setPhoto(e.target.files?.[0] ?? null)} />
        </Button>
        <Box sx={{ flexGrow: 1 }} />
        <Button onClick={onCancel}>Cancel</Button>
        <Button variant="contained" disabled={busy} onClick={confirm}>Receive</Button>
      </Stack>
    </Box>
  );
}

/** Stock that arrived but wasn't on the ASN: received onto a new pallet. */
export function ExtraPanel({ load, onDone, onCancel }: { load: Load, onDone: (message: string) => void, onCancel: () => void }) {
  const [sku, setSku] = useState('');
  const [qty, setQty] = useState('');
  const [lotCode, setLotCode] = useState('');
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const confirm = async () => {
    setBusy(true);
    setError('');
    try {
      const r = await api<ExtraResult>('POST', `/api/loads/${load.id}/extras`, { sku: sku.trim(), qty: Number(qty), lotCode: lotCode.trim() || null, note: note.trim() || null });
      onDone(`${qty} × ${sku.trim()} received onto pallet ${r.palletScanCode}`);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Box sx={{ p: 2, mb: 2, border: 1, borderColor: 'divider', borderRadius: 1 }}>
      <Typography variant="subtitle1">Unexpected item (not on the ASN)</Typography>
      {error && <Alert severity="error" sx={{ my: 1 }} onClose={() => setError('')}>{error}</Alert>}
      <Stack direction="row" spacing={1} sx={{ my: 1 }}>
        <TextField size="small" label="SKU" value={sku} onChange={(e) => setSku(e.target.value)} />
        <TextField size="small" label="Quantity" type="number" value={qty} onChange={(e) => setQty(e.target.value)} slotProps={{ htmlInput: { min: 1 } }} sx={{ width: 110 }} />
        <TextField size="small" label="Lot code" value={lotCode} onChange={(e) => setLotCode(e.target.value)} />
        <TextField size="small" label="Note" value={note} onChange={(e) => setNote(e.target.value)} sx={{ flexGrow: 1 }} />
      </Stack>
      <Stack direction="row" spacing={1} sx={{ justifyContent: 'flex-end' }}>
        <Button onClick={onCancel}>Cancel</Button>
        <Button variant="contained" disabled={busy || !sku.trim() || !(Number(qty) > 0)} onClick={confirm}>Receive</Button>
      </Stack>
    </Box>
  );
}

/** A row that isn't as expected: a light tint that keeps the text readable in light and dark mode. */
const differs = { bgcolor: (theme: Theme) => alpha(theme.palette.warning.main, 0.16) };

const emailLabel: Record<string, string> = { NONE: 'Not emailed', PENDING: 'Email queued', SENT: 'Emailed', FAILED: 'Email failed', SKIPPED: 'Not emailed' };

/** A completed receiving load's receipt report, with Print, CSV, Send and Acknowledge. */
export function ReceiptReportView({ loadId, onChanged }: { loadId: number, onChanged?: () => void }) {
  const [report, setReport] = useState<ReceiptReport | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api<ReceiptReport>('GET', `/api/loads/${loadId}/receipt-report`).then(setReport).catch((e) => setError(errorMessage(e)));
  }, [loadId]);
  const act = async (work: () => Promise<ReceiptReport>) => {
    setBusy(true);
    setError('');
    try {
      setReport(await work());
      onChanged?.();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  if (!report) return error ? <Alert severity="info">{error}</Alert> : null;
  const t = report.totals;
  return (
    <Box sx={{ mb: 2 }}>
      <Stack direction="row" spacing={1} sx={{ alignItems: 'center', mb: 1 }}>
        <Typography variant="h6" sx={{ flexGrow: 1 }}>Receipt report</Typography>
        <Chip size="small" color={t.discrepancy ? 'warning' : 'success'} label={t.discrepancy ? 'Differences' : 'As expected'} />
        <Chip size="small" label={report.status === 'ACKNOWLEDGED' ? 'Acknowledged' : report.status === 'SENT' ? 'Sent' : 'Open'} />
        <Button size="small" startIcon={<PrintIcon />} onClick={() => window.open(`/api/loads/${loadId}/receipt-report?format=html`, '_blank')}>Print</Button>
        <Button size="small" startIcon={<DownloadIcon />} onClick={() => download(`/api/loads/${loadId}/receipt-report?format=csv`, `receipt-${loadId}.csv`).catch((e) => setError(errorMessage(e)))}>CSV</Button>
        <Button size="small" disabled={busy} onClick={() => act(() => api<ReceiptReport>('POST', `/api/loads/${loadId}/receipt-report/send`))}>Send to vendor</Button>
        {report.status !== 'ACKNOWLEDGED' && (
          <Button size="small" variant="contained" disabled={busy} onClick={() => act(() => api<ReceiptReport>('PUT', `/api/loads/${loadId}/receipt-report`, { status: 'ACKNOWLEDGED' }))}>Acknowledge</Button>
        )}
      </Stack>
      {error && <Alert severity="error" sx={{ mb: 1 }} onClose={() => setError('')}>{error}</Alert>}
      <Typography variant="body2" sx={{ mb: 1 }}>
        {t.linesAsExpected} of {t.lines} lines as expected · expected {t.unitsExpected}, received {t.unitsReceived}, damaged {t.unitsDamaged},
        short {t.unitsShort}, over {t.unitsOver}, not on the ASN {t.unitsExtra}
      </Typography>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
        Vendor: {report.vendorName ?? 'none'} · {report.emailNote?.startsWith('Not emailed') ? report.emailNote : <>
          {emailLabel[report.emailStatus] ?? report.emailStatus}
          {report.sentTo ? ` to ${report.sentTo}` : ''}{report.sentAt ? ` ${formatShortDateTime(new Date(report.sentAt))}` : ''}
          {report.emailNote ? ` (${report.emailNote})` : ''}
        </>}
      </Typography>
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>Pallet</TableCell><TableCell>SKU</TableCell><TableCell>Lot</TableCell><TableCell>Expected</TableCell><TableCell>Received</TableCell><TableCell>Damaged</TableCell><TableCell>Short</TableCell><TableCell>Over</TableCell><TableCell>Notes</TableCell></TableRow>
        </TableHead>
        <TableBody>
          {report.lines.map((l) => (
            <TableRow key={l.lotId} sx={l.asExpected ? undefined : differs}>
              <TableCell>{l.palletScanCode}</TableCell><TableCell>{l.sku}</TableCell><TableCell>{l.lotCode ?? ''}</TableCell>
              <TableCell>{l.expected}</TableCell><TableCell>{l.received}</TableCell><TableCell>{l.damaged}</TableCell><TableCell>{l.short}</TableCell><TableCell>{l.over}</TableCell>
              <TableCell>{[l.neverArrived ? 'Pallet never arrived' : null, l.damageReason, l.note].filter(Boolean).join('; ')}</TableCell>
            </TableRow>
          ))}
          {report.extras.map((x) => (
            <TableRow key={`x${x.lotId}`} sx={differs}>
              <TableCell>{x.palletScanCode}</TableCell><TableCell>{x.sku}</TableCell><TableCell>{x.lotCode ?? ''}</TableCell>
              <TableCell>0</TableCell><TableCell>{x.qty}</TableCell><TableCell>0</TableCell><TableCell>0</TableCell><TableCell>0</TableCell>
              <TableCell>{['Not on the ASN', x.note].filter(Boolean).join('; ')}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {report.photos.length > 0 && (
        <Stack direction="row" spacing={1} sx={{ mt: 1 }}>
          {report.photos.map((p) => (
            <a key={p.palletId} href={`/api/loads/${loadId}/receive/${p.palletId}/photo`} target="_blank" rel="noreferrer">
              <img src={`/api/loads/${loadId}/receive/${p.palletId}/photo`} alt={`Pallet ${p.palletScanCode}`} style={{ height: 80, borderRadius: 4 }} />
            </a>
          ))}
        </Stack>
      )}
    </Box>
  );
}

/** Per vendor and month: shipments and lines as expected, and the units off (design.md §19.2). */
export function VendorAccuracyReport({ warehouses }: { warehouses: Warehouse[] }) {
  const [warehouseId, setWarehouseId] = useState<number | ''>('');
  const [rows, setRows] = useState<VendorAccuracy[]>([]);
  const [error, setError] = useState('');
  useEffect(() => {
    api<VendorAccuracy[]>('GET', `/api/receipt-reports/vendor-accuracy${warehouseId ? `?warehouseId=${warehouseId}` : ''}`).then(setRows).catch((e) => setError(errorMessage(e)));
  }, [warehouseId]);
  const csv = () => {
    const head = 'vendor,month,shipments,shipments as expected,lines,lines as expected,line accuracy %,units expected,units received,short,over,damaged,not on ASN\n';
    const body = rows.map((r) => [r.vendorName.includes(',') ? `"${r.vendorName}"` : r.vendorName, r.month, r.shipments, r.shipmentsAsExpected, r.lines, r.linesAsExpected,
      r.lineAccuracyPct, r.unitsExpected, r.unitsReceived, r.unitsShort, r.unitsOver, r.unitsDamaged, r.unitsExtra].join(',')).join('\n');
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([head + body + '\n'], { type: 'text/csv' }));
    link.download = 'vendor-accuracy.csv';
    link.click();
  };
  return (
    <>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 2 }}>
        <FormControl size="small" sx={{ minWidth: 200 }}>
          <InputLabel>Warehouse</InputLabel>
          <Select label="Warehouse" value={warehouseId} onChange={(e) => setWarehouseId(e.target.value as number | '')}>
            <MenuItem value="">All</MenuItem>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
        <Button startIcon={<DownloadIcon />} disabled={rows.length === 0} onClick={csv}>CSV</Button>
      </Stack>
      {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>Vendor</TableCell><TableCell>Month</TableCell><TableCell>Shipments</TableCell><TableCell>As expected</TableCell><TableCell>Lines</TableCell>
            <TableCell>Line accuracy</TableCell><TableCell>Short</TableCell><TableCell>Over</TableCell><TableCell>Damaged</TableCell><TableCell>Not on ASN</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {rows.length === 0 && <TableRow><TableCell colSpan={10}>No receipts yet: a report is made when a receiving load is completed.</TableCell></TableRow>}
          {rows.map((r) => (
            <TableRow key={`${r.vendorCompanyId}-${r.month}`}>
              <TableCell>{r.vendorName}</TableCell><TableCell>{r.month}</TableCell><TableCell>{r.shipments}</TableCell><TableCell>{r.shipmentsAsExpected}</TableCell>
              <TableCell>{r.lines}</TableCell><TableCell>{r.lineAccuracyPct}%</TableCell><TableCell>{r.unitsShort}</TableCell><TableCell>{r.unitsOver}</TableCell>
              <TableCell>{r.unitsDamaged}</TableCell><TableCell>{r.unitsExtra}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </>
  );
}
