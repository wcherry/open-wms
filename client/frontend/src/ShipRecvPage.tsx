import React, { useEffect, useState } from 'react';
import { Button, FormControlLabel, Paper, Stack, Switch, TableContainer } from '@mui/material';
import { BaseProps, Load } from './schema';
import { formatShortDate, formatShortTime } from './helper';
import { fetchOne } from './service';
import Title from './components/Title';
import LoadDetailsModal, { StatusChip } from './LoadDetailsModal';
import CreateLoadModal from './CreateLoadModal';
import BasicTable from './components/BasicTable';
import Spacer from './components/Spacer';
import Page from './components/Page';

const FINISHED = ['COMPLETED', 'CANCELLED'];

export default function ShipRecvPage({ setNotification }: BaseProps) {
  const [loads, setLoads] = useState<Load[]>([]);
  const [refreshWhen, setRefreshWhen] = useState<Date>(new Date());
  const [showDetails, setShowDetails] = useState(false);
  const [showCreate, setShowCreate] = useState(false);
  const [showFinished, setShowFinished] = useState(false);
  const [selectedLoad, setSelectedLoad] = useState<Load | undefined>(undefined);

  const refreshData = async () => {
    setLoads(await fetchOne('/api/loads', undefined, []));
    setRefreshWhen(new Date());
  };

  useEffect(() => {
    refreshData();
    const id = setInterval(refreshData, 30 * 1000);
    return () => clearInterval(id);
  }, []);

  const handleOpen = (load: Load) => {
    setSelectedLoad(load);
    setShowDetails(true);
  };

  const visible = loads.filter((it) => showFinished || !FINISHED.includes(it.status));
  const incomingLoads = visible.filter((it) => it.type === 'RECEIVING');
  const outgoingLoads = visible.filter((it) => it.type === 'SHIPPING');

  const headers = [
    { id: "id", label: "Load#", minWidth: "10%", format: (v: number) => v.toString().padStart(6, '0') },
    { id: "expectedDelivery", key: "expectedDeliveryDate", label: "Date", minWidth: "16%", format: (v: Date) => formatShortDate(v) },
    { id: "expectedDelivery", key: "expectedDeliveryTime", label: "Time", minWidth: "8%", format: (v: Date) => formatShortTime(v) },
    { id: "status", label: "Status", minWidth: "14%", format: (v: string) => <StatusChip status={v} /> },
    { id: "dockName", label: "Dock", minWidth: "8%" },
    { id: "numberOfPallets", label: "Pallets", minWidth: "8%" },
    { id: "referenceNumber", label: "Notes", minWidth: "36%", format: (v: string) => v ? `Ref #${v}` : '' },
  ];

  return (
    <Page display="column" width="calc(100% - 360px)">
      <LoadDetailsModal value={selectedLoad} show={showDetails} onClose={() => setShowDetails(false)}
        onChanged={refreshData} setNotification={setNotification} />
      <CreateLoadModal show={showCreate} setNotification={setNotification}
        onClose={(created) => { setShowCreate(false); if (created) refreshData(); }} />
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mt: 2, mb: 1, p: 1, backgroundColor: 'white' }}>
        <Button variant="contained" onClick={() => setShowCreate(true)}>New load</Button>
        <FormControlLabel control={<Switch checked={showFinished} onChange={(e) => setShowFinished(e.target.checked)} />} label="Show completed and cancelled" />
        <span style={{ flexGrow: 1 }} />
        <span>Last updated: {refreshWhen.toLocaleTimeString()}</span>
      </Stack>
      <Stack direction="row">
        <TableContainer component={Paper}>
          <Title>Receiving</Title>
          <BasicTable headers={headers} data={incomingLoads} onRowClick={handleOpen} refreshData={refreshData} />
        </TableContainer>
        <Spacer width="24px" />
        <TableContainer component={Paper}>
          <Title>Shipping</Title>
          <BasicTable headers={headers} data={outgoingLoads} onRowClick={handleOpen} refreshData={refreshData} />
        </TableContainer>
      </Stack>
    </Page>
  );
}
