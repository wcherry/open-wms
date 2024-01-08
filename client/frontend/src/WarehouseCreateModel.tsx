import React, { useEffect, useState } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, FormControlLabel, InputLabel, Select, MenuItem, Input, FilledInput, TextField} from '@material-ui/core';
import { makeStyles } from '@material-ui/core/styles'; 
import { create } from './service';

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

interface WarehouseCreateModalProps{
  onClose?: Function;
  show: boolean;
}

export default function WarehouseCreateModal({
  onClose,
  show,
}: WarehouseCreateModalProps) {
  const classes = useStyles(); 
  const [visible, setVisible] = useState(show);
  const [warehouseName, setWarehouseName] = useState<String>("");

  useEffect(() => {
    setVisible(show);
  }, [show]);

  const saveWarehouse = async () => {
    return await create(`/api/warehouse`, {name: warehouseName});
  }

  const handleSave = async () => {
    setVisible(false);
    let {id} = await saveWarehouse();
    onClose == null || onClose(id);
  };

  const handleClose = () => {
    setVisible(false);
  };

  return (
    <Dialog open={visible} maxWidth="sm" fullWidth>
      <DialogTitle>{"Create New Warehouse"}</DialogTitle>
      <DialogContent dividers>
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Name</InputLabel>
          <Input placeholder='Enter warehouse name' value={warehouseName} onChange={(event) => setWarehouseName(event.target.value)}></Input>
        </FormControl> 
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={warehouseName.length < 3}>Save</Button>
      </DialogActions>
    </Dialog>
  )
}
