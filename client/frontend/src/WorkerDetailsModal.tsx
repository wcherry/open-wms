import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, FormControlLabel, InputLabel, Select, MenuItem, Input, FilledInput, TextField} from '@material-ui/core';
import { makeStyles } from '@material-ui/core/styles'; 
import { AuthUser, BaseProps, WorkerSummary, Worker, Dictionary, Warehouse } from './schema';
import { create, fetchAll } from './service';
import { formatPhoneNumberLive, getDict } from './helper';

import Chip from '@material-ui/core/Chip';
import Autocomplete from '@material-ui/lab/Autocomplete';
import UserRegisterModal from './UserDeviceRegisterModal';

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

interface WorkerDetailsModalProps extends BaseProps {
  value : WorkerSummary | null;
  onClose?: Function;
  show: boolean;
}

export default function WorkerDetailsModal({
  value,
  onClose,
  show,
}: WorkerDetailsModalProps) {
  const classes = useStyles(); 
  const [visible, setVisible] = useState(show);
  const [readyToSave, setReadyToSave] = useState(false);
  const [showUserRegisterModal, setShowUserRegisterModal] = useState(false);
  const [users, setUsers] = useState<AuthUser[]>([]);
  const [settings, setSettings] = useState<Dictionary<Dictionary<string>> | null>(null);
  const [selectedUser, setSelectedUser] = useState<AuthUser | null>(null);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedShift, setSelectedShift] = useState<number>(1);
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const [worker, setWorker] = useState<{phoneNumber: string, firstName: string,lastName: string}>({phoneNumber: '', firstName: '', lastName: ''});

  const getUsers = async () => {
    const users = await fetchAll(`/api/users?filter=workers`);
    setUsers(users);
  };

  const getSettings = async () => {
    const settings = await fetchAll(`/api/settings/warehouse`);
    setSettings(settings);
  };

  const getWarehouses = async () => {
    const warehouses = await fetchAll(`/api/warehouses`);
    setWarehouses(warehouses);
  };

  const saveWorker = async () => {
    const newWorker: Worker = {
      firstName: worker.firstName,
      lastName: worker.lastName,
      phoneNumber: worker.phoneNumber,
      skills: selectedSkills.join(","),
      defaultWarehouseId: selectedWarehouse,
      defaultShiftNumber: selectedShift,
      userId: selectedUser?.id || 0,
      emailAddress: selectedUser?.emailAddress || '',
      defaultRole: 'worker'
    }
    await create(`/api/worker`, newWorker);
  }

  useEffect(() => {
    getUsers();
    getSettings();
    getWarehouses();
    setVisible(show);
    if(value) {
      setWorker({phoneNumber: value.phoneNumber || '', firstName: value.firstName || '', lastName: value.lastName || ''});
    } else {
      setWorker({phoneNumber: '', firstName: '', lastName: ''});
    }
  }, [show, value]);

  const handleSave = async () => {
    setVisible(false);
    await saveWorker();
    onClose == null || onClose();
  };

  const handleClose = () => {
    setVisible(false);
    onClose == null || onClose();
  };

  const handleUserChange = (event: any) => {
    console.log("User changed to " + event.target.value);
    let user = users.filter((it) => event.target.value === it.username)[0];
    setSelectedUser(() => user);
    setWorker({...worker, firstName: user.firstName, lastName: user.lastName});
  }

  const handleRegisterUser = () => {
    console.log("Register user clicked");
    setShowUserRegisterModal(true);
  }

  const handlePhoneNumber = (event: any) => {
    let updatedWorker = {...worker}
    let phoneNumber = event.target.value;
    updatedWorker.phoneNumber = formatPhoneNumberLive(phoneNumber);
    setWorker(updatedWorker);    
  }

  const handleWarehouseChange = (event: any) => {
    let warehouse = event.target.value;
    console.log("Warehouse changed to " + warehouse);
    setSelectedWarehouse(() => parseInt(warehouse));
    //setSelectedWarehouse(parseInt(warehouse));
  }

  const handleShiftChange = (event: any) => {
    setSelectedShift(() => event.target.value);
  }

  const onTagsChange = (event: any, values: string[]) => {
    console.log("SKILLS:", values.join(","));
    setSelectedSkills(values);
  }
  
  return (
    <Dialog open={visible} maxWidth="sm" fullWidth>
      {/* <UserRegisterModal scanCode={''} workerId={0} show={showUserRegisterModal} onCancel={() => setShowUserRegisterModal(false)} /> */}
      <DialogTitle>{value ? `Update ${value.username}` : "Create New Worker"}</DialogTitle>
      <DialogContent dividers>
        <div>
          <FormControl style={{width: "200px"}}>
            <InputLabel id="user-select-label">User</InputLabel>
            <Select
              labelId="user-select-label"
              id="user-select"
              value={selectedUser?.username || ''}
              label="All"
              onChange={handleUserChange}
              data-test-id="user-select"
            >
              {users.map(it => <MenuItem key={it.username} value={it.username}>{it.username}</MenuItem>)}
            </Select>
          </FormControl>           
          <Button variant="contained" color="primary" onClick={handleRegisterUser} style={{verticalAlign: "bottom", marginLeft: "32px"}}>New User</Button>
          </div>
          <small><i>{selectedUser?.emailAddress || ''}</i></small>
          <FormControl fullWidth margin='normal'>
            <InputLabel id="user-first-name-label">First Name</InputLabel>
            <Input placeholder='Enter first name' value={worker.firstName} onChange={(event) => setWorker({...worker, firstName: event.target.value})}></Input>
          </FormControl> 
          <FormControl fullWidth margin='normal'>
            <InputLabel id="user-first-name-label">Last Name</InputLabel>
            <Input placeholder='Enter last name'  value={worker.lastName} onChange={(event) => setWorker({...worker, firstName: event.target.value})}></Input>
          </FormControl> 
          <FormControl fullWidth margin='normal'>
            <InputLabel id="user-first-name-label">Phone Number</InputLabel>
            <Input value={worker.phoneNumber} placeholder='Enter phone number' type='tel' onChange={handlePhoneNumber} />
          </FormControl>
          <FormControl style={{width: "240px"}}>
          <InputLabel id="demo-simple-select-label">Warehouse</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={selectedWarehouse}
            label="None"
            onChange={handleWarehouseChange}
          >
            <MenuItem key={0} value={0}>None</MenuItem>
            {warehouses.map(it => <MenuItem key={it.id} value={it.id}>{it.name}</MenuItem>)}
          </Select>
        </FormControl>
          <FormControl style={{width: "240px", marginLeft: "68px"}}>
            <InputLabel id="user-select-label">Shift</InputLabel>
            <Select
              labelId="shift-select-label"
              id="shift-select"
              value={selectedShift}
              // label="All"
              onChange={handleShiftChange}
              data-test-id="shift-select"
            >
              <MenuItem key={1} value={1}>{`Daytime   ${getDict(settings, selectedWarehouse.toString(), "shift_1_start_time")} - ${getDict(settings, selectedWarehouse.toString(), "shift_1_end_time")}`}</MenuItem>
              <MenuItem key={2} value={2}>{`Swing     ${getDict(settings, selectedWarehouse.toString(), "shift_2_start_time")} - ${getDict(settings, selectedWarehouse.toString(), "shift_2_end_time")}`}</MenuItem>
              <MenuItem key={3} value={3}>{`Overnight ${getDict(settings, selectedWarehouse.toString(), "shift_3_start_time")} - ${getDict(settings, selectedWarehouse.toString(), "shift_3_end_time")}`}</MenuItem>
            </Select>
          </FormControl>           
          {/* <FormControl fullWidth margin='normal'>
            <InputLabel id="user-first-name-label">Skills</InputLabel>
            <Input placeholder='Enter skills with comma between'  value={worker.lastName} onChange={(event) => setWorker({...worker, firstName: event.target.value})}></Input>
          </FormControl>  */}
          <Autocomplete
            multiple
            id="tags-standard"
            options={skills}
            //getOptionLabel={(option) => option.title}
            defaultValue={[]}
            onChange={onTagsChange}
            renderInput={(params) => (
              <TextField
                {...params}
                variant="standard"
                label="Skills..."
                placeholder="Add Skills..."
                onChange={(event) => console.log(`SKILLS2: ${event.target.value}`)}
              />
            )}
          />      
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={readyToSave}>Save</Button>
      </DialogActions>
    </Dialog>
  )
}
