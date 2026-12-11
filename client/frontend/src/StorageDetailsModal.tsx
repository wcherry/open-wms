import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, FormControlLabel, InputLabel, Select, MenuItem, Input, FilledInput, TextField} from '@mui/material';
import { AuthUser, BaseProps, Storage, Dictionary, Warehouse } from './schema';
import { create, fetchAll, update } from './service';
import { formatPhoneNumberLive, getDict } from './helper';

import Chip from '@mui/material/Chip';
import Autocomplete from '@mui/material/Autocomplete';

const skills = ["Forklift", "Pallet Jack", "Maintanice"]; 


interface StorageDetailsModalProps extends BaseProps {
  value : Storage | null;
  warehouseId: number;
  onClose?: Function;
  show: boolean;
}

export default function WorkerDetailsModal({
  value,
  warehouseId,
  onClose,
  show,
}: StorageDetailsModalProps) {
  const [visible, setVisible] = useState(show);
  const [readyToSave, setReadyToSave] = useState(false);
  const [settings, setSettings] = useState<Dictionary<Dictionary<string>> | null>(null);
  const [selectedType, setSelectedType] = useState<String>('SHELF');
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedShift, setSelectedShift] = useState<number>(1);
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const [storage, setStorage] = useState<Storage>({...value} as Storage);

  // const getUsers = async () => {
  //   const users = await fetchAll(`/api/users?filter=workers`);
  //   setUsers(users);
  // };

  const getSettings = async () => {
    const settings = await fetchAll(`/api/settings/warehouse`);
    setSettings(settings);
  };

  const getWarehouses = async () => {
    const warehouses = await fetchAll(`/api/warehouses`);
    setWarehouses(warehouses);
  };

  const saveStorage = async () => {
    const body = {...storage, spaceType: storage.spaceType || 'SHELF', warehouseId};
    if (storage.id) {
      await update(`/api/warehouses/${warehouseId}/storage/${storage.id}`, body);
    } else {
      await create(`/api/warehouses/${warehouseId}/storage`, body);
    }
  }

  useEffect(() => {
    // getUsers();
    getSettings();
    getWarehouses();
    setVisible(show);
    setStorage(value ? {...value} : {spaceType: 'SHELF'} as Storage);
  }, [show, value]);

  const handleSave = async () => {
    setVisible(false);
    await saveStorage();
    onClose == null || onClose();
  };

  const handleClose = () => {
    setVisible(false);
    onClose == null || onClose();
  };

  // const handleUserChange = (event: any) => {
  //   console.log("User changed to " + event.target.value);
  //   let user = users.filter((it) => event.target.value === it.username)[0];
  //   setSelectedUser(() => user);
  //   //setStorage({...worker, firstName: user.firstName, lastName: user.lastName});
  // }

  const handleRegisterUser = () => {
    console.log("Register user clicked")
  }

  const handleWarehouseChange = (event: any) => {
    let warehouse = event.target.value;
    console.log("Warehouse changed to " + warehouse);
    setSelectedWarehouse(() => parseInt(warehouse));
    //setSelectedWarehouse(parseInt(warehouse));
  }
  
  return (
    <Dialog open={visible} maxWidth="sm" fullWidth>
      <DialogTitle>{value ? "Update Shelf" : "Create New Shelf"}</DialogTitle>
      <DialogContent dividers>
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Name</InputLabel>
          <Input placeholder='Enter shelf name' value={storage.name} onChange={(event) => setStorage({...storage, name: event.target.value})}></Input>
        </FormControl> 
        <FormControl style={{width: "200px"}}>            
          <InputLabel id="type-select-label">Type</InputLabel>
          <Select
            labelId="type-select-label"
            id="type-select"
            value={selectedType}
            label="All"
            //onChange={handleTypeChange}
            data-test-id="type-select"
          >
            <MenuItem key="SHELF" value="SHELF">SHELF</MenuItem>
          </Select>
        </FormControl>   
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Scan Code</InputLabel>
          <Input placeholder='Enter scan code' value={storage.scanCode} onChange={(event) => setStorage({...storage,scanCode: event.target.value})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel id="region-label">Storage Region</InputLabel>
          <Input placeholder='Enter putaway region, e.g. A1' value={storage.storageRegion ?? ''} onChange={(event) => setStorage({...storage, storageRegion: event.target.value})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Shelf Width</InputLabel>
          <Input placeholder='Enter shelf width' value={storage.shelfWidth} onChange={(event) => setStorage({...storage, shelfWidth: parseFloat(event.target.value||"0")})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Shelf Height</InputLabel>
          <Input placeholder='Enter shelf height' value={storage.shelfHeight} onChange={(event) => setStorage({...storage, shelfHeight: parseFloat(event.target.value||"0")})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Shelf Depth</InputLabel>
          <Input placeholder='Enter shelf depth' value={storage.shelfDepth} onChange={(event) => setStorage({...storage, shelfDepth: parseFloat(event.target.value||"0")})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel id="name-label">Temperture</InputLabel>
          <Input placeholder='Enter temperature' value={storage.temperture} onChange={(event) => setStorage({...storage, temperture: Number(event.target.value)})}></Input>
        </FormControl> 
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={readyToSave}>Save</Button>
      </DialogActions>
    </Dialog>
  )
}
