import React, { useEffect, useState } from 'react';
import { Checkbox, FormControlLabel, Stack, TextField } from '@mui/material';
import type { Storage } from './api-types';
import { api } from './service';
import { FormDialog, NumberField, SelectField } from './ui';

interface StorageDetailsModalProps {
  /** The location to edit, or null to add one. */
  value: Storage | null;
  warehouseId: number;
  onClose?: () => void;
  show: boolean;
}

// CROSS_DOCK: a lane for cross-docked stock, never a putaway suggestion (design.md §17.8).
// QUARANTINE: takes held stock only (design.md §16.4).
const SPACE_TYPES = [
  { value: 'SHELF', label: 'Shelf' },
  { value: 'RACK', label: 'Rack' },
  { value: 'FLOOR', label: 'Floor' },
  { value: 'CROSS_DOCK', label: 'Cross-dock lane' },
  { value: 'QUARANTINE', label: 'Quarantine' },
];

/** Adds or edits a storage location: its codes, size, map place and slotting limits. */
export default function StorageDetailsModal({ value, warehouseId, onClose, show }: StorageDetailsModalProps) {
  const [storage, setStorage] = useState<Storage>({} as Storage);
  useEffect(() => { if (show) setStorage(value ? { ...value } : { spaceType: 'SHELF', capacity: 1 } as Storage); }, [show, value]);
  const set = <K extends keyof Storage>(key: K, v: Storage[K]) => setStorage((s) => ({ ...s, [key]: v }));
  const num = (key: 'shelfWidth' | 'shelfHeight' | 'shelfDepth' | 'temperture' | 'capacity', label: string, extra: { min?: number, integer?: boolean } = {}) => (
    <NumberField label={label} value={storage[key] ?? null} onChange={(v) => set(key, v ?? undefined)} fullWidth {...extra} />
  );

  const save = async () => {
    const body = { ...storage, spaceType: storage.spaceType || 'SHELF', warehouseId };
    if (storage.id) await api('PUT', `/api/warehouses/${warehouseId}/storage/${storage.id}`, body);
    else await api('POST', `/api/warehouses/${warehouseId}/storage`, body);
    onClose?.();
  };

  return (
    <FormDialog open={show} onClose={() => onClose?.()} title={value ? `Edit ${value.name ?? 'location'}` : 'New location'} submitLabel="Save location"
      onSubmit={save} closeOnSuccess={false} submitDisabled={!storage.name?.trim()}>
      <Stack direction="row" spacing={2}>
        <TextField label="Name" required fullWidth value={storage.name ?? ''} onChange={(e) => set('name', e.target.value)} />
        <SelectField label="Type" value={storage.spaceType || 'SHELF'} onChange={(v) => set('spaceType', v ?? 'SHELF')} options={SPACE_TYPES} size="medium" minWidth={200} />
      </Stack>
      <Stack direction="row" spacing={2}>
        <TextField label="Scan code" fullWidth value={storage.scanCode ?? ''} onChange={(e) => set('scanCode', e.target.value)} />
        <TextField label="Storage region" fullWidth placeholder="A putaway region, e.g. A1" value={storage.storageRegion ?? ''} onChange={(e) => set('storageRegion', e.target.value)} />
      </Stack>
      <Stack direction="row" spacing={2}>
        {num('shelfWidth', 'Shelf width', { min: 0 })}
        {num('shelfHeight', 'Shelf height', { min: 0 })}
        {num('shelfDepth', 'Shelf depth', { min: 0 })}
      </Stack>
      <Stack direction="row" spacing={2}>
        {num('capacity', 'Capacity (pallets)', { min: 0, integer: true })}
        {num('temperture', 'Temperature')}
      </Stack>
      <Stack direction="row" spacing={1}>
        {(['mapX', 'mapY', 'mapWidth', 'mapHeight'] as const).map((field) => (
          <NumberField key={field} label={`Map ${field.replace('map', '')}`} integer value={storage[field] ?? null} onChange={(v) => set(field, v)} />
        ))}
      </Stack>
      <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
        <NumberField label="Level height" min={0} helperText="Shelf floor above the ground" value={storage.levelHeight ?? null} onChange={(v) => set('levelHeight', v)} />
        <NumberField label="Max weight" min={0} helperText="Empty: not checked" value={storage.maxWeight ?? null} onChange={(v) => set('maxWeight', v)} />
        <FormControlLabel label="Slottable" control={<Checkbox checked={storage.slottable ?? true} onChange={(e) => set('slottable', e.target.checked)} />} />
      </Stack>
    </FormDialog>
  );
}
