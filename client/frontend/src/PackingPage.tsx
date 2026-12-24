/** The packing station (design.md §17.4): scan an order or tote, open a carton, scan every
 * unit in, weigh and close, print the label. Built for a scanner and keyboard. */
import React, { useEffect, useRef, useState } from 'react';
import { Alert, Box, Button, Chip, Grid, IconButton, MenuItem, Paper, Stack, Tab, Tabs, TextField, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import BarCode from './components/BarCode';
import Page from './components/Page';
import { ParcelCloseOut, ParcelLabel } from './ParcelShipping';
import type { Carton, CartonLabel, CartonType, PackableOrder, PackingView } from './api-types';
import { DataTable, ErrorAlert, FormDialog, PageHeader, Section, StatusChip, useConfirm, useNotify, type Column } from './ui';

/** A short tone: high for a good scan, low for a bad one. Silent where audio isn't available. */
export function beep(good: boolean) {
  const Ctx = (window as any).AudioContext ?? (window as any).webkitAudioContext;
  if (!Ctx) return;
  try {
    const ctx = new Ctx();
    const osc = ctx.createOscillator();
    osc.frequency.value = good ? 880 : 220;
    osc.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + (good ? 0.08 : 0.3));
  } catch {
    // No sound is fine.
  }
}

const big = { '& input': { fontSize: '1.5rem' } };

/** The printable carton label. */
export function Label({ label }: { label: CartonLabel }) {
  return (
    <Box sx={{ border: '2px solid black', p: 2, width: 400, fontFamily: 'monospace' }} data-testid="carton-label">
      <Typography variant="caption">SHIP FROM</Typography>
      <Typography>{label.shipFrom.join(', ')}</Typography>
      <Typography variant="caption">SHIP TO</Typography>
      {label.shipTo.map((l) => <Typography key={l} variant="h6">{l}</Typography>)}
      <Typography>Order {label.orderNumber}{label.customerPo ? ` · PO ${label.customerPo}` : ''}</Typography>
      <Typography>{label.carrierName ?? ''}{label.loadReference ? ` · ${label.loadReference}` : ''}</Typography>
      <Typography variant="h6">Carton {label.cartonNumber} of {label.cartonCount}{label.weight ? ` · ${label.weight}` : ''}</Typography>
      <BarCode uuid={label.sscc} />
      <Typography>(00) {label.sscc}</Typography>
    </Box>
  );
}

