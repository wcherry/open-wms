import React from 'react';
import { Autocomplete, Box, TextField, Typography } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import { api } from '../service';
import type { ItemMatch } from '../api-types';
import type { Storage, Warehouse } from '../schema';
import { SelectField } from './SelectField';

interface PickerCommon {
  label?: string;
  required?: boolean;
  disabled?: boolean;
  error?: string;
  helperText?: React.ReactNode;
  size?: 'small' | 'medium';
  fullWidth?: boolean;
}

/** A short wait after typing before asking the server. */
function useDebounced<T>(value: T, ms = 250): T {
  const [v, setV] = React.useState(value);
  React.useEffect(() => { const t = setTimeout(() => setV(value), ms); return () => clearTimeout(t); }, [value, ms]);
  return v;
}

export interface ItemPickerProps extends PickerCommon {
  /** The chosen SKU, or null. */
  value: string | null;
  onChange: (sku: string | null, item: ItemMatch | null) => void;
  /** Count on hand in this warehouse only. */
  warehouseId?: number;
}

/**
 * Pick an item by SKU or name (`GET /api/items`), showing its name and what's on hand. Typing a
 * SKU and leaving the field keeps it, for an item the list hasn't loaded.
 */
export function ItemPicker({ value, onChange, warehouseId, label = 'Item', required, disabled, error, helperText, size = 'small', fullWidth }: ItemPickerProps) {
  const [input, setInput] = React.useState(value ?? '');
  const search = useDebounced(input);
  const items = useQuery({
    queryKey: ['item-search', search, warehouseId ?? 0],
    queryFn: () => api<ItemMatch[]>('GET', `/api/items?${new URLSearchParams({ search, limit: '20', ...(warehouseId ? { warehouseId: String(warehouseId) } : {}) })}`),
    staleTime: 30_000,
  });
  const options = items.data ?? [];
  const selected = options.find((o) => o.sku === value) ?? (value ? { sku: value, name: '', onHand: 0 } as ItemMatch : null);
  return (
    <Autocomplete<ItemMatch, false, false, false>
      value={selected}
      inputValue={input}
      onInputChange={(_, v) => setInput(v)}
      onChange={(_, item) => onChange(item?.sku ?? null, item)}
      options={options}
      loading={items.isFetching}
      filterOptions={(x) => x}
      getOptionLabel={(o) => o.sku}
      isOptionEqualToValue={(a, b) => a.sku === b.sku}
      disabled={disabled}
      fullWidth={fullWidth}
      noOptionsText={search ? `No item matches "${search}"` : 'Type a SKU or a name'}
      renderOption={({ key, ...props }, o) => (
        <Box component="li" key={key} {...props} sx={{ display: 'block !important' }}>
          <Typography variant="body2" sx={{ fontFamily: 'monospace' }}>{o.sku}</Typography>
          <Typography variant="caption" color="text.secondary">{o.name} · {o.onHand} {o.defaultUom?.toLowerCase() ?? 'ea'} on hand</Typography>
        </Box>
      )}
      renderInput={(params) => (
        <TextField {...params} label={label} size={size} required={required} error={!!error} helperText={error ?? helperText ?? (selected?.name || undefined)} />
      )}
      sx={{ minWidth: 220 }}
    />
  );
}

export interface LocationPickerProps extends PickerCommon {
  warehouseId: number;
  /** The chosen location's id, or null. */
  value: number | null;
  onChange: (id: number | null, location: Storage | null) => void;
  /** Only some locations: those in a region, those with room. */
  filter?: (location: Storage) => boolean;
}

/** Pick a location by name or scan code, showing its region and how full it is. */
export function LocationPicker({ warehouseId, value, onChange, filter, label = 'Location', required, disabled, error, helperText, size = 'small', fullWidth }: LocationPickerProps) {
  const storage = useQuery({
    queryKey: ['storage', warehouseId],
    enabled: warehouseId > 0,
    queryFn: () => api<Storage[]>('GET', `/api/warehouses/${warehouseId}/storage`),
  });
  const options = (storage.data ?? []).filter((s) => !filter || filter(s));
  const selected = options.find((s) => s.id === value) ?? null;
  return (
    <Autocomplete<Storage, false, false, false>
      value={selected}
      onChange={(_, s) => onChange(s?.id ?? null, s)}
      options={options}
      loading={storage.isPending && warehouseId > 0}
      getOptionLabel={(s) => s.name ?? ''}
      isOptionEqualToValue={(a, b) => a.id === b.id}
      filterOptions={(list, { inputValue }) => {
        const q = inputValue.trim().toLowerCase();
        return q ? list.filter((s) => s.name?.toLowerCase().includes(q) || s.scanCode?.toLowerCase().includes(q)) : list;
      }}
      disabled={disabled || warehouseId <= 0}
      fullWidth={fullWidth}
      noOptionsText="No location matches"
      renderOption={({ key, ...props }, s) => (
        <Box component="li" key={key} {...props} sx={{ display: 'block !important' }}>
          <Typography variant="body2">{s.name}</Typography>
          <Typography variant="caption" color="text.secondary">
            {[s.storageRegion, s.scanCode, s.capacity ? `${(s as Storage & { occupied?: number }).occupied ?? 0} of ${s.capacity} pallets` : null].filter(Boolean).join(' · ')}
          </Typography>
        </Box>
      )}
      renderInput={(params) => (
        <TextField {...params} label={label} size={size} required={required} error={!!error}
          helperText={error ?? helperText ?? (warehouseId <= 0 ? 'Choose a warehouse first' : undefined)} />
      )}
      sx={{ minWidth: 220 }}
    />
  );
}

export interface WarehouseSelectProps extends PickerCommon {
  value: number | null;
  onChange: (id: number | null) => void;
  /** Offer every warehouse at once, in words: "All warehouses". Chosen, it gives null. */
  all?: string;
  /** Pick the first warehouse when none is chosen (a page that shows one at a time). */
  pickFirst?: boolean;
}

/** The warehouse filter, first in a page header's filters. */
export function WarehouseSelect({ value, onChange, all, pickFirst, label = 'Warehouse', required, disabled, error, helperText, size = 'small', fullWidth }: WarehouseSelectProps) {
  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  React.useEffect(() => {
    if (pickFirst && (value === null || value === 0) && warehouses.data?.length) onChange(warehouses.data[0].id ?? null);
  }, [pickFirst, value, warehouses.data, onChange]);
  return (
    <SelectField<number>
      label={label}
      value={value === 0 ? null : value}
      onChange={onChange}
      none={all}
      options={(warehouses.data ?? []).map((w) => ({ value: w.id as number, label: w.name ?? `Warehouse ${w.id}` }))}
      required={required}
      disabled={disabled}
      error={error}
      helperText={helperText}
      size={size}
      fullWidth={fullWidth}
      minWidth={180}
    />
  );
}
