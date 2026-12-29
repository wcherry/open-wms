import React, { useState } from 'react';
import { Button, IconButton, Tooltip } from '@mui/material';
import PhoneIcon from '@mui/icons-material/MobileScreenShareRounded';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { WorkerSummary } from './api-types';
import { api } from './service';
import { useAuth } from './auth';
import WorkerDetailsModal from './WorkerDetailsModal';
import UserRegisterModal from './UserDeviceRegisterModal';
import Page from './components/Page';
import { DataTable, PageHeader, SearchField, Section, WarehouseSelect, type Column } from './ui';

/** Workforce → Workers: who works where and on which shift, and their handheld badges. */
export default function WorkersPage() {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [search, setSearch] = useState('');
  const [open, setOpen] = useState<WorkerSummary | null | undefined>(undefined);
  const [registering, setRegistering] = useState<WorkerSummary | null>(null);
  const workers = useQuery({
    queryKey: ['workers', warehouseId ?? 0],
    queryFn: () => api<WorkerSummary[]>('GET', `/api/warehouses/${warehouseId ?? 0}/workers`),
  });
  const q = search.trim().toLowerCase();
  const rows = workers.data?.filter((w) => !q || `${w.username} ${w.firstName ?? ''} ${w.lastName ?? ''} ${w.skills ?? ''}`.toLowerCase().includes(q));
  const manage = can('MANAGE_WORKFORCE');

  const columns: Column<WorkerSummary>[] = [
    { id: 'username', header: 'Username', sortable: true },
    { id: 'name', header: 'Name', sortable: true, sortValue: (w) => `${w.lastName ?? ''} ${w.firstName ?? ''}`, cell: (w) => [w.lastName, w.firstName].filter(Boolean).join(', ') },
    { id: 'warehouse', header: 'Warehouse', sortable: true },
    { id: 'shift', header: 'Shift' },
    { id: 'role', header: 'Role', cell: (w) => w.role ?? '' },
    { id: 'skills', header: 'Skills', cell: (w) => w.skills ?? '' },
  ];

  return (
    <Page>
      <PageHeader title="Workers" actions={manage && <Button variant="contained" onClick={() => setOpen(null)}>Add worker</Button>}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <SearchField value={search} onChange={setSearch} />
      </PageHeader>
      <Section>
        <DataTable label="Workers" columns={columns} rows={rows} rowKey={(w) => w.id!} loading={workers.isPending} error={workers.error}
          onRetry={() => workers.refetch()} onRowClick={setOpen} rowLabel={(w) => w.username} pageSize={50}
          empty={q ? 'No workers match.' : { title: 'No workers yet.', children: manage ? 'Add the people who work the floor.' : undefined }}
          actions={manage ? (w) => (
            <Tooltip title="Register a handheld">
              <IconButton size="small" aria-label={`Register a handheld for ${w.username}`} onClick={() => setRegistering(w)}><PhoneIcon fontSize="small" /></IconButton>
            </Tooltip>
          ) : undefined} />
      </Section>
      <WorkerDetailsModal value={open ?? null} show={open !== undefined}
        onClose={(changed) => { setOpen(undefined); if (changed) queryClient.invalidateQueries({ queryKey: ['workers'] }); }}
        onRegister={(w) => { setOpen(undefined); setRegistering(w); }} />
      {registering && <UserRegisterModal value={registering} show onCancel={() => { setRegistering(null); queryClient.invalidateQueries({ queryKey: ['workers'] }); }} />}
    </Page>
  );
}
