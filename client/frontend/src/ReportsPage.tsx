import { useAppTheme } from './theme';
import React, { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useWarehouses } from './queries';
import { useSearchParams } from 'react-router';
import {
  Alert, Box, Button, FormControl, FormControlLabel, Switch, InputLabel, MenuItem, Paper, Select, Stack, Tab, Table, TableBody, TableCell, TableHead,
  TableRow, Tabs, Typography,
} from '@mui/material';
import PrintIcon from '@mui/icons-material/Print';
import DownloadIcon from '@mui/icons-material/Download';
import { useAuth } from './auth';
import type { Permission } from './api-types';
import type { Load, Manifest, ManifestAddress, PalletDto as Pallet, Storage, Valuation, Warehouse, WorkerSummary } from './api-types';
import { api, errorMessage } from './service';
import { formatShortDate, formatShortDateTime } from './helper';
import BarCode from './components/BarCode';
import QRCode from './components/QRCode';
import Page from './components/Page';
import { BolView, LoadPackingLists } from './FreightDocs';
import type { BillOfLading, CostOfGoodsShipped, ReturnsReportRow, VendorReturnsReport } from './api-types';
import { AdjustmentsReport } from './Adjustments';
import { ReportLibrary, ReportSchedules } from './ReportLibrary';
import { VendorAccuracyReport } from './ReceiptParts';
import { AbcReportView, SpaceReportView } from './SpaceParts';
import {
  DataTable, DateField, ErrorAlert, PageHeader, PaperSheet, SelectField, WarehouseSelect, formatDate, formatMoney, formatPercent, humanizeTitle, type Column,
} from './ui';
import { localeSettings } from './locale';
import { addDays, localToday } from './zonedTime';

const TABS = ['library', 'schedules', 'labels', 'valuation', 'cogs', 'returns', 'timesheets', 'manifest', 'packing', 'adjustments', 'vendors', 'abc', 'space'] as const;
type TabId = typeof TABS[number];
/** Tabs whose report the server keeps to one permission (the rest are open to everyone). */
const TAB_NEEDS: Partial<Record<TabId, Permission>> = { valuation: 'VIEW_FINANCIALS', cogs: 'VIEW_FINANCIALS', returns: 'VIEW_FINANCIALS', timesheets: 'MANAGE_WORKFORCE' };
const money = (n?: number | null) => formatMoney(n);

/** Downloads a file from the API (the session cookie goes along). */
export async function download(url: string, fileName: string) {
  const response = await window.fetch(url);
  if (!response.ok) {
    const body = await response.json().catch(() => null);
    throw new Error(body?.message ?? response.statusText);
  }
  const blob = await response.blob();
  const named = /filename="([^"]+)"/.exec(response.headers?.get?.('content-disposition') ?? '')?.[1];
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = named ?? fileName;
  link.click();
  URL.revokeObjectURL(link.href);
}

function LoadSelect({ loads, value, onChange }: { loads: Load[], value: number, onChange: (id: number) => void }) {
  return (
    <SelectField label="Load" value={value || null} onChange={(v) => onChange(v ?? 0)} minWidth={260}
      options={loads.map((l) => ({ value: l.id!, label: `${l.referenceNumber || `Load ${l.id}`} · ${l.type === 'SHIPPING' ? 'out' : 'in'} · ${formatShortDate(l.expectedDelivery)}` }))} />
  );
}

/** The first of this month and today, in the user's time zone. */
function thisMonth() {
  const today = localToday(localeSettings().timeZone);
  return { first: `${today.slice(0, 8)}01`, today };
}

// ---------------------------------------------------------------- Labels and badges

type LabelKind = 'pallets' | 'locations' | 'badges';

