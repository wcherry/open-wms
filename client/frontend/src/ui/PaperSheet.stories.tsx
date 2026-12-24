import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Typography } from '@mui/material';
import { PaperSheet } from './PaperSheet';
import BarCode from '../components/BarCode';

const meta: Meta<typeof PaperSheet> = { title: 'Display/PaperSheet', component: PaperSheet };
export default meta;

/** The same in light and dark mode: it stands for paper. */
export const Label: StoryObj<typeof PaperSheet> = {
  render: () => (
    <PaperSheet sx={{ p: 2, width: 320, border: 1, borderColor: 'divider' }}>
      <Typography variant="h6" component="p">SO-1042 · carton 2 of 3</Typography>
      <Typography variant="body2">Fresh Mart, Springfield</Typography>
      <BarCode uuid="000000000000000094" />
    </PaperSheet>
  ),
};
