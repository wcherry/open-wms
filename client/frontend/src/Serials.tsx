/** Serial numbers (design.md §16.8): look one up (where it is, or the customer it went to, and
 * its history), list an item's serials, and set how an item is tracked. */
import React, { useState } from 'react';
import {
  Alert, Button, Chip, MenuItem, Paper, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { Serial, SerialHistory } from './api-types';
import type { BaseProps } from './schema';

const when = (d?: string | null) => (d ? new Date(d).toLocaleString() : '');
const where = (s: Serial) =>
  s.customer || s.orderNumber ? `Order ${s.orderNumber ?? s.orderId}${s.customer ? ` for ${s.customer}` : ''}` : [s.storageName, s.palletLpn && `pallet ${s.palletLpn}`].filter(Boolean).join(', ');

/** Inventory → Serials. */
export default function SerialsPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const [sku, setSku] = useState('');
  const [serial, setSerial] = useState('');
  const [found, setFound] = useState<SerialHistory | null>(null);
  const [list, setList] = useState<Serial[] | null>(null);
  const [mode, setMode] = useState('FULL');
  const [lotId, setLotId] = useState('');
  const [toRegister, setToRegister] = useState('');
  const [error, setError] = useState('');

  const look = async () => {
    setError('');
    setList(null);
    try {
      if (serial.trim()) setFound(await api<SerialHistory>('GET', `/api/serials/${encodeURIComponent(sku.trim())}/${encodeURIComponent(serial.trim())}`));
      else { setFound(null); setList(await api<Serial[]>('GET', `/api/serials?sku=${encodeURIComponent(sku.trim())}`)); }
    } catch (e) { setFound(null); setError(errorMessage(e)); }
  };
  const setTracking = async () => {
    setError('');
    try { await api('PUT', `/api/items/${encodeURIComponent(sku.trim())}/serial-tracking`, { serialTracking: mode }); setNotification(`${sku.trim()} is now tracked: ${mode.toLowerCase()}`); } catch (e) { setError(errorMessage(e)); }
  };

  const register = async () => {
    setError('');
    const serials = toRegister.split(/[\s,]+/).filter(Boolean);
    try {
      const r = await api<{ registered: number }>('POST', '/api/serials', { lotId: Number(lotId), serials });
      setNotification(`Registered ${r.registered} serials on lot ${lotId}`);
      setToRegister('');
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Page>
      <PanelBar title="Serials">
        <TextField size="small" label="SKU" value={sku} onChange={(e) => setSku(e.target.value)} />
        <TextField size="small" label="Serial (empty: all)" value={serial} onChange={(e) => setSerial(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') look(); }} />
        <Button variant="contained" disabled={!sku.trim()} onClick={look}>Find</Button>
      </PanelBar>
      <Paper sx={{ p: 2 }}>
        {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
        {found && (
          <>
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mb: 1 }}>
              <Typography variant="h6">{found.serial.sku} · {found.serial.serial}</Typography>
              <Chip label={found.serial.status.toLowerCase().replace('_', ' ')} color={found.serial.status === 'SHIPPED' ? 'success' : 'info'} />
            </Stack>
            <Typography sx={{ mb: 2 }}>{where(found.serial) || '–'}{found.serial.lotId ? ` · lot ${found.serial.lotCode ?? found.serial.lotId}` : ''}</Typography>
            <Table size="small">
              <TableHead><TableRow><TableCell>When</TableCell><TableCell>What</TableCell><TableCell>Lot</TableCell><TableCell>By</TableCell></TableRow></TableHead>
              <TableBody>
                {found.events.map((e, i) => (
                  <TableRow key={i}><TableCell>{when(e.createdAt)}</TableCell><TableCell>{e.event.toLowerCase()}{e.refType ? ` (${e.refType.toLowerCase()} ${e.refId})` : ''}</TableCell>
                    <TableCell>{e.lotId}</TableCell><TableCell>{e.createdBy}</TableCell></TableRow>
                ))}
              </TableBody>
            </Table>
          </>
        )}
        {list && (
          <Table size="small">
            <TableHead><TableRow><TableCell>Serial</TableCell><TableCell>Status</TableCell><TableCell>Where</TableCell><TableCell>Shipped</TableCell></TableRow></TableHead>
            <TableBody>
              {list.length === 0 && <TableRow><TableCell colSpan={4}>No serials.</TableCell></TableRow>}
              {list.map((s) => (
                <TableRow key={s.id} hover onClick={() => { setSerial(s.serial); setFound({ serial: s, events: [] }); }}>
                  <TableCell>{s.serial}</TableCell><TableCell>{s.status.toLowerCase().replace('_', ' ')}</TableCell><TableCell>{where(s)}</TableCell><TableCell>{when(s.shippedAt)}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
        <Typography variant="subtitle2" sx={{ mt: 3 }}>Register serials on a lot (items tracked from receipt; an incoming lot needs one per unit before it is received)</Typography>
        <Stack direction="row" spacing={1} sx={{ mt: 1, alignItems: 'flex-start' }}>
          <TextField size="small" label="Lot id" value={lotId} onChange={(e) => setLotId(e.target.value.replace(/\D/g, ''))} sx={{ width: 120 }} />
          <TextField size="small" label="Serials (one per line)" multiline minRows={2} value={toRegister} onChange={(e) => setToRegister(e.target.value)} sx={{ flex: 1 }} />
          <Button onClick={register} disabled={!lotId || !toRegister.trim()}>Register</Button>
        </Stack>
        {can('MANAGE_OPERATIONS') && sku.trim() && (
          <Stack direction="row" spacing={1} sx={{ mt: 3, alignItems: 'center' }}>
            <Typography>Track {sku.trim()} by serial:</Typography>
            <TextField select size="small" value={mode} onChange={(e) => setMode(e.target.value)}>
              <MenuItem value="NONE">none</MenuItem><MenuItem value="OUTBOUND">when picked</MenuItem><MenuItem value="FULL">from receipt</MenuItem>
            </TextField>
            <Button onClick={setTracking}>Set</Button>
          </Stack>
        )}
      </Paper>
    </Page>
  );
}
