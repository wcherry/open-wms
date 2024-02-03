import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, FormControlLabel, InputLabel, Select, MenuItem, Input, FilledInput, TextField} from '@material-ui/core';
import { makeStyles } from '@material-ui/core/styles'; 
import { AuthUser, BaseProps, WorkerSummary, Worker, Dictionary, Warehouse, Load, Pallet, Lot } from './schema';
import { create, fetchAll } from './service';
import { formatPhoneNumberLive, getDict } from './helper';
import { TableContainer, TableHead, Table, TableCell, TableRow, TableBody, Paper, Fab } from '@material-ui/core';

import Autocomplete from '@material-ui/lab/Autocomplete';
import BarCode from './components/BarCode';
import BasicTable from './components/BasicTable';

const skills = ["Forklift", "Pallet Jack", "Maintanice"]; 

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

interface ReceiveDetailsModalProps {
  value : Load | undefined;
  onClose?: Function;
  show: boolean;
}

export default function ReceiveDetailsModal({
  value,
  onClose,
  show,
}: ReceiveDetailsModalProps) {
  const classes = useStyles(); 
  const [visible, setVisible] = useState(show);
  const [pallets, setPallets] = useState<Pallet[]>([]);

  useEffect(() => {
    setVisible(show);
    if(value) getPalletsForLoad(value.id);
  }, [show, value]);

  const getPalletsForLoad = async (loadId: number) => {
    const pallets = await fetchAll(`/api/load/${loadId}/pallets`);
    console.log("Pallets for load", pallets);
    setPallets(pallets);
  }

  const handleClose = () => {
    setVisible(false);
    setPallets([]);
    onClose == null || onClose();
  };

  const headers = [
    {id: "id", label: "Pallet-Id"}, 
    {id: "lots", label: "Lots", format: (value: Array<Lot>) => value.map((it) => `${it.id} (${it.sku})`).join(", ")}, 
    {id: "scanCode", label: "Bar Code", minWidth: 180, format: (value: string) => <BarCode uuid={value} />}, 
  ];
  
  return (
    <Dialog open={visible} maxWidth="md" fullWidth>
      <DialogTitle>Load Details</DialogTitle>
      <DialogContent dividers>
        <div>
          <BasicTable headers={headers} data={pallets} />
        </div>
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
      </DialogActions>
    </Dialog>
  )
}
