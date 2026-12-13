/** The packing station (design.md §17.4): scan an order or tote, open a carton, scan every
 * unit in, weigh and close, print the label. Built for a scanner and keyboard. */
import React, { useEffect, useRef, useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, Grid, IconButton, MenuItem, Paper, Stack, Tab, Table, TableBody,
  TableCell, TableHead, TableRow, Tabs, TextField, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps } from './schema';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import BarCode from './components/BarCode';
import Page from './components/Page';
import { ParcelCloseOut, ParcelLabel } from './ParcelShipping';
import PanelBar from './components/PanelBar';
import type { Carton, CartonLabel, CartonType, PackableOrder, PackingView } from './api-types';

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

function Station({ setNotification }: BaseProps) {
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
      setNotification(`Carton ${c.scanCode} open`);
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
      setNotification(`Carton ${closed.scanCode} closed`);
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
              <Typography variant="h5">Order {v.orderNumber} <Chip size="small" label={v.status.replace('_', ' ').toLowerCase()} /></Typography>
              {v.shipToName && <Typography color="text.secondary">Ship to {v.shipToName}</Typography>}
              <Table size="small">
                <TableHead><TableRow><TableCell>SKU</TableCell><TableCell>Item</TableCell><TableCell>Ordered</TableCell><TableCell>Picked</TableCell><TableCell>Packed</TableCell><TableCell>To pack</TableCell></TableRow></TableHead>
                <TableBody>
                  {v.lines.map((l) => (
                    <TableRow key={l.orderLineId} selected={l.qtyToPack > 0}>
                      <TableCell>{l.sku}</TableCell><TableCell>{l.name}</TableCell><TableCell>{l.qtyOrdered}</TableCell>
                      <TableCell>{l.qtyPicked}</TableCell><TableCell>{l.qtyPacked}</TableCell><TableCell><b>{l.qtyToPack}</b></TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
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
              <Table size="small" sx={{ mt: 2 }}>
                <TableHead><TableRow><TableCell>Carton</TableCell><TableCell>Status</TableCell><TableCell>Contents</TableCell><TableCell>Weight</TableCell></TableRow></TableHead>
                <TableBody>
                  {v.cartons.map((c) => (
                    <TableRow key={c.id} hover selected={c.id === cartonId} sx={{ cursor: 'pointer' }} onClick={() => { setCartonId(c.id); setLabel(null); }}>
                      <TableCell>{c.scanCode}</TableCell><TableCell>{c.status.toLowerCase()}</TableCell>
                      <TableCell>{c.contents.map((i) => `${i.qty} × ${i.sku}`).join(', ') || '–'}</TableCell><TableCell>{c.weight ?? '–'}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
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
                <Table size="small">
                  <TableBody>
                    {carton.contents.length === 0 && <TableRow><TableCell>Empty: scan items in.</TableCell></TableRow>}
                    {carton.contents.map((c) => (
                      <TableRow key={c.id}>
                        <TableCell>{c.sku}</TableCell><TableCell>{c.lotScanCode ? `lot ${c.lotScanCode}` : ''}</TableCell><TableCell>{c.qty}</TableCell>
                        <TableCell><IconButton size="small" aria-label={`Take out ${c.sku}`} onClick={() => remove(`/api/cartons/${carton.id}/items/${c.id}`)}><DeleteIcon fontSize="small" /></IconButton></TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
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
                <ParcelLabel cartonId={carton.id} onNotify={setNotification} />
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

function CartonTypes({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const types = useQuery({ queryKey: ['carton-types', 0], queryFn: () => api<CartonType[]>('GET', '/api/carton-types') });
  const [editing, setEditing] = useState<{ id: number | null; form: TypeForm } | null>(null);
  const [error, setError] = useState('');
  const save = async () => {
    const f = editing!.form;
    const body = { name: f.name, length: Number(f.length), width: Number(f.width), height: Number(f.height), maxWeight: Number(f.maxWeight), tareWeight: Number(f.tareWeight) };
    try {
      await api(editing!.id ? 'PUT' : 'POST', editing!.id ? `/api/carton-types/${editing!.id}` : '/api/carton-types', body);
      setNotification(`Carton type ${f.name} saved`);
      setEditing(null);
      queryClient.invalidateQueries({ queryKey: ['carton-types'] });
    } catch (e) { setError(errorMessage(e)); }
  };
  const retire = async (t: CartonType) => {
    try {
      await api('DELETE', `/api/carton-types/${t.id}`);
      queryClient.invalidateQueries({ queryKey: ['carton-types'] });
    } catch (e) { setError(errorMessage(e)); }
  };
  const manage = can('MANAGE_OPERATIONS');
  return (
    <Paper sx={{ p: 2 }}>
      {manage && <Button variant="contained" sx={{ mb: 2 }} onClick={() => { setError(''); setEditing({ id: null, form: blankType }); }}>New carton type</Button>}
      <Table size="small">
        <TableHead><TableRow><TableCell>Name</TableCell><TableCell>Inside (L × W × H)</TableCell><TableCell>Max weight</TableCell><TableCell>Box weight</TableCell><TableCell /></TableRow></TableHead>
        <TableBody>
          {types.data?.length === 0 && <TableRow><TableCell colSpan={5}>No carton types yet.</TableCell></TableRow>}
          {(types.data ?? []).map((t) => (
            <TableRow key={t.id}>
              <TableCell>{t.name}</TableCell><TableCell>{t.length} × {t.width} × {t.height}</TableCell><TableCell>{t.maxWeight}</TableCell><TableCell>{t.tareWeight}</TableCell>
              <TableCell>
                {manage && (
                  <>
                    <Button size="small" onClick={() => setEditing({ id: t.id, form: { name: t.name, length: String(t.length), width: String(t.width), height: String(t.height), maxWeight: String(t.maxWeight), tareWeight: String(t.tareWeight) } })}>Edit</Button>
                    <Button size="small" color="error" onClick={() => retire(t)}>Retire</Button>
                  </>
                )}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {editing && (
        <Dialog open onClose={() => setEditing(null)}>
          <DialogTitle>{editing.id ? 'Edit carton type' : 'New carton type'}</DialogTitle>
          <DialogContent>
            {error && <Alert severity="error" sx={{ mb: 1 }}>{error}</Alert>}
            <Grid container spacing={1} sx={{ mt: 1 }}>
              {([['name', 'Name'], ['length', 'Length'], ['width', 'Width'], ['height', 'Height'], ['maxWeight', 'Max weight'], ['tareWeight', 'Box weight']] as const).map(([k, l]) => (
                <Grid key={k} size={k === 'name' ? 12 : 4}>
                  <TextField fullWidth size="small" label={l} value={editing.form[k]} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, [k]: e.target.value } })} />
                </Grid>
              ))}
            </Grid>
          </DialogContent>
          <DialogActions>
            <Button onClick={() => setEditing(null)}>Cancel</Button>
            <Button variant="contained" disabled={!editing.form.name.trim()} onClick={save}>Save</Button>
          </DialogActions>
        </Dialog>
      )}
    </Paper>
  );
}

export default function PackingPage(props: BaseProps) {
  const [tab, setTab] = useState(0);
  return (
    <Page>
      <PanelBar title="Packing"><span /></PanelBar>
      <Tabs value={tab} onChange={(_, t) => setTab(t)} sx={{ mb: 1 }}>
        <Tab label="Station" />
        <Tab label="Carton types" />
        <Tab label="Parcels" />
      </Tabs>
      {tab === 0 && <Station {...props} />}
      {tab === 1 && <CartonTypes {...props} />}
      {tab === 2 && <ParcelCloseOut />}
    </Page>
  );
}
