import React, { useState, useEffect } from 'react';
import {Alert, Button, Checkbox, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, FormControlLabel, InputLabel, Select, MenuItem, Input, FilledInput, TextField} from '@mui/material';
import { AuthUser, BaseProps, Storage, Dictionary, Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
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
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedShift, setSelectedShift] = useState<number>(1);
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const [storage, setStorage] = useState<Storage>({...value} as Storage);
  const [error, setError] = useState('');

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
      await api('PUT', `/api/warehouses/${warehouseId}/storage/${storage.id}`, body);
    } else {
      await api('POST', `/api/warehouses/${warehouseId}/storage`, body);
    }
  }

  useEffect(() => {
    // getUsers();
    getSettings();
    getWarehouses();
    setVisible(show);
    setStorage(value ? {...value} : {spaceType: 'SHELF', capacity: 1} as Storage);
    setError('');
  }, [show, value]);

  const handleSave = async () => {
    try {
      await saveStorage();
    } catch (e) {
      setError(errorMessage(e));
      return;
    }
    setVisible(false);
    onClose == null || onClose();
  };

  /** A whole number, or null when the field is blank. */
  const optionalInt = (text: string) => (text.trim() === '' ? null : parseInt(text, 10));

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
          <InputLabel htmlFor="storage-name">Name</InputLabel>
          <Input id="storage-name" placeholder='Enter shelf name' value={storage.name} onChange={(event) => setStorage({...storage, name: event.target.value})}></Input>
        </FormControl> 
        <FormControl style={{width: "200px"}}>            
          <InputLabel id="type-select-label">Type</InputLabel>
          <Select
            labelId="type-select-label"
            id="type-select"
            value={storage.spaceType || 'SHELF'}
            label="Type"
            onChange={(event) => setStorage({...storage, spaceType: String(event.target.value)})}
            data-test-id="type-select"
          >
            {/* CROSS_DOCK: a lane for cross-docked stock, never a putaway suggestion (design.md §17.8) */}
            {/* QUARANTINE: takes held stock only (design.md §16.4) */}
            {['SHELF', 'RACK', 'FLOOR', 'CROSS_DOCK', 'QUARANTINE'].map((t) => <MenuItem key={t} value={t}>{t.replace('_', '-')}</MenuItem>)}
          </Select>
        </FormControl>   
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-scan-code">Scan Code</InputLabel>
          <Input id="storage-scan-code" placeholder='Enter scan code' value={storage.scanCode} onChange={(event) => setStorage({...storage,scanCode: event.target.value})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-storage-region">Storage Region</InputLabel>
          <Input id="storage-storage-region" placeholder='Enter putaway region, e.g. A1' value={storage.storageRegion ?? ''} onChange={(event) => setStorage({...storage, storageRegion: event.target.value})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-shelf-width">Shelf Width</InputLabel>
          <Input id="storage-shelf-width" placeholder='Enter shelf width' value={storage.shelfWidth} onChange={(event) => setStorage({...storage, shelfWidth: parseFloat(event.target.value||"0")})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-shelf-height">Shelf Height</InputLabel>
          <Input id="storage-shelf-height" placeholder='Enter shelf height' value={storage.shelfHeight} onChange={(event) => setStorage({...storage, shelfHeight: parseFloat(event.target.value||"0")})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-shelf-depth">Shelf Depth</InputLabel>
          <Input id="storage-shelf-depth" placeholder='Enter shelf depth' value={storage.shelfDepth} onChange={(event) => setStorage({...storage, shelfDepth: parseFloat(event.target.value||"0")})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-temperature">Temperature</InputLabel>
          <Input id="storage-temperature" placeholder='Enter temperature' value={storage.temperture} onChange={(event) => setStorage({...storage, temperture: Number(event.target.value)})}></Input>
        </FormControl> 
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="storage-capacity-pallets">Capacity (pallets)</InputLabel>
          <Input id="storage-capacity-pallets" type="number" value={storage.capacity ?? 1} onChange={(event) => setStorage({...storage, capacity: parseInt(event.target.value || '0', 10)})}></Input>
        </FormControl>
        <div style={{display: 'flex', gap: '8px'}}>
          {(['mapX', 'mapY', 'mapWidth', 'mapHeight'] as const).map((field) => (
            <TextField key={field} margin='normal' size='small' type='number' label={`Map ${field.replace('map', '')}`}
              value={storage[field] ?? ''} onChange={(event) => setStorage({...storage, [field]: optionalInt(event.target.value)})} />
          ))}
        </div>
        <div style={{display: 'flex', gap: '8px', alignItems: 'center'}}>
          <TextField margin='normal' size='small' type='number' label='Level height' helperText='Shelf floor above the ground'
            value={storage.levelHeight ?? ''} onChange={(event) => setStorage({...storage, levelHeight: event.target.value === '' ? null : Number(event.target.value)})} />
          <TextField margin='normal' size='small' type='number' label='Max weight' helperText='Empty: not checked'
            value={storage.maxWeight ?? ''} onChange={(event) => setStorage({...storage, maxWeight: event.target.value === '' ? null : Number(event.target.value)})} />
          <FormControlLabel label='Slottable' control={<Checkbox checked={storage.slottable ?? true} onChange={(event) => setStorage({...storage, slottable: event.target.checked})} />} />
        </div>
        {error && <Alert severity="error">{error}</Alert>}
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={readyToSave}>Save</Button>
      </DialogActions>
    </Dialog>
  )
}