function Labels({ warehouses, loads }: { warehouses: Warehouse[], loads: Load[] }) {
  const { paper } = useAppTheme().tokens;
  const [kind, setKind] = useState<LabelKind>('pallets');
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [loadId, setLoadId] = useState(0);
  const pallets = useQuery({
    queryKey: ['load-pallets', loadId], enabled: kind === 'pallets' && !!loadId,
    queryFn: () => api<Pallet[]>('GET', `/api/loads/${loadId}/pallets`),
  }).data ?? [];
  const locations = useQuery({
    queryKey: ['storage', warehouseId], enabled: kind === 'locations' && !!warehouseId,
    queryFn: () => api<Storage[]>('GET', `/api/warehouses/${warehouseId}/storage`),
  }).data ?? [];
  const workers = useQuery({
    queryKey: ['warehouse-workers', warehouseId], enabled: kind === 'badges' && !!warehouseId,
    queryFn: () => api<WorkerSummary[]>('GET', `/api/warehouses/${warehouseId}/workers`),
  }).data ?? [];

  const labels: React.ReactNode[] = kind === 'pallets'
    ? pallets.map((p) => (
      <Box key={p.id} className="label" sx={{ border: 1, borderStyle: 'dashed', borderColor: paper.border, p: 1, width: 300, textAlign: 'center' }}>
        <Typography sx={{ fontWeight: 800 }}>{p.scanCode}</Typography>
        <Typography variant="caption">{(p.lots ?? []).map((l) => `${l.itemQty} × ${l.sku}`).join(', ')}</Typography>
        <BarCode uuid={p.scanCode} />
      </Box>
    ))
    : kind === 'locations'
      ? locations.filter((l) => l.scanCode).map((l) => (
        <Box key={l.id} className="label" sx={{ border: 1, borderStyle: 'dashed', borderColor: paper.border, p: 1, width: 300, textAlign: 'center' }}>
          <Typography sx={{ fontWeight: 800, fontSize: 20 }}>{l.name}</Typography>
          <Typography variant="caption">{[l.storageRegion, l.temperture != null ? `${l.temperture}°` : null].filter(Boolean).join(' · ')}</Typography>
          <BarCode uuid={l.scanCode!} />
        </Box>
      ))
      : workers.map((w) => (
        <Box key={w.id} className="label" sx={{ border: 1, borderColor: paper.cut, borderRadius: 2, p: 2, width: 204, height: 324, textAlign: 'center', display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'space-between' }}>
          <Typography sx={{ fontWeight: 900, letterSpacing: 2 }}>OPENWMS</Typography>
          <Box>
            <Typography sx={{ fontWeight: 800, fontSize: 22 }}>{w.firstName}</Typography>
            <Typography sx={{ fontSize: 18 }}>{w.lastName}</Typography>
            <Typography variant="caption">{w.role || w.warehouse}</Typography>
          </Box>
          {w.badgeCode ? <QRCode uuid={w.badgeCode} /> : <Typography variant="caption" color="error">No badge yet: register one on the Workers page</Typography>}
          <Typography variant="caption">{w.badgeCode ?? ''}</Typography>
        </Box>
      ));

  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2, alignItems: 'center' }}>
        <SelectField label="Print" value={kind} onChange={(v) => setKind(v ?? 'pallets')} minWidth={200}
          options={[
            { value: 'pallets' as const, label: 'Pallet labels (a load)' },
            { value: 'locations' as const, label: 'Location labels' },
            { value: 'badges' as const, label: 'Worker badges' },
          ]} />
        {kind === 'pallets'
          ? <LoadSelect loads={loads} value={loadId} onChange={setLoadId} />
          : <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />}
        <Button variant="contained" startIcon={<PrintIcon />} disabled={labels.length === 0} onClick={() => window.print()}>Print {labels.length}</Button>
      </Stack>
      <PaperSheet className="print-area label-sheet" sx={{ display: 'flex', flexWrap: 'wrap', gap: 2, p: 1 }}>
        {labels.length === 0 ? <Typography className="no-print">Nothing to print yet.</Typography> : labels}
      </PaperSheet>
    </>
  );
}

// ---------------------------------------------------------------- Inventory valuation

