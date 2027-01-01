/** Serial numbers (design.md §16.8): look one up (where it is, or the customer it went to, and
 * its history), list an item's serials, and set how an item is tracked. */
import React, { useState } from 'react';
import { Button, Stack, TextField } from '@mui/material';
import { api } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import type { Serial, SerialHistory } from './api-types';
import { DataTable, DateTime, ErrorAlert, PageHeader, Section, SelectField, StatusChip, humanize, useNotify } from './ui';

const where = (s: Serial) =>
  s.customer || s.orderNumber ? `Order ${s.orderNumber ?? s.orderId}${s.customer ? ` for ${s.customer}` : ''}` : [s.storageName, s.palletLpn && `pallet ${s.palletLpn}`].filter(Boolean).join(', ');

const TRACKING = [{ value: 'NONE', label: 'None' }, { value: 'OUTBOUND', label: 'When picked' }, { value: 'FULL', label: 'From receipt' }];

/** Inventory → Serials. */
export default function SerialsPage() {
  const notify = useNotify();
  const { can } = useAuth();
  const [sku, setSku] = useState('');
  const [serial, setSerial] = useState('');
  const [found, setFound] = useState<SerialHistory | null>(null);
  const [list, setList] = useState<Serial[] | null>(null);
  const [mode, setMode] = useState<string | null>('FULL');
  const [lotId, setLotId] = useState('');
  const [toRegister, setToRegister] = useState('');
  const [error, setError] = useState<unknown>(null);

  const look = async () => {
    if (!sku.trim()) return;
    setError(null);
    setList(null);
    try {
      if (serial.trim()) setFound(await api<SerialHistory>('GET', `/api/serials/${encodeURIComponent(sku.trim())}/${encodeURIComponent(serial.trim())}`));
      else { setFound(null); setList(await api<Serial[]>('GET', `/api/serials?sku=${encodeURIComponent(sku.trim())}`)); }
    } catch (e) { setFound(null); setError(e); }
  };
  const setTracking = async () => {
    setError(null);
    try { await api('PUT', `/api/items/${encodeURIComponent(sku.trim())}/serial-tracking`, { serialTracking: mode }); notify(`${sku.trim()} is now tracked: ${humanize(mode)}`); } catch (e) { setError(e); }
  };

  const register = async () => {
    setError(null);
    const serials = toRegister.split(/[\s,]+/).filter(Boolean);
    try {
      const r = await api<{ registered: number }>('POST', '/api/serials', { lotId: Number(lotId), serials });
      notify(`Registered ${r.registered} serials on lot ${lotId}`);
      setToRegister('');
    } catch (e) { setError(e); }
  };

  return (
    <Page>
      <PageHeader title="Serials">
        <TextField size="small" label="SKU" value={sku} onChange={(e) => setSku(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') look(); }} />
        <TextField size="small" label="Serial (empty: all)" value={serial} onChange={(e) => setSerial(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') look(); }} />
        <Button variant="contained" disabled={!sku.trim()} onClick={look}>Find</Button>
      </PageHeader>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <Stack spacing={2}>
        {found && (
          <Section title={`${found.serial.sku} · ${found.serial.serial}`}
            subtitle={`${where(found.serial) || '—'}${found.serial.lotId ? ` · lot ${found.serial.lotCode ?? found.serial.lotId}` : ''}`}
            actions={<StatusChip size="medium" status={found.serial.status} />}>
            <DataTable label={`History of serial ${found.serial.serial}`} rows={found.events} rowKey={(e) => `${e.createdAt}-${e.event}-${e.refId ?? ''}`}
              empty="No history recorded."
              columns={[
                { id: 'createdAt', header: 'When', cell: (e) => <DateTime value={e.createdAt} /> },
                { id: 'event', header: 'What', cell: (e) => `${humanize(e.event)}${e.refType ? ` (${humanize(e.refType)} ${e.refId})` : ''}` },
                { id: 'lotId', header: 'Lot' },
                { id: 'createdBy', header: 'By', cell: (e) => e.createdBy ?? '' },
              ]} />
          </Section>
        )}
        {list && (
          <Section title={`Serials of ${sku.trim()}`}>
            <DataTable label={`Serials of ${sku.trim()}`} rows={list} rowKey={(s) => s.id} empty="No serials." pageSize={50}
              onRowClick={(s) => { setSerial(s.serial); setFound({ serial: s, events: [] }); }} rowLabel={(s) => `serial ${s.serial}`}
              columns={[
                { id: 'serial', header: 'Serial', sortable: true },
                { id: 'status', header: 'Status', cell: (s) => <StatusChip status={s.status} /> },
                { id: 'where', header: 'Where', cell: where },
                { id: 'shippedAt', header: 'Shipped', cell: (s) => <DateTime value={s.shippedAt} warehouseId={s.warehouseId} /> },
              ]} />
          </Section>
        )}
        <Section title="Register serials on a lot" subtitle="For items tracked from receipt: an incoming lot needs one per unit before it is received.">
          <Stack direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
            <TextField size="small" label="Lot id" value={lotId} onChange={(e) => setLotId(e.target.value.replace(/\D/g, ''))} sx={{ width: 120 }} slotProps={{ htmlInput: { inputMode: 'numeric' } }} />
            <TextField size="small" label="Serials (one per line)" multiline minRows={2} value={toRegister} onChange={(e) => setToRegister(e.target.value)} sx={{ flex: 1 }} />
            <Button onClick={register} disabled={!lotId || !toRegister.trim()}>Register</Button>
          </Stack>
        </Section>
        {can('MANAGE_OPERATIONS') && sku.trim() && (
          <Section title={`Track ${sku.trim()} by serial`}>
            <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
              <SelectField label="Tracking" value={mode} onChange={setMode} options={TRACKING} />
              <Button onClick={setTracking}>Set tracking</Button>
            </Stack>
          </Section>
        )}
      </Stack>
    </Page>
  );
}
