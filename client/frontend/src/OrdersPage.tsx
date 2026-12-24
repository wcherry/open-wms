/** Customer orders, load planning and pick tasks (design.md §17.1–§17.3). */
import React, { useEffect, useRef, useState } from 'react';
import { Button, Grid, IconButton, Stack, Tab, Table, TableBody, TableCell, TableHead, TableRow, Tabs, TextField, Typography } from '@mui/material';
import { addDays, localToday } from './zonedTime';
import { localeSettings } from './locale';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Warehouse } from './schema';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import OrderDetailsModal from './OrderDetailsModal';
import PickTasks from './PickTasks';
import Waves from './Waves';
import { emptyLine, ORDER_STATUSES, OrderForm, SHIP_METHODS, toOrderDto } from './orders';
import type { ImportResult, Order, PlannedLoad } from './api-types';
import {
  DataTable, DateField, ErrorAlert, FormDialog, PageHeader, SearchField, Section, SelectField, StatusChip, WarehouseSelect,
  formatDay, humanizeTitle, useNotify, type Column,
} from './ui';

type CompanyOption = { id: number; name: string };

/** Tomorrow, as a calendar day where the user is (not in UTC). */
const tomorrow = () => addDays(localToday(localeSettings().timeZone), 1);

function NewOrderDialog({ show, warehouses, onClose }: {
  show: boolean; warehouses: Warehouse[]; onClose: (changed: boolean) => void
}) {
  const notify = useNotify();
  const blank = (): OrderForm => ({
    warehouseId: warehouses[0]?.id ?? 0, orderNumber: '', customerCompanyId: '', customerPo: '', shipToName: '', shipToAddress1: '',
    shipToCity: '', shipToState: '', shipToPostalCode: '', deliveryInstructions: '', requestedShipDate: tomorrow(), priority: 3, shipMethod: '', lines: [emptyLine()],
  });
  const [form, setForm] = useState<OrderForm>(blank);
  const [customers, setCustomers] = useState<CompanyOption[]>([]);
  useEffect(() => {
    if (show) {
      setForm(blank());
      api('GET', '/api/companies?type=CUSTOMER').then(setCustomers).catch(() => setCustomers([]));
    }
  }, [show]);
  const set = (patch: Partial<OrderForm>) => setForm({ ...form, ...patch });
  const setLine = (i: number, patch: Partial<OrderForm['lines'][number]>) => set({ lines: form.lines.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  const text = (field: keyof OrderForm, label: string, xs = 6) => (
    <Grid size={xs}><TextField fullWidth size="small" label={label} value={(form[field] as string | undefined) ?? ''} onChange={(e) => set({ [field]: e.target.value } as Partial<OrderForm>)} /></Grid>
  );
  const save = async () => {
    await api('POST', '/api/orders', toOrderDto(form));
    notify(`Order ${form.orderNumber.trim()} created`);
    onClose(true);
  };

  return (
    <FormDialog open={show} onClose={() => onClose(false)} title="New order" submitLabel="Create order" onSubmit={save} maxWidth="md"
      submitDisabled={!form.orderNumber.trim() || !form.warehouseId}>
        <Grid container spacing={2}>
          <Grid size={4}>
            <SelectField<number> fullWidth required label="Warehouse" value={form.warehouseId || null} onChange={(v) => set({ warehouseId: v ?? 0 })}
              options={warehouses.map((w) => ({ value: w.id, label: w.name }))} />
          </Grid>
          {text('orderNumber', 'Order number', 4)}
          {text('customerPo', 'Customer PO', 4)}
          <Grid size={4}>
            <SelectField<number> fullWidth label="Customer" value={form.customerCompanyId === '' ? null : form.customerCompanyId} onChange={(v) => set({ customerCompanyId: v ?? '' })}
              none="None" options={customers.map((c) => ({ value: c.id, label: c.name }))} />
          </Grid>
          <Grid size={3}>
            <DateField fullWidth label="Ship by" value={form.requestedShipDate || null} onChange={(v) => set({ requestedShipDate: v ?? '' })} />
          </Grid>
          <Grid size={2}>
            <SelectField<number> fullWidth label="Priority" value={form.priority} onChange={(v) => set({ priority: v ?? 3 })} options={[1, 2, 3, 4, 5]} minWidth={0} />
          </Grid>
          <Grid size={3}>
            <SelectField<string> fullWidth label="Ship method" value={form.shipMethod || null} onChange={(v) => set({ shipMethod: v ?? '' })}
              none="Any" options={SHIP_METHODS.map((m) => ({ value: m, label: m }))} minWidth={0} />
          </Grid>
          {text('shipToName', 'Ship to name')}
          {text('shipToAddress1', 'Address')}
          {text('shipToCity', 'City', 4)}
          {text('shipToState', 'State', 4)}
          {text('shipToPostalCode', 'Postal code', 4)}
          {text('deliveryInstructions', 'Delivery instructions (printed on the BOL)', 12)}
        </Grid>
        {/* The order's lines: an editable grid of fields, not a data table. */}
        <Table size="small" aria-label="Order lines">
          <TableHead><TableRow><TableCell>SKU or GTIN</TableCell><TableCell>Qty</TableCell><TableCell>Unit</TableCell><TableCell>Min days left</TableCell><TableCell /></TableRow></TableHead>
          <TableBody>
            {form.lines.map((l, i) => (
              <TableRow key={i}>
                <TableCell><TextField size="small" value={l.sku} onChange={(e) => setLine(i, { sku: e.target.value })} slotProps={{ htmlInput: { 'aria-label': `SKU ${i + 1}` } }} /></TableCell>
                <TableCell><TextField size="small" sx={{ width: 90 }} value={l.qty} onChange={(e) => setLine(i, { qty: e.target.value.replace(/\D/g, '') })} slotProps={{ htmlInput: { 'aria-label': `Qty ${i + 1}`, inputMode: 'numeric' } }} /></TableCell>
                <TableCell><TextField size="small" sx={{ width: 70 }} placeholder="base" value={l.uom} onChange={(e) => setLine(i, { uom: e.target.value.toUpperCase() })} /></TableCell>
                <TableCell><TextField size="small" sx={{ width: 90 }} value={l.minDaysToExpiry} onChange={(e) => setLine(i, { minDaysToExpiry: e.target.value.replace(/\D/g, '') })} /></TableCell>
                <TableCell><IconButton aria-label="Remove line" disabled={form.lines.length === 1} onClick={() => set({ lines: form.lines.filter((_, j) => j !== i) })}><DeleteIcon /></IconButton></TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        <Button sx={{ alignSelf: 'flex-start' }} onClick={() => set({ lines: [...form.lines, emptyLine()] })}>Add line</Button>
    </FormDialog>
  );
}

/** Groups the day's open orders into loads, previews them and creates the loads. */
function Planning({ warehouses }: { warehouses: Warehouse[] }) {
  const notify = useNotify();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [date, setDate] = useState(tomorrow());
  const [groupBy, setGroupBy] = useState('carrier');
  const [groups, setGroups] = useState<PlannedLoad[] | null>(null);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => { if (!warehouseId && warehouses[0]) setWarehouseId(warehouses[0].id); }, [warehouses]);
  useEffect(() => setGroups(null), [warehouseId, date, groupBy]);

  const plan = async (preview: boolean) => {
    try {
      setError(null);
      const result = await api<PlannedLoad[]>('POST', '/api/orders/plan', { warehouseId, date, groupBy, preview });
      setGroups(result);
      if (!preview) {
        notify(`Created ${result.length} loads`);
        queryClient.invalidateQueries({ queryKey: ['orders'] });
      }
    } catch (e) {
      setError(e);
    }
  };
  const groupColumns: Column<PlannedLoad>[] = [
    { id: 'group', header: 'Group' },
    { id: 'orderNumbers', header: 'Orders', cell: (g) => g.orderNumbers.join(', ') },
    { id: 'qty', header: 'Quantity', numeric: true },
    { id: 'loadId', header: 'Load', cell: (g) => (g.loadId ? `Load ${g.loadId}` : '—') },
  ];

  return (
    <Section title="Load planning" subtitle="Open orders due to ship by the day, with something not yet on a load. Orders on hold are left out.">
      <Stack direction="row" spacing={2} sx={{ mb: 2, flexWrap: 'wrap', rowGap: 1.5, alignItems: 'center' }}>
        <SelectField<number> label="Warehouse" value={warehouseId || null} onChange={(v) => setWarehouseId(v ?? 0)} options={warehouses.map((w) => ({ value: w.id, label: w.name }))} />
        <DateField label="Ship by" value={date} onChange={(v) => v && setDate(v)} />
        <SelectField<string> label="One load per" value={groupBy} onChange={(v) => v && setGroupBy(v)}
          options={[{ value: 'carrier', label: 'Carrier' }, { value: 'customer', label: 'Customer' }, { value: 'ship_method', label: 'Ship method' }]} />
        <Button onClick={() => plan(true)} disabled={!warehouseId}>Preview</Button>
        {can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => plan(false)} disabled={!groups?.length || groups.some((g) => g.loadId)}>Create loads</Button>}
      </Stack>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      {groups && <DataTable label="Planned loads" columns={groupColumns} rows={groups} rowKey={(g) => g.group} empty="Nothing to plan for that day." />}
    </Section>
  );
}

export default function OrdersPage() {
  const notify = useNotify();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [tab, setTab] = useState(0);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [warehouseId, setWarehouseId] = useState(0);
  const [status, setStatus] = useState('OPEN');
  const [search, setSearch] = useState('');
  const [creating, setCreating] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [error, setError] = useState<unknown>(null);
  const file = useRef<HTMLInputElement>(null);
  useEffect(() => { api('GET', '/api/warehouses').then(setWarehouses).catch(() => setWarehouses([])); }, []);

  const statuses = status === 'OPEN' ? 'NEW,ALLOCATED,PICKING,PICKED,PACKED,PARTIALLY_SHIPPED,ON_HOLD' : status === 'ALL' ? '' : status;
  const params = new URLSearchParams({ warehouseId: String(warehouseId), pageSize: '200' });
  if (statuses) params.set('status', statuses);
  if (search.trim()) params.set('q', search.trim());
  const orders = useQuery({ queryKey: ['orders', params.toString()], queryFn: () => api<Order[]>('GET', `/api/orders?${params}`) });
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['orders'] });

  const importCsv = async (f: File) => {
    const target = warehouseId || warehouses[0]?.id;
    try {
      const result = await api<ImportResult>('POST', `/api/orders/import?warehouseId=${target}`, new Blob([await f.text()], { type: 'text/csv' }));
      notify(`Imported ${result.created.length} orders${result.skipped.length ? `; ${result.skipped.length} already there` : ''}`);
      refresh();
    } catch (e) {
      setError(e);
    }
  };
  const columns: Column<Order>[] = [
    { id: 'orderNumber', header: 'Order', sortable: true, cell: (o) => <>{o.orderNumber}{o.customerPo && <Typography component="span" variant="caption" color="text.secondary"> PO {o.customerPo}</Typography>}</> },
    { id: 'customerName', header: 'Customer', sortable: true, cell: (o) => o.customerName ?? '—' },
    { id: 'requestedShipDate', header: 'Ship by', sortable: true, cell: (o) => formatDay(o.requestedShipDate) },
    { id: 'priority', header: 'Priority', numeric: true, sortable: true },
    { id: 'status', header: 'Status', cell: (o) => <StatusChip status={o.status} kind="order" /> },
    { id: 'planned', header: 'Planned', numeric: true, cell: (o) => `${o.qtyPlanned} / ${o.qtyOrdered}` },
    { id: 'qtyPicked', header: 'Picked', numeric: true },
    { id: 'qtyShipped', header: 'Shipped', numeric: true },
  ];
  const manage = can('MANAGE_OPERATIONS');

  return (
    <Page>
      <PageHeader title="Orders" actions={manage && (
        <>
          <Button onClick={() => file.current?.click()} disabled={!warehouses.length}>Import CSV</Button>
          <input ref={file} type="file" accept=".csv,text/csv" hidden aria-label="Order CSV file"
            onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ''; if (f) importCsv(f); }} />
          <Button variant="contained" onClick={() => setCreating(true)}>New order</Button>
        </>
      )}>
        <WarehouseSelect value={warehouseId || null} onChange={(v) => setWarehouseId(v ?? 0)} all="All warehouses" />
        {tab === 0 && (
          <>
            <SelectField<string> label="Status" value={status} onChange={(v) => setStatus(v ?? 'ALL')} none="All"
              options={[{ value: 'OPEN', label: 'Open' }, ...ORDER_STATUSES.map((s) => ({ value: s, label: humanizeTitle(s) }))]} />
            <SearchField value={search} onChange={setSearch} placeholder="Order, PO or ship-to" />
          </>
        )}
      </PageHeader>
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 2 }}>
        <Tab label="Orders" />
        <Tab label="Load planning" />
        <Tab label="Pick tasks" />
        <Tab label="Waves" />
      </Tabs>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      {tab === 3 ? <Waves warehouseId={warehouseId || warehouses[0]?.id || 0} /> : tab === 2 ? <PickTasks warehouseId={warehouseId} /> : tab === 1 ? <Planning warehouses={warehouses} /> : (
        <DataTable<Order>
          label="Orders"
          columns={columns}
          rows={orders.data}
          rowKey={(o) => o.id}
          loading={orders.isPending}
          error={orders.error}
          onRetry={() => orders.refetch()}
          empty={search.trim() ? `No order matches "${search.trim()}".` : status === 'OPEN' ? 'No open orders.' : 'No orders match these filters.'}
          onRowClick={(o) => setOpen(o.id)}
          rowLabel={(o) => `order ${o.orderNumber}`}
          rowTone={(o) => (o.status === 'ON_HOLD' ? 'danger' : undefined)}
          maxHeight="65vh"
        />
      )}
      <NewOrderDialog show={creating} warehouses={warehouses}
        onClose={(changed) => { setCreating(false); if (changed) refresh(); }} />
      <OrderDetailsModal orderId={open} onClose={(changed) => { setOpen(null); if (changed) refresh(); }} />
    </Page>
  );
}
