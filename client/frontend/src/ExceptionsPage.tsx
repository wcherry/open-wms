import React, { useState } from 'react';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import ExceptionsDetailsModal from './ExceptionDetailsModal';
import type { Exception, ExceptionCodeInfo } from './api-types';
import { api } from './service';
import Page from './components/Page';
import { DataTable, DateTime, PageHeader, SearchField, SelectField, StatusChip, WarehouseSelect, useNotify, type Column } from './ui';

const PAGE = 25;
const TIMEFRAMES = [
  { value: 0, label: 'Any time' },
  { value: 1, label: 'Last day' },
  { value: 2, label: 'Current shift' },
  { value: 3, label: 'Prior shift' },
];

/** Exceptions the rules raised, newest first, each opening to its fixes. */
export default function ExceptionsPage() {
  const notify = useNotify();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [timeframe, setTimeframe] = useState<number | null>(0);
  const [search, setSearch] = useState('');
  const [selected, setSelected] = useState<Exception | null>(null);

  const codes = useQuery({ queryKey: ['exception-codes'], queryFn: () => api<ExceptionCodeInfo[]>('GET', '/api/exceptions/codes') });
  const list = useInfiniteQuery({
    queryKey: ['exceptions', warehouseId ?? 0, status ?? 'ALL', timeframe ?? 0],
    initialPageParam: 0,
    queryFn: ({ pageParam }) => api<Exception[]>('GET', `/api/exceptions?${new URLSearchParams({
      warehouseId: String(warehouseId ?? 0), status: status ?? 'ALL', timeframeId: String(timeframe ?? 0), pageNumber: String(pageParam), pageSize: String(PAGE),
    })}`),
    getNextPageParam: (last, all) => (last.length === PAGE ? all.length : undefined),
  });
  const codeName = (code: number) => codes.data?.find((c) => c.code === code)?.name ?? (code ? `Code ${code}` : 'Other');

  const columns: Column<Exception>[] = [
    { id: 'timestamp', header: 'Raised', cell: (e) => <DateTime value={e.timestamp as unknown as string} warehouseId={e.warehouseId} /> },
    { id: 'level', header: 'Level', cell: (e) => (e.level === 0 ? 'Error' : 'Warning') },
    { id: 'code', header: 'Type', cell: (e) => codeName(e.code) },
    { id: 'status', header: 'Status', cell: (e) => <StatusChip status={e.status} kind="exception" /> },
    { id: 'message', header: 'Message' },
    { id: 'id', header: 'ID', numeric: true },
  ];
  const q = search.trim().toLowerCase();
  const all = list.data?.pages.flat();
  const rows = q ? all?.filter((e) => e.message?.toLowerCase().includes(q) || codeName(e.code).toLowerCase().includes(q)) : all;

  return (
    <Page>
      <ExceptionsDetailsModal value={selected} show={selected !== null} codes={codes.data ?? []} onCancel={() => setSelected(null)}
        onSubmit={(done: string) => { setSelected(null); notify(done); void list.refetch(); }} />
      <PageHeader title="Exceptions">
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <SelectField label="Status" value={status} onChange={setStatus} none="New and resolved" options={['NEW', 'RESOLVED']} />
        <SelectField label="Raised" value={timeframe} onChange={(v) => setTimeframe(v ?? 0)} options={TIMEFRAMES} />
        <SearchField value={search} onChange={setSearch} placeholder="Message or type" />
      </PageHeader>
      <DataTable<Exception>
        label="Exceptions"
        columns={columns}
        rows={rows}
        rowKey={(e) => e.id}
        loading={list.isPending}
        error={list.error}
        onRetry={() => list.refetch()}
        empty={q ? `No exception on this page matches "${search.trim()}".` : 'No exceptions: the rules found nothing to look at.'}
        onRowClick={setSelected}
        rowLabel={(e) => `exception ${e.id}: ${e.message}`}
        rowTone={(e) => (e.status === 'NEW' && e.level === 0 ? 'danger' : undefined)}
        loadMore={{ hasMore: !!list.hasNextPage, loading: list.isFetchingNextPage, onLoadMore: () => list.fetchNextPage() }}
        maxHeight="70vh"
      />
    </Page>
  );
}
