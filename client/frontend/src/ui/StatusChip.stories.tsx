import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Stack } from '@mui/material';
import { expect, within } from 'storybook/test';
import { StatusChip } from './StatusChip';

const meta: Meta<typeof StatusChip> = {
  title: 'Display/StatusChip',
  component: StatusChip,
  args: { status: 'IN_PROGRESS' },
};
export default meta;
type Story = StoryObj<typeof StatusChip>;

export const Default: Story = {
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('in progress')).toBeTruthy();
  },
};

export const EveryTone: Story = {
  render: () => (
    <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', rowGap: 1 }}>
      {['PLANNED', 'RELEASED', 'PICKING', 'SHIPPED', 'SHORT', 'ON_HOLD'].map((s) => <StatusChip key={s} status={s} />)}
    </Stack>
  ),
};

/** The same status, another meaning: an open task is ready, an open exception needs attention. */
export const ByKind: Story = {
  render: () => (
    <Stack direction="row" spacing={1}>
      <StatusChip status="OPEN" kind="task" />
      <StatusChip status="OPEN" kind="exception" />
    </Stack>
  ),
};

export const CustomLabel: Story = { args: { status: 'DRAFT', kind: 'layout', label: 'Version 3 · draft' } };
export const Unknown: Story = { args: { status: null } };
export const Medium: Story = { args: { status: 'PARTIALLY_SHIPPED', size: 'medium' } };