function Station() {
  const notify = useNotify();
  const { can } = useAuth();
  const [scan, setScan] = useState('');
  const [choices, setChoices] = useState<PackableOrder[]>([]);
  const [orderId, setOrderId] = useState<number | null>(null);
  const [cartonId, setCartonId] = useState<number | null>(null);
  const [cartonType, setCartonType] = useState<number | ''>('');
  const [item, setItem] = useState('');
  const [qty, setQty] = useState('1');
  const [weight, setWeight] = useState('');
  const [dims, setDims] = useState({ length: '', width: '', height: '' });
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  const [label, setLabel] = useState<CartonLabel | null>(null);
  const itemField = useRef<HTMLInputElement>(null);
  const queryClient = useQueryClient();

  const view = useQuery({ queryKey: ['packing', orderId], enabled: orderId !== null, queryFn: () => api<PackingView>('GET', `/api/packing/${orderId}`) });
  const types = useQuery({ queryKey: ['carton-types', view.data?.warehouseId], enabled: !!view.data, queryFn: () => api<CartonType[]>('GET', `/api/carton-types?warehouseId=${view.data!.warehouseId}`) });
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['packing'] });
  const carton: Carton | undefined = view.data?.cartons.find((c) => c.id === cartonId);

  useEffect(() => {
    const suggested = view.data?.suggested[0]?.cartonTypeId;
    if (suggested && cartonType === '') setCartonType(suggested);
  }, [view.data]);
  useEffect(() => { if (carton?.status === 'OPEN') itemField.current?.focus(); }, [carton?.id, carton?.status]);

  const fail = (e: unknown) => { beep(false); setError(errorMessage(e)); };

  const find = async () => {
    setError('');
    try {
      const found = await api<PackableOrder[]>('GET', `/api/packing/find?scan=${encodeURIComponent(scan.trim())}`);
      if (found.length === 0) return fail(new Error(`Nothing to pack for ${scan.trim()}`));
      beep(true);
      setChoices(found.length > 1 ? found : []);
      if (found.length === 1) choose(found[0].orderId);
    } catch (e) { fail(e); }
  };
  const choose = (id: number) => { setOrderId(id); setCartonId(null); setCartonType(''); setLabel(null); setChoices([]); };

  const open = async () => {
    setError('');
    try {
      const c = await api<Carton>('POST', '/api/cartons', { orderId, cartonTypeId: cartonType === '' ? null : cartonType });
      setCartonId(c.id);
      setLabel(null);
      notify(`Carton ${c.scanCode} open`);
      refresh();
    } catch (e) { fail(e); }
  };

  const pack = async () => {
    setError('');
    try {
      await api<Carton>('PUT', `/api/cartons/${cartonId}/items`, { scan: item.trim(), qty: Number(qty) || 1 });
      beep(true);
      setItem('');
      setQty('1');
      refresh();
    } catch (e) {
      // The next scan starts fresh, so a scanner doesn't append to the bad code.
      setItem('');
      fail(e);
    }
  };

  const remove = async (path: string) => {
    try { await api('DELETE', path); refresh(); } catch (e) { fail(e); }
  };

  const close = async () => {
    setError('');
    const num = (v: string) => (v.trim() ? Number(v) : undefined);
    try {
      const closed = await api<Carton>('PUT', `/api/cartons/${cartonId}/close`, {
        weight: Number(weight), length: num(dims.length), width: num(dims.width), height: num(dims.height), overrideNote: note.trim() || undefined,
      });
      beep(true);
      setLabel(await api<CartonLabel>('GET', `/api/cartons/${closed.id}/label`));
      setWeight('');
      setNote('');
      notify(`Carton ${closed.scanCode} closed`);
      refresh();
    } catch (e) { fail(e); }
  };

  const v = view.data;
  return (
    <Stack spacing={2}>
      <Paper sx={{ p: 2 }}>
        <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
          <TextField autoFocus label="Scan an order, pallet or tote" value={scan} sx={{ flexGrow: 1, ...big }}
            onChange={(e) => setScan(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && scan.trim()) find(); }} />
          <Button variant="contained" disabled={!scan.trim()} onClick={find}>Find</Button>
        </Stack>
        {choices.length > 0 && (
          <Stack direction="row" spacing={1} sx={{ mt: 1 }}>
            {choices.map((c) => <Chip key={c.orderId} label={`${c.orderNumber} (${c.status.toLowerCase()})`} onClick={() => choose(c.orderId)} />)}
          </Stack>
        )}
      </Paper>
      {error && <Alert severity="error" onClose={() => setError('')} sx={{ fontSize: '1.2rem' }}>{error}</Alert>}
      {view.error && <Alert severity="error">{errorMessage(view.error)}</Alert>}
      {v && (
        <Grid container spacing={2}>
          <Grid size={{ xs: 12, md: 6 }}>
            <Paper sx={{ p: 2 }}>
              <Typography variant="h5">Order {v.orderNumber} <StatusChip status={v.status} kind="order" /></Typography>
              {v.shipToName && <Typography color="text.secondary">Ship to {v.shipToName}</Typography>}
              <DataTable label="Lines to pack" rowKey={(l) => l.orderLineId} rows={v.lines} empty="No lines."
                columns={[
                  { id: 'sku', header: 'SKU' },
                  { id: 'name', header: 'Item' },
                  { id: 'qtyOrdered', header: 'Ordered', numeric: true },
                  { id: 'qtyPicked', header: 'Picked', numeric: true },
                  { id: 'qtyPacked', header: 'Packed', numeric: true },
                  { id: 'qtyToPack', header: 'To pack', numeric: true, cell: (l) => <b>{l.qtyToPack}</b> },
                ]} />
              {v.suggested.length > 0 && (
                <Typography sx={{ mt: 1 }}>Suggested: {v.suggested.map((s) => `${s.cartonTypeName ?? 'no box fits'} (${s.items.map((i) => `${i.qty} × ${i.sku}`).join(', ')})`).join('; ')}</Typography>
              )}
              {v.unmeasuredSkus.length > 0 && <Alert severity="info" sx={{ mt: 1 }}>No size or weight for {v.unmeasuredSkus.join(', ')}: the suggestion and weight check leave them out.</Alert>}
              <Stack direction="row" spacing={2} sx={{ mt: 2, alignItems: 'center' }}>
                <TextField select size="small" label="Carton" sx={{ minWidth: 200 }} value={cartonType} onChange={(e) => setCartonType(e.target.value === '' ? '' : Number(e.target.value))}>
                  <MenuItem value="">Other box</MenuItem>
                  {(types.data ?? []).map((t) => <MenuItem key={t.id} value={t.id}>{t.name} ({t.length}×{t.width}×{t.height})</MenuItem>)}
                </TextField>
                <Button variant="contained" disabled={!v.lines.some((l) => l.qtyToPack > 0)} onClick={open}>Open carton</Button>
              </Stack>
              <Box sx={{ mt: 2 }}>
                <DataTable label="Cartons" rowKey={(c) => c.id} rows={v.cartons} empty="No cartons yet: open one to start."
                  onRowClick={(c) => { setCartonId(c.id); setLabel(null); }} rowLabel={(c) => `carton ${c.scanCode}`}
                  isCurrent={(c) => c.id === cartonId}
                  columns={[
                    { id: 'scanCode', header: 'Carton' },
                    { id: 'status', header: 'Status', cell: (c) => <StatusChip status={c.status} /> },
                    { id: 'contents', header: 'Contents', cell: (c) => c.contents.map((i) => `${i.qty} × ${i.sku}`).join(', ') || '—' },
                    { id: 'weight', header: 'Weight', numeric: true, cell: (c) => c.weight ?? '—' },
                  ]} />
              </Box>
            </Paper>
          </Grid>
          <Grid size={{ xs: 12, md: 6 }}>
            {carton && carton.status === 'OPEN' && (
              <Paper sx={{ p: 2 }}>
                <Typography variant="h5">Carton {carton.scanCode}</Typography>
                <Stack direction="row" spacing={2} sx={{ my: 2 }}>
                  <TextField inputRef={itemField} label="Scan item or lot" value={item} sx={{ flexGrow: 1, ...big }}
                    onChange={(e) => setItem(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && item.trim()) pack(); }} />
                  <TextField label="Qty" value={qty} sx={{ width: 90, ...big }} onChange={(e) => setQty(e.target.value.replace(/\D/g, ''))} />
                </Stack>
                <DataTable label={`Contents of carton ${carton.scanCode}`} rowKey={(c) => c.id} rows={carton.contents} empty="Empty: scan items in."
                  actions={(c) => <IconButton size="small" aria-label={`Take out ${c.sku}`} onClick={() => remove(`/api/cartons/${carton.id}/items/${c.id}`)}><DeleteIcon fontSize="small" /></IconButton>}
                  columns={[
                    { id: 'sku', header: 'SKU' },
                    { id: 'lot', header: 'Lot', cell: (c) => (c.lotScanCode ? `lot ${c.lotScanCode}` : '') },
                    { id: 'qty', header: 'Qty', numeric: true },
                  ]} />
                <Stack direction="row" spacing={1} sx={{ mt: 2 }}>
                  <TextField size="small" label="Weight" value={weight} onChange={(e) => setWeight(e.target.value)} sx={{ width: 110 }} />
                  {!carton.cartonTypeId && (['length', 'width', 'height'] as const).map((d) => (
                    <TextField key={d} size="small" label={d} value={dims[d]} onChange={(e) => setDims({ ...dims, [d]: e.target.value })} sx={{ width: 90 }} />
                  ))}
                </Stack>
                {can('MANAGE_OPERATIONS') && (
                  <TextField size="small" fullWidth sx={{ mt: 1 }} label="Accept an off weight because… (supervisor)" value={note} onChange={(e) => setNote(e.target.value)} />
                )}
                <Stack direction="row" spacing={2} sx={{ mt: 2 }}>
                  <Button variant="contained" disabled={!weight.trim() || carton.contents.length === 0} onClick={close}>Close carton</Button>
                  <Button color="error" onClick={() => remove(`/api/cartons/${carton.id}`)}>Remove carton</Button>
                </Stack>
              </Paper>
            )}
            {label && (
              <Paper sx={{ p: 2 }}>
                <Label label={label} />
                <Button sx={{ mt: 1 }} onClick={() => window.print()}>Print label</Button>
              </Paper>
            )}
            {carton && (carton.status === 'CLOSED' || carton.trackingNumber) && (
              <Paper sx={{ p: 2, mt: 2 }}>
                <Typography variant="h5">Carton {carton.scanCode}</Typography>
                <ParcelLabel cartonId={carton.id} onNotify={notify} />
              </Paper>
            )}
          </Grid>
        </Grid>
      )}
    </Stack>
  );
}

