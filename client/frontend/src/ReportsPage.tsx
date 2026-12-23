import React, { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router';
import {
  Alert, Box, Button, FormControl, FormControlLabel, Switch, InputLabel, MenuItem, Paper, Select, Stack, Tab, Table, TableBody, TableCell, TableHead,
  TableRow, Tabs, TextField, Typography,
} from '@mui/material';
import PrintIcon from '@mui/icons-material/Print';
import DownloadIcon from '@mui/icons-material/Download';
import { useAuth } from './auth';
import type { Permission } from './api-types';
import { BaseProps, Load, Manifest, ManifestAddress, Pallet, Storage, Valuation, Warehouse, WorkerSummary } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { formatShortDate, formatShortDateTime } from './helper';
import BarCode from './components/BarCode';
import QRCode from './components/QRCode';
import PanelBar from './components/PanelBar';
import Page from './components/Page';
import { BolView, LoadPackingLists } from './FreightDocs';
import type { BillOfLading, CostOfGoodsShipped } from './api-types';
import { AdjustmentsReport } from './Adjustments';
import PaperBox from './components/PaperBox';
import { VendorAccuracyReport } from './ReceiptParts';
import { AbcReportView, SpaceReportView } from './SpaceParts';

const TABS = ['labels', 'valuation', 'cogs', 'timesheets', 'manifest', 'packing', 'adjustments', 'vendors', 'abc', 'space'] as const;
type TabId = typeof TABS[number];
/** Tabs whose report the server keeps to one permission (the rest are open to everyone). */
const TAB_NEEDS: Partial<Record<TabId, Permission>> = { valuation: 'VIEW_FINANCIALS', cogs: 'VIEW_FINANCIALS', timesheets: 'MANAGE_WORKFORCE' };
const money = (n?: number | null) => n == null ? '–' : n.toLocaleString(undefined, { style: 'currency', currency: 'USD' });

/** Downloads a file from the API (the session cookie goes along). */
export async function download(url: string, fileName: string) {
  const response = await window.fetch(url);
  if (!response.ok) {
    const body = await response.json().catch(() => null);
    throw new Error(body?.message ?? response.statusText);
  }
  const blob = await response.blob();
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(link.href);
}

function WarehouseSelect({ warehouses, value, onChange, allowAll }: { warehouses: Warehouse[], value: number, onChange: (id: number) => void, allowAll?: boolean }) {
  return (
    <FormControl size="small" sx={{ minWidth: 180 }}>
      <InputLabel id="report-warehouse">Warehouse</InputLabel>
      <Select labelId="report-warehouse" label="Warehouse" value={value || (allowAll ? 0 : '')} onChange={(e) => onChange(Number(e.target.value))}>
        {allowAll && <MenuItem value={0}>All</MenuItem>}
        {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
      </Select>
    </FormControl>
  );
}

function LoadSelect({ loads, value, onChange }: { loads: Load[], value: number, onChange: (id: number) => void }) {
  return (
    <FormControl size="small" sx={{ minWidth: 260 }}>
      <InputLabel id="report-load">Load</InputLabel>
      <Select labelId="report-load" label="Load" value={value || ''} onChange={(e) => onChange(Number(e.target.value))}>
        {loads.map((l) => (
          <MenuItem key={l.id} value={l.id}>
            {l.referenceNumber || `Load ${l.id}`} · {l.type === 'SHIPPING' ? 'out' : 'in'} · {formatShortDate(l.expectedDelivery)}
          </MenuItem>
        ))}
      </Select>
    </FormControl>
  );
}

// ---------------------------------------------------------------- Labels and badges

type LabelKind = 'pallets' | 'locations' | 'badges';

function Labels({ warehouses, loads }: { warehouses: Warehouse[], loads: Load[] }) {
  const [kind, setKind] = useState<LabelKind>('pallets');
  const [warehouseId, setWarehouseId] = useState(0);
  const [loadId, setLoadId] = useState(0);
  const [pallets, setPallets] = useState<Pallet[]>([]);
  const [locations, setLocations] = useState<Storage[]>([]);
  const [workers, setWorkers] = useState<WorkerSummary[]>([]);

  useEffect(() => { if (!warehouseId && warehouses[0]) setWarehouseId(warehouses[0].id); }, [warehouses]);
  useEffect(() => { if (loadId) fetchAll(`/api/loads/${loadId}/pallets`).then(setPallets); }, [loadId]);
  useEffect(() => {
    if (!warehouseId) return;
    if (kind === 'locations') fetchAll(`/api/warehouses/${warehouseId}/storage`).then(setLocations);
    if (kind === 'badges') fetchAll(`/api/warehouses/${warehouseId}/workers`).then(setWorkers);
  }, [kind, warehouseId]);

  const labels: React.ReactNode[] = kind === 'pallets'
    ? pallets.map((p) => (
      <Box key={p.id} className="label" sx={{ border: '1px dashed #999', p: 1, width: 300, textAlign: 'center' }}>
        <Typography sx={{ fontWeight: 800 }}>{p.scanCode}</Typography>
        <Typography variant="caption">{(p.lots ?? []).map((l) => `${l.itemQty} × ${l.sku}`).join(', ')}</Typography>
        <BarCode uuid={p.scanCode} />
      </Box>
    ))
    : kind === 'locations'
      ? locations.filter((l) => l.scanCode).map((l) => (
        <Box key={l.id} className="label" sx={{ border: '1px dashed #999', p: 1, width: 300, textAlign: 'center' }}>
          <Typography sx={{ fontWeight: 800, fontSize: 20 }}>{l.name}</Typography>
          <Typography variant="caption">{[l.storageRegion, l.temperture != null ? `${l.temperture}°` : null].filter(Boolean).join(' · ')}</Typography>
          <BarCode uuid={l.scanCode!} />
        </Box>
      ))
      : workers.map((w) => (
        <Box key={w.id} className="label" sx={{ border: '1px solid #333', borderRadius: 2, p: 2, width: 204, height: 324, textAlign: 'center', display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'space-between' }}>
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
        <FormControl size="small" sx={{ minWidth: 180 }}>
          <InputLabel id="label-kind">Print</InputLabel>
          <Select labelId="label-kind" label="Print" value={kind} onChange={(e) => setKind(e.target.value as LabelKind)}>
            <MenuItem value="pallets">Pallet labels (a load)</MenuItem>
            <MenuItem value="locations">Location labels</MenuItem>
            <MenuItem value="badges">Worker badges</MenuItem>
          </Select>
        </FormControl>
        {kind === 'pallets'
          ? <LoadSelect loads={loads} value={loadId} onChange={setLoadId} />
          : <WarehouseSelect warehouses={warehouses} value={warehouseId} onChange={setWarehouseId} />}
        <Button variant="contained" startIcon={<PrintIcon />} disabled={labels.length === 0} onClick={() => window.print()}>Print {labels.length}</Button>
      </Stack>
      <PaperBox className="print-area label-sheet" sx={{ display: 'flex', flexWrap: 'wrap', gap: 2, p: 1 }}>
        {labels.length === 0 ? <Typography className="no-print">Nothing to print yet.</Typography> : labels}
      </PaperBox>
    </>
  );
}

// ---------------------------------------------------------------- Inventory valuation

function ValuationReport({ warehouses }: { warehouses: Warehouse[] }) {
  const [warehouseId, setWarehouseId] = useState(0);
  const [byLot, setByLot] = useState(false);
  const [valuation, setValuation] = useState<Valuation | null>(null);
  const [error, setError] = useState('');
  const query = `warehouseId=${warehouseId}&byLot=${byLot}`;

  useEffect(() => {
    api<Valuation>('GET', `/api/reports/inventory-valuation?${query}`).then((v) => { setValuation(v); setError(''); }).catch((e) => setError(errorMessage(e)));
  }, [query]);

  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2 }}>
        <WarehouseSelect warehouses={warehouses} value={warehouseId} onChange={setWarehouseId} allowAll />
        <FormControlLabel control={<Switch checked={byLot} onChange={(e) => setByLot(e.target.checked)} />} label="By lot" />
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/reports/inventory-valuation?${query}&format=csv`, 'inventory-valuation.csv').catch((e) => setError(errorMessage(e)))}>CSV</Button>
        <Button startIcon={<PrintIcon />} disabled={!valuation} onClick={() => window.print()}>Print</Button>
      </Stack>
      {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
      {valuation && (
        <PaperBox className="print-area">
          <Typography variant="h6">Inventory valuation · {new Date().toLocaleDateString()}</Typography>
          <Table size="small">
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
        </PaperBox>
      )}
    </>
  );
}

// ---------------------------------------------------------------- Cost of goods shipped

/** What was shipped between two dates and what it cost; and the ledger with costs, for the ERP. */
export function CogsReport({ warehouses }: { warehouses: Warehouse[] }) {
  const today = new Date().toISOString().slice(0, 10);
  const [warehouseId, setWarehouseId] = useState(0);
  const [start, setStart] = useState(today.slice(0, 8) + '01');
  const [end, setEnd] = useState(today);
  const [report, setReport] = useState<CostOfGoodsShipped | null>(null);
  const [error, setError] = useState('');
  const query = `warehouseId=${warehouseId}&startDate=${start}&endDate=${end}`;

  useEffect(() => {
    if (!start || !end) return;
    api<CostOfGoodsShipped>('GET', `/api/reports/cost-of-goods-shipped?${query}`).then((r) => { setReport(r); setError(''); }).catch((e) => setError(errorMessage(e)));
  }, [query, start, end]);

  return (
    <>
      <Stack direction="row" spacing={2} className="no-print" sx={{ mb: 2 }}>
        <WarehouseSelect warehouses={warehouses} value={warehouseId} onChange={setWarehouseId} allowAll />
        <TextField size="small" type="date" label="From" value={start} onChange={(e) => setStart(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField size="small" type="date" label="To" value={end} onChange={(e) => setEnd(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/reports/cost-of-goods-shipped?${query}&format=csv`, 'cost-of-goods-shipped.csv').catch((e) => setError(errorMessage(e)))}>CSV</Button>
        <Button startIcon={<DownloadIcon />} onClick={() => download(`/api/inventory/transactions?warehouseId=${warehouseId}&from=${start}&to=${end}&format=csv`, `inventory-ledger-${start}-to-${end}.csv`).catch((e) => setError(errorMessage(e)))}>
          Ledger CSV
        </Button>
      </Stack>
      {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
      {report && (
        <Table size="small">
          <TableHead><TableRow><TableCell>Warehouse</TableCell><TableCell>SKU</TableCell><TableCell>Item</TableCell><TableCell align="right">Shipped</TableCell><TableCell align="right">Cost</TableCell></TableRow></TableHead>
          <TableBody>
            {report.rows.length === 0 && <TableRow><TableCell colSpan={5}>Nothing shipped in these dates.</TableCell></TableRow>}
            {report.rows.map((r) => (
              <TableRow key={`${r.warehouseId}-${r.sku}`}>
                <TableCell>{r.warehouse}</TableCell><TableCell>{r.sku}</TableCell><TableCell>{r.name}</TableCell><TableCell align="right">{r.qty}</TableCell>
                <TableCell align="right">{money(r.cost)}{r.qtyWithoutCost > 0 ? ` (${r.qtyWithoutCost} without a cost)` : ''}</TableCell>
              </TableRow>
            ))}
            <TableRow>
              <TableCell colSpan={3}><b>Total</b></TableCell><TableCell align="right"><b>{report.totalQty}</b></TableCell><TableCell align="right"><b>{money(report.totalCost)}</b></TableCell>
            </TableRow>
          </TableBody>
        </Table>
      )}
    </>
  );
}

