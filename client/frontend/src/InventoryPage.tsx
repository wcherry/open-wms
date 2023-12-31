import React, { useEffect, useState } from 'react';
import { FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Warehouse } from './schema';
import { formatShortDate } from './helper';
import { fetchAll } from './service';

export default function InventoryPage(props : BaseProps) {
  const [loading, setLoading] = useState<boolean>(true);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);
  const [inventory, setInventory] = useState<Inventory[]>([]);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [selectedInventory, setSelectedInventory] = useState<Inventory|null>(null);
  
  const getWarehouses = async () => {
    try{
      const warehouses = await fetchAll('/api/warehouses');
      setWarehouses(warehouses);
    } catch(error){
      console.log(error);
    }
  };

  const getInventory = async () => {
    const exceptions = await fetchAll('/api/inventory', { params: {warehouseId: selectedWarehouse, timeframeId: selectedTimeframe}});
    setInventory(exceptions);
  };

  useEffect(()=>{getInventory()},
  [selectedWarehouse, selectedTimeframe])

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouses();
    let p2 = getInventory();
    Promise.all([p1, p2]).then(() => setLoading(false));
  }, []);

  const handleRefreshData = async () => {
    console.log('Refreshing...');

    setLoading(true);
    let p1 = getWarehouses();
    let p2 = getInventory();
    Promise.all([p1, p2]).then(() => setLoading(false));
  }

  const handleCloseDetailsModal = () => {
    setShowDetailsModal(false);
  };

  const handleWarehouseChange = (event: any) => {
    setSelectedWarehouse(() => event.target.value);
  }

  const handleTimeframeChange = (event: any) => {
    setSelectedTimeframe(event.target.value);
  }

  const handleInventoryDetails = (i : Inventory) => {
    setSelectedInventory(i);
    setShowDetailsModal(true);
  }

  const handleHelp = () => {
    console.log("Help clicked")
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
      <InventoryDetailsModal value={selectedInventory} show={showDetailsModal} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/>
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
                    <MenuItem key={0} value={0}>All</MenuItem>
            {warehouses.map(it => <MenuItem key={it.id} value={it.id}>{it.name}</MenuItem>)}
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
              <TableCell>SKU</TableCell>
              <TableCell>Name</TableCell>
              <TableCell>Quanity</TableCell>
              <TableCell>Number of Lots</TableCell>
              <TableCell>Best By</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
          {inventory.length === 0 && loading === false ?
          (<TableRow key={-1} onClick={handleRefreshData} style={{ cursor: 'pointer' }}>
                <TableCell colSpan={5} component="th" scope="row" align='center'>No Data Found, Click to Refresh</TableCell>
                </TableRow>) :

            inventory.map((it) => (
              <TableRow role="checkbox" tabIndex={-1} key={it.sku} onClick={() => handleInventoryDetails(it)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{it.sku}</TableCell>
                <TableCell>{it.name}</TableCell>
                <TableCell>{it.itemQty}</TableCell>
                <TableCell>{it.numOfLots}</TableCell>
                <TableCell>{formatShortDate(it.bestByDate)}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
    </div>
  );
}
