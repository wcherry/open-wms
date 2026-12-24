import React from 'react';
import { Box, Button, Stack, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, Typography } from '@mui/material';

export interface ChartTable {
  columns: string[];
  rows: (string | number | null)[][];
}

export interface ChartFrameProps {
  /** What the chart shows (not a conclusion): "Cumulative share of picks by SKU rank". */
  title: string;
  /** Series, for a legend (two or more). */
  legend?: { label: string; color: string }[];
  /** The hover readout, or what to say when nothing is hovered. */
  readout: React.ReactNode;
  /** The same numbers as a table, for screen readers and anyone who'd rather read them. */
  table: ChartTable;
  /** A caveat that belongs on the chart: "Days without a snapshot are left out." */
  note?: string;
  children: React.ReactNode;
  maxWidth?: number;
}

/**
 * The frame every chart sits in (ui-ux-standards.md §12): its title, a legend for two or more
 * series, a hover readout, a caveat, and a "Show as table" view with the same numbers.
 */
export function ChartFrame({ title, legend, readout, table, note, children, maxWidth = 560 }: ChartFrameProps) {
  const [asTable, setAsTable] = React.useState(false);
  return (
    <Box component="figure" sx={{ m: 0, maxWidth }}>
      <Stack direction="row" spacing={1} sx={{ alignItems: 'center', mb: 0.5 }}>
        <Typography component="figcaption" variant="subtitle2" sx={{ flex: 1 }}>{title}</Typography>
        <Button size="small" aria-pressed={asTable} onClick={() => setAsTable(!asTable)}>{asTable ? 'Show as chart' : 'Show as table'}</Button>
      </Stack>
      {asTable ? (
        <TableContainer sx={{ maxHeight: 320 }}>
          <Table size="small" stickyHeader aria-label={title}>
            <TableHead><TableRow>{table.columns.map((c, i) => <TableCell key={c} align={i ? 'right' : 'left'}>{c}</TableCell>)}</TableRow></TableHead>
            <TableBody>
              {table.rows.map((r, i) => (
                <TableRow key={i}>
                  {r.map((v, j) => (
                    <TableCell key={j} align={j ? 'right' : 'left'} component={j === 0 ? 'th' : 'td'} scope={j === 0 ? 'row' : undefined}
                      sx={{ fontVariantNumeric: 'tabular-nums' }}>{v ?? '—'}</TableCell>
                  ))}
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </TableContainer>
      ) : (
        <>
          {legend && legend.length > 1 && (
            <Stack direction="row" spacing={2} sx={{ mb: 0.5 }}>
              {legend.map((l) => (
                <Stack key={l.label} direction="row" spacing={0.5} sx={{ alignItems: 'center' }}>
                  <Box aria-hidden sx={{ width: 14, height: 2, bgcolor: l.color }} /><Typography variant="caption">{l.label}</Typography>
                </Stack>
              ))}
            </Stack>
          )}
          {children}
          <Typography variant="caption" color="text.secondary" sx={{ minHeight: 20, display: 'block' }} aria-live="polite">{readout}</Typography>
        </>
      )}
      {note && <Typography variant="caption" color="text.secondary" sx={{ display: 'block' }}>{note}</Typography>}
    </Box>
  );
}

export default ChartFrame;
