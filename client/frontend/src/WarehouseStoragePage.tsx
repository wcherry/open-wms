import React, {useState, useEffect} from 'react';
import { BaseProps, Storage } from './schema';
import { useParams } from "react-router";
import { Button } from '@mui/material';
import UserRegisterModal from './UserDeviceRegisterModal';
import Title from './components/Title';
import { fetchAll } from './service';
import BasicTable from './components/BasicTable';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import StorageDetailsModal from './StorageDetailsModal';


export default function WarehouseStoragePage(props : BaseProps) {
  const { warehouseId } = useParams();


  const [loading, setLoading] = useState<boolean>(true);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [storages, setStorages] = useState<Storage[]>([]);
  const [selected, setSelected] = useState<Storage | null>(null);
  
  const getWarehouseStorage = async () => {
    const s : Storage[] = await fetchAll(`/api/warehouses/${warehouseId}/storage`);
    setStorages(s);
  };

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouseStorage();
    Promise.all([p1]).then(() => setLoading(false));
    console.log('Loading done', warehouseId);
  }, [warehouseId]);

  const headers = [
    {id: 'id', label: 'Id'},
    {id: 'name', label: 'Name'},
    {id: 'spaceType', label: 'Type'},
    {id: 'shelfWidth', label: 'Width'},
    {id: 'shelfHeight', label: 'Height'},
    {id: 'shelfDepth', label: 'Depth'},
    {id: 'temperture', label: 'Temperture'},
  // scanCode?: string,
  // warehouseId?: number,
  ];

  const handleStorageDetails = (storage : Storage) => {
    setSelected(storage);
    setShowDetailsModal(true);
  }

  const handleCreateNew = () => {
    setSelected(null);
    setShowDetailsModal(true);
  }
  
  const handleCloseDetailsModal = () => {
    setShowDetailsModal(false);
    getWarehouseStorage();
  }
  
  return (
    <Page>
    <StorageDetailsModal value={selected} warehouseId={Number(warehouseId)} show={showDetailsModal} onClose={handleCloseDetailsModal} setNotification={props.setNotification}/>
    <PanelBar title="Warehouse Storage" style={{flexDirection: "row"}}>
      <Button variant="contained" color="primary" onClick={handleCreateNew} style={{marginRight: "24px"}}>Create New</Button>
    </PanelBar>
    <BasicTable headers={headers} data={storages} onRowClick={handleStorageDetails} style={{height: "85vh"}}/>
    </Page>
  );
}



