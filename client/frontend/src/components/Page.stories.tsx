import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button, Paper, Typography } from '@mui/material';
import Page from './Page';
import { PageHeader } from '../ui';

const meta: Meta<typeof Page> = {
  title: 'Containers/Page',
  component: Page,
  parameters: { layout: 'fullscreen' },
};
export default meta;
type Story = StoryObj<typeof Page>;

const card = (n: number) => (
  <Paper key={n} sx={{ p: 2, flex: '1 1 240px' }}>
    <Typography>Card {n}</Typography>
  </Paper>
);

export const Column: Story = {
  args: {
    children: (
      <>
        <PageHeader title="Waves" actions={<Button variant="contained">New wave</Button>} />
        {card(1)}
      </>
    ),
  },
};

export const Row: Story = { args: { display: 'row', children: [1, 2, 3, 4].map(card) } };