function ValuationReport() {
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [byLot, setByLot] = useState(false);
  const [actionError, setError] = useState<unknown>(null);
  const query = `warehouseId=${warehouseId ?? 0}&byLot=${byLot}`;
  const valuationQuery = useQuery({ queryKey: ['inventory-valuation', query], queryFn: () => api<Valuation>('GET', `/api/reports/inventory-valuation?${query}`) });
  const valuation = valuationQuery.data ?? null;
  const error = actionError ?? valuationQuery.error;

  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2 }}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <FormControlLabel control={<Switch checked={byLot} onChange={(e) => setByLot(e.target.checked)} />} label="By lot" />
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/reports/inventory-valuation?${query}&format=csv`, 'inventory-valuation.csv').catch(setError)}>Download CSV</Button>
        <Button startIcon={<PrintIcon />} disabled={!valuation} onClick={() => window.print()}>Print</Button>
      </Stack>
      <ErrorAlert error={error} sx={{ mb: 2 }} />
      {valuation && (
        <PaperSheet className="print-area">
          <Typography variant="h6">Inventory valuation · {formatDate(new Date())}</Typography>
          {/* A printable: every row on paper, so a plain table rather than DataTable (it pages). */}
          <Table size="small" aria-label="Inventory valuation">
            <TableHead><TableRow><TableCell>Warehouse</TableCell><TableCell>SKU</TableCell><TableCell>Item</TableCell><TableCell>{byLot ? 'Lot' : ''}</TableCell><TableCell>Method</TableCell>
              <TableCell align="right">Qty</TableCell><TableCell align="right">Unit cost</TableCell><TableCell align="right">Value</TableCell></TableRow></TableHead>
            <TableBody>
              {valuation.rows.map((r) => (
                <TableRow key={`${r.warehouseId}-${r.sku}-${r.lotId ?? ''}`}>
                  <TableCell>{r.warehouse}</TableCell><TableCell>{r.sku}</TableCell><TableCell>{r.name}</TableCell><TableCell>{r.lotId ?? ''}</TableCell>
                  <TableCell>{r.method.toLowerCase()}</TableCell><TableCell align="right">{r.qty}</TableCell><TableCell align="right">{money(r.unitCost)}</TableCell><TableCell align="right">{money(r.value)}</TableCell>
                </TableRow>
              ))}
              <TableRow>
                <TableCell colSpan={5}><b>Total</b></TableCell><TableCell align="right"><b>{valuation.totalQty}</b></TableCell>
                <TableCell /><TableCell align="right"><b>{money(valuation.totalValue)}</b></TableCell>
              </TableRow>
            </TableBody>
          </Table>
          {valuation.itemsWithoutCost > 0 && (
            <Alert severity="info" className="no-print" sx={{ mt: 2 }}>
              {valuation.itemsWithoutCost} items have no unit cost and are left out of the total. Set <i>unitCost</i> when syncing items.
            </Alert>
          )}
          <Typography variant="body2" color="text.secondary" className="no-print" sx={{ mt: 2 }}>
            Each warehouse values stock by its <i>costing_method</i> setting: STANDARD (the item's unit cost), FIFO (what each lot cost) or AVERAGE.
          </Typography>
        </PaperSheet>
      )}
    </>
  );
}

// ---------------------------------------------------------------- Returns

const RETURN_GROUPS = [
  { value: 'reason', label: 'Reason' }, { value: 'customer', label: 'Customer' }, { value: 'sku', label: 'SKU' }, { value: 'disposition', label: 'Disposition' },
];

/** Returns by reason, customer, SKU or disposition, and what went back to vendors (design.md §18). */
export function ReturnsReport() {
  const [{ first, today }] = useState(thisMonth);
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [start, setStart] = useState(first);
  const [end, setEnd] = useState(today);
  const [groupBy, setGroupBy] = useState<string>('reason');
  const [actionError, setError] = useState<unknown>(null);
  const query = `warehouseId=${warehouseId ?? 0}&from=${start}&to=${end}`;
  const rowsQuery = useQuery({ queryKey: ['returns-report', query, groupBy], queryFn: () => api<ReturnsReportRow[]>('GET', `/api/reports/returns?${query}&groupBy=${groupBy}`) });
  const vendorsQuery = useQuery({ queryKey: ['vendor-returns-report', query], queryFn: () => api<VendorReturnsReport>('GET', `/api/reports/vendor-returns?${query}`) });
  const rows = rowsQuery.data;
  const vendors = vendorsQuery.data ?? null;
  const error = actionError ?? rowsQuery.error ?? vendorsQuery.error;
  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2, flexWrap: 'wrap', rowGap: 1 }}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <DateField label="From" value={start} onChange={(d) => d && setStart(d)} max={end} />
        <DateField label="To" value={end} onChange={(d) => d && setEnd(d)} min={start} />
        <SelectField label="By" value={groupBy} onChange={(v) => v && setGroupBy(v)} options={RETURN_GROUPS} />
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/reports/returns?${query}&groupBy=${groupBy}&format=csv`, `returns-${start}-to-${end}.csv`).catch(setError)}>CSV</Button>
      </Stack>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <DataTable label="Returns" rows={rows} rowKey={(r) => r.key} loading={!rows && !error} empty="Nothing came back in this period."
        columns={[
          { id: 'label', header: RETURN_GROUPS.find((g) => g.value === groupBy)!.label, cell: (r) => r.label ?? r.key },
          { id: 'units', header: 'Units', numeric: true, cell: (r) => r.units },
          { id: 'value', header: 'Value', numeric: true, cell: (r) => money(r.value) },
          ...(groupBy === 'sku' ? [
            { id: 'shipped', header: 'Shipped', numeric: true, cell: (r: ReturnsReportRow) => r.shipped ?? '—' },
            { id: 'rate', header: 'Return rate', numeric: true, cell: (r: ReturnsReportRow) => (r.returnRate == null ? '—' : formatPercent(r.returnRate * 100)) },
          ] : []),
        ]} />
      <Typography variant="h6" component="h2" sx={{ mt: 3, mb: 1 }}>Vendor returns</Typography>
      {vendors && <Typography color="text.secondary" sx={{ mb: 1 }}>Waiting to go back: {vendors.waitingUnits} units, {money(vendors.waitingValue)}.</Typography>}
      <DataTable label="Vendor returns" rows={vendors?.rows} rowKey={(r) => `${r.vendorId}-${r.reason}`} loading={!vendors && !error} empty="Nothing went back to a vendor in this period."
        columns={[
          { id: 'vendor', header: 'Vendor', cell: (r) => r.vendorName ?? `#${r.vendorId}` },
          { id: 'reason', header: 'Reason', cell: (r) => humanizeTitle(r.reason) },
          { id: 'returns', header: 'Returns', numeric: true, cell: (r) => r.returns },
          { id: 'units', header: 'Units', numeric: true, cell: (r) => r.units },
          { id: 'sent', header: 'Value sent', numeric: true, cell: (r) => money(r.valueShipped) },
          { id: 'credit', header: 'Credited', numeric: true, cell: (r) => money(r.creditReceived) },
        ]} />
    </>
  );
}

