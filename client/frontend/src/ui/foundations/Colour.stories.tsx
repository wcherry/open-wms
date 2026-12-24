import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Box, Stack, Table, TableBody, TableCell, TableHead, TableRow, Typography } from '@mui/material';
import { THEMES, useAppTheme, type ThemeTokens } from '../../theme';
import { contrast } from '../../theme/contrast';

/**
 * Every colour token, with its contrast against the surface it usually sits on. Components read
 * these through `useAppTheme().tokens` or the MUI palette, never as hex (ui-ux-standards.md §4).
 */
const meta: Meta = { title: 'Foundations/Colour' };
export default meta;

function flatten(tokens: object, prefix = ''): [string, string][] {
  return Object.entries(tokens).flatMap(([k, v]) => {
    const name = prefix ? `${prefix}.${k}` : k;
    if (typeof v === 'string') return [[name, v] as [string, string]];
    if (Array.isArray(v)) return v.map((c, i) => [`${name}[${i}]`, c] as [string, string]);
    return flatten(v, name);
  });
}

function TokenTable({ tokens, caption }: { tokens: ThemeTokens; caption: string }) {
  return (
    <Table size="small" aria-label={caption}>
      <TableHead>
        <TableRow>
          <TableCell>Token</TableCell>
          <TableCell>Colour</TableCell>
          <TableCell align="right">On surface</TableCell>
        </TableRow>
      </TableHead>
      <TableBody>
        {flatten(tokens).map(([name, value]) => (
          <TableRow key={name}>
            <TableCell component="th" scope="row" sx={{ fontFamily: 'monospace' }}>{name}</TableCell>
            <TableCell>
              <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
                <Box aria-hidden sx={{ width: 24, height: 24, borderRadius: 0.5, bgcolor: value, border: 1, borderColor: 'divider' }} />
                <Typography variant="body2" sx={{ fontFamily: 'monospace' }}>{value}</Typography>
              </Stack>
            </TableCell>
            <TableCell align="right" sx={{ fontVariantNumeric: 'tabular-nums' }}>{contrast(value, tokens.surface).toFixed(2)}:1</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** The tokens of the theme and mode picked in the toolbar. */
export const InUse: StoryObj = {
  render: function InUse() {
    const { tokens, mode } = useAppTheme();
    return <TokenTable tokens={tokens} caption={`Colour tokens, ${mode} mode`} />;
  },
};

/** Light and dark side by side, for each registered theme. */
export const BothModes: StoryObj = {
  render: () => (
    <Stack spacing={3}>
      {THEMES.map((t) => (
        <Box key={t.id}>
          <Typography variant="h2" gutterBottom>{t.label}</Typography>
          <Stack direction="row" spacing={2}>
            {(['light', 'dark'] as const).map((m) => (
              <Box key={m} sx={{ flex: 1, minWidth: 0 }}>
                <Typography variant="h6">{m === 'light' ? 'Light' : 'Dark'}</Typography>
                <TokenTable tokens={t.palettes[m]} caption={`${t.label} colour tokens, ${m} mode`} />
              </Box>
            ))}
          </Stack>
        </Box>
      ))}
    </Stack>
  ),
};
