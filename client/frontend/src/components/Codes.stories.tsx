import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Stack } from '@mui/material';
import BarCode from './BarCode';
import QRCode from './QRCode';

/** The printed codes: a Code 128 barcode for labels, a QR code for device registration. */
const meta: Meta = { title: 'Display/Codes' };
export default meta;

export const Barcode: StoryObj = { render: () => <BarCode uuid="LP-000123" /> };
export const Qr: StoryObj = { render: () => <QRCode uuid="00000000-0000-4000-8000-000000000002" /> };
export const Both: StoryObj = {
  render: () => (
    <Stack direction="row" spacing={2} sx={{ alignItems: "center" }}>
      <BarCode uuid="SKU-1042" />
      <QRCode uuid="SKU-1042" />
    </Stack>
  ),
};
