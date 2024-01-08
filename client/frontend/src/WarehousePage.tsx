import React, { useCallback, useEffect, useState } from 'react';
import { Button, FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import { BaseProps, Inventory, Warehouse, WarehouseSummary } from './schema';
import { useNavigate, useLocation } from "react-router-dom";
import { fetchOne } from './service';
import Title from './components/Title';

export interface WarehousePageProps extends BaseProps {
}

export default function WarehousePage(props : WarehousePageProps) {
  const nav = useNavigate();
  const location=useLocation();

  const [loading, setLoading] = useState<boolean>(true);
  const [warehouse, setWarehouse] = useState<Warehouse>({} as Warehouse);
  
  const getWarehouse = async () => {
    const warehouse = await fetchOne(`/api/warehouse/${location.state.warehouseId}`);
    setWarehouse(warehouse);
  };

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouse();
    Promise.all([p1]).then(() => setLoading(false));
    console.log('Loading done', location.state);
  }, [location.state.warehouseId]);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%", backgroundColor: "white" }}>
      <Title>{location.state.warehouseId} Warehouse</Title>
    </div>
  );
}
