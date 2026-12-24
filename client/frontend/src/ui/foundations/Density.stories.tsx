import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField } from '@mui/material';
import { DENSITIES, DENSITY_IDS, useAppTheme } from '../../theme';

/**
 * Spacing and density: one spacing unit (`p: 2` is twice it) and control sizes per density.
 * Compact is for a desk and a mouse; spacious for touch screens and gloves (ui-ux-standards.md §10).
 */
const meta: Meta = { title: 'Foundations/Spacing and density' };
export default meta;

const ROWS: [string, (d: (typeof DENSITIES)['normal']) => string][] = [
  ['Base font size', (d) => `${d.fontSize} px`],
  ['Spacing unit', (d) => `${d.spacing} px`],
  ['Inputs and tables', (d) => d.controlSize],
  ['Buttons', (d) => `${d.buttonSize}, at least ${d.buttonMinHeight} px high`],
  ['Table cell padding', (d) => d.tableCellPadding],
  ['Menu and tab height', (d) => `${d.navItemHeight} px`],
  ['Page padding', (d) => `${d.pagePaddingX} × ${d.pagePaddingY} px`],
  ['Page title', (d) => `${d.headingSize} px`],
];

export const Metrics: StoryObj = {
  render: () => (
    <Table size="small" aria-label="Density metrics">
      <TableHead>
        <TableRow>
          <TableCell>What</TableCell>
          {DENSITY_IDS.map((id) => <TableCell key={id}>{DENSITIES[id].label}</TableCell>)}
        </TableRow>
      </TableHead>
      <TableBody>
        {ROWS.map(([label, value]) => (
          <TableRow key={label}>
            <TableCell component="th" scope="row">{label}</TableCell>
            {DENSITY_IDS.map((id) => <TableCell key={id}>{value(DENSITIES[id])}</TableCell>)}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  ),
};

/** Controls at the density picked in the toolbar. */
export const InUse: StoryObj = {
  render: function InUse() {
    const { density } = useAppTheme();
    return (
      <Stack spacing={2} sx={{ maxWidth: 420 }}>
        <TextField label={`Location (${density.label.toLowerCase()})`} defaultValue="A-01-03" />
        <Stack direction="row" spacing={1}>
          <Button variant="contained">Receive pallet</Button>
          <Button>Cancel</Button>
        </Stack>
      </Stack>
    );
  },
};
