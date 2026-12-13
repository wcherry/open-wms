/** Customer orders, load planning and pick tasks (design.md §17.1–§17.3). */
import React, { useEffect, useRef, useState } from 'react';
import {
  Alert, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, Grid, IconButton, MenuItem, Paper, Stack, Tab, Table, TableBody,
  TableCell, TableHead, TableRow, Tabs, TextField, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps, Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { useAuth } from './auth';
import { formatShortDate } from './helper';
import PanelBar from './components/PanelBar';
import Page from './components/Page';
import OrderDetailsModal from './OrderDetailsModal';
import PickTasks from './PickTasks';
import Waves from './Waves';
import { emptyLine, ORDER_STATUSES, OrderForm, SHIP_METHODS, statusColor, toOrderDto } from './orders';
import type { ImportResult, Order, PlannedLoad } from './api-types';

type CompanyOption = { id: number; name: string };

const today = () => new Date().toISOString().slice(0, 10);
const tomorrow = () => new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);

function NewOrderDialog({ show, warehouses, onClose, setNotification }: {
  show: boolean; warehouses: Warehouse[]; onClose: (changed: boolean) => void; setNotification: (m: string) => void;
}) {
  const blank = (): OrderForm => ({
    warehouseId: warehouses[0]?.id ?? 0, orderNumber: '', customerCompanyId: '', customerPo: '', shipToName: '', shipToAddress1: '',
    shipToCity: '', shipToState: '', shipToPostalCode: '', deliveryInstructions: '', requestedShipDate: tomorrow(), priority: 3, shipMethod: '', lines: [emptyLine()],
  });
  const [form, setForm] = useState<OrderForm>(blank);
  const [customers, setCustomers] = useState<CompanyOption[]>([]);
  const [error, setError] = useState('');
  useEffect(() => {
    if (show) {
      setForm(blank());
      setError('');
      fetchAll('/api/companies?type=CUSTOMER').then(setCustomers);
    }
  }, [show]);
  if (!show) return null;
  const set = (patch: Partial<OrderForm>) => setForm({ ...form, ...patch });
  const setLine = (i: number, patch: Partial<OrderForm['lines'][number]>) => set({ lines: form.lines.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  const text = (field: keyof OrderForm, label: string, xs = 6) => (
    <Grid size={xs}><TextField fullWidth size="small" label={label} value={(form[field] as string | undefined) ?? ''} onChange={(e) => set({ [field]: e.target.value } as Partial<OrderForm>)} /></Grid>
  );
  const save = async () => {
    try {
      await api('POST', '/api/orders', toOrderDto(form));
      setNotification(`Order ${form.orderNumber.trim()} created`);
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <Dialog open maxWidth="md" fullWidth onClose={() => onClose(false)}>
      <DialogTitle>New order</DialogTitle>
      <DialogContent dividers>
        <Grid container spacing={2}>
          <Grid size={4}>
            <TextField select fullWidth size="small" label="Warehouse" value={form.warehouseId} onChange={(e) => set({ warehouseId: Number(e.target.value) })}>
              {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
            </TextField>
          </Grid>
          {text('orderNumber', 'Order number', 4)}
          {text('customerPo', 'Customer PO', 4)}
          <Grid size={4}>
            <TextField select fullWidth size="small" label="Customer" value={form.customerCompanyId} onChange={(e) => set({ customerCompanyId: e.target.value === '' ? '' : Number(e.target.value) })}>
              <MenuItem value="">None</MenuItem>
              {customers.map((c) => <MenuItem key={c.id} value={c.id}>{c.name}</MenuItem>)}
            </TextField>
          </Grid>
          <Grid size={3}>
            <TextField fullWidth size="small" type="date" label="Ship by" value={form.requestedShipDate} onChange={(e) => set({ requestedShipDate: e.target.value })} slotProps={{ inputLabel: { shrink: true } }} />
          </Grid>
          <Grid size={2}>
            <TextField select fullWidth size="small" label="Priority" value={form.priority} onChange={(e) => set({ priority: Number(e.target.value) })}>
              {[1, 2, 3, 4, 5].map((p) => <MenuItem key={p} value={p}>{p}</MenuItem>)}
            </TextField>
          </Grid>
          <Grid size={3}>
            <TextField select fullWidth size="small" label="Ship method" value={form.shipMethod} onChange={(e) => set({ shipMethod: e.target.value })}>
              <MenuItem value="">–</MenuItem>
              {SHIP_METHODS.map((m) => <MenuItem key={m} value={m}>{m}</MenuItem>)}
            </TextField>
          </Grid>
          {text('shipToName', 'Ship to name')}
          {text('shipToAddress1', 'Address')}
          {text('shipToCity', 'City', 4)}
          {text('shipToState', 'State', 4)}
          {text('shipToPostalCode', 'Postal code', 4)}
          {text('deliveryInstructions', 'Delivery instructions (printed on the BOL)', 12)}
        </Grid>
        <Table size="small" sx={{ mt: 2 }}>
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
        <Button sx={{ mt: 1 }} onClick={() => set({ lines: [...form.lines, emptyLine()] })}>Add line</Button>
        {error && <Alert severity="error" sx={{ mt: 2 }}>{error}</Alert>}
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onClose(false)}>Cancel</Button>
        <Button variant="contained" onClick={save}>Create order</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Groups the day's open orders into loads, previews them and creates the loads. */
function Planning({ warehouses, setNotification }: { warehouses: Warehouse[]; setNotification: (m: string) => void }) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState(0);
  const [date, setDate] = useState(tomorrow());
  const [groupBy, setGroupBy] = useState('carrier');
  const [groups, setGroups] = useState<PlannedLoad[] | null>(null);
  const [error, setError] = useState('');
  useEffect(() => { if (!warehouseId && warehouses[0]) setWarehouseId(warehouses[0].id); }, [warehouses]);
  useEffect(() => setGroups(null), [warehouseId, date, groupBy]);

  const plan = async (preview: boolean) => {
    try {
      setError('');
      const result = await api<PlannedLoad[]>('POST', '/api/orders/plan', { warehouseId, date, groupBy, preview });
      setGroups(result);
      if (!preview) {
        setNotification(`Created ${result.length} loads`);
        queryClient.invalidateQueries({ queryKey: ['orders'] });
      }
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={2} sx={{ mb: 2 }}>
        <TextField select size="small" label="Warehouse" sx={{ minWidth: 180 }} value={warehouseId || ''} onChange={(e) => setWarehouseId(Number(e.target.value))}>
          {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
        </TextField>
        <TextField size="small" type="date" label="Ship by" value={date} onChange={(e) => setDate(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField select size="small" label="One load per" sx={{ minWidth: 160 }} value={groupBy} onChange={(e) => setGroupBy(e.target.value)}>
          <MenuItem value="carrier">Carrier</MenuItem>
          <MenuItem value="customer">Customer</MenuItem>
          <MenuItem value="ship_method">Ship method</MenuItem>
        </TextField>
        <Button onClick={() => plan(true)} disabled={!warehouseId}>Preview</Button>
        {can('MANAGE_OPERATIONS') && <Button variant="contained" onClick={() => plan(false)} disabled={!groups?.length || groups.some((g) => g.loadId)}>Create loads</Button>}
      </Stack>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
        Open orders due to ship by the day, with something not yet on a load. Orders on hold are left out.
      </Typography>
      {error && <Alert severity="error" sx={{ mb: 1 }}>{error}</Alert>}
      {groups && (
        <Table size="small">
          <TableHead><TableRow><TableCell>Group</TableCell><TableCell>Orders</TableCell><TableCell>Quantity</TableCell><TableCell>Load</TableCell></TableRow></TableHead>
          <TableBody>
            {groups.length === 0 && <TableRow><TableCell colSpan={4}>Nothing to plan.</TableCell></TableRow>}
            {groups.map((g) => (
              <TableRow key={g.group}>
                <TableCell>{g.group}</TableCell>
                <TableCell>{g.orderNumbers.join(', ')}</TableCell>
                <TableCell>{g.qty}</TableCell>
                <TableCell>{g.loadId ? `Load ${g.loadId}` : '–'}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </Paper>
  );
}

export default function OrdersPage(props: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [tab, setTab] = useState(0);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [warehouseId, setWarehouseId] = useState(0);
  const [status, setStatus] = useState('OPEN');
  const [search, setSearch] = useState('');
  const [creating, setCreating] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [error, setError] = useState('');
  const file = useRef<HTMLInputElement>(null);
  useEffect(() => { fetchAll('/api/warehouses').then(setWarehouses); }, []);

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
      props.setNotification(`Imported ${result.created.length} orders${result.skipped.length ? `; ${result.skipped.length} already there` : ''}`);
      refresh();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <Page>
      <PanelBar title="Orders">
        <Stack direction="row" spacing={2} sx={{ alignItems: "center" }}>
          <TextField select size="small" label="Warehouse" sx={{ minWidth: 180 }} value={warehouseId} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            <MenuItem value={0}>All</MenuItem>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </TextField>
          {tab === 0 && (
            <>
              <TextField select size="small" label="Status" sx={{ minWidth: 160 }} value={status} onChange={(e) => setStatus(e.target.value)}>
                <MenuItem value="OPEN">Open</MenuItem>
                {ORDER_STATUSES.map((s) => <MenuItem key={s} value={s}>{s.replace('_', ' ').toLowerCase()}</MenuItem>)}
                <MenuItem value="ALL">All</MenuItem>
              </TextField>
              <TextField size="small" label="Search" placeholder="Order, PO or ship-to" value={search} onChange={(e) => setSearch(e.target.value)} />
            </>
          )}
          {can('MANAGE_OPERATIONS') && (
            <>
              <Button variant="contained" onClick={() => setCreating(true)}>New order</Button>
              <Button onClick={() => file.current?.click()} disabled={!warehouses.length}>Import CSV</Button>
              <input ref={file} type="file" accept=".csv,text/csv" hidden aria-label="Order CSV file"
                onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ''; if (f) importCsv(f); }} />
            </>
          )}
        </Stack>
      </PanelBar>
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 1 }}>
        <Tab label="Orders" />
        <Tab label="Load planning" />
        <Tab label="Pick tasks" />
        <Tab label="Waves" />
      </Tabs>
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}
      {tab === 3 ? <Waves warehouseId={warehouseId || warehouses[0]?.id || 0} setNotification={props.setNotification} /> : tab === 2 ? <PickTasks warehouseId={warehouseId} setNotification={props.setNotification} /> : tab === 1 ? <Planning warehouses={warehouses} setNotification={props.setNotification} /> : (
        <Paper sx={{ p: 2 }}>
          {orders.error && <Alert severity="error">{errorMessage(orders.error)}</Alert>}
          <Table size="small">
            <TableHead>
              <TableRow>
                <TableCell>Order</TableCell><TableCell>Customer</TableCell><TableCell>Ship by</TableCell><TableCell>Priority</TableCell>
                <TableCell>Status</TableCell><TableCell>Planned</TableCell><TableCell>Picked</TableCell><TableCell>Shipped</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {orders.data?.length === 0 && <TableRow><TableCell colSpan={8}>No orders.</TableCell></TableRow>}
              {(orders.data ?? []).map((o) => (
                <TableRow key={o.id} hover sx={{ cursor: 'pointer' }} onClick={() => setOpen(o.id)}>
                  <TableCell>{o.orderNumber}{o.customerPo && <Typography component="span" variant="caption" color="text.secondary"> PO {o.customerPo}</Typography>}</TableCell>
                  <TableCell>{o.customerName ?? '–'}</TableCell>
                  <TableCell>{o.requestedShipDate ? formatShortDate(o.requestedShipDate) : '–'}</TableCell>
                  <TableCell>{o.priority}</TableCell>
                  <TableCell><Chip size="small" color={statusColor(o.status)} label={o.status.replace('_', ' ').toLowerCase()} /></TableCell>
                  <TableCell>{o.qtyPlanned} / {o.qtyOrdered}</TableCell>
                  <TableCell>{o.qtyPicked}</TableCell>
                  <TableCell>{o.qtyShipped}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Paper>
      )}
      <NewOrderDialog show={creating} warehouses={warehouses} setNotification={props.setNotification}
        onClose={(changed) => { setCreating(false); if (changed) refresh(); }} />
      <OrderDetailsModal orderId={open} setNotification={props.setNotification} onClose={(changed) => { setOpen(null); if (changed) refresh(); }} />
    </Page>
  );
}
