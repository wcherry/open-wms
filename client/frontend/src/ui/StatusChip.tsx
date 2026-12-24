import React from 'react';
import { Chip, type ChipProps } from '@mui/material';
import { useAppTheme } from '../theme';
import { humanize } from './format';
import { toneOf, type StatusKind } from './status';
import type { StatusTone } from '../theme/types';

export interface StatusChipProps {
  /** The status as the server sends it: `IN_PROGRESS`. */
  status: string | null | undefined;
  /** The domain, where a status means something else there (an open exception needs attention). */
  kind?: StatusKind;
  /** Words to show instead of the humanized status ("Version 3 · draft"). The tone still follows `status`. */
  label?: React.ReactNode;
  /** The tone, where it depends on more than the status (a count with variances). */
  tone?: StatusTone;
  size?: ChipProps['size'];
  sx?: ChipProps['sx'];
}

/**
 * A status as a word in its tone's colours (ui-ux-standards.md §4). Use it wherever a status is
 * shown, so one status looks the same on every page; never colour alone, the word is always there.
 * Not for choices or filters (use a Chip or a select) or for counts (use a Badge).
 */
export function StatusChip({ status, kind, label, tone: override, size = 'small', sx }: StatusChipProps) {
  const tone = useAppTheme().tokens.status[override ?? toneOf(status, kind)];
  return (
    <Chip
      size={size}
      label={label ?? (humanize(status) || 'unknown')}
      sx={[{ bgcolor: tone.soft, color: tone.onSoft, fontWeight: 600, border: 1, borderColor: tone.fill }, ...(Array.isArray(sx) ? sx : [sx])]}
    />
  );
}

export default StatusChip;
