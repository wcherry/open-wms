import React, { useCallback, useEffect, useState } from 'react';
import { Button, FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Warehouse, WarehouseSummary } from './schema';
import NavBar from './NavBar';
import Fab from '@material-ui/core/Fab';
import { formatShortDate } from './helper';
import { useNavigate } from "react-router-dom";
import { fetchAll } from './service';
import Title from './components/Title';
import BasicTable from './components/BasicTable';
import WarehouseCreateModal from './WarehouseCreateModel';

export default function WarehousesPage(props : BaseProps) {
  const nav = useNavigate();
  const [loading, setLoading] = useState<boolean>(true);
  const [warehouses, setWarehouses] = useState<WarehouseSummary[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  
  const getWarehouses = async () => {
    const warehouses = await fetchAll('/api/warehouses/summary');
    setWarehouses(warehouses);
  };

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouses();
    Promise.all([p1]).then(() => setLoading(false));
  }, []);

  const handleCloseDetailsModal = (id: number) => {
    nav("/warehouse", {state:{warehouseId: id}});
  }

  const headers = [
    {id: 'id', label: 'Id'},
    {id: 'name', label: 'Name'},
    {id: 'address', label: 'Address'},
  ];

  const handleWarehouseDetails = (warehouse : any) => {
    nav("/warehouse", {state:{warehouseId: warehouse.id}});
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
      <WarehouseCreateModal show={showDetailsModal} onClose={handleCloseDetailsModal} />
      <div style={{display: "flex", justifyContent: "space-between", backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px"}}>
        <Title>Warehouses</Title>
        <Button variant="contained" color="primary" onClick={() => setShowDetailsModal(true)} style={{marginRight: "24px"}}>Create New</Button>
      </div>
      <BasicTable headers={headers} rows={warehouses} onRowClick={handleWarehouseDetails}/>
    </div>
  );
}