type TypeForm = { name: string; length: string; width: string; height: string; maxWeight: string; tareWeight: string };
const blankType: TypeForm = { name: '', length: '', width: '', height: '', maxWeight: '', tareWeight: '0' };

function CartonTypes() {
  const notify = useNotify();
  const confirm = useConfirm();
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const types = useQuery({ queryKey: ['carton-types', 0], queryFn: () => api<CartonType[]>('GET', '/api/carton-types') });
  const [editing, setEditing] = useState<{ id: number | null; form: TypeForm } | null>(null);
  const [error, setError] = useState<unknown>(null);
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['carton-types'] });
  const save = async () => {
    const f = editing!.form;
    const body = { name: f.name.trim(), length: Number(f.length), width: Number(f.width), height: Number(f.height), maxWeight: Number(f.maxWeight), tareWeight: Number(f.tareWeight) };
    await api(editing!.id ? 'PUT' : 'POST', editing!.id ? `/api/carton-types/${editing!.id}` : '/api/carton-types', body);
    notify(`Carton type ${body.name} saved`);
    refresh();
  };
  const retire = async (t: CartonType) => {
    const yes = await confirm({ title: `Retire carton type ${t.name}?`, confirmLabel: 'Retire carton type', body: 'Cartons already packed in it keep it; it is no longer offered at the station.' });
    if (!yes) return;
    try {
      await api('DELETE', `/api/carton-types/${t.id}`);
      notify(`Retired carton type ${t.name}`);
      refresh();
    } catch (e) { setError(e); }
  };
  const manage = can('MANAGE_OPERATIONS');
  const columns: Column<CartonType>[] = [
    { id: 'name', header: 'Name', sortable: true },
    { id: 'size', header: 'Inside (L × W × H)', cell: (t) => `${t.length} × ${t.width} × ${t.height}` },
    { id: 'maxWeight', header: 'Max weight', numeric: true, sortable: true },
    { id: 'tareWeight', header: 'Box weight', numeric: true },
  ];
  const form = editing?.form;
  const invalid = !form || !form.name.trim() || (['length', 'width', 'height', 'maxWeight'] as const).some((k) => !(Number(form[k]) > 0));
  return (
    <Section title="Carton types" actions={manage && <Button variant="contained" onClick={() => setEditing({ id: null, form: blankType })}>New carton type</Button>}>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      <DataTable label="Carton types" columns={columns} rows={types.data} rowKey={(t) => t.id} loading={types.isPending} error={types.error} onRetry={() => types.refetch()}
        empty={{ title: 'No carton types yet.', children: 'Add the boxes the station packs into, so it can suggest one and check the weight.' }}
        actions={manage ? (t) => (
          <>
            <Button size="small" onClick={() => setEditing({ id: t.id, form: { name: t.name, length: String(t.length), width: String(t.width), height: String(t.height), maxWeight: String(t.maxWeight), tareWeight: String(t.tareWeight) } })}>Edit</Button>
            <Button size="small" color="error" onClick={() => retire(t)}>Retire</Button>
          </>
        ) : undefined} />
      <FormDialog open={!!editing} onClose={() => setEditing(null)} title={editing?.id ? 'Edit carton type' : 'New carton type'} submitLabel="Save carton type"
        onSubmit={save} submitDisabled={invalid}>
        {editing && (
          <Grid container spacing={1}>
            {([['name', 'Name'], ['length', 'Length'], ['width', 'Width'], ['height', 'Height'], ['maxWeight', 'Max weight'], ['tareWeight', 'Box weight']] as const).map(([k, l]) => (
              <Grid key={k} size={k === 'name' ? 12 : 4}>
                <TextField fullWidth size="small" label={l} value={editing.form[k]} required={k !== 'tareWeight'}
                  slotProps={{ htmlInput: k === 'name' ? undefined : { inputMode: 'decimal' } }}
                  onChange={(e) => setEditing({ ...editing, form: { ...editing.form, [k]: e.target.value } })} />
              </Grid>
            ))}
          </Grid>
        )}
      </FormDialog>
    </Section>
  );
}

export default function PackingPage() {
  const [tab, setTab] = useState(0);
  return (
    <Page>
      <PageHeader title="Packing" />
      <Tabs value={tab} onChange={(_, t) => setTab(t)} sx={{ mb: 1 }}>
        <Tab label="Station" />
        <Tab label="Carton types" />
        <Tab label="Parcels" />
      </Tabs>
      {tab === 0 && <Station />}
      {tab === 1 && <CartonTypes />}
      {tab === 2 && <ParcelCloseOut />}
    </Page>
  );
}
