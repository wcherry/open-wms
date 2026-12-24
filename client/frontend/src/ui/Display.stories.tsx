import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button, Grid, MenuItem, Stack, TextField } from '@mui/material';
import { PageHeader } from './PageHeader';
import { Section } from './Section';
import { KeyValueList } from './KeyValueList';
import { StatTile } from './StatTile';
import { Progress } from './Progress';
import { DateTime, Duration, Quantity } from './Values';
import { StatusChip } from './StatusChip';

const meta: Meta = { title: 'Display/Pieces' };
export default meta;

/** A page header with filters in the standard order and one primary action. */
export const Header: StoryObj = {
  render: () => (
    <PageHeader title="Orders" subtitle="Fresno · open orders"
      actions={<Button variant="contained">New order</Button>}>
      <TextField select size="small" label="Warehouse" value={1} sx={{ minWidth: 160 }}><MenuItem value={1}>Fresno</MenuItem></TextField>
      <TextField select size="small" label="Status" value="OPEN" sx={{ minWidth: 140 }}><MenuItem value="OPEN">Open</MenuItem></TextField>
      <TextField size="small" label="Search" placeholder="Order, PO or ship-to" />
    </PageHeader>
  ),
};

export const HeaderLongTitle: StoryObj = {
  render: () => <PageHeader title="Inbound appointments and gate check-ins for every dock door" actions={<Button variant="contained">Book appointment</Button>} />,
};

export const Sections: StoryObj = {
  render: () => (
    <Stack spacing={2}>
      <Section title="Templates" subtitle="Saved rules for planning waves" actions={<Button>New template</Button>}>
        Content of the section.
      </Section>
      <Section title="Plain section" plain>Inside a card or a dialog.</Section>
    </Stack>
  ),
};

export const Facts: StoryObj = {
  render: () => (
    <KeyValueList items={[
      { label: 'Order', value: 'SO-1042' },
      { label: 'Status', value: <StatusChip status="PICKING" kind="order" /> },
      { label: 'Ship by', value: <DateTime value="2026-12-24T17:00:00Z" show="date" /> },
      { label: 'Tote', value: 'TOTE-0071', copy: 'TOTE-0071', mono: true },
      { label: 'Carrier', value: null },
      { label: 'Ship to', value: 'E2E Customer, 1 Industrial Way, Fresno CA 93725, a long address that wraps' },
    ]} />
  ),
};

export const Tiles: StoryObj = {
  render: () => (
    <Grid container spacing={2}>
      <Grid size={{ xs: 12, sm: 4 }}><StatTile label="Open exceptions" value="14" tone="danger" delta={{ text: '+4 since yesterday', good: false }} onClick={() => undefined} /></Grid>
      <Grid size={{ xs: 12, sm: 4 }}><StatTile label="Positions used" value="86" unit="%" hint="1,204 of 1,400" /></Grid>
      <Grid size={{ xs: 12, sm: 4 }}><StatTile label="Cube used" value="—" hint="Sizes unknown for 120 items" /></Grid>
    </Grid>
  ),
};

export const Values: StoryObj = {
  render: () => (
    <KeyValueList columns={3} items={[
      { label: 'On hand', value: <Quantity qty={12} uom="EA" /> },
      { label: 'Converted', value: <Quantity qty={2} uom="CS" base={{ qty: 24, uom: 'EA' }} /> },
      { label: 'Unknown', value: <Quantity qty={null} uom="EA" /> },
      { label: 'Arrived', value: <DateTime value="2026-12-23T14:05:00Z" /> },
      { label: 'Dwell', value: <Duration minutes={125} /> },
      { label: 'Progress', value: <Progress done={12} total={40} short={2} of="picks" /> },
    ]} />
  ),
};
