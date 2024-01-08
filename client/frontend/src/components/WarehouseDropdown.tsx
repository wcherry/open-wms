import { FormControl, InputLabel, MenuItem, Select } from '@material-ui/core';
import React, { useEffect, useState } from 'react';
import { Warehouse } from '../schema';
import { fetchAll } from '../service';

interface WarehouseDropdownProps {
    onWarehouseChange?: (Warehouse: any) => void;
}

const ALL_WAREHOUSES = {id: 0, name: 'All'};

const WarehouseDropdown: React.FC<WarehouseDropdownProps> = ({onWarehouseChange}) => {
    const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
    const [warehouses, setWarehouses] = useState<Warehouse[]>([]);

    const getWarehouses = async () => {
        const warehouses = await fetchAll('/api/warehouses');
        setWarehouses(warehouses);
    };

    useEffect(() => {
        getWarehouses();
        }, []);
    
    const handleWarehouseChange = (event: any) => {
        const id = event.target.value;
        setSelectedWarehouse(id);
        onWarehouseChange && onWarehouseChange(warehouses.find(it => it.id === id) || ALL_WAREHOUSES);
    }
    
    return (
        <FormControl style={{width: "45%", marginLeft: "24px"}}>
          <InputLabel id="demo-simple-select-label">Warehouse</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={selectedWarehouse}
            label="All"
            onChange={(event: any) => handleWarehouseChange(event)}
          >
            <MenuItem key={0} value={0}>All</MenuItem>
            {warehouses.map(it => <MenuItem key={it.id} value={it.id}>{it.name}</MenuItem>)}
          </Select>
        </FormControl>
    );
};

export default WarehouseDropdown;