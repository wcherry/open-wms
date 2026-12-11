import React, { useCallback, useEffect, useState } from 'react';
import { Button, FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@mui/material';
import { BaseProps, Inventory, Warehouse, WarehouseSummary } from './schema';
import { useNavigate, useParams } from "react-router";
import { fetchOne } from './service';
import Title from './components/Title';

export interface WarehousePageProps extends BaseProps {
}

export default function WarehousePage(props : WarehousePageProps) {
  const nav = useNavigate();
  const { warehouseId } = useParams();

  const [loading, setLoading] = useState<boolean>(true);
  const [warehouse, setWarehouse] = useState<Warehouse>({} as Warehouse);
  
  const getWarehouse = async () => {
    const warehouse = await fetchOne(`/api/warehouses/${warehouseId}?embed=address`);
    setWarehouse(warehouse);
  };

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouse();
    Promise.all([p1]).then(() => setLoading(false));
    console.log('Loading done', warehouseId);
  }, [warehouseId]);

  const handleWarehouseStorage = () => {
    console.log('Warehouse Storage clicked');
    nav(`/warehouse/${warehouseId}/storage`);
  }


  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%", backgroundColor: "white" }}>
      <Title>{warehouse.name}</Title>
      <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'space-between', padding: "10px" }}>
        <TextField label="Street 1" value={warehouse.address?.street1 || ''} disabled />
        <TextField label="Street 2" value={warehouse.address?.street2 || ''} disabled />
        <TextField label="City" value={warehouse.address?.city || ''} disabled />
        <TextField label="State" value={warehouse.address?.state || ''} disabled />
        <TextField label="Zip" value={warehouse.address?.postalCode || ''} disabled />
    </div>
    <Button variant="contained" color="primary" onClick={handleWarehouseStorage}>View Storage</Button>
  </div>
  );
}

