import React, { useEffect, useRef, useState } from 'react';
import {
  Alert, Button, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, IconButton, InputLabel, MenuItem,
  Select, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { DateTimePicker } from '@mui/x-date-pickers';
import dayjs, { Dayjs } from 'dayjs';
import { Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { parseLoadCsv, ReceiveRow, ShipRow } from './loadCsv';

interface CreateLoadModalProps {
  show: boolean;
  onClose: (created?: number) => void;
  setNotification: (message: string) => void;
}

const emptyReceiveRow = (): ReceiveRow => ({ palletScanCode: '', sku: '', qty: 1, bestByDate: '', lotScanCode: '' });
const emptyShipRow = (): ShipRow => ({ sku: '', qty: 1 });

/**
 * Creates a load. A receiving load lists its pallets and lots (one row per lot; rows with the
 * same pallet code share a pallet); a shipping load lists SKUs and quantities. Either can be
 * imported from a CSV file or an ASN export (see loadCsv.ts for the columns).
 */
export default function CreateLoadModal({ show, onClose, setNotification }: CreateLoadModalProps) {
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [type, setType] = useState<'RECEIVING' | 'SHIPPING'>('RECEIVING');
  const [warehouseId, setWarehouseId] = useState<number>(0);
  const [reference, setReference] = useState('');
  const [expected, setExpected] = useState<Dayjs | null>(dayjs().add(1, 'day').hour(9).minute(0).second(0));
  const [receiveRows, setReceiveRows] = useState<ReceiveRow[]>([emptyReceiveRow()]);
  const [shipRows, setShipRows] = useState<ShipRow[]>([emptyShipRow()]);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!show) return;
    fetchAll('/api/warehouses').then((list: Warehouse[]) => {
      setWarehouses(list);
      if (list.length > 0) setWarehouseId((current) => current || list[0].id);
    });
    setError('');
  }, [show]);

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
      setNotification(`Imported ${parsed.rows.length} rows from ${file.name}`);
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
      expectedDelivery: expected?.toDate().toISOString(),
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
    if (!warehouseId || !expected) {
      setError('Choose a warehouse and the expected time');
      return;
    }
    setSaving(true);
    try {
      const created = await api<{ id: number, dockId?: number }>('POST', '/api/loads', buildBody());
      setNotification(created.dockId ? `Created load ${created.id} at dock ${created.dockId}` : `Created load ${created.id}; no dock was free`);
      reset();
      onClose(created.id);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };

  const setReceive = (i: number, patch: Partial<ReceiveRow>) =>
    setReceiveRows((rows) => rows.map((row, j) => (i === j ? { ...row, ...patch } : row)));
  const setShip = (i: number, patch: Partial<ShipRow>) =>
    setShipRows((rows) => rows.map((row, j) => (i === j ? { ...row, ...patch } : row)));

  return (
    <Dialog open={show} maxWidth="lg" fullWidth onClose={() => onClose()}>
      <DialogTitle>New Load</DialogTitle>
      <DialogContent dividers>
        <Stack direction="row" spacing={2} sx={{ mb: 2, mt: 1 }}>
          <FormControl sx={{ minWidth: 160 }}>
            <InputLabel id="load-type">Type</InputLabel>
            <Select labelId="load-type" label="Type" value={type} onChange={(e) => setType(e.target.value as 'RECEIVING' | 'SHIPPING')}>
              <MenuItem value="RECEIVING">Receiving</MenuItem>
              <MenuItem value="SHIPPING">Shipping</MenuItem>
            </Select>
          </FormControl>
          <FormControl sx={{ minWidth: 180 }}>
            <InputLabel id="load-warehouse">Warehouse</InputLabel>
            <Select labelId="load-warehouse" label="Warehouse" value={warehouseId || ''} onChange={(e) => setWarehouseId(Number(e.target.value))}>
              {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
            </Select>
          </FormControl>
          <TextField label="Reference #" value={reference} onChange={(e) => setReference(e.target.value)} />
          <DateTimePicker label={type === 'RECEIVING' ? 'Expected arrival' : 'Departs'} value={expected} onChange={setExpected} />
        </Stack>

        <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 1 }}>
          <Typography variant="subtitle1" sx={{ flexGrow: 1 }}>
            {type === 'RECEIVING' ? 'Pallets and lots (one row per lot)' : 'Lines to ship'}
          </Typography>
          <input ref={fileInput} type="file" accept=".csv,.txt,text/csv" hidden onChange={handleImport} />
          <Button variant="outlined" onClick={() => fileInput.current?.click()}>Import CSV / ASN</Button>
          <Button onClick={() => (type === 'RECEIVING' ? setReceiveRows([...receiveRows, emptyReceiveRow()]) : setShipRows([...shipRows, emptyShipRow()]))}>
            Add row
          </Button>
        </Stack>

        {type === 'RECEIVING' ? (
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>Pallet scan code</TableCell><TableCell>SKU or GTIN</TableCell><TableCell>Qty</TableCell><TableCell>Unit</TableCell>
                <TableCell>Best by</TableCell><TableCell>Lot scan code</TableCell><TableCell />
              </TableRow>
            </TableHead>
            <TableBody>
              {receiveRows.map((row, i) => (
                <TableRow key={i}>
                  <TableCell><TextField size="small" value={row.palletScanCode} onChange={(e) => setReceive(i, { palletScanCode: e.target.value })} /></TableCell>
                  <TableCell><TextField size="small" value={row.sku} onChange={(e) => setReceive(i, { sku: e.target.value })} /></TableCell>
                  <TableCell><TextField size="small" type="number" sx={{ width: 90 }} value={row.qty} onChange={(e) => setReceive(i, { qty: Number(e.target.value) })} /></TableCell>
                  <TableCell><TextField size="small" sx={{ width: 70 }} placeholder="base" value={row.uom ?? ''} onChange={(e) => setReceive(i, { uom: e.target.value.toUpperCase() })} slotProps={{ htmlInput: { 'aria-label': 'Unit' } }} /></TableCell>
                  <TableCell><TextField size="small" type="date" value={row.bestByDate ?? ''} onChange={(e) => setReceive(i, { bestByDate: e.target.value })} /></TableCell>
                  <TableCell><TextField size="small" value={row.lotScanCode ?? ''} onChange={(e) => setReceive(i, { lotScanCode: e.target.value })} /></TableCell>
                  <TableCell><IconButton aria-label="Remove row" onClick={() => setReceiveRows(receiveRows.filter((_, j) => j !== i))}><DeleteIcon /></IconButton></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        ) : (
          <Table size="small">
            <TableHead>
              <TableRow><TableCell>SKU or GTIN</TableCell><TableCell>Qty</TableCell><TableCell>Unit</TableCell><TableCell /></TableRow>
            </TableHead>
            <TableBody>
              {shipRows.map((row, i) => (
                <TableRow key={i}>
                  <TableCell><TextField size="small" value={row.sku} onChange={(e) => setShip(i, { sku: e.target.value })} /></TableCell>
                  <TableCell><TextField size="small" type="number" sx={{ width: 110 }} value={row.qty} onChange={(e) => setShip(i, { qty: Number(e.target.value) })} /></TableCell>
                  <TableCell><TextField size="small" sx={{ width: 70 }} placeholder="base" value={row.uom ?? ''} onChange={(e) => setShip(i, { uom: e.target.value.toUpperCase() })} slotProps={{ htmlInput: { 'aria-label': 'Unit' } }} /></TableCell>
                  <TableCell><IconButton aria-label="Remove row" onClick={() => setShipRows(shipRows.filter((_, j) => j !== i))}><DeleteIcon /></IconButton></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        {error && <Alert severity="error" sx={{ mt: 2 }}>{error}</Alert>}
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onClose()}>Cancel</Button>
        <Button variant="contained" onClick={handleSave} disabled={saving}>Create load</Button>
      </DialogActions>
    </Dialog>
  );
}
