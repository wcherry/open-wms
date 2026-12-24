import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Box, Stack, Table, TableBody, TableCell, TableHead, TableRow, Typography } from '@mui/material';
import { STATUS_TONES, useAppTheme, type StatusTone } from '../../theme';
import { StatusChip } from '../StatusChip';
import { tonesByStatus } from '../status';

/**
 * The six status tones and every status in each (ui/status.ts). One status has one tone on
 * every page; a domain may change a status's meaning (exceptions, layouts).
 */
const meta: Meta = { title: 'Foundations/Status tones' };
export default meta;

const MEANS: Record<StatusTone, string> = {
  neutral: 'Not started, inactive or cancelled',
  info: 'Ready, or waiting on someone',
  progress: 'Being worked now',
  success: 'Finished as intended',
  warning: 'Needs attention, not yet wrong',
  danger: 'Failed, blocked or wrong',
};

export const Tones: StoryObj = {
  render: function Tones() {
    const { status } = useAppTheme().tokens;
    const byTone = Object.entries(tonesByStatus()).reduce<Record<string, string[]>>((acc, [s, t]) => ({ ...acc, [t]: [...(acc[t] ?? []), s] }), {});
    return (
      <Table size="small" aria-label="Status tones">
        <TableHead>
          <TableRow>
            <TableCell>Tone</TableCell>
            <TableCell>Means</TableCell>
            <TableCell>Fill</TableCell>
            <TableCell>Statuses</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {STATUS_TONES.map((tone) => (
            <TableRow key={tone}>
              <TableCell component="th" scope="row">{tone}</TableCell>
              <TableCell>{MEANS[tone]}</TableCell>
              <TableCell>
                <Box sx={{ bgcolor: status[tone].fill, color: status[tone].onFill, px: 1, py: 0.5, borderRadius: 1, display: 'inline-block' }}>
                  <Typography variant="caption">On fill</Typography>
                </Box>
              </TableCell>
              <TableCell>
                <Stack direction="row" sx={{ flexWrap: 'wrap', gap: 0.5 }}>
                  {(byTone[tone] ?? []).map((s) => <StatusChip key={s} status={s} />)}
                </Stack>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    );
  },
};
