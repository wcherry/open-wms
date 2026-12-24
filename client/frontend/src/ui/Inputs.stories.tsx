import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Stack, Typography } from '@mui/material';
import { expect, userEvent, within } from 'storybook/test';
import { SelectField } from './SelectField';
import { NumberField } from './NumberField';
import { SearchField } from './SearchField';
import { ScanField } from './ScanField';
import { DateField, DateTimeField } from './DateField';
import { ItemPicker, LocationPicker, WarehouseSelect } from './pickers';
import { CsvImportDialog } from './CsvImportDialog';

const WAREHOUSES = [{ id: 1, name: 'Fresno' }, { id: 2, name: 'Bakersfield' }];
const ITEMS = [
  { sku: '1000-1000-01', name: 'Strawberries 10lb', defaultUom: 'Case', onHand: 120 },
  { sku: '1000-1002-01', name: 'Blueberries', defaultUom: 'Case', onHand: 0 },
];
const STORAGE = [
  { id: 11, name: 'A-01-01', storageRegion: 'Dry', scanCode: 'LOC-A0101', capacity: 2 },
  { id: 12, name: 'C-02-03', storageRegion: 'Cold', scanCode: 'LOC-C0203', capacity: 1 },
];

const meta: Meta = {
  title: 'Inputs/Fields',
  parameters: { api: { 'GET /api/warehouses': WAREHOUSES, 'GET /api/items': ITEMS, 'GET /api/warehouses/1/storage': STORAGE } },
};
export default meta;

function Show({ value }: { value: unknown }) {
  return <Typography variant="caption" color="text.secondary">Value: {JSON.stringify(value)}</Typography>;
}

export const Select: StoryObj = {
  render: function Select() {
    const [status, setStatus] = React.useState<string | null>(null);
    return (
      <Stack spacing={1} sx={{ maxWidth: 320 }}>
        <SelectField label="Status" value={status} onChange={setStatus} none="Any status" options={['OPEN', 'IN_PROGRESS', 'DONE']} />
        <Show value={status} />
      </Stack>
    );
  },
};

export const Number: StoryObj = {
  render: function Number() {
    const [qty, setQty] = React.useState<number | null>(4);
    return (
      <Stack spacing={2} sx={{ maxWidth: 320 }}>
        <NumberField label="Quantity" value={qty} onChange={setQty} integer min={1} max={99} unit="ea" required />
        <NumberField label="Weight" value={null} onChange={() => undefined} unit="lb" error="Heavier than the location allows (2,000 lb)" />
        <Show value={qty} />
      </Stack>
    );
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const field = c.getByRole('textbox', { name: /Quantity/ });
    await userEvent.clear(field);
    await userEvent.type(field, '2.5');
    await userEvent.tab();
    await expect(c.getByText('Enter a whole number')).toBeInTheDocument();
  },
};

export const Search: StoryObj = {
  render: function Search() {
    const [q, setQ] = React.useState('');
    return <Stack spacing={1} sx={{ maxWidth: 320 }}><SearchField value={q} onChange={setQ} placeholder="Order, PO or ship-to" /><Show value={q} /></Stack>;
  },
};

export const Scan: StoryObj = {
  render: () => (
    <Stack sx={{ maxWidth: 360 }}>
      <ScanField label="Scan the pick location" helperText="Expecting A-01-03"
        onScan={(code) => { if (code !== 'A-01-03') throw new Error(`${code} isn't the pick location: go to A-01-03`); }} />
    </Stack>
  ),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const field = c.getByRole('textbox', { name: 'Scan the pick location' });
    await userEvent.type(field, 'A-01-04{Enter}');
    await expect(await c.findByText("A-01-04 isn't the pick location: go to A-01-03")).toBeInTheDocument();
    // The refused code stays selected, so the next scan replaces it.
    await userEvent.type(field, 'A-01-03{Enter}', { skipClick: true });
    await expect(await c.findByText('Last scan: A-01-03')).toBeInTheDocument();
  },
};

export const Dates: StoryObj = {
  render: function Dates() {
    const [day, setDay] = React.useState<string | null>('2026-12-24');
    const [at, setAt] = React.useState<string | null>('2026-12-23T15:00:00Z');
    return (
      <Stack spacing={2} sx={{ maxWidth: 320 }}>
        <DateField label="Ship by" value={day} onChange={setDay} />
        <DateTimeField label="Appointment" value={at} onChange={setAt} timeZone="America/Los_Angeles" />
        <Show value={{ day, at }} />
      </Stack>
    );
  },
};

export const Pickers: StoryObj = {
  render: function Pickers() {
    const [warehouse, setWarehouse] = React.useState<number | null>(null);
    const [sku, setSku] = React.useState<string | null>(null);
    const [location, setLocation] = React.useState<number | null>(null);
    return (
      <Stack spacing={2} sx={{ maxWidth: 360 }}>
        <WarehouseSelect value={warehouse} onChange={setWarehouse} pickFirst />
        <ItemPicker value={sku} onChange={setSku} warehouseId={warehouse ?? undefined} />
        <LocationPicker warehouseId={warehouse ?? 0} value={location} onChange={setLocation} />
        <Show value={{ warehouse, sku, location }} />
      </Stack>
    );
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(await c.findByText('Fresno')).toBeInTheDocument();
  },
};

export const CsvImport: StoryObj = {
  render: () => (
    <CsvImportDialog open onClose={() => undefined} title="Import items" header="sku,name,default_uom"
      description="One item per line. A SKU that exists is updated; nothing changes if any line is wrong."
      onImport={async (csv) => (csv.includes('bad') ? ['Line 2: name is empty'] : [])} />
  ),
};
