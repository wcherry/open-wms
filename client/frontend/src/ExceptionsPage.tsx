import React, { useCallback, useEffect, useState } from 'react';
import {Button, FormControl, FormLabel, IconButton, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import axios from 'axios';
import CreateUserModal from './CreateUserModal';
import { BaseProps, Exception, Warehouse } from './schema';
import NavBar from './NavBar';
import Fab from '@material-ui/core/Fab';
// import {AddIcon} from '@material-ui/system';


export default function ExceptionsPage(props : BaseProps) {
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);
  const [exceptions, setExceptions] = useState<Exception[]>([]);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);

  const getWarehouses = async () => {
    const warehouses = await (await axios.get('/api/warehouses')).data;
    setWarehouses(warehouses);
  };

  const getExceptions = async () => {
    const exceptions = await (await axios.get('/api/exceptions', { params: {warehouseId: selectedWarehouse, timeframeId: selectedTimeframe}})).data;
    setExceptions(exceptions);
  };

  useEffect(()=>{getExceptions()},
  [selectedWarehouse, selectedTimeframe])

  const updateException = async (exception: Exception) => {
    try {
      await (
        await axios.put('/api/exception', exception)
      ).data;
      props.setNotification('Successfully updated exception');
    } catch (e: any) {
      console.log(e);
      props.setNotification(e.message);
    }
  };

  useEffect(() => {
    console.log('Loading...');
    getWarehouses();
    getExceptions();
  }, []);

  // const [showUserModal, setShowUserModal] = useState(false);
  
  // const [selectedUser, setSelectedUser] = useState<User | undefined>(undefined);  

  // const handleCreateUser = async (user: User) => {
  //   setShowUserModal(false);
  //   await createUser(user);
  //   await getUsers();
  // };

  const handleEditException = (u: Exception) => {
    // setSelectedE(u);
    // setShowUserModal(true);
  };

  // const handleCancelCreateUser = () => {
  //   setShowUserModal(false);
  // };

  // const handleShowCreateModal = () => {
  //   setShowUserModal(true);
  // };

  const handleWarehouseChange = (event: any) => {
    setSelectedWarehouse(() => event.target.value);
    //getExceptions();
  }

  const handleTimeframeChange = (event: any) => {
    setSelectedTimeframe(event.target.value);
    //getExceptions();
  }

  const handleHelp = () => {
    console.log("Help clicked")
  }


  return (
    <div style={{ display: 'flex', flexDirection: 'row' }}>
      <div style={{position: "fixed", right: "24px", top: "24px"}}>
        <Fab color="primary" aria-label="help" onClick={handleHelp}>
          <h1>?</h1>
        </Fab>
      </div>
      <NavBar />
      <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
        {/* <CreateUserModal value={selectedUser} show={showUserModal} onSubmit={handleCreateUser} onCancel={handleCancelCreateUser} setNotification={props.setNotification}/> */}
        <div style={{backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px"}}>
          <FormControl style={{width: "45%"}}>
            <InputLabel id="demo-simple-select-label">Warehouse</InputLabel>
            <Select
              labelId="demo-simple-select-label"
              id="demo-simple-select"
              value={selectedWarehouse}
              label="All"
              onChange={handleWarehouseChange}
            >
                      <MenuItem value={0}>All</MenuItem>
              {warehouses.map(it => <MenuItem value={it.id}>{it.name}</MenuItem>)}
            </Select>
          </FormControl>
          <FormControl style={{paddingLeft: "24px", paddingRight: "24px", paddingTop: "18px"}}>
            <TextField placeholder={"search"}></TextField>
          </FormControl>
          <FormControl>
            <InputLabel id="demo-simple-time-label">Timeframe</InputLabel>
            <Select
              labelId="demo-simple-time-label"
              id="demo-time-select"
              value={selectedTimeframe}
              label="All"
              onChange={handleTimeframeChange}
            >
                      <MenuItem value={0}>All</MenuItem>
                      <MenuItem value={1}>Last Day</MenuItem>
                      <MenuItem value={2}>Current Shift</MenuItem>
                      <MenuItem value={3}>Prior Shift</MenuItem>
            </Select>
          </FormControl>
          </div>
        <TableContainer component={Paper} style={{height: "82%"}}>
          <Table style={{ minWidth: "80%" }}>
            <TableHead>
              <TableRow>
                <TableCell>Id</TableCell>
                <TableCell>Status</TableCell>
                <TableCell>Message</TableCell>
                <TableCell>Timestamp</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {exceptions.map((it) => (
                <TableRow role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleEditException(it)} style={{ cursor: 'pointer' }}>
                  <TableCell component="th" scope="row">{it.id}</TableCell>
                  <TableCell>{it.status}</TableCell>
                  <TableCell>{it.message}</TableCell>
                  <TableCell>{it.timestamp?.toLocaleString()}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </TableContainer>
      </div>
    </div>
  );
}
