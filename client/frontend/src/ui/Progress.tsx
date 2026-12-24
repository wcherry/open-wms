import React from 'react';
import { Box, LinearProgress, Typography } from '@mui/material';

export interface ProgressProps {
  done: number;
  total: number;
  /** Finished, but short: counted as done for the bar, and said in the count. */
  short?: number;
  /** What is counted: "picks", "lines". */
  of?: string;
}

/** How far a piece of work has got: a bar and "12/40 · 2 short" (a wave, a load, a count). */
export function Progress({ done, total, short = 0, of = 'tasks' }: ProgressProps) {
  const pct = total ? Math.min(100, Math.round(((done + short) * 100) / total)) : 0;
  return (
    <Box sx={{ minWidth: 120 }}>
      <LinearProgress variant="determinate" value={pct} aria-label={`${done} of ${total} ${of} done${short ? `, ${short} short` : ''}`} />
      <Typography variant="caption" sx={{ fontVariantNumeric: 'tabular-nums' }}>{done}/{total}{short ? ` · ${short} short` : ''}</Typography>
    </Box>
  );
}

export default Progress;
