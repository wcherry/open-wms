import React, { useEffect, useState } from 'react';
import { Stack, TextField, Typography } from '@mui/material';
import type { Item } from './api-types';
import { api } from './service';
import { FormDialog, NumberField, WarehouseSelect, useNotify } from './ui';

interface NewItemDialogProps {
  show: boolean;
  /** `sku` of the item added, or null when cancelled. */
  onClose: (sku: string | null) => void;
}

type Num = number | null;

/**
 * Adds an item (KI-119): its SKU and name, the base unit it is counted in, and what putaway and
 * slotting check it against (size, weight, temperature). More units (cases, pallets) are added
 * from the item once it exists. The server refuses a SKU in use or a bad value, with the reason.
 */
export default function NewItemDialog({ show, onClose }: NewItemDialogProps) {
  const notify = useNotify();
  const [sku, setSku] = useState('');
  const [name, setName] = useState('');
  const [unit, setUnit] = useState('each');
  const [cost, setCost] = useState<Num>(null);
  const [size, setSize] = useState<{ width: Num; height: Num; depth: Num; weight: Num }>({ width: null, height: null, depth: null, weight: null });
  const [temp, setTemp] = useState<{ min: Num; max: Num }>({ min: null, max: null });
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  useEffect(() => {
    if (!show) return;
    setSku(''); setName(''); setUnit('each'); setCost(null);
    setSize({ width: null, height: null, depth: null, weight: null }); setTemp({ min: null, max: null }); setWarehouseId(null);
  }, [show]);

  const upsideDown = temp.min !== null && temp.max !== null && temp.min > temp.max;
  const save = async () => {
    const item: Item = {
      sku: sku.trim(), name: name.trim(), defaultUom: unit.trim() || null, unitCost: cost,
      defaultUomWidth: size.width, defaultUomHeight: size.height, defaultUomDepth: size.depth, defaultUomWeight: size.weight,
      tempertureMin: temp.min, tempertureMax: temp.max, preferedWarehouseId: warehouseId,
    };
    await api('POST', '/api/items', item);
    notify(`Added ${item.sku}. It shows on Stock once some is received.`);
    onClose(item.sku);
  };

  return (
    <FormDialog open={show} onClose={() => onClose(null)} title="New item" submitLabel="Add item" onSubmit={save} closeOnSuccess={false}
      submitDisabled={!sku.trim() || !name.trim() || upsideDown} maxWidth="md">
      <Stack direction="row" spacing={2}>
        <TextField label="SKU" required value={sku} onChange={(e) => setSku(e.target.value)} slotProps={{ htmlInput: { maxLength: 64 } }} />
        <TextField label="Name" required fullWidth value={name} onChange={(e) => setName(e.target.value)} slotProps={{ htmlInput: { maxLength: 256 } }} />
      </Stack>
      <Stack direction="row" spacing={2}>
        <TextField label="Base unit" value={unit} onChange={(e) => setUnit(e.target.value)} helperText="What one is counted as: each, box, kg" />
        <NumberField label="Unit cost" min={0} value={cost} onChange={setCost} helperText="What one base unit is worth" />
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="No preference" label="Preferred warehouse" size="medium" fullWidth />
      </Stack>
      <Typography variant="subtitle2">One base unit</Typography>
      <Stack direction="row" spacing={2}>
        <NumberField label="Width" min={0} value={size.width} onChange={(v) => setSize((s) => ({ ...s, width: v }))} />
        <NumberField label="Height" min={0} value={size.height} onChange={(v) => setSize((s) => ({ ...s, height: v }))} />
        <NumberField label="Depth" min={0} value={size.depth} onChange={(v) => setSize((s) => ({ ...s, depth: v }))} />
        <NumberField label="Weight" min={0} value={size.weight} onChange={(v) => setSize((s) => ({ ...s, weight: v }))} />
      </Stack>
      <Stack direction="row" spacing={2}>
        <NumberField label="Lowest temperature" value={temp.min} onChange={(v) => setTemp((t) => ({ ...t, min: v }))}
          helperText="Empty: any" error={upsideDown ? 'Above the highest' : undefined} />
        <NumberField label="Highest temperature" value={temp.max} onChange={(v) => setTemp((t) => ({ ...t, max: v }))} helperText="Empty: any" />
      </Stack>
    </FormDialog>
  );
}
