import React, { useEffect, useState } from 'react';
import { FormControl, Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@mui/material';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Warehouse } from './schema';
import { formatShortDate } from './helper';
import { fetchAll } from './service';
import WarehouseDropdown from './components/WarehouseDropdown';
import TimeFrameDropdown from './components/TimeFrameDropdown';
import Title from './components/Title';
import SearchBar from './components/SearchBar';
import PanelBar from './components/PanelBar';
import BasicTable from './components/BasicTable';
import Page from './components/Page';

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

  const headers = [
    { id: 'sku', label: 'SKU'},
    { id: 'name',label: 'Name'},
    { id: 'qtyDisplay', label: 'Quantity' },
    { id: 'numOfLots', label: 'Number of Lots'},
    { id: 'heldQty', label: 'On hold', format: (v: any) => (v ? String(v) : '') },
    { id: 'abcClass', label: 'Class', format: (v: any) => v ?? '' },
    { label: 'Best By', id: 'bestByDate', format: (v: any) => (v ? formatShortDate(v) : '—') },
  ];

  return (
    <Page>
      <InventoryDetailsModal value={selectedInventory} show={showDetailsModal} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/>
      <PanelBar title="Inventory">
        <WarehouseDropdown onWarehouseChange={handleWarehouseChange}/>
        <TimeFrameDropdown onTimeFrameChange={handleTimeframeChange}/>
        <SearchBar />
      </PanelBar>
      <BasicTable loading={loading} refreshData={handleRefreshData} headers={headers} data={inventory} onRowClick={handleInventoryDetails}/>
    </Page>
  );
}
