import React from 'react';
import { Box, Stack, Typography } from '@mui/material';
import InboxOutlined from '@mui/icons-material/InboxOutlined';

export interface EmptyStateProps {
  /** What's missing, and why, in a sentence: "No waves are open." */
  title: string;
  /** What to do next, if the title doesn't say: "Plan one from the orders above." */
  children?: React.ReactNode;
  /** A next step as a control: a button or a link. */
  action?: React.ReactNode;
  icon?: React.ReactNode;
  /** Small and without the icon, for inside a table or a card. */
  compact?: boolean;
}

/**
 * An empty list or area that says what's missing, why, and what to do next
 * (ui-ux-standards.md §2). Use it instead of "No data"; DataTable shows one by itself.
 * Not for errors (ErrorAlert) or for a wait (Loading).
 */
export function EmptyState({ title, children, action, icon, compact }: EmptyStateProps) {
  return (
    <Stack spacing={compact ? 0.5 : 1} sx={{ alignItems: 'center', textAlign: 'center', py: compact ? 2 : 5, px: 2, color: 'text.secondary' }}>
      {!compact && <Box aria-hidden sx={{ fontSize: 40, lineHeight: 0, opacity: 0.6 }}>{icon ?? <InboxOutlined fontSize="inherit" />}</Box>}
      <Typography variant={compact ? 'body2' : 'body1'} sx={{ color: 'text.primary', fontWeight: compact ? 400 : 600 }}>{title}</Typography>
      {children && <Typography variant="body2" component="div" sx={{ maxWidth: 520 }}>{children}</Typography>}
      {action && <Box sx={{ pt: 1 }}>{action}</Box>}
    </Stack>
  );
}

export default EmptyState;
