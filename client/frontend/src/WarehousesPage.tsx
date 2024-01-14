import React, { useEffect, useState } from 'react';
import { Button} from '@material-ui/core';
import { BaseProps, WarehouseSummary } from './schema';
import { useNavigate } from "react-router-dom";
import { fetchAll } from './service';
import Title from './components/Title';
import BasicTable from './components/BasicTable';
import WarehouseCreateModal from './WarehouseCreateModel';
import PanelBar from './components/PanelBar';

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
      <PanelBar title={'Warehouses'} style={{flexDirection: "row"}}>
        <Button variant="contained" color="primary" onClick={() => setShowDetailsModal(true)} style={{marginRight: "24px"}}>Create New</Button>
      </PanelBar>
      <BasicTable headers={headers} rows={warehouses} onRowClick={handleWarehouseDetails} style={{height: "85vh"}}/>
    </div>
  );
}
