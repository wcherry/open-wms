import React, {useState, useEffect} from 'react';
import { BaseProps, Storage } from './schema';
import { useParams, useSearchParams } from "react-router";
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
  // ?storage=<id> opens that location (the layout's 3D view links here).
  const [searchParams, setSearchParams] = useSearchParams();
  const openId = Number(searchParams.get('storage')) || null;


  const [loading, setLoading] = useState<boolean>(true);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [storages, setStorages] = useState<Storage[]>([]);
  const [selected, setSelected] = useState<Storage | null>(null);
  
  const getWarehouseStorage = async () => {
    const s : Storage[] = await fetchAll(`/api/warehouses/${warehouseId}/storage`);
    setStorages(s);
    return s;
  };

  useEffect(() => {
    console.log('Loading...');
    getWarehouseStorage().then((s) => {
      setLoading(false);
      const linked = openId ? s.find((x) => x.id === openId) : undefined;
      if (linked) {
        setSelected(linked);
        setShowDetailsModal(true);
      }
    });
    console.log('Loading done', warehouseId);
  }, [warehouseId]);

  const headers = [
    {id: 'id', label: 'Id'},
    {id: 'name', label: 'Name'},
    {id: 'spaceType', label: 'Type'},
    {id: 'shelfWidth', label: 'Width'},
    {id: 'shelfHeight', label: 'Height'},
    {id: 'shelfDepth', label: 'Depth'},
    {id: 'temperture', label: 'Temperature'},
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
    if (openId) setSearchParams({}, { replace: true });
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



