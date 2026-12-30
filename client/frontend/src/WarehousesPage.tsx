import React, { useState } from 'react';
import { Button } from '@mui/material';
import { useNavigate } from 'react-router';
import { useQuery } from '@tanstack/react-query';
import type { WarehouseSummary } from './api-types';
import { api } from './service';
import WarehouseCreateModal from './WarehouseCreateModel';
import Page from './components/Page';
import { DataTable, PageHeader, type Column } from './ui';

const columns: Column<WarehouseSummary>[] = [
  { id: 'name', header: 'Name', sortable: true },
  { id: 'address', header: 'Address', sortable: true },
  { id: 'id', header: 'ID', numeric: true, sortable: true },
];

/** Admin → Warehouses: every site, each opening its own page. */
export default function WarehousesPage() {
  const nav = useNavigate();
  const [creating, setCreating] = useState(false);
  const warehouses = useQuery({ queryKey: ['warehouses', 'summary'], queryFn: () => api<WarehouseSummary[]>('GET', '/api/warehouses/summary') });

  return (
    <Page>
      <WarehouseCreateModal open={creating} onClose={() => setCreating(false)} onCreated={(id) => nav(`/warehouse/${id}`)} />
      <PageHeader title="Warehouses" actions={<Button variant="contained" onClick={() => setCreating(true)}>New warehouse</Button>} />
      <DataTable<WarehouseSummary>
        label="Warehouses"
        columns={columns}
        rows={warehouses.data}
        rowKey={(w) => w.id}
        loading={warehouses.isPending}
        error={warehouses.error}
        onRetry={() => warehouses.refetch()}
        empty={{ title: 'No warehouses yet.', children: 'Create the first one to add its locations and docks.' }}
        onRowClick={(w) => nav(`/warehouse/${w.id}`)}
        rowLabel={(w) => `warehouse ${w.name}`}
        defaultSort={{ id: 'name', direction: 'asc' }}
      />
    </Page>
  );
}
