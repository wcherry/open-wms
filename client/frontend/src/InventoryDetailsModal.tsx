import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, TableContainer, Paper, Table, TableHead, TableRow, TableCell, TableBody} from '@material-ui/core';
import { makeStyles } from '@material-ui/core/styles'; 
import { BaseProps, Inventory, Lot } from './schema';
import axios from 'axios';
import { formatShortDate } from './helper';

const useStyles = makeStyles((theme) => ({ 
  root: { 
    textAlign: "center", 
    marginTop: "50px"
  }, 
  btns:{ 
      '& > *': { 
      margin: theme.spacing(1), 
    }, 
      marginTop: "40px"
  } 
})); 

interface InventoryDetailsModalProps extends BaseProps {
  value : Inventory | null;
  onCancel?: Function;
  show: boolean;
}

export default function InventoryDetailsModal({
  value,
  onCancel,
  show,
}: InventoryDetailsModalProps) {
  const classes = useStyles(); 
  const [visible, setVisible] = useState(show);
  const [lots, setLots] = useState<Lot[]>([]);

  const getInventoryLots = async () => {
    if(value){
      const lots = await (await axios.get(`/api/inventory/${value.id}/lots`)).data;
      setLots(lots);
    }
  };

  useEffect(() => {
    getInventoryLots();
    setVisible(show);
  }, [show, value]);

  const handleClose = () => {
    setVisible(false);
    onCancel == null || onCancel();
  };

  return (
    <Dialog open={visible}>
      <DialogTitle>Inventory Details</DialogTitle>
      <DialogContent dividers>
      <div><span>Item SKU</span><span>{value?.sku}</span></div>
      <div><span>Item Name</span><span>{value?.name}</span></div>
      <br/>
        <Table style={{ minWidth: "80%" }}>
          <TableHead>
            <TableRow>
              <TableCell>Lot-Id</TableCell>
              <TableCell>Quanity</TableCell>
              <TableCell>Pallet-Id</TableCell>
              <TableCell>Best By</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {lots.map((it) => (
              <TableRow key={it.lotId}>
                <TableCell component="th" scope="row">{it.id}</TableCell>
                <TableCell>{it.itemQty}</TableCell>
                <TableCell>{it.palletId}</TableCell>
                <TableCell>{formatShortDate(it.itemBestByDate)}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
      </DialogActions>
    </Dialog>
  )
}
