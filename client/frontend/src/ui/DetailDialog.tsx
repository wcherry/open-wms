import React from 'react';
import { Button, Dialog, DialogActions, DialogContent, DialogTitle, Stack, type DialogProps } from '@mui/material';

export interface DetailDialogProps {
  open: boolean;
  onClose: () => void;
  /** What it is: "Load 000123 · Receiving". */
  title: React.ReactNode;
  /** Beside the title: usually its StatusChip. */
  status?: React.ReactNode;
  children: React.ReactNode;
  /** Buttons before Close ("Print BOL"); Close is always last. */
  actions?: React.ReactNode;
  /** A destructive action on the left, kept apart from the rest ("Cancel order"). */
  destructive?: React.ReactNode;
  maxWidth?: DialogProps['maxWidth'];
  /** The label of the closing button. */
  closeLabel?: string;
}

/**
 * A dialog that shows one thing (ui-ux-standards.md §7): its title and status, its facts and
 * tables, and the actions on it. Forms go in FormDialog; questions in useConfirm.
 */
export function DetailDialog({ open, onClose, title, status, children, actions, destructive, maxWidth = 'lg', closeLabel = 'Close' }: DetailDialogProps) {
  const titleId = React.useId();
  return (
    <Dialog open={open} onClose={onClose} maxWidth={maxWidth} fullWidth aria-labelledby={titleId}>
      <DialogTitle id={titleId} component="div">
        <Stack direction="row" spacing={2} sx={{ alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
          <span role="heading" aria-level={2}>{title}</span>
          {status}
        </Stack>
      </DialogTitle>
      <DialogContent dividers>{children}</DialogContent>
      {/* The buttons never print: a label or report printed from the dialog is the content alone. */}
      <DialogActions className="no-print">
        {destructive && <Stack direction="row" spacing={1} sx={{ flex: 1 }}>{destructive}</Stack>}
        {actions}
        <Button variant="contained" onClick={onClose}>{closeLabel}</Button>
      </DialogActions>
    </Dialog>
  );
}