// ---------------------------------------------------------------- Timesheet export

function TimesheetExport() {
  const monday = (() => { const d = new Date(); d.setDate(d.getDate() - ((d.getDay() + 6) % 7)); return d.toISOString().slice(0, 10); })();
  const [start, setStart] = useState(monday);
  const [end, setEnd] = useState(new Date().toISOString().slice(0, 10));
  const [error, setError] = useState('');

  return (
    <Stack spacing={2}>
      <Typography>Every clock-in and clock-out between two dates, one row per punch, for payroll.</Typography>
      <Stack direction="row" spacing={2}>
        <TextField size="small" type="date" label="From" value={start} onChange={(e) => setStart(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField size="small" type="date" label="To" value={end} onChange={(e) => setEnd(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <Button variant="contained" startIcon={<DownloadIcon />} disabled={!start || !end}
          onClick={() => download(`/api/reports/timesheets?startDate=${start}&endDate=${end}`, `timesheets-${start}-to-${end}.csv`).then(() => setError('')).catch((e) => setError(errorMessage(e)))}>
          Download CSV
        </Button>
      </Stack>
      {error && <Alert severity="error">{error}</Alert>}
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
    <PaperBox className="print-area" sx={{ p: 2 }}>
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
    </PaperBox>
  );
}

/** A load's manifest, or for a shipping load its VICS bill of lading (design.md §17.7). */
function ManifestReport({ loads, initialLoadId, initialFormat }: { loads: Load[], initialLoadId: number, initialFormat: string }) {
  const [loadId, setLoadId] = useState(initialLoadId);
  const [format, setFormat] = useState(initialFormat === 'vics' ? 'vics' : 'simple');
  const [manifest, setManifest] = useState<Manifest | null>(null);
  const [bol, setBol] = useState<BillOfLading | null>(null);
  const [error, setError] = useState('');
  const shipping = loads.find((l) => l.id === loadId)?.type !== 'RECEIVING';
  const vics = format === 'vics' && shipping;

  useEffect(() => {
    setManifest(null);
    setBol(null);
    setError('');
    if (!loadId) return;
    if (vics) api<BillOfLading>('GET', `/api/loads/${loadId}/bol`).then(setBol).catch((e) => setError(errorMessage(e)));
    else api<Manifest>('GET', `/api/loads/${loadId}/manifest`).then(setManifest).catch((e) => setError(errorMessage(e)));
  }, [loadId, vics]);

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
export default function ReportsPage(_props: BaseProps) {
  const [params, setParams] = useSearchParams();
  const { can } = useAuth();
  const allowed = (t: TabId) => !TAB_NEEDS[t] || can(TAB_NEEDS[t]!);
  const asked = params.get('tab') ?? '';
  const tab: TabId = (TABS as readonly string[]).includes(asked) && allowed(asked as TabId) ? asked as TabId : 'labels';
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [loads, setLoads] = useState<Load[]>([]);

  useEffect(() => {
    fetchAll('/api/warehouses').then(setWarehouses);
    fetchAll('/api/loads').then(setLoads);
  }, []);

  return (
    <Page>
      <Box className="no-print">
        <PanelBar title="Reports & Printables">
          <Tabs value={tab} onChange={(_, t) => setParams({ tab: t })}>
            <Tab value="labels" label="Labels & badges" />
            {allowed('valuation') && <Tab value="valuation" label="Inventory valuation" />}
            {allowed('cogs') && <Tab value="cogs" label="Cost of goods shipped" />}
            {allowed('timesheets') && <Tab value="timesheets" label="Timesheets" />}
            <Tab value="manifest" label="Manifest / BOL" />
            <Tab value="packing" label="Packing lists" />
            <Tab value="adjustments" label="Adjustments" />
            <Tab value="vendors" label="Vendor accuracy" />
            <Tab value="abc" label="ABC analysis" />
            <Tab value="space" label="Space utilization" />
          </Tabs>
        </PanelBar>
      </Box>
      <Paper sx={{ p: 2 }}>
        {tab === 'labels' && <Labels warehouses={warehouses} loads={loads} />}
        {tab === 'valuation' && <ValuationReport warehouses={warehouses} />}
        {tab === 'cogs' && <CogsReport warehouses={warehouses} />}
        {tab === 'timesheets' && <TimesheetExport />}
        {tab === 'manifest' && <ManifestReport loads={loads} initialLoadId={Number(params.get('loadId') ?? 0)} initialFormat={params.get('format') ?? ''} />}
        {tab === 'adjustments' && <AdjustmentsReport warehouses={warehouses} />}
        {tab === 'vendors' && <VendorAccuracyReport warehouses={warehouses} />}
        {tab === 'abc' && <AbcReportView warehouses={warehouses} />}
        {tab === 'space' && <SpaceReportView warehouses={warehouses} />}
        {tab === 'packing' && <PackingListsReport loads={loads} initialLoadId={Number(params.get('loadId') ?? 0)} />}
      </Paper>
    </Page>
  );
}
