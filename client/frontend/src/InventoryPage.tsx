import React, { useState } from 'react';
import { Button } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import InventoryDetailsModal from './InventoryDetailsModal';
import NewItemDialog from './NewItemDialog';
import { useAuth } from './auth';
import type { ItemSummary as Inventory } from './api-types';
import { api } from './service';
import Page from './components/Page';
import { RecallBanner } from './Recalls';
import { DataTable, PageHeader, SearchField, WarehouseSelect, formatDate, type Column } from './ui';

type Row = Inventory & { qtyDisplay?: string | null; heldQty?: number };

const columns: Column<Row>[] = [
  { id: 'sku', header: 'SKU', sortable: true },
  { id: 'name', header: 'Name', sortable: true },
  { id: 'itemQty', header: 'Quantity', numeric: true, sortable: true, cell: (r) => r.qtyDisplay ?? r.itemQty },
  { id: 'numOfLots', header: 'Lots', numeric: true, sortable: true },
  { id: 'heldQty', header: 'On hold', numeric: true, sortable: true, cell: (r) => (r.heldQty ? r.heldQty : '') },
  { id: 'abcClass', header: 'Class', sortable: true, cell: (r) => r.abcClass ?? '' },
  { id: 'bestByDate', header: 'Best by', sortable: true, sortValue: (r) => (r.bestByDate ? String(r.bestByDate) : null), cell: (r) => formatDate(r.bestByDate) },
];

/** Inventory → Stock: what is on hand, by item, in one warehouse or all of them. */
export default function InventoryPage() {
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [search, setSearch] = useState('');
  const [selected, setSelected] = useState<Inventory | null>(null);
  const [adding, setAdding] = useState(false);
  const { can } = useAuth();

  const inventory = useQuery({
    queryKey: ['inventory', warehouseId ?? 0],
    queryFn: () => api<Row[]>('GET', `/api/inventory?warehouseId=${warehouseId ?? 0}`),
  });
  const q = search.trim().toLowerCase();
  const rows = q ? inventory.data?.filter((r) => r.sku.toLowerCase().includes(q) || r.name?.toLowerCase().includes(q)) : inventory.data;

  return (
    <Page>
      <InventoryDetailsModal value={selected} show={selected !== null} onCancel={() => setSelected(null)} />
      <NewItemDialog show={adding} onClose={() => setAdding(false)} />
      <RecallBanner />
      <PageHeader title="Inventory" actions={can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => setAdding(true)}>New item</Button>}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <SearchField value={search} onChange={setSearch} placeholder="SKU or name" />
      </PageHeader>
      <DataTable<Row>
        label="Stock on hand"
        columns={columns}
        rows={rows}
        rowKey={(r) => r.sku}
        loading={inventory.isPending}
        error={inventory.error}
        onRetry={() => inventory.refetch()}
        empty={q ? `Nothing on hand matches "${search.trim()}".` : 'Nothing on hand in this warehouse yet.'}
        onRowClick={setSelected}
        rowLabel={(r) => `${r.sku} ${r.name}`}
        defaultSort={{ id: 'sku', direction: 'asc' }}
        maxHeight="70vh"
      />
    </Page>
  );
}
