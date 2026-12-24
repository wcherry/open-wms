import React from 'react';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ApiError } from '../service';
import { DataTable, type Column } from './DataTable';

type Row = { id: number; sku: string; qty: number | null };
const rows: Row[] = [{ id: 1, sku: 'B-2', qty: 5 }, { id: 2, sku: 'A-1', qty: null }, { id: 3, sku: 'C-3', qty: 12 }];
const columns: Column<Row>[] = [{ id: 'sku', header: 'SKU', sortable: true }, { id: 'qty', header: 'On hand', unit: 'ea', numeric: true, sortable: true }];
const firstColumn = () => screen.getAllByRole('row').slice(1).map((r) => within(r).getAllByRole('rowheader')[0].textContent);

it('puts the unit in the header, right-aligns numbers, and sorts with unknowns last', async () => {
  render(<DataTable label="Stock" columns={columns} rows={rows} rowKey={(r) => r.id} empty="No stock." />);
  expect(screen.getByRole('columnheader', { name: 'On hand (ea)' })).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'On hand (ea)' }));
  expect(firstColumn()).toEqual(['B-2', 'C-3', 'A-1']);
  await userEvent.click(screen.getByRole('button', { name: 'On hand (ea)' }));
  expect(firstColumn()).toEqual(['C-3', 'B-2', 'A-1']);
  expect(screen.getAllByRole('cell').find((c) => c.textContent === '12')).toHaveStyle({ textAlign: 'right' });
});

it('shows placeholder rows, then the empty sentence, then an error with retry', async () => {
  const retry = vi.fn();
  const { rerender } = render(<DataTable label="Stock" columns={columns} rows={undefined} loading rowKey={(r) => r.id} empty="No stock in Fresno yet." />);
  expect(screen.getByRole('table', { name: 'Stock' })).toHaveAttribute('aria-busy', 'true');
  rerender(<DataTable label="Stock" columns={columns} rows={[]} rowKey={(r) => r.id} empty="No stock in Fresno yet." />);
  expect(screen.getByText('No stock in Fresno yet.')).toBeInTheDocument();
  rerender(<DataTable label="Stock" columns={columns} rows={undefined} error={new ApiError('Server busy', 503)} onRetry={retry} rowKey={(r) => r.id} empty="x" />);
  await userEvent.click(screen.getByRole('button', { name: 'Retry' }));
  expect(retry).toHaveBeenCalled();
});

it('opens a row on click and on Enter, but not from its actions', async () => {
  const open = vi.fn();
  const act = vi.fn();
  render(<DataTable label="Stock" columns={columns} rows={rows} rowKey={(r) => r.id} empty="x" onRowClick={open}
    actions={(r) => <button onClick={() => act(r.sku)}>Remove {r.sku}</button>} />);
  await userEvent.click(screen.getByText('B-2'));
  expect(open).toHaveBeenLastCalledWith(rows[0]);
  screen.getAllByRole('row')[3].focus();
  await userEvent.keyboard('{Enter}');
  expect(open).toHaveBeenLastCalledWith(rows[2]);
  await userEvent.click(screen.getByRole('button', { name: 'Remove A-1' }));
  expect(act).toHaveBeenCalledWith('A-1');
  expect(open).toHaveBeenCalledTimes(2);
});

it('selects rows, all at once, and shows the bulk actions', async () => {
  function Picker() {
    const [selected, setSelected] = React.useState<Set<number | string>>(new Set());
    return <DataTable label="Stock" columns={columns} rows={rows} rowKey={(r) => r.id} empty="x" rowLabel={(r) => r.sku}
      selection={{ selected, onChange: setSelected, isSelectable: (r) => r.qty !== null, bulkActions: <button>Move {selected.size}</button> }} />;
  }
  render(<Picker />);
  await userEvent.click(screen.getByRole('checkbox', { name: 'Select B-2' }));
  expect(screen.getByRole('button', { name: 'Move 1' })).toBeInTheDocument();
  expect(screen.getByRole('checkbox', { name: 'Select A-1' })).toBeDisabled();
  await userEvent.click(screen.getByRole('checkbox', { name: 'Select all stock' }));
  expect(screen.getByRole('button', { name: 'Move 2' })).toBeInTheDocument();
});

it('links Download CSV and pages long lists', async () => {
  const many = Array.from({ length: 5 }, (_, i) => ({ id: i, sku: `S-${i}`, qty: i }));
  render(<DataTable label="Stock" columns={columns} rows={many} rowKey={(r) => r.id} empty="x" pageSize={2} csvHref="/api/stock?format=csv" />);
  expect(screen.getByRole('link', { name: 'Download CSV' })).toHaveAttribute('href', '/api/stock?format=csv');
  expect(firstColumn()).toEqual(['S-0', 'S-1']);
  await userEvent.click(screen.getByRole('button', { name: /next page/i }));
  expect(firstColumn()).toEqual(['S-2', 'S-3']);
});
