import React from 'react';
import { Box, LinearProgress, Skeleton, Stack } from '@mui/material';

export interface LoadingProps {
  /**
   * `rows`: a list's first load, as placeholder rows. `block`: a card or a chart's first load.
   * `bar`: a refetch or a background save, a thin bar over what's already shown.
   */
  variant?: 'rows' | 'block' | 'bar';
  rows?: number;
  /** The block's height in px. */
  height?: number;
  /** What is loading, for screen readers: "Loading waves". */
  label?: string;
}

/**
 * Something is on its way (ui-ux-standards.md §8): a page never shows a blank area while it waits.
 * DataTable shows placeholder rows by itself; use this for other content.
 */
export function Loading({ variant = 'rows', rows = 3, height = 120, label = 'Loading' }: LoadingProps) {
  if (variant === 'bar') return <LinearProgress aria-label={label} sx={{ height: 3 }} />;
  return (
    <Box role="status" aria-label={label} aria-busy="true">
      {variant === 'block'
        ? <Skeleton variant="rounded" height={height} />
        : <Stack spacing={1}>{Array.from({ length: rows }, (_, i) => <Skeleton key={i} variant="rounded" height={28} />)}</Stack>}
    </Box>
  );
}

export default Loading;
