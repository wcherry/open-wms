import React, { useEffect, useRef, useState } from 'react';
import { Button, IconButton, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import dayjs from 'dayjs';
import { api, errorMessage } from './service';
import { parseLoadCsv, ReceiveRow, ShipRow } from './loadCsv';
import { timeZoneFor } from './locale';
import { addDays, localToday, zonedToUtc } from './zonedTime';
import { DateTimeField, ErrorAlert, FormDialog, SelectField, WarehouseSelect, useNotify } from './ui';

interface CreateLoadModalProps {
  show: boolean;
  onClose: (created?: number) => void;
}

const emptyReceiveRow = (): ReceiveRow => ({ palletScanCode: '', sku: '', qty: 1, bestByDate: '', lotScanCode: '' });
const emptyShipRow = (): ShipRow => ({ sku: '', qty: 1 });

/**
 * Creates a load. A receiving load lists its pallets and lots (one row per lot; rows with the
 * same pallet code share a pallet); a shipping load lists SKUs and quantities. Either can be
 * imported from a CSV file or an ASN export (see loadCsv.ts for the columns).
 */
export default function CreateLoadModal({ show, onClose }: CreateLoadModalProps) {
  const notify = useNotify();
  const [type, setType] = useState<'RECEIVING' | 'SHIPPING'>('RECEIVING');
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [reference, setReference] = useState('');
  // Tomorrow at 9:00 on the warehouse's clock (its own zone where it has one, KI-52).
  const tomorrowAtNine = (warehouse?: number | null) => { const tz = timeZoneFor(warehouse); return zonedToUtc(addDays(localToday(tz), 1), '09:00', tz); };
  const [expected, setExpected] = useState<string | null>(() => tomorrowAtNine());
  // Until the user sets the time, it follows the warehouse chosen.
  const [expectedTouched, setExpectedTouched] = useState(false);
  useEffect(() => { if (!expectedTouched) setExpected(tomorrowAtNine(warehouseId)); }, [warehouseId, expectedTouched]);
  const [receiveRows, setReceiveRows] = useState<ReceiveRow[]>([emptyReceiveRow()]);
  const [shipRows, setShipRows] = useState<ShipRow[]>([emptyShipRow()]);
  const [error, setError] = useState('');
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => { if (show) setError(''); }, [show]);

  const reset = () => {
    setReference('');
    setReceiveRows([emptyReceiveRow()]);
    setShipRows([emptyShipRow()]);
    setError('');
  };

  const handleImport = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    try {
      const parsed = parseLoadCsv(await file.text(), type);
      if (parsed.type === 'RECEIVING') {
        setReceiveRows(parsed.rows);
      } else {
        setShipRows(parsed.rows);
      }
      notify(`Imported ${parsed.rows.length} rows from ${file.name}`);
      setError('');
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const buildBody = () => {
    const load = {
      type,
      warehouseId,
      referenceNumber: reference.trim(),
      expectedDelivery: expected ?? undefined,
    };
    if (type === 'SHIPPING') {
      return { load, lines: shipRows.filter((r) => r.sku.trim()).map((r) => ({ sku: r.sku.trim(), qty: Number(r.qty), uom: r.uom?.trim() || undefined })) };
    }
    const pallets = new Map<string, any>();
    for (const row of receiveRows.filter((r) => r.palletScanCode.trim())) {
      const code = row.palletScanCode.trim();
      if (!pallets.has(code)) pallets.set(code, { scanCode: code, lots: [] });
      if (row.sku.trim()) {
        pallets.get(code).lots.push({
          sku: row.sku.trim(),
          itemQty: Number(row.qty),
          uom: row.uom?.trim() || undefined,
          itemBestByDate: row.bestByDate ? dayjs(row.bestByDate).toDate().toISOString() : null,
          scanCode: row.lotScanCode?.trim() || null,
        });
      }
    }
    return { load, pallets: Array.from(pallets.values()) };
  };

  const handleSave = async () => {
    const created = await api<{ id: number, dockId?: number }>('POST', '/api/loads', buildBody());
    notify(created.dockId ? `Created load ${created.id} at dock ${created.dockId}` : `Created load ${created.id}; no dock was free`);
    reset();
    onClose(created.id);
  };

  const setReceive = (i: number, patch: Partial<ReceiveRow>) =>
    setReceiveRows((rows) => rows.map((row, j) => (i === j ? { ...row, ...patch } : row)));
  const setShip = (i: number, patch: Partial<ShipRow>) =>
    setShipRows((rows) => rows.map((row, j) => (i === j ? { ...row, ...patch } : row)));

  const cell = (label: string, i: number) => ({ htmlInput: { 'aria-label': `${label}, row ${i + 1}` } });

  return (
    <FormDialog open={show} onClose={() => onClose()} title="New load" submitLabel="Create load" onSubmit={handleSave} maxWidth="lg"
      submitDisabled={!warehouseId || !expected} closeOnSuccess={false}>
        <Stack direction="row" spacing={2} sx={{ flexWrap: 'wrap', rowGap: 2 }}>
          <SelectField<'RECEIVING' | 'SHIPPING'> label="Direction" size="medium" value={type} onChange={(v) => v && setType(v)}
            options={[{ value: 'RECEIVING', label: 'Receiving' }, { value: 'SHIPPING', label: 'Shipping' }]} />
          <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst required size="medium" />
          <TextField label="Reference #" value={reference} onChange={(e) => setReference(e.target.value)} />
          <DateTimeField label={type === 'RECEIVING' ? 'Expected arrival' : 'Departs'} value={expected} onChange={(v) => { setExpected(v); setExpectedTouched(true); }} required size="medium"
            timeZone={timeZoneFor(warehouseId)} />
        </Stack>

        <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
          <Typography variant="subtitle1" component="h3" sx={{ flexGrow: 1 }}>
            {type === 'RECEIVING' ? 'Pallets and lots (one row per lot)' : 'Lines to ship'}
          </Typography>
          <input ref={fileInput} type="file" accept=".csv,.txt,text/csv" hidden onChange={handleImport} aria-label="Load CSV or ASN file" />
          <Button variant="outlined" onClick={() => fileInput.current?.click()}>Import CSV / ASN</Button>
          <Button onClick={() => (type === 'RECEIVING' ? setReceiveRows([...receiveRows, emptyReceiveRow()]) : setShipRows([...shipRows, emptyShipRow()]))}>
            Add row
          </Button>
        </Stack>

        {/* Editable entry grids, one row per lot or line: fields in cells, not a data table. */}
        {type === 'RECEIVING' ? (
          <Table size="small" aria-label="Pallets and lots">
            <TableHead>
              <TableRow>
                <TableCell>Pallet scan code</TableCell><TableCell>SKU or GTIN</TableCell><TableCell>Qty</TableCell><TableCell>Unit</TableCell>
                <TableCell>Best by</TableCell><TableCell>Lot scan code</TableCell><TableCell />
              </TableRow>
            </TableHead>
            <TableBody>
              {receiveRows.map((row, i) => (
                <TableRow key={i}>
                  <TableCell><TextField size="small" value={row.palletScanCode} onChange={(e) => setReceive(i, { palletScanCode: e.target.value })} slotProps={cell('Pallet scan code', i)} /></TableCell>
                  <TableCell><TextField size="small" value={row.sku} onChange={(e) => setReceive(i, { sku: e.target.value })} slotProps={cell('SKU', i)} /></TableCell>
                  <TableCell><TextField size="small" type="number" sx={{ width: 90 }} value={row.qty} onChange={(e) => setReceive(i, { qty: Number(e.target.value) })} slotProps={cell('Qty', i)} /></TableCell>
                  <TableCell><TextField size="small" sx={{ width: 70 }} placeholder="base" value={row.uom ?? ''} onChange={(e) => setReceive(i, { uom: e.target.value.toUpperCase() })} slotProps={cell('Unit', i)} /></TableCell>
                  <TableCell><TextField size="small" type="date" value={row.bestByDate ?? ''} onChange={(e) => setReceive(i, { bestByDate: e.target.value })} slotProps={cell('Best by', i)} /></TableCell>
                  <TableCell><TextField size="small" value={row.lotScanCode ?? ''} onChange={(e) => setReceive(i, { lotScanCode: e.target.value })} slotProps={cell('Lot scan code', i)} /></TableCell>
                  <TableCell><IconButton aria-label={`Remove row ${i + 1}`} onClick={() => setReceiveRows(receiveRows.filter((_, j) => j !== i))}><DeleteIcon /></IconButton></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        ) : (
          <Table size="small" aria-label="Lines to ship">
            <TableHead>
              <TableRow><TableCell>SKU or GTIN</TableCell><TableCell>Qty</TableCell><TableCell>Unit</TableCell><TableCell /></TableRow>
            </TableHead>
            <TableBody>
              {shipRows.map((row, i) => (
                <TableRow key={i}>
                  <TableCell><TextField size="small" value={row.sku} onChange={(e) => setShip(i, { sku: e.target.value })} slotProps={cell('SKU', i)} /></TableCell>
                  <TableCell><TextField size="small" type="number" sx={{ width: 110 }} value={row.qty} onChange={(e) => setShip(i, { qty: Number(e.target.value) })} slotProps={cell('Qty', i)} /></TableCell>
                  <TableCell><TextField size="small" sx={{ width: 70 }} placeholder="base" value={row.uom ?? ''} onChange={(e) => setShip(i, { uom: e.target.value.toUpperCase() })} slotProps={cell('Unit', i)} /></TableCell>
                  <TableCell><IconButton aria-label={`Remove row ${i + 1}`} onClick={() => setShipRows(shipRows.filter((_, j) => j !== i))}><DeleteIcon /></IconButton></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        <ErrorAlert error={error || null} onClose={() => setError('')} />
    </FormDialog>
  );
}