// ---------------------------------------------------------------- Cost of goods shipped

type CogsRow = CostOfGoodsShipped['rows'][number] & { total?: boolean };

/** What was shipped between two dates and what it cost; and the ledger with costs, for the ERP. */
export function CogsReport() {
  const [{ first, today }] = useState(thisMonth);
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [start, setStart] = useState(first);
  const [end, setEnd] = useState(today);
  const [actionError, setError] = useState<unknown>(null);
  const wid = warehouseId ?? 0;
  const query = `warehouseId=${wid}&startDate=${start}&endDate=${end}`;
  const reportQuery = useQuery({ queryKey: ['cost-of-goods-shipped', query], queryFn: () => api<CostOfGoodsShipped>('GET', `/api/reports/cost-of-goods-shipped?${query}`) });
  const report = reportQuery.data ?? null;
  const error = actionError ?? reportQuery.error;

  // The total goes last, in bold; the columns don't sort so it stays there.
  const rows: CogsRow[] | undefined = report ? (report.rows.length > 0
    ? [...report.rows, { warehouseId: -1, warehouse: '', sku: '', name: '', qty: report.totalQty, cost: report.totalCost, qtyWithoutCost: 0,
      qtyReturned: report.totalReturnedQty, returnedCost: report.totalReturnedCost, total: true }]
    : []) : undefined;
  const bold = (r: CogsRow, v: React.ReactNode) => (r.total ? <strong>{v}</strong> : v);
  const columns: Column<CogsRow>[] = [
    { id: 'warehouse', header: 'Warehouse', cell: (r) => (r.total ? <strong>Total</strong> : r.warehouse) },
    { id: 'sku', header: 'SKU' },
    { id: 'name', header: 'Item' },
    { id: 'qty', header: 'Shipped', numeric: true, cell: (r) => bold(r, r.qty) },
    { id: 'cost', header: 'Cost', numeric: true, cell: (r) => bold(r, `${money(r.cost)}${r.qtyWithoutCost > 0 ? ` (${r.qtyWithoutCost} without a cost)` : ''}`) },
    { id: 'qtyReturned', header: 'Returned', numeric: true, cell: (r) => bold(r, r.qtyReturned) },
    { id: 'returnedCost', header: 'Returned cost', numeric: true, cell: (r) => bold(r, money(r.returnedCost)) },
  ];

  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2, flexWrap: 'wrap', rowGap: 1 }}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <DateField label="From" value={start} onChange={(d) => d && setStart(d)} max={end} />
        <DateField label="To" value={end} onChange={(d) => d && setEnd(d)} min={start} />
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/inventory/transactions?warehouseId=${wid}&from=${start}&to=${end}&format=csv`, `inventory-ledger-${start}-to-${end}.csv`).catch(setError)}>
          Ledger CSV
        </Button>
      </Stack>
      <DataTable label="Cost of goods shipped" columns={columns} rows={rows} rowKey={(r) => `${r.warehouseId}-${r.sku}`} loading={!report && !error}
        error={error} empty="Nothing shipped in these dates." csvHref={`/api/reports/cost-of-goods-shipped?${query}&format=csv`} />
    </>
  );
}

// ---------------------------------------------------------------- Timesheet export

function TimesheetExport() {
  const [today] = useState(() => localToday(localeSettings().timeZone));
  // Monday of this week: the weekday of a calendar day doesn't depend on the time zone.
  const monday = addDays(today, -((new Date(`${today}T12:00:00Z`).getUTCDay() + 6) % 7));
  const [start, setStart] = useState(monday);
  const [end, setEnd] = useState(today);
  const [error, setError] = useState<unknown>(null);

  return (
    <Stack spacing={2}>
      <Typography>Every clock-in and clock-out between two dates, one row per punch, for payroll.</Typography>
      <Stack direction="row" spacing={2}>
        <DateField label="From" value={start} onChange={(d) => d && setStart(d)} max={end} />
        <DateField label="To" value={end} onChange={(d) => d && setEnd(d)} min={start} />
        <Button variant="contained" startIcon={<DownloadIcon />} disabled={!start || !end}
          onClick={() => download(`/api/reports/timesheets?startDate=${start}&endDate=${end}`, `timesheets-${start}-to-${end}.csv`).then(() => setError(null)).catch(setError)}>
          Download CSV
        </Button>
      </Stack>
      <ErrorAlert error={error} />
    </Stack>
  );
}

// ---------------------------------------------------------------- Manifest / bill of lading

function Address({ title, address }: { title: string, address?: ManifestAddress | null }) {
  return (
    <Box sx={{ flex: 1, border: 1, borderColor: 'divider', p: 1 }}>
      <Typography variant="caption" sx={{ fontWeight: 700 }}>{title}</Typography>
      {!address ? <Typography variant="body2">–</Typography> : (
        <Typography variant="body2" sx={{ whiteSpace: 'pre-line' }}>
          {[address.name, address.street1, address.street2, [address.city, address.state, address.postalCode].filter(Boolean).join(', '), address.country,
            address.contactName && `Contact: ${address.contactName}${address.contactPhone ? `, ${address.contactPhone}` : ''}`].filter(Boolean).join('\n')}
        </Typography>
      )}
    </Box>
  );
}

export function ManifestView({ manifest }: { manifest: Manifest }) {
  const { load } = manifest;
  const shipping = load.loadType === 'SHIPPING';
  return (
    <PaperSheet className="print-area" sx={{ p: 2 }}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', alignItems: 'center', mb: 2 }}>
        <Box>
          <Typography variant="h5" sx={{ fontWeight: 800 }}>{shipping ? 'Bill of Lading' : 'Receiving Manifest'}</Typography>
          <Typography variant="body2">
            Load {String(load.id).padStart(6, '0')} · Ref {load.referenceNumber || '–'} · Dock {load.dockName ?? '–'}{load.carrierName ? ` · Carrier ${load.carrierName}` : ''} · {load.status.toLowerCase()}
          </Typography>
          <Typography variant="body2">
            Expected {load.expectedDelivery ? formatShortDateTime(new Date(load.expectedDelivery)) : '–'}
            {load.completedAt ? ` · completed ${formatShortDateTime(new Date(load.completedAt))}` : ''}
          </Typography>
        </Box>
        <BarCode uuid={load.referenceNumber || String(load.id)} />
      </Stack>
      <Stack direction="row" spacing={2} sx={{ mb: 2 }}>
        <Address title={shipping ? 'SHIPPER' : 'CONSIGNEE'} address={manifest.warehouse} />
        <Address title={shipping ? 'CONSIGNEE' : 'SHIPPER'} address={manifest.customer} />
      </Stack>
      <Table size="small">
        <TableHead><TableRow><TableCell>Pallet</TableCell><TableCell>SKU</TableCell><TableCell>Description</TableCell><TableCell align="right">Qty</TableCell><TableCell>Unit</TableCell><TableCell>Best by</TableCell><TableCell align="right">Weight</TableCell></TableRow></TableHead>
        <TableBody>
          {manifest.lines.length === 0 && <TableRow><TableCell colSpan={7}>No pallets on this load.</TableCell></TableRow>}
          {manifest.lines.map((l) => (
            <TableRow key={l.lotId}>
              <TableCell>{l.palletScanCode ?? l.palletId}</TableCell><TableCell>{l.sku}</TableCell><TableCell>{l.name}</TableCell>
              <TableCell align="right">{l.qty}</TableCell><TableCell>{l.uom}</TableCell>
              <TableCell>{l.bestBy ? formatShortDate(new Date(l.bestBy)) : ''}</TableCell><TableCell align="right">{l.weight ?? ''}</TableCell>
            </TableRow>
          ))}
          <TableRow>
            <TableCell colSpan={3}><b>{manifest.totalPallets} pallets</b></TableCell>
            <TableCell align="right"><b>{manifest.totalUnits}</b></TableCell><TableCell colSpan={2} />
            <TableCell align="right"><b>{manifest.totalWeight ?? ''}</b></TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <Stack direction="row" spacing={4} sx={{ mt: 6 }}>
        {['Shipper signature / date', 'Carrier signature / date', 'Consignee signature / date'].map((s) => (
          <Box key={s} sx={{ flex: 1, borderTop: '1px solid black', pt: 0.5 }}><Typography variant="caption">{s}</Typography></Box>
        ))}
      </Stack>
    </PaperSheet>
  );
}

/** A load's manifest, or for a shipping load its VICS bill of lading (design.md §17.7). */
function ManifestReport({ loads, initialLoadId, initialFormat }: { loads: Load[], initialLoadId: number, initialFormat: string }) {
  const [loadId, setLoadId] = useState(initialLoadId);
  const [format, setFormat] = useState(initialFormat === 'vics' ? 'vics' : 'simple');
  const [actionError, setError] = useState('');
  const shipping = loads.find((l) => l.id === loadId)?.type !== 'RECEIVING';
  const vics = format === 'vics' && shipping;
  const bolQuery = useQuery({ queryKey: ['bol', loadId], enabled: !!loadId && vics, queryFn: () => api<BillOfLading>('GET', `/api/loads/${loadId}/bol`) });
  const manifestQuery = useQuery({ queryKey: ['manifest', loadId], enabled: !!loadId && !vics, queryFn: () => api<Manifest>('GET', `/api/loads/${loadId}/manifest`) });
  const bol = vics ? bolQuery.data ?? null : null;
  const manifest = vics ? null : manifestQuery.data ?? null;
  const loadError = vics ? bolQuery.error : manifestQuery.error;
  const error = actionError || (loadId && loadError ? errorMessage(loadError) : '');

  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2 }}>
        <LoadSelect loads={loads} value={loadId} onChange={setLoadId} />
        <FormControl size="small" sx={{ minWidth: 200 }}>
          <InputLabel id="report-format">Format</InputLabel>
          <Select labelId="report-format" label="Format" value={format} onChange={(e) => setFormat(e.target.value)}>
            <MenuItem value="simple">Simple manifest</MenuItem>
            <MenuItem value="vics" disabled={!shipping}>VICS bill of lading</MenuItem>
          </Select>
        </FormControl>
        <Button variant="contained" startIcon={<PrintIcon />} disabled={!manifest && !bol} onClick={() => window.print()}>Print</Button>
      </Stack>
      {error && <Alert severity="error">{error}</Alert>}
      {manifest && <ManifestView manifest={manifest} />}
      {bol && <BolView bol={bol} />}
    </>
  );
}

/** Every order's packing list on a shipping load (design.md §17.7). */
function PackingListsReport({ loads, initialLoadId }: { loads: Load[], initialLoadId: number }) {
  const [loadId, setLoadId] = useState(initialLoadId);
  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2 }}>
        <LoadSelect loads={loads.filter((l) => l.type === 'SHIPPING')} value={loadId} onChange={setLoadId} />
        <Button variant="contained" startIcon={<PrintIcon />} disabled={!loadId} onClick={() => window.print()}>Print</Button>
      </Stack>
      <LoadPackingLists loadId={loadId} />
    </>
  );
}

/** Reports and printables (design.md §14.5). `?tab=manifest&loadId=N` opens a load's manifest (`&format=vics` its
 * bill of lading); `?tab=packing&loadId=N` its packing lists. */
export default function ReportsPage() {
  const [params, setParams] = useSearchParams();
  const { can } = useAuth();
  const allowed = (t: TabId) => !TAB_NEEDS[t] || can(TAB_NEEDS[t]!);
  const asked = params.get('tab') ?? '';
  const tab: TabId = (TABS as readonly string[]).includes(asked) && allowed(asked as TabId) ? asked as TabId : 'library';
  const warehouses = useWarehouses().data ?? [];
  const loads = useQuery({ queryKey: ['loads'], queryFn: () => api<Load[]>('GET', '/api/loads') }).data ?? [];

  return (
    <Page>
      <Box className="no-print">
        <PageHeader title="Reports & printables">
          <Tabs value={tab} onChange={(_, t) => setParams({ tab: t })}>
            <Tab value="library" label="Report library" />
            <Tab value="schedules" label="My schedules" />
            <Tab value="labels" label="Labels & badges" />
            {allowed('valuation') && <Tab value="valuation" label="Inventory valuation" />}
            {allowed('cogs') && <Tab value="cogs" label="Cost of goods shipped" />}
            {allowed('returns') && <Tab value="returns" label="Returns" />}
            {allowed('timesheets') && <Tab value="timesheets" label="Timesheets" />}
            <Tab value="manifest" label="Manifest / BOL" />
            <Tab value="packing" label="Packing lists" />
            <Tab value="adjustments" label="Adjustments" />
            <Tab value="vendors" label="Vendor accuracy" />
            <Tab value="abc" label="ABC analysis" />
            <Tab value="space" label="Space utilization" />
          </Tabs>
        </PageHeader>
      </Box>
      <Paper sx={{ p: 2 }}>
        {tab === 'library' && <ReportLibrary />}
        {tab === 'schedules' && <ReportSchedules />}
        {tab === 'labels' && <Labels warehouses={warehouses} loads={loads} />}
        {tab === 'valuation' && <ValuationReport />}
        {tab === 'cogs' && <CogsReport />}
        {tab === 'returns' && <ReturnsReport />}
        {tab === 'timesheets' && <TimesheetExport />}
        {tab === 'manifest' && <ManifestReport loads={loads} initialLoadId={Number(params.get('loadId') ?? 0)} initialFormat={params.get('format') ?? ''} />}
        {tab === 'adjustments' && <AdjustmentsReport />}
        {tab === 'vendors' && <VendorAccuracyReport warehouses={warehouses} />}
        {tab === 'abc' && <AbcReportView warehouses={warehouses} />}
        {tab === 'space' && <SpaceReportView warehouses={warehouses} />}
        {tab === 'packing' && <PackingListsReport loads={loads} initialLoadId={Number(params.get('loadId') ?? 0)} />}
      </Paper>
    </Page>
  );
}
