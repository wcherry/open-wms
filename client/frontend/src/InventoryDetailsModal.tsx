import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, Table, TableHead, TableRow, TableCell, TableBody, Tab, Tabs} from '@mui/material';
import { BaseProps, Inventory, Lot } from './schema';
import { fetchOne } from './service';
import { formatShortDate } from './helper';
import InventoryMovements from './InventoryMovements';
import ItemUnits from './ItemUnits';
import ItemFreightForm from './ItemFreightForm';
import { AdjustableLot, AdjustLotDialog } from './Adjustments';
import { HoldChips, PlaceHoldDialog } from './Quality';
import { MovableLot, MoveLotDialog } from './Moves';
import { useAuth } from './auth';


interface InventoryDetailsModalProps extends BaseProps {
  value : Inventory | null;
  onCancel?: Function;
  show: boolean;
}

export default function InventoryDetailsModal({
  value,
  onCancel,
  show,
  setNotification,
}: InventoryDetailsModalProps) {
  const [visible, setVisible] = useState(show);
  const [lots, setLots] = useState<Lot[]>([]);
  const [tab, setTab] = useState(0);
  const [adjusting, setAdjusting] = useState<AdjustableLot | null>(null);
  const [holding, setHolding] = useState<number | null>(null);
  const [moving, setMoving] = useState<MovableLot | null>(null);
  const { can } = useAuth();

  const getInventoryLots = async () => {
    if(value){
      const lots = await fetchOne(`/api/inventory/${value.sku}/lots`);
      setLots(lots);
    }
  };

  useEffect(() => {
    getInventoryLots();
    setVisible(show);
    setTab(0);
  }, [show, value]);

  const handleClose = () => {
    setVisible(false);
    onCancel == null || onCancel();
  };

  return (
    <Dialog open={visible} maxWidth="md" fullWidth>
      <DialogTitle>Inventory Details</DialogTitle>
      <DialogContent dividers>
      <div><span>Item SKU</span><span>{value?.sku}</span></div>
      <div><span>Item Name</span><span>{value?.name}</span></div>
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 1 }}>
        <Tab label="Lots" />
        <Tab label="Movements" />
        <Tab label="Units" />
        <Tab label="Freight" />
      </Tabs>
      {tab === 3 && value ? <ItemFreightForm sku={value.sku} /> : tab === 2 && value ? <ItemUnits sku={value.sku} /> : tab === 1 && value ? <InventoryMovements sku={value.sku} /> : (
        <Table style={{ minWidth: "80%" }}>
          <TableHead>
            <TableRow>
              <TableCell>Lot-Id</TableCell>
              <TableCell>Quantity</TableCell>
              <TableCell>Pallet-Id</TableCell>
              <TableCell>Best By</TableCell>
              <TableCell />
            </TableRow>
          </TableHead>
          <TableBody>
            {lots.map((it) => (
              <TableRow key={it.lotId}>
                <TableCell component="th" scope="row">{it.id}</TableCell>
                <TableCell>{(it as any).qtyDisplay ?? it.itemQty} <HoldChips holds={(it as any).holds} /></TableCell>
                <TableCell>{it.palletId}</TableCell>
                <TableCell>{formatShortDate(it.itemBestByDate)}</TableCell>
                <TableCell>
                  <Button size="small" onClick={() => setAdjusting({ id: it.id, sku: value?.sku ?? '', qty: it.itemQty, scanCode: it.scanCode })}>Adjust</Button>
                  {(it as any).status === 'STORED' && <Button size="small" onClick={() => setMoving({ id: it.id, sku: value?.sku ?? '', qty: it.itemQty })}>Move</Button>}
                  {can('MANAGE_QUALITY') && <Button size="small" color="warning" onClick={() => setHolding(it.id)}>Hold</Button>}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
      </DialogContent>
      <AdjustLotDialog lot={adjusting} onClose={() => setAdjusting(null)}
        onDone={(a) => { setNotification?.(a.status === 'POSTED' ? `Adjusted ${a.sku} by ${a.qtyDelta}` : `The ${a.sku} adjustment waits for approval`); getInventoryLots(); }} />
      <MoveLotDialog lot={moving} onClose={() => setMoving(null)}
        onDone={(r) => { setNotification?.(`Moved ${r.lots.map((l) => `${l.qty} ${l.sku}`).join(', ')} to ${r.to.name}`); getInventoryLots(); }} />
      <PlaceHoldDialog open={holding !== null} preset={{ scopeType: 'LOT', scopeId: holding ?? undefined }} onClose={() => setHolding(null)}
        onDone={(h) => { setNotification?.(`Placed a hold on ${h.scopeLabel}`); getInventoryLots(); }} />
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
      </DialogActions>
    </Dialog>
  )
}
