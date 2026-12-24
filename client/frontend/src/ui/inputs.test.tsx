import React from 'react';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Providers, mockApi } from './testing';
import { NumberField } from './NumberField';
import { SelectField } from './SelectField';
import { SearchField } from './SearchField';
import { ScanField } from './ScanField';
import { ItemPicker, WarehouseSelect } from './pickers';
import { CsvImportDialog } from './CsvImportDialog';

it('NumberField gives null when empty and says what is wrong', async () => {
  const change = vi.fn();
  render(<NumberField label="Quantity" value={3} onChange={change} integer min={1} max={9} />);
  const field = screen.getByRole('textbox', { name: 'Quantity' });
  await userEvent.clear(field);
  expect(change).toHaveBeenLastCalledWith(null);
  await userEvent.type(field, '12');
  await userEvent.tab();
  expect(screen.getByText('Enter a number from 1 to 9')).toBeInTheDocument();
  expect(change).not.toHaveBeenCalledWith(12);
  await userEvent.clear(field);
  await userEvent.type(field, '7');
  expect(change).toHaveBeenLastCalledWith(7);
});

it('SelectField humanizes enum values and gives null for its none choice', async () => {
  const change = vi.fn();
  render(<SelectField label="Status" value="OPEN" onChange={change} none="Any status" options={['OPEN', 'IN_PROGRESS']} />);
  await userEvent.click(screen.getByRole('combobox', { name: 'Status' }));
  await userEvent.click(screen.getByRole('option', { name: 'In progress' }));
  expect(change).toHaveBeenLastCalledWith('IN_PROGRESS');
  await userEvent.click(screen.getByRole('combobox', { name: 'Status' }));
  await userEvent.click(screen.getByRole('option', { name: 'Any status' }));
  expect(change).toHaveBeenLastCalledWith(null);
});

it('SearchField waits for typing to stop, and clears at once', async () => {
  vi.useFakeTimers();
  try {
    const change = vi.fn();
    render(<SearchField value="" onChange={change} delay={300} />);
    fireEvent.change(screen.getByRole('searchbox', { name: 'Search' }), { target: { value: 'SO-1' } });
    expect(change).not.toHaveBeenCalled();
    act(() => { vi.advanceTimersByTime(300); });
    expect(change).toHaveBeenLastCalledWith('SO-1');
    fireEvent.click(screen.getByRole('button', { name: 'Clear search' }));
    expect(change).toHaveBeenLastCalledWith('');
  } finally {
    vi.useRealTimers();
  }
});

it('ScanField clears after a good scan and keeps the reason for a bad one', async () => {
  const onScan = vi.fn((code: string) => { if (code === 'BAD') throw new Error('Not this pallet: scan P-2'); });
  render(<ScanField label="Scan the pallet" onScan={onScan} />);
  const field = screen.getByRole('textbox', { name: 'Scan the pallet' });
  await userEvent.type(field, 'BAD{Enter}');
  expect(await screen.findByText('Not this pallet: scan P-2')).toBeInTheDocument();
  expect(field).toHaveValue('BAD');
  // Still selected: the next scan replaces it.
  await userEvent.type(field, 'P-2{Enter}', { initialSelectionStart: 0, initialSelectionEnd: 3 });
  expect(await screen.findByText('Last scan: P-2')).toBeInTheDocument();
  expect(field).toHaveValue('');
  expect(onScan).toHaveBeenCalledTimes(2);
});

it('ItemPicker searches the server and returns the SKU', async () => {
  const { calls, restore } = mockApi({
    'GET /api/items': [{ sku: '1000-1002-01', name: 'Blueberries', defaultUom: 'Case', onHand: 7 }],
  });
  try {
    const change = vi.fn();
    render(<Providers><ItemPicker value={null} onChange={change} warehouseId={1} /></Providers>);
    await userEvent.type(screen.getByRole('combobox', { name: 'Item' }), 'blue');
    await waitFor(() => expect(calls.some((c) => c.url.includes('search=blue') && c.url.includes('warehouseId=1'))).toBe(true));
    await userEvent.click(await screen.findByText('1000-1002-01'));
    expect(change).toHaveBeenCalledWith('1000-1002-01', expect.objectContaining({ name: 'Blueberries' }));
  } finally {
    restore();
  }
});

it('WarehouseSelect picks the first warehouse when asked', async () => {
  const { restore } = mockApi({ 'GET /api/warehouses': [{ id: 4, name: 'Fresno' }, { id: 5, name: 'Reno' }] });
  try {
    const change = vi.fn();
    render(<Providers><WarehouseSelect value={null} onChange={change} pickFirst /></Providers>);
    await waitFor(() => expect(change).toHaveBeenCalledWith(4));
  } finally {
    restore();
  }
});

it('CsvImportDialog lists every problem and stays open, then closes when it goes through', async () => {
  const close = vi.fn();
  const onImport = vi.fn().mockResolvedValueOnce(['Line 2: no location B-09', 'Line 3: max_weight is not a number']).mockResolvedValueOnce([]);
  render(<Providers><CsvImportDialog open onClose={close} title="Import" header="location,max_weight" description="Columns." onImport={onImport} /></Providers>);
  const csv = screen.getByRole('textbox', { name: 'CSV' });
  await userEvent.type(csv, 'B-09,10');
  await userEvent.click(screen.getByRole('button', { name: 'Import' }));
  expect(await screen.findByText('Line 2: no location B-09')).toBeInTheDocument();
  expect(screen.getByText('Line 3: max_weight is not a number')).toBeInTheDocument();
  expect(close).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('button', { name: 'Import' }));
  await waitFor(() => expect(close).toHaveBeenCalled());
  expect(onImport).toHaveBeenLastCalledWith('location,max_weight\nB-09,10');
});
