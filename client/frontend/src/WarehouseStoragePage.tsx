import React, {useState, useEffect} from 'react';
import { BaseProps, Storage } from './schema';
import { useNavigate, useLocation } from "react-router-dom";
import { Button } from '@material-ui/core';
import UserRegisterModal from './UserDeviceRegisterModal';
import Title from './components/Title';
import { fetchAll } from './service';
import BasicTable from './components/BasicTable';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import StorageDetailsModal from './StorageDetailsModal';


export default function WarehouseStoragePage(props : BaseProps) {
  const nav = useNavigate();
  const location=useLocation();


  const [loading, setLoading] = useState<boolean>(true);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [storages, setStorages] = useState<Storage[]>([]);
  const [index, setIndex] = useState<number>(0);
  
  const getWarehouseStorage = async () => {
    const s : Storage[] = await fetchAll(`/api/warehouse/${location.state.warehouseId}/storage`);
    setStorages(s);
  };

  useEffect(() => {
    console.log('Loading...');
    let p1 = getWarehouseStorage();
    Promise.all([p1]).then(() => setLoading(false));
    console.log('Loading done', location.state);
  }, [location.state.warehouseId]);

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

  const handleStorageDetails = (storage : any) => {
    console.log('Storage clicked', storage);
    setIndex(storage.id);
  }
  
  const handleCloseDetailsModal = (id: number) => {
    nav("/warehouse", {state:{warehouseId: id}});
  }
  
  return (
    <Page>
    <StorageDetailsModal value={storages ? storages[index] : {}} show={showDetailsModal} onClose={handleCloseDetailsModal} setNotification={props.setNotification}/>
    <PanelBar title="Warehouse Storage" style={{flexDirection: "row"}}>
      <Button variant="contained" color="primary" onClick={() => setShowDetailsModal(true)} style={{marginRight: "24px"}}>Create New</Button>
    </PanelBar>
    <BasicTable headers={headers} data={storages} onRowClick={handleStorageDetails} style={{height: "85vh"}}/>
    </Page>
  );
}



