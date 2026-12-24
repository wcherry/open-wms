import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button, IconButton, Tooltip } from '@mui/material';
import Delete from '@mui/icons-material/Delete';
import { expect, userEvent, within } from 'storybook/test';
import { ApiError } from '../service';
import { DataTable, type Column } from './DataTable';
import { StatusChip } from './StatusChip';
import { Progress } from './Progress';
import { DateTime } from './Values';

type Wave = { id: number; name: string; status: string; orders: number; picks: number; done: number; cutoffAt: string | null };
const WAVES: Wave[] = [
  { id: 1, name: 'W-12 Morning', status: 'PICKING', orders: 18, picks: 40, done: 12, cutoffAt: '2026-12-23T15:00:00Z' },
  { id: 2, name: 'W-13 Noon', status: 'RELEASED', orders: 6, picks: 14, done: 0, cutoffAt: '2026-12-23T18:00:00Z' },
  { id: 3, name: 'W-14 PM LTL', status: 'PLANNED', orders: 22, picks: 0, done: 0, cutoffAt: null },
  { id: 4, name: 'W-11 Overnight cross-dock for the Bakersfield returns, with a long name', status: 'DONE', orders: 3, picks: 9, done: 9, cutoffAt: '2026-12-22T06:00:00Z' },
];
const columns: Column<Wave>[] = [
  { id: 'name', header: 'Wave', sortable: true },
  { id: 'status', header: 'Status', sortable: true, cell: (w) => <StatusChip status={w.status} kind="wave" /> },
  { id: 'orders', header: 'Orders', numeric: true, sortable: true },
  { id: 'cutoffAt', header: 'Cutoff', sortable: true, cell: (w) => <DateTime value={w.cutoffAt} /> },
  { id: 'progress', header: 'Progress', cell: (w) => (w.picks ? <Progress done={w.done} total={w.picks} of="picks" /> : '') },
];

const meta: Meta<typeof DataTable<Wave>> = {
  title: 'Display/DataTable',
  component: DataTable,
  args: { label: 'Waves', columns, rows: WAVES, rowKey: (w: Wave) => w.id, empty: 'No waves are open.' },
};
export default meta;
type Story = StoryObj<typeof DataTable<Wave>>;

export const Default: Story = {};
export const Loading: Story = { args: { rows: undefined, loading: true } };
export const Empty: Story = {
  args: { rows: [], empty: { title: 'No waves are open.', children: 'Plan one from the orders waiting.', action: <Button variant="outlined">Plan a wave</Button> } },
};
export const Error: Story = { args: { rows: undefined, error: new ApiError('The server is busy. Try again in a minute.', 503), onRetry: () => undefined } };

/** A row opens on click or Enter; trailing actions are labelled icon buttons. */
export const RowActions: Story = {
  args: {
    onRowClick: () => undefined,
    rowLabel: (w: Wave) => `wave ${w.name}`,
    actions: (w: Wave) => (
      <Tooltip title={`Cancel ${w.name}`}>
        <IconButton size="small" aria-label={`Cancel ${w.name}`}><Delete fontSize="small" /></IconButton>
      </Tooltip>
    ),
  },
};

export const Selection: Story = {
  render: function Selection(args) {
    const [selected, setSelected] = React.useState<Set<number | string>>(new Set([2]));
    return (
      <DataTable {...args} rowLabel={(w: Wave) => w.name}
        selection={{ selected, onChange: setSelected, isSelectable: (w: Wave) => w.status === 'PLANNED' || w.status === 'RELEASED',
          bulkActions: <Button size="small" variant="contained">Release {selected.size} waves</Button> }} />
    );
  },
};

export const Sorted: Story = {
  args: { defaultSort: { id: 'orders', direction: 'desc' } },
  play: async ({ canvasElement }) => {
    const table = within(canvasElement);
    const first = () => table.getAllByRole('row')[1].querySelector('th')!.textContent;
    await expect(first()).toBe('W-14 PM LTL');
    await userEvent.click(table.getByRole('button', { name: 'Orders' }));
    await expect(first()).toBe('W-11 Overnight cross-dock for the Bakersfield returns, with a long name');
  },
};

export const Paged: Story = {
  args: { pageSize: 2 },
};

export const WithCsvAndLoadMore: Story = {
  args: { csvHref: '/api/waves?format=csv', loadMore: { hasMore: true, onLoadMore: () => undefined } },
};

export const Highlighted: Story = { args: { rowTone: (w: Wave) => (w.status === 'PLANNED' ? 'warning' : undefined) } };

type Stock = { sku: string; qty: number; weight: number | null };

/** Units in the headers, numbers right-aligned, an unknown weight as a dash. */
export const Units: StoryObj = {
  render: () => (
    <DataTable<Stock>
      label="Stock"
      rowKey={(r) => r.sku}
      empty="No stock."
      columns={[
        { id: 'sku', header: 'SKU' },
        { id: 'qty', header: 'On hand', unit: 'ea', numeric: true },
        { id: 'weight', header: 'Weight', unit: 'lb', numeric: true },
      ]}
      rows={[{ sku: 'SKU-1042', qty: 1200, weight: 350.5 }, { sku: 'SKU-77', qty: 4, weight: null }]}
    />
  ),
};
