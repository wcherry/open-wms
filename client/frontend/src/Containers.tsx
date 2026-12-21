/** License plates and nested containers (design.md §16.7): look up an LPN, see what is in it,
 * make new LPNs, put containers on a pallet or take them off. */
import React, { useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, MenuItem, Paper, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import { PrintLabelsDialog } from './LabelParts';
import type { ContainerView as Container } from './api-types';
import type { BaseProps, Warehouse } from './schema';

const TYPES = ['PALLET', 'CASE', 'TOTE', 'CARTON'];

function Lots({ c, depth }: { c: Container; depth: number }) {
  return (
    <>
      <TableRow sx={{ bgcolor: depth === 0 ? 'action.hover' : undefined }}>
        <TableCell sx={{ pl: 2 + depth * 4 }}><strong>{c.lpn}</strong></TableCell>
        <TableCell><Chip size="small" label={c.containerType.toLowerCase()} /></TableCell>
        <TableCell>{c.status.toLowerCase()}</TableCell>
        <TableCell>{c.storageName ?? ''}</TableCell>
        <TableCell>{c.totalQty}</TableCell>
      </TableRow>
      {c.lots.map((l) => (
        <TableRow key={`lot-${l.lotId}`}>
          <TableCell sx={{ pl: 4 + depth * 4 }} colSpan={2}>Lot {l.lotId}{l.lotCode ? ` (${l.lotCode})` : ''}: {l.sku}</TableCell>
          <TableCell>{l.status.toLowerCase()}</TableCell><TableCell /><TableCell>{l.qty}</TableCell>
        </TableRow>
      ))}
    </>
  );
}

function NewDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (c: Container[]) => void }) {
  const [form, setForm] = useState({ warehouseId: 0, containerType: 'PALLET', count: '1', parentLpn: '' });
  const [error, setError] = useState('');
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const save = async () => {
    setError('');
    try {
      onDone(await api<Container[]>('POST', '/api/containers', {
        warehouseId: form.warehouseId, containerType: form.containerType, count: Number(form.count), parentLpn: form.parentLpn.trim() || undefined,
      }));
      onClose();
    } catch (e) { setError(errorMessage(e)); }
  };
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>New LPNs</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2} sx={{ mt: 1 }}>
          <TextField select label="Warehouse" value={form.warehouseId || ''} onChange={(e) => setForm({ ...form, warehouseId: Number(e.target.value) })}>
            {(warehouses.data ?? []).map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </TextField>
          <TextField select label="Type" value={form.containerType} onChange={(e) => setForm({ ...form, containerType: e.target.value })}>
            {TYPES.map((t) => <MenuItem key={t} value={t}>{t.toLowerCase()}</MenuItem>)}
          </TextField>
          <TextField label="How many (1–100)" value={form.count} onChange={(e) => setForm({ ...form, count: e.target.value.replace(/\D/g, '') })} />
          {form.containerType !== 'PALLET' && <TextField label="On pallet (LPN, optional)" value={form.parentLpn} onChange={(e) => setForm({ ...form, parentLpn: e.target.value })} />}
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={!form.warehouseId || !Number(form.count)} onClick={save}>Create</Button>
      </DialogActions>
    </Dialog>
  );
}

/** Inventory → Containers. */
export default function ContainersPage({ setNotification }: BaseProps) {
  const [lpn, setLpn] = useState('');
  const [container, setContainer] = useState<Container | null>(null);
  const [child, setChild] = useState('');
  const [creating, setCreating] = useState(false);
  // LPN labels (design.md §19.4): the containers just made, or the one found
  const [made, setMade] = useState<number[]>([]);
  const [printing, setPrinting] = useState<number[] | null>(null);
  const [error, setError] = useState('');

  const look = async (code = lpn) => {
    setError('');
    try { setContainer(await api<Container>('GET', `/api/containers/${encodeURIComponent(code.trim())}`)); } catch (e) { setContainer(null); setError(errorMessage(e)); }
  };
  const putOn = async () => {
    if (!container) return;
    setError('');
    try {
      const c = await api<Container>('GET', `/api/containers/${encodeURIComponent(child.trim())}`);
      setContainer(await api<Container>('PUT', `/api/containers/${c.id}/nest`, { parentLpn: container.lpn }));
      setNotification(`Put ${c.lpn} on ${container.lpn}`);
      setChild('');
    } catch (e) { setError(errorMessage(e)); }
  };
  const takeOff = async (c: Container) => {
    setError('');
    try { await api('PUT', `/api/containers/${c.id}/unnest`); setNotification(`Took ${c.lpn} off ${container?.lpn}`); look(container?.lpn); } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Page>
      <PanelBar title="Containers">
        <TextField size="small" label="LPN" value={lpn} onChange={(e) => setLpn(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') look(); }} />
        <Button onClick={() => look()} disabled={!lpn.trim()}>Find</Button>
        <Button variant="contained" onClick={() => setCreating(true)}>New LPNs</Button>
        {made.length > 0 && <Button onClick={() => setPrinting(made)}>Print LPN labels ({made.length})</Button>}
        {container && <Button onClick={() => setPrinting([container.id])}>Print label</Button>}
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        <Typography color="text.secondary" sx={{ mb: 2 }}>
          Scanning a pallet's LPN to receive, put away, move or hold it covers the cases, totes and cartons on it.
        </Typography>
        {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
        {container && (
          <>
            {container.parentLpn && <Alert severity="info" sx={{ mb: 2 }}>On pallet <Button size="small" onClick={() => { setLpn(container.parentLpn!); look(container.parentLpn!); }}>{container.parentLpn}</Button></Alert>}
            <Table size="small">
              <TableHead><TableRow><TableCell>LPN / lot</TableCell><TableCell>Type</TableCell><TableCell>Status</TableCell><TableCell>Location</TableCell><TableCell>Quantity</TableCell></TableRow></TableHead>
              <TableBody>
                <Lots c={container} depth={0} />
                {container.children.map((c) => <Lots key={c.id} c={c} depth={1} />)}
              </TableBody>
            </Table>
            {container.containerType === 'PALLET' && (
              <Box sx={{ mt: 2 }}>
                <Stack direction="row" spacing={1} sx={{ alignItems: 'center', flexWrap: 'wrap' }}>
                  <TextField size="small" label="Put on it (LPN)" value={child} onChange={(e) => setChild(e.target.value)} />
                  <Button onClick={putOn} disabled={!child.trim()}>Put on</Button>
                  {container.children.map((c) => <Button key={c.id} size="small" color="inherit" onClick={() => takeOff(c)}>Take off {c.lpn}</Button>)}
                </Stack>
              </Box>
            )}
          </>
        )}
      </Paper>
      <NewDialog open={creating} onClose={() => setCreating(false)}
        onDone={(cs) => { setNotification(`Created ${cs.map((c) => c.lpn).join(', ')}`); setMade(cs.map((c) => c.id)); if (cs.length === 1) { setLpn(cs[0].lpn); setContainer(cs[0]); } }} />
      {printing && <PrintLabelsDialog ids={printing} onClose={() => setPrinting(null)} />}
    </Page>
  );
}
