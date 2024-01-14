import React, { useEffect, useState } from 'react';
import { Button, FormControl, IconButton, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, WorkerSummary, Warehouse } from './schema';
import { formatShortDate } from './helper';
import { fetchAll } from './service';
import WorkerDetailsModal from './WorkerDetailsModal';
import { useNavigate } from 'react-router';

import CalendarMonth from '@mui/icons-material/CalendarMonth';
import Phone from '@mui/icons-material/MobileScreenShareRounded';
import { visuallyHidden } from '@mui/utils';
import UserRegisterModal from './UserDeviceRegisterModal';
import { WifiPassword } from '@mui/icons-material';

export default function WorkersPage(props : BaseProps) {
  const [loading, setLoading] = useState<boolean>(true);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [workers, setWorkers] = useState<WorkerSummary[]>([]);
  const [selectedWorker, setSelectedWorker] = useState<WorkerSummary | null>(null);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [visible, setVisible] = useState(false);
  const [workerId, setWorkerId] = useState<number | null>(null);

  const nav = useNavigate();
  
  const getWorkers = async () => {
    const workers = await fetchAll(`/api/warehouses/${selectedWarehouse}/workers`);
    setWorkers(workers);
  };

  const getWarehouses = async () => {
    const warehouses = await fetchAll('/api/warehouses');
    setWarehouses(warehouses);
  };

  useEffect(()=>{getWorkers()},
  [selectedWarehouse])

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouses();
    let p2 = getWorkers();
    Promise.all([p1, p2]).then(() => setLoading(false));
  }, []);

  const handleRefreshData = async () => {
    console.log('Refreshing...');

    setLoading(true);
    let p1 = getWarehouses();
    let p2 = getWorkers();
    Promise.all([p1, p2]).then(() => setLoading(false));
  }

  const handleCloseDetailsModal = () => {
    setShowDetailsModal(false);
    handleRefreshData()
  };

  const handleWarehouseChange = (event: any) => {
    setSelectedWarehouse(() => event.target.value);
  }

  const handleAddWorker = () => {
    setShowDetailsModal(true);
  }

  const handleWorkerDetails = (i : WorkerSummary) => {
    setSelectedWorker(i);
    setShowDetailsModal(true);
  }

  const handleHelp = () => {
    console.log("Help clicked")
  }

  const handleDeviceRegister = (event: any, workerId : number | undefined) => {
    const worker = workers.find(it => it.id === workerId);
    console.log("Device Register", workerId, worker);
    setSelectedWorker(worker || null);
    setVisible(true);
    event.stopPropagation();
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
      <WorkerDetailsModal value={selectedWorker} show={showDetailsModal} onClose={handleCloseDetailsModal} setNotification={props.setNotification}/>
      {selectedWorker ? <UserRegisterModal value={selectedWorker} show={visible} onCancel={() => setVisible(false)} /> : ''}
      <div style={{display: "flex", backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px"}}>
        <FormControl style={{width: "45%"}}>
          <InputLabel id="demo-simple-select-label">Warehouse</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={selectedWarehouse}
            label="All"
            onChange={handleWarehouseChange}
          >
                    <MenuItem key={0} value={0}>All</MenuItem>
            {warehouses.map(it => <MenuItem key={it.id} value={it.id}>{it.name}</MenuItem>)}
          </Select>
        </FormControl>
        <FormControl style={{paddingLeft: "24px", paddingRight: "24px", paddingTop: "18px"}}>
          <TextField placeholder={"search"}></TextField>
        </FormControl>
        <Button variant="contained" color="primary" style={{height: "40px", marginTop: "8px", marginLeft: "auto"}} onClick={handleAddWorker}>Add Worker</Button>
        </div>
      <TableContainer component={Paper} style={{height: "82%"}}>
        <Table style={{ minWidth: "80%" }}>
          <TableHead>
            <TableRow>
              <TableCell>Username</TableCell>
              <TableCell>Name</TableCell>
              <TableCell>Warehouse</TableCell>
              <TableCell>Shift</TableCell>
              <TableCell>Role</TableCell>
              <TableCell>Skills</TableCell>
              <TableCell></TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
          {workers.length === 0 && loading === false ?
          (<TableRow key={-1} onClick={handleRefreshData} style={{ cursor: 'pointer' }}>
                <TableCell colSpan={5} component="th" scope="row" align='center'>No Data Found, Click to Refresh</TableCell>
                </TableRow>) :

            workers.map((it) => (
              <TableRow role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleWorkerDetails(it)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{it.username}</TableCell>
                <TableCell>{it.lastName}, {it.firstName}</TableCell>
                <TableCell>{it.warehouse}</TableCell>
                <TableCell>{it.shift}</TableCell>
                <TableCell>{it.role}</TableCell>
                <TableCell>{it.skills}</TableCell>
                <TableCell size='small'><Phone onClick={(event) => handleDeviceRegister(event, it.id)}/></TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
    </div>
  );
}
