import React, { useEffect, useState } from 'react';
import { useParams, useSearchParams } from 'react-router';
import { Button } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import type { Storage } from './api-types';
import { api } from './service';
import Page from './components/Page';
import StorageDetailsModal from './StorageDetailsModal';
import { DataTable, PageHeader, SearchField, humanizeTitle, type Column } from './ui';

const columns: Column<Storage>[] = [
  { id: 'name', header: 'Name', sortable: true },
  { id: 'storageRegion', header: 'Region', sortable: true },
  { id: 'spaceType', header: 'Type', sortable: true, cell: (s) => humanizeTitle(s.spaceType) },
  { id: 'scanCode', header: 'Scan code', cell: (s) => <span style={{ fontFamily: 'monospace' }}>{s.scanCode}</span> },
  { id: 'shelfWidth', header: 'Width', unit: 'in', numeric: true, sortable: true },
  { id: 'shelfHeight', header: 'Height', unit: 'in', numeric: true, sortable: true },
  { id: 'shelfDepth', header: 'Depth', unit: 'in', numeric: true, sortable: true },
  { id: 'temperture', header: 'Temperature', unit: '°F', numeric: true, sortable: true },
];

/** A warehouse's locations. `?storage=<id>` opens that location (the layout's 3D view links here). */
export default function WarehouseStoragePage() {
  const { warehouseId } = useParams();
  const [searchParams, setSearchParams] = useSearchParams();
  const openId = Number(searchParams.get('storage')) || null;
  const [open, setOpen] = useState<{ storage: Storage | null } | null>(null);
  const [search, setSearch] = useState('');

  const storage = useQuery({
    queryKey: ['storage', Number(warehouseId)],
    queryFn: () => api<Storage[]>('GET', `/api/warehouses/${warehouseId}/storage`),
  });
  useEffect(() => {
    const linked = openId ? storage.data?.find((s) => s.id === openId) : undefined;
    if (linked) setOpen({ storage: linked });
    // Only when the list first arrives, or the link changes.
  }, [openId, storage.data === undefined]);

  const close = () => {
    setOpen(null);
    if (openId) setSearchParams({}, { replace: true });
    void storage.refetch();
  };
  const q = search.trim().toLowerCase();
  const rows = q ? storage.data?.filter((s) => s.name?.toLowerCase().includes(q) || s.scanCode?.toLowerCase().includes(q) || s.storageRegion?.toLowerCase().includes(q)) : storage.data;

  return (
    <Page>
      <StorageDetailsModal value={open?.storage ?? null} warehouseId={Number(warehouseId)} show={open !== null} onClose={close} />
      <PageHeader title="Warehouse storage" actions={<Button variant="contained" onClick={() => setOpen({ storage: null })}>New location</Button>}>
        <SearchField value={search} onChange={setSearch} placeholder="Name, scan code or region" />
      </PageHeader>
      <DataTable<Storage>
        label="Locations"
        columns={columns}
        rows={rows}
        rowKey={(s) => s.id ?? s.name ?? ''}
        loading={storage.isPending}
        error={storage.error}
        onRetry={() => storage.refetch()}
        empty={q ? `No location matches "${search.trim()}".` : { title: 'No locations yet.', children: 'Add them one at a time, or draw them on the layout.' }}
        onRowClick={(s) => setOpen({ storage: s })}
        rowLabel={(s) => `location ${s.name}`}
        defaultSort={{ id: 'name', direction: 'asc' }}
        maxHeight="75vh"
      />
    </Page>
  );
}
