import React, { useState } from 'react';
import { Button, FormControlLabel, Grid, Switch } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import type { Load } from './api-types';
import { api } from './service';
import LoadDetailsModal from './LoadDetailsModal';
import CreateLoadModal from './CreateLoadModal';
import Page from './components/Page';
import { DataTable, DateTime, PageHeader, Section, StatusChip, formatTime, type Column } from './ui';

const FINISHED = ['COMPLETED', 'CANCELLED'];

const columns: Column<Load>[] = [
  { id: 'id', header: 'Load', sortable: true, cell: (l) => String(l.id).padStart(6, '0') },
  { id: 'expectedDelivery', header: 'Expected', sortable: true, sortValue: (l) => String(l.expectedDelivery ?? ''), cell: (l) => <DateTime value={l.expectedDelivery as unknown as string} warehouseId={l.warehouseId} /> },
  { id: 'status', header: 'Status', sortable: true, cell: (l) => <StatusChip status={l.status} kind="load" /> },
  { id: 'dockName', header: 'Dock', sortable: true },
  { id: 'numberOfPallets', header: 'Pallets', numeric: true, sortable: true },
  { id: 'referenceNumber', header: 'Notes', cell: (l) => (l.referenceNumber ? `Ref #${l.referenceNumber}` : '') },
];

/** Inbound and outbound loads side by side, refreshed every 30 seconds. */
export default function ShipRecvPage() {
  const [creating, setCreating] = useState(false);
  const [showFinished, setShowFinished] = useState(false);
  const [selected, setSelected] = useState<Load | undefined>(undefined);
  const loads = useQuery({ queryKey: ['loads'], queryFn: () => api<Load[]>('GET', '/api/loads'), refetchInterval: 30_000 });

  const visible = loads.data?.filter((l) => showFinished || !FINISHED.includes(l.status));
  const table = (type: string, label: string, empty: string) => (
    <DataTable<Load>
      label={label}
      columns={columns}
      rows={visible?.filter((l) => l.type === type)}
      rowKey={(l) => l.id}
      loading={loads.isPending}
      error={loads.error}
      onRetry={() => loads.refetch()}
      empty={empty}
      onRowClick={setSelected}
      rowLabel={(l) => `load ${l.id}`}
      defaultSort={{ id: 'expectedDelivery', direction: 'asc' }}
      maxHeight="65vh"
    />
  );

  return (
    <Page>
      <LoadDetailsModal value={selected} show={selected !== undefined} onClose={() => setSelected(undefined)} onChanged={() => loads.refetch()} />
      <CreateLoadModal show={creating} onClose={(created) => { setCreating(false); if (created) void loads.refetch(); }} />
      <PageHeader title="Loads" subtitle={loads.dataUpdatedAt ? `Updated ${formatTime(new Date(loads.dataUpdatedAt))}; refreshes every 30 seconds` : undefined}
        actions={<Button variant="contained" onClick={() => setCreating(true)}>New load</Button>}>
        <FormControlLabel control={<Switch checked={showFinished} onChange={(e) => setShowFinished(e.target.checked)} />} label="Show completed and cancelled" />
      </PageHeader>
      <Grid container spacing={3}>
        <Grid size={{ xs: 12, lg: 6 }}><Section title="Receiving">{table('RECEIVING', 'Receiving loads', 'No loads are due in.')}</Section></Grid>
        <Grid size={{ xs: 12, lg: 6 }}><Section title="Shipping">{table('SHIPPING', 'Shipping loads', 'No loads are going out.')}</Section></Grid>
      </Grid>
    </Page>
  );
}
