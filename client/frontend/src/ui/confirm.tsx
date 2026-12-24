import React from 'react';
import { Button, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle } from '@mui/material';

export interface ConfirmOptions {
  /** The question, naming the thing: "Delete location A-01-03?" */
  title: string;
  /** What happens and what can't be undone: "Its stock history stays; the location can't be used again." */
  body?: React.ReactNode;
  /** The verb again: "Delete location". Never "OK" or "Yes". */
  confirmLabel: string;
  /** A destructive action: the button is in the error colour. Defaults to true. */
  danger?: boolean;
  cancelLabel?: string;
}

export interface ConfirmDialogProps extends ConfirmOptions {
  open: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * Asks before a destructive or hard-to-undo action (ui-ux-standards.md §7). Usually through
 * `useConfirm()`; this component is for a confirmation that needs its own state. Never
 * `window.confirm`.
 */
export function ConfirmDialog({ open, title, body, confirmLabel, cancelLabel = 'Cancel', danger = true, onConfirm, onCancel }: ConfirmDialogProps) {
  return (
    <Dialog open={open} onClose={onCancel} maxWidth="xs" fullWidth aria-describedby={body ? 'confirm-body' : undefined}>
      <DialogTitle>{title}</DialogTitle>
      {body && (
        <DialogContent>
          <DialogContentText id="confirm-body" component="div">{body}</DialogContentText>
        </DialogContent>
      )}
      <DialogActions>
        <Button onClick={onCancel} autoFocus>{cancelLabel}</Button>
        <Button variant="contained" color={danger ? 'error' : 'primary'} onClick={onConfirm}>{confirmLabel}</Button>
      </DialogActions>
    </Dialog>
  );
}

type Ask = (options: ConfirmOptions) => Promise<boolean>;
const ConfirmContext = React.createContext<Ask | null>(null);

/** Where confirmations open: once, around the app (App.tsx) and every story. */
export function ConfirmProvider({ children }: { children: React.ReactNode }) {
  const [asking, setAsking] = React.useState<(ConfirmOptions & { resolve: (yes: boolean) => void }) | null>(null);
  const ask = React.useCallback<Ask>((options) => new Promise((resolve) => setAsking({ ...options, resolve })), []);
  const answer = (yes: boolean) => { asking?.resolve(yes); setAsking(null); };
  return (
    <ConfirmContext.Provider value={ask}>
      {children}
      {asking && <ConfirmDialog open {...asking} onConfirm={() => answer(true)} onCancel={() => answer(false)} />}
    </ConfirmContext.Provider>
  );
}

/**
 * Ask first: `if (await confirm({ title: 'Cancel wave W-12?', confirmLabel: 'Cancel wave' })) ...`.
 * Resolves true when the user confirms, false when they cancel or close the dialog.
 */
export function useConfirm(): Ask {
  const ask = React.useContext(ConfirmContext);
  if (!ask) throw new Error('useConfirm needs a ConfirmProvider above it');
  return ask;
}
