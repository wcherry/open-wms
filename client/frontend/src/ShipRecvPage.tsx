import React, { useEffect, useState } from 'react';
import axios from 'axios';
import NavBar from './NavBar';
import CreateLoadModal from './ExceptionDetailsModal';
import { Button, TableContainer, TableHead, Table, TableCell, TableRow, TableBody, Paper, Fab } from '@material-ui/core';
import { BaseProps, Load } from './schema';
import {formatShortDate, formatShortTime} from './helper';

export default function ShipRecvPage({setNotification}: BaseProps) {
  const [incomingLoads, setIncomingLoads] = useState<Load[]>([]);
  const [outgoingLoads, setOutgoingLoads] = useState<Load[]>([]);
  const [refreshWhen, setRefreshWhen] = useState<Date>(new Date());

  const getLoads = async () => {
    const loads = await (await axios.get('/api/loads')).data;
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

  const [selectedLoad, setSelectedLoad] = useState<Load | undefined>(undefined);

  const createLoad = async (name: string) => {
    try {
      await (
        await axios.post('/api/load', { name, active: true })
      ).data;
      setNotification('Successfully created load');
    } catch (e: any) {
      console.log(e);
      setNotification(e.message);
    }
  };


  const [showCreateModal, setShowCreateModal] = useState(false);

  const handleCreateLoad = async (text: string) => {
    setShowCreateModal(false);
    await createLoad(text);
    await getLoads();
  };
  
  const handleEdit = (p: Load) => {
    setSelectedLoad(p);
    setShowCreateModal(true);
  };

  const handleCancelCreate = () => {
    setShowCreateModal(false);
  };

  const handleShowCreateModal = () => {
    setShowCreateModal(true);
  };

  const handleHelp = () => {
    console.log("Help clicked")
  }

  const refreshData = async () =>{
    await getLoads();
    setRefreshWhen(new Date());
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'row' }}>
      <div style={{position: "fixed", right: "24px", top: "24px"}}>
        <Fab color="primary" aria-label="help" onClick={handleHelp}>
          <h1>?</h1>
        </Fab>
      </div>
    <NavBar />
    <div style={{ display: 'flex', flexDirection: 'row', marginTop: "20px"}}>
      <TableContainer component={Paper} style={{width: "100%"}}>
        <center><h1>Receiving</h1></center>
        <Table style={{ minWidth: 650 }}>
          <TableHead>
            <TableRow>
              <TableCell width={"10%"}>Load#</TableCell>
              <TableCell width={"22%"}>Date</TableCell>
              <TableCell width={"8%"}>Time</TableCell>
              <TableCell width={"8%"}>Dock</TableCell>
              <TableCell width={"8%"}>Pallets</TableCell>
              <TableCell width={"44%"}>Notes</TableCell>              
            </TableRow>
          </TableHead>
          <TableBody>
            {incomingLoads.map((it) => (
              <TableRow role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleEdit(it)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{it.id.toString().padStart(6,'0')}</TableCell>
                <TableCell>{formatShortDate(it.expectedDelivery)}</TableCell>
                <TableCell>{formatShortTime(it.expectedDelivery)}</TableCell>
                <TableCell>{it.dock}</TableCell>
                <TableCell>{it.numberOfPallets}</TableCell>
                <TableCell>{it.referenceNumber ? `Ref #${it.referenceNumber}` :''}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        <span>
        Last Updated: {refreshWhen.toLocaleTimeString()}
        </span>
      </TableContainer>
      <div style={{minWidth: "24px", height: "100vh"}}></div>
      <TableContainer component={Paper} style={{width: "100%"}}>
      <center><h1>Shipping</h1></center>
        <Table style={{ minWidth: 650 }}>
          <TableHead>
            <TableRow>
              <TableCell width={"10%"}>Load#</TableCell>
              <TableCell width={"22%"}>Date</TableCell>
              <TableCell width={"8%"}>Time</TableCell>
              <TableCell width={"8%"}>Dock</TableCell>
              <TableCell width={"8%"}>Pallets</TableCell>
              <TableCell width={"44%"}>Notes</TableCell>              
            </TableRow>
          </TableHead>
          <TableBody>
          {outgoingLoads.map((it) => (
              <TableRow role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleEdit(it)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{it.id.toString().padStart(6,'0')}</TableCell>
                <TableCell>{formatShortDate(it.expectedDelivery)}</TableCell>
                <TableCell>{formatShortTime(it.expectedDelivery)}</TableCell>
                <TableCell>{it.dock}</TableCell>
                <TableCell>{it.numberOfPallets}</TableCell>
                <TableCell>{it.referenceNumber ? `Ref #${it.referenceNumber}` :''}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        <span>
        Last Updated: {refreshWhen.toLocaleTimeString()}
        </span>
      </TableContainer>
    </div>
  </div>
  );
}
