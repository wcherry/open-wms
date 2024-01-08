import React, { useEffect, useState } from 'react';
import { FormControl, Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Warehouse } from './schema';
import { formatShortDate } from './helper';
import { fetchAll } from './service';
import WarehouseDropdown from './components/WarehouseDropdown';
import TimeFrameDropdown from './components/TimeFrameDropdown';
import Title from './components/Title';
import SearchBar from './components/SearchBar';

export default function InventoryPage(props : BaseProps) {
  const [loading, setLoading] = useState<boolean>(true);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);
  const [inventory, setInventory] = useState<Inventory[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [selectedInventory, setSelectedInventory] = useState<Inventory|null>(null);
  
  const getInventory = async () => {
    const inventory = await fetchAll('/api/inventory', {warehouseId: selectedWarehouse, timeframeId: selectedTimeframe});
    setInventory(inventory);
  };

  useEffect(()=>{getInventory()},
  [selectedWarehouse, selectedTimeframe])

  useEffect(() => {
    console.log('Loading...');
    const p = getInventory();
    p.then(() => setLoading(false));
  }, []);

  const handleRefreshData = async () => {
    console.log('Refreshing...');

    setLoading(true);
    const p = getInventory();
    p.then(() => setLoading(false));
  }

  const handleCloseDetailsModal = () => {
    setShowDetailsModal(false);
  };

  const handleWarehouseChange = (warehouse: Warehouse) => {
    setSelectedWarehouse(() => warehouse.id);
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
        <Title>Inventory</Title>
        <WarehouseDropdown onWarehouseChange={handleWarehouseChange}/>
        <TimeFrameDropdown onTimeFrameChange={handleTimeframeChange}/>
        <SearchBar />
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
