import React, { useEffect, useState } from 'react';
import {FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import ExceptionsDetailsModal from './ExceptionDetailsModal';
import { BaseProps, Exception, Warehouse, ResolveAction} from './schema';
import { fetchAll, update } from './service';


export default function ExceptionsPage(props : BaseProps) {
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);
  const [exceptions, setExceptions] = useState<Exception[]>([]);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [selectedException, setSelectedException] = useState<Exception|null>(null);

  const getWarehouses = async () => {
    const warehouses = await fetchAll('/api/warehouses');
    setWarehouses(warehouses);
  };

  const getExceptions = async () => {
    console.log('Getting exceptions...', selectedWarehouse, selectedTimeframe);
    const exceptions = await fetchAll(`/api/exceptions?warehouseId=${selectedWarehouse}&timeframeId=${selectedTimeframe}`);
    setExceptions(exceptions);
  };

  useEffect(()=>{getExceptions()},
  [selectedWarehouse, selectedTimeframe])

  const resolveException = async (exception: Exception, resolveAction: ResolveAction) => {
    const response = await update('/api/exception', {exception, resolveAction: {actionId: resolveAction.actionId, refId: resolveAction.refId}})
    if(response.status == 'OK') props.setNotification('Successfully resolved exception');
  };

  useEffect(() => {
    console.log('Loading...');
    getWarehouses();
    getExceptions();
  }, []);

  const handleExceptionResolved = async (action: ResolveAction) => {
    setShowDetailsModal(false);
    if(selectedException){
      await resolveException(selectedException, action);
      await getExceptions();
    } else {
      props.setNotification('Unable to resolve exception, please refresh page and try again');
    }
  };

  const handleEditException = (ex: Exception) => {
    setSelectedException(ex);
    setShowDetailsModal(true);
  };

  const handleCloseDetailsModal = () => {
    setShowDetailsModal(false);
  };

  const handleWarehouseChange = (event: any) => {
    setSelectedWarehouse(() => event.target.value);
  }

  const handleTimeframeChange = (event: any) => {
    setSelectedTimeframe(event.target.value);
  }

  return (
      <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
        <ExceptionsDetailsModal value={selectedException} show={showDetailsModal} onSubmit={handleExceptionResolved} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/>
        <div style={{backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px"}}>
          <FormControl style={{width: "45%"}}>
            <InputLabel id="warehouse-select-label">Warehouse</InputLabel>
            <Select
              labelId="warehouse-select-label"
              id="warehouse-select"
              value={selectedWarehouse}
              label="All"
              onChange={handleWarehouseChange}
              data-test-id="warehouse-select"
            >
              <MenuItem value={0}>All</MenuItem>
              {warehouses.map(it => <MenuItem key={it.id} value={it.id}>{it.name}</MenuItem>)}
            </Select>
          </FormControl>
          <FormControl style={{paddingLeft: "24px", paddingRight: "24px", paddingTop: "18px"}}>
            <TextField placeholder={"search"}></TextField>
          </FormControl>
          <FormControl>
            <InputLabel id="timeframe-select-label">Timeframe</InputLabel>
            <Select
              labelId="timeframe-select-label"
              id="timeframe-select"
              value={selectedTimeframe}
              label="All"
              onChange={handleTimeframeChange}
              data-test-id="timeframe-select"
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
  );
}
