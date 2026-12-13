/** An item's freight description for the bill of lading (design.md §17.7): NMFC class and
 * number, and hazmat. Editable with MANAGE_OPERATIONS. */
import React, { useEffect, useState } from 'react';
import { Alert, Button, Checkbox, FormControlLabel, MenuItem, Stack, TextField } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import type { ItemFreight } from './api-types';

export const FREIGHT_CLASSES = ['50', '55', '60', '65', '70', '77.5', '85', '92.5', '100', '110', '125', '150', '175', '200', '250', '300', '400', '500'];

export default function ItemFreightForm({ sku }: { sku: string }) {
  const { can } = useAuth();
  const edit = can('MANAGE_OPERATIONS');
  const queryClient = useQueryClient();
  const uri = `/api/items/${encodeURIComponent(sku)}/freight`;
  const freight = useQuery({ queryKey: ['freight', sku], queryFn: () => api<ItemFreight>('GET', uri) });
  const [form, setForm] = useState({ freightClass: '', nmfcCode: '', hazmat: false, hazmatDescription: '' });
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  useEffect(() => {
    const f = freight.data;
    if (f) setForm({ freightClass: f.freightClass ?? '', nmfcCode: f.nmfcCode ?? '', hazmat: !!f.hazmat, hazmatDescription: f.hazmatDescription ?? '' });
  }, [freight.data]);

  const save = async () => {
    setError('');
    setMessage('');
    try {
      await api('PUT', uri, { freightClass: form.freightClass || null, nmfcCode: form.nmfcCode.trim() || null, hazmat: form.hazmat, hazmatDescription: form.hazmatDescription.trim() || null });
      setMessage('Saved');
      queryClient.invalidateQueries({ queryKey: ['freight', sku] });
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Stack spacing={2} sx={{ mt: 1, maxWidth: 520 }}>
      {(error || freight.error) && <Alert severity="error">{error || errorMessage(freight.error)}</Alert>}
      {message && <Alert severity="success">{message}</Alert>}
      <Stack direction="row" spacing={2}>
        <TextField select size="small" label="Freight class" sx={{ minWidth: 160 }} disabled={!edit} value={form.freightClass} onChange={(e) => setForm({ ...form, freightClass: e.target.value })}>
          <MenuItem value="">None</MenuItem>
          {FREIGHT_CLASSES.map((c) => <MenuItem key={c} value={c}>{c}</MenuItem>)}
        </TextField>
        <TextField size="small" label="NMFC number" disabled={!edit} value={form.nmfcCode} onChange={(e) => setForm({ ...form, nmfcCode: e.target.value })} />
      </Stack>
      <FormControlLabel control={<Checkbox checked={form.hazmat} disabled={!edit} onChange={(e) => setForm({ ...form, hazmat: e.target.checked })} />} label="Hazardous material" />
      {form.hazmat && (
        <TextField size="small" label="Hazmat description (UN number, name, class, packing group)" disabled={!edit} value={form.hazmatDescription}
          onChange={(e) => setForm({ ...form, hazmatDescription: e.target.value })} />
      )}
      {edit && <Button variant="contained" sx={{ alignSelf: 'flex-start' }} onClick={save}>Save</Button>}
    </Stack>
  );
}
