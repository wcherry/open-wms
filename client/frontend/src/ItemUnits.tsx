/**
 * Units of measure (design.md §16.2): an item's units, editable with MANAGE_OPERATIONS, and a
 * picker for quantity fields. Quantities are stored in the base unit; other units say how many
 * base units they hold.
 */
import React, { useEffect, useState } from 'react';
import {
  Button, Checkbox, IconButton, MenuItem, Radio, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import type { ItemUom, ItemUomDto } from './api-types';
import { ErrorAlert, Loading } from './ui';

export function useUnits(sku: string | null | undefined) {
  return useQuery({
    queryKey: ['uoms', sku],
    queryFn: () => api<ItemUom[]>('GET', `/api/items/${encodeURIComponent(sku!)}/uoms`),
    enabled: !!sku,
    staleTime: 60_000,
  });
}

/** A unit picker for one item's quantity field; the empty value is the base unit. */
export function UnitSelect({ sku, value, onChange, label = 'Unit' }: { sku: string; value: string; onChange: (code: string) => void; label?: string }) {
  const units = useUnits(sku);
  const base = units.data?.find((u) => u.isBase);
  return (
    <TextField select size="small" label={label} sx={{ minWidth: 90 }} value={value} onChange={(e) => onChange(e.target.value)}>
      <MenuItem value="">{base ? base.uomCode : 'Base'}</MenuItem>
      {(units.data ?? []).filter((u) => !u.isBase).map((u) => (
        <MenuItem key={u.uomCode} value={u.uomCode}>{u.uomCode} ({u.qtyInBase} {base?.uomCode ?? ''})</MenuItem>
      ))}
    </TextField>
  );
}

type Row = { uomCode: string; name: string; qtyInBase: string; isBase: boolean; gtin: string };

const toRow = (u: ItemUom): Row => ({ uomCode: u.uomCode, name: u.name ?? '', qtyInBase: String(u.qtyInBase), isBase: u.isBase, gtin: u.gtin ?? '' });

export function rowsToDtos(rows: Row[], receiving: string, picking: string): ItemUomDto[] {
  return rows.map((r) => ({
    uomCode: r.uomCode.trim().toUpperCase(),
    name: r.name.trim() || null,
    qtyInBase: r.isBase ? 1 : Number(r.qtyInBase),
    isBase: r.isBase,
    gtin: r.gtin.trim() || null,
    isReceivingDefault: r.uomCode.trim().toUpperCase() === receiving,
    isPickingDefault: r.uomCode.trim().toUpperCase() === picking,
  }) as ItemUomDto);
}

export default function ItemUnits({ sku }: { sku: string }) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const units = useUnits(sku);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [receiving, setReceiving] = useState('');
  const [picking, setPicking] = useState('');
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    if (units.data) {
      setRows(units.data.map(toRow));
      setReceiving(units.data.find((u) => u.isReceivingDefault)?.uomCode ?? '');
      setPicking(units.data.find((u) => u.isPickingDefault)?.uomCode ?? '');
    }
  }, [units.data]);

  const save = useMutation({
    mutationFn: (dtos: ItemUomDto[]) => api<ItemUom[]>('PUT', `/api/items/${encodeURIComponent(sku)}/uoms`, dtos),
    onSuccess: (saved) => {
      setError(null);
      queryClient.setQueryData(['uoms', sku], saved);
    },
    onError: (e) => setError(e),
  });

  if (units.error) return <ErrorAlert error={units.error} onRetry={() => units.refetch()} />;
  if (units.isLoading || !rows) return <Loading label="Loading the units" />;
  const editable = can('MANAGE_OPERATIONS');
  const set = (i: number, patch: Partial<Row>) => setRows(rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  const baseCode = rows.find((r) => r.isBase)?.uomCode || 'base';

  return (
    <Stack spacing={1}>
      <Typography variant="body2" color="text.secondary">
        Stock is kept in the base unit ({baseCode}); other units hold a number of {baseCode}. Scanning a unit's GTIN counts one of that unit.
      </Typography>
      {/* An editable grid: a field in every cell, so a plain table rather than a DataTable. */}
      <Table size="small" aria-label={`Units of ${sku}`}>
        <TableHead>
          <TableRow>
            <TableCell>Code</TableCell><TableCell>Name</TableCell><TableCell>Holds</TableCell><TableCell>Base</TableCell>
            <TableCell>GTIN</TableCell><TableCell>Receive in</TableCell><TableCell>Pick in</TableCell>{editable && <TableCell />}
          </TableRow>
        </TableHead>
        <TableBody>
          {rows.map((r, i) => (
            <TableRow key={i}>
              <TableCell>{editable ? <TextField size="small" sx={{ width: 80 }} value={r.uomCode} onChange={(e) => set(i, { uomCode: e.target.value })} slotProps={{ htmlInput: { 'aria-label': 'Unit code' } }} /> : r.uomCode}</TableCell>
              <TableCell>{editable ? <TextField size="small" value={r.name} onChange={(e) => set(i, { name: e.target.value })} /> : r.name}</TableCell>
              <TableCell>
                {r.isBase ? `1 ${baseCode}` : editable
                  ? <TextField size="small" sx={{ width: 90 }} value={r.qtyInBase} onChange={(e) => set(i, { qtyInBase: e.target.value.replace(/\D/g, '') })} slotProps={{ htmlInput: { 'aria-label': 'Holds', inputMode: 'numeric' } }} />
                  : `${r.qtyInBase} ${baseCode}`}
              </TableCell>
              <TableCell><Radio size="small" checked={r.isBase} disabled={!editable} slotProps={{ input: { 'aria-label': `${r.uomCode || 'New unit'} is the base unit` } }} onChange={() => setRows(rows.map((x, j) => ({ ...x, isBase: j === i })))} /></TableCell>
              <TableCell>{editable ? <TextField size="small" sx={{ width: 160 }} value={r.gtin} onChange={(e) => set(i, { gtin: e.target.value.replace(/\D/g, '') })} /> : r.gtin}</TableCell>
              <TableCell><Checkbox size="small" disabled={!editable} slotProps={{ input: { 'aria-label': `Receive in ${r.uomCode || 'new unit'}` } }} checked={receiving === r.uomCode.toUpperCase()} onChange={() => setReceiving(r.uomCode.toUpperCase())} /></TableCell>
              <TableCell><Checkbox size="small" disabled={!editable} slotProps={{ input: { 'aria-label': `Pick in ${r.uomCode || 'new unit'}` } }} checked={picking === r.uomCode.toUpperCase()} onChange={() => setPicking(r.uomCode.toUpperCase())} /></TableCell>
              {editable && (
                <TableCell>
                  <IconButton aria-label="Remove unit" disabled={r.isBase} onClick={() => setRows(rows.filter((_, j) => j !== i))}><DeleteIcon /></IconButton>
                </TableCell>
              )}
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <ErrorAlert error={error} onClose={() => setError(null)} />
      {editable && (
        <Stack direction="row" spacing={1}>
          <Button onClick={() => setRows([...rows, { uomCode: '', name: '', qtyInBase: '', isBase: false, gtin: '' }])}>Add unit</Button>
          <Button variant="contained" disabled={save.isPending} onClick={() => save.mutate(rowsToDtos(rows, receiving, picking))}>Save units</Button>
        </Stack>
      )}
    </Stack>
  );
}
