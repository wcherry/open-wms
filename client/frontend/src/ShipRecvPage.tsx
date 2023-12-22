import React, { useEffect, useState } from 'react';
import axios from 'axios';
import NavBar from './NavBar';
import CreatePermissionModal from './CreatePermissonModal';
import { Button, TableContainer, TableHead, Table, TableCell, TableRow, TableBody, Paper, Fab } from '@material-ui/core';
import { BaseProps } from './schema';

type Permission = {
  id: number;
  name: string;
  active: boolean;
};

export default function ShipRecvPage({setNotification}: BaseProps) {
  const getPermissions = async () => {
    const permissions = await (await axios.get('/api/permissions')).data;
    setPermissions(permissions);
  };
  const empty_permissions: Permission[] = [];

  const [permissions, setPermissions] = useState<Permission[]>(empty_permissions);
  useEffect(() => {
    getPermissions();
  }, []);

  const [selectedPermission, setSelectedPermission] = useState<Permission | undefined>(undefined);

  const createPermission = async (name: string) => {
    try {
      await (
        await axios.post('/api/permission', { name, active: true })
      ).data;
      setNotification('Successfully created permission');
    } catch (e: any) {
      console.log(e);
      setNotification(e.message);
    }
  };


  const [showCreateModal, setShowCreateModal] = useState(false);

  const handleCreatePermission = async (text: string) => {
    setShowCreateModal(false);
    await createPermission(text);
    await getPermissions();
  };
  
  const handleEdit = (p: Permission) => {
    setSelectedPermission(p);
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
              <TableCell width={"20%"}>Date</TableCell>
              <TableCell width={"10%"}>Time</TableCell>
              <TableCell width={"10%"}>Dock</TableCell>
              <TableCell width={"10%"}>Pallets</TableCell>
              <TableCell width={"50%"}>Notes</TableCell>              
            </TableRow>
          </TableHead>
          <TableBody>
            <TableRow role="checkbox" tabIndex={-1} key={0} style={{ cursor: 'pointer' }}>
              <TableCell>2023-12-31</TableCell>
              <TableCell>11:15</TableCell>
              <TableCell>7</TableCell>
              <TableCell>22</TableCell>
              <TableCell>Extra special delivery</TableCell>
            </TableRow>
            {permissions.map((it) => (
              <TableRow role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleEdit(it)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{it.id}</TableCell>
                <TableCell>{it.name}</TableCell>
                <TableCell>{it.active.toString()}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
      <div style={{minWidth: "24px", height: "100vh"}}></div>
      <TableContainer component={Paper} style={{width: "100%"}}>
      <center><h1>Shipping</h1></center>
        <Table style={{ minWidth: 650 }}>
          <TableHead>
            <TableRow>
              <TableCell width={"20%"}>Date</TableCell>
              <TableCell width={"10%"}>Time</TableCell>
              <TableCell width={"10%"}>Dock</TableCell>
              <TableCell width={"10%"}>Pallets</TableCell>
              <TableCell width={"50%"}>Notes</TableCell>              
            </TableRow>
          </TableHead>
          <TableBody>
            <TableRow role="checkbox" tabIndex={-1} key={0} style={{ cursor: 'pointer' }}>
              <TableCell>2023-12-31</TableCell>
              <TableCell>11:15</TableCell>
              <TableCell>7</TableCell>
              <TableCell>22</TableCell>
              <TableCell>Extra special delivery</TableCell>
            </TableRow>
            {permissions.map((it) => (
              <TableRow role="checkbox" tabIndex={-1} key={it.id} onClick={() => handleEdit(it)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{it.id}</TableCell>
                <TableCell>{it.name}</TableCell>
                <TableCell>{it.active.toString()}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
    </div>
  </div>
  );
}
