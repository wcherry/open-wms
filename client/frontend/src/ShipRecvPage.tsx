import React, { useEffect, useState } from 'react';
import { TableContainer, TableHead, Table, TableCell, TableRow, TableBody, Paper, Fab } from '@material-ui/core';
import { BaseProps, Load } from './schema';
import {formatShortDate, formatShortTime} from './helper';
import { fetchOne } from './service';
import Title from './components/Title';
import ReceiveDetailsModal from './ReceiveDetailsModal';
import { minWidth } from '@mui/system';
import BasicTable from './components/BasicTable';
import Spacer from './components/Spacer';
import Page from './components/Page';

export default function ShipRecvPage({setNotification}: BaseProps) {
  const [incomingLoads, setIncomingLoads] = useState<Load[]>([]);
  const [outgoingLoads, setOutgoingLoads] = useState<Load[]>([]);
  const [refreshWhen, setRefreshWhen] = useState<Date>(new Date());
  const [showCreateModal, setShowCreateModal] = useState(false);
  const [selectedLoad, setSelectedLoad] = useState<Load | undefined>(undefined);

  const getLoads = async () => {
    const loads = await fetchOne('/api/loads');
    setIncomingLoads(loads.filter((it:Load)=>it.type==='RECEIVING'));
    setOutgoingLoads(loads.filter((it:Load)=>it.type==='SHIPPING'));
  };

  useEffect(() => {
    refreshData();
    const id = setInterval(function() {
      refreshData();
    }, 30*1000);  
    return () => clearInterval(id);
  }, []);

  const handleEdit = (p: Load) => {
    setSelectedLoad(p);
    setShowCreateModal(true);
    console.log("Edit clicked");
  };

  const handleHelp = () => {
    console.log("Help clicked")
  }

  const refreshData = async () =>{
    await getLoads();
    setRefreshWhen(new Date());
  }

  const headers = [
    {id: "id", label: "Load#", minWidth: "10%", format: (v: number) => v.toString().padStart(6,'0')},
    {id: "expectedDelivery", key: "expectedDeliveryDate", label: "Date", minWidth: "22%", format: (v: Date) => formatShortDate(v)},
    {id: "expectedDelivery", key: "expectedDeliveryTime", label: "Time", minWidth: "8%", format: (v: Date) => formatShortTime(v)},
    {id: "dock", label: "Dock", minWidth: "8%"},
    {id: "numberOfPallets", label: "Pallets", minWidth: "8%"},
    {id: "referenceNumber", label: "Notes", minWidth: "44%", format: (v: string) => v ? `Ref #${v}` :''},
  ];

  return (
    <Page display="row">
    {/* <div style={{ display: 'flex', flexDirection: 'row', marginTop: "20px", width: "70%"}}> */}
      <ReceiveDetailsModal value={selectedLoad} show={showCreateModal} onClose={() => setShowCreateModal(false)} />
      <TableContainer component={Paper}>
        <Title>Receiving</Title>
        <BasicTable headers={headers} data={incomingLoads} onRowClick={handleEdit} refreshData={refreshData} />
        <span>
        Last Updated: {refreshWhen.toLocaleTimeString()}
        </span>
      </TableContainer>
      <Spacer width="24px"/>
      <TableContainer component={Paper}>
        <Title>Shipping</Title>
        <BasicTable headers={headers} data={outgoingLoads} onRowClick={handleEdit} refreshData={refreshData} />
        <span>
        Last Updated: {refreshWhen.toLocaleTimeString()}
        </span>
      </TableContainer>
    {/* </div> */}
    </Page>
  );
}
