import React from 'react';
import { Box, ButtonBase, Paper, Typography } from '@mui/material';
import { useAppTheme } from '../theme';
import type { StatusTone } from '../theme/types';

export interface StatTileProps {
  /** What the number counts: "Open exceptions". */
  label: string;
  /** The number, formatted ("1,204", "86%"), or "—" when unknown. */
  value: React.ReactNode;
  unit?: string;
  /** A change against a comparison, and whether up is good: "+4 since yesterday". */
  delta?: { text: string; good: boolean };
  /** A short note under the number: "of 1,400 positions". */
  hint?: React.ReactNode;
  /** Opens the list behind the number. */
  onClick?: () => void;
  /** Draws the eye when the number needs attention: a bar along the top, beside words that say why. */
  tone?: StatusTone;
}

/**
 * One number that answers a question (ui-ux-standards.md §12: sometimes the answer isn't a
 * chart). For dashboards and report headers. Several tiles sit in a Grid.
 */
export function StatTile({ label, value, unit, delta, hint, onClick, tone }: StatTileProps) {
  const { tokens } = useAppTheme();
  const body = (
    <Box sx={{ p: 2, width: '100%', textAlign: 'left' }}>
      <Typography variant="body2" color="text.secondary">{label}</Typography>
      <Typography sx={{ fontSize: '1.75rem', fontWeight: 700, lineHeight: 1.2, fontVariantNumeric: 'tabular-nums' }}>
        {value ?? '—'}{unit && <Typography component="span" sx={{ ml: 0.5, fontSize: '1rem', color: 'text.secondary' }}>{unit}</Typography>}
      </Typography>
      {delta && <Typography variant="caption" sx={{ color: delta.good ? tokens.success : tokens.error, fontWeight: 600 }}>{delta.text}</Typography>}
      {hint && <Typography variant="caption" color="text.secondary" component="div">{hint}</Typography>}
    </Box>
  );
  return (
    <Paper variant="outlined" sx={{ height: '100%', display: 'flex', borderTop: tone ? `4px solid ${tokens.status[tone].fill}` : undefined }}>
      {onClick ? <ButtonBase onClick={onClick} sx={{ width: '100%', borderRadius: 'inherit' }}>{body}</ButtonBase> : body}
    </Paper>
  );
}

export default StatTile;
