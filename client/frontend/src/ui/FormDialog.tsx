import React from 'react';
import { Button, CircularProgress, Dialog, DialogActions, DialogContent, DialogTitle, Stack, type DialogProps } from '@mui/material';
import { ErrorAlert } from './ErrorAlert';

export interface FormDialogProps {
  open: boolean;
  title: React.ReactNode;
  /** The fields. */
  children: React.ReactNode;
  /** Saves. A rejected promise shows its message at the top of the form and keeps the dialog open. */
  onSubmit: () => Promise<unknown> | unknown;
  /** Cancel, Escape, or after a successful submit. */
  onClose: () => void;
  /** The verb: "Save template", "Book appointment". */
  submitLabel: string;
  /** Not ready to submit (a required field is empty). */
  submitDisabled?: boolean;
  /** Close after a successful submit (the default), or leave it to the caller. */
  closeOnSuccess?: boolean;
  /** A destructive action on the left of the buttons ("Delete template"), kept apart from the safe ones. */
  destructive?: React.ReactNode;
  /** An error found before submitting, shown with the server's. */
  error?: unknown;
  maxWidth?: DialogProps['maxWidth'];
}

/**
 * A dialog that is a form (ui-ux-standards.md §7): the first field gets focus, Enter submits,
 * Escape and Cancel close, the submit button names the action and is disabled and spinning while
 * the save runs, and the server's refusal shows at the top. Use it for every form in a dialog;
 * a dialog that only shows one thing is a DetailDialog.
 */
export function FormDialog({
  open, title, children, onSubmit, onClose, submitLabel, submitDisabled, closeOnSuccess = true, destructive, error, maxWidth = 'sm',
}: FormDialogProps) {
  const [pending, setPending] = React.useState(false);
  const [failure, setFailure] = React.useState<unknown>(null);
  const content = React.useRef<HTMLDivElement>(null);
  const titleId = React.useId();

  React.useEffect(() => { if (open) setFailure(null); }, [open]);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (pending || submitDisabled) return;
    setPending(true);
    setFailure(null);
    try {
      await onSubmit();
      if (closeOnSuccess) onClose();
    } catch (err) {
      setFailure(err);
    } finally {
      setPending(false);
    }
  };

  // The first field gets focus when the dialog opens, unless the user is already in one (they
  // clicked a field before the opening transition ended).
  const focusFirst = () => {
    const active = document.activeElement;
    if (active && active !== document.body && content.current?.contains(active) && active.matches('input, textarea, [role=combobox]')) return;
    const first = content.current?.querySelector<HTMLElement>('input:not([type=hidden]):not([disabled]), textarea, [role=combobox]');
    first?.focus();
  };

  return (
    <Dialog
      open={open}
      onClose={() => { if (!pending) onClose(); }}
      maxWidth={maxWidth}
      fullWidth
      aria-labelledby={titleId}
      slotProps={{ paper: { component: 'form', onSubmit: submit, noValidate: true } as object, transition: { onEntered: focusFirst } }}
    >
      <DialogTitle id={titleId}>{title}</DialogTitle>
      <DialogContent ref={content}>
        <Stack spacing={2} sx={{ pt: 1 }}>
          <ErrorAlert error={failure ?? error} />
          {children}
        </Stack>
      </DialogContent>
      <DialogActions>
        {destructive && <Stack direction="row" sx={{ flex: 1 }}>{destructive}</Stack>}
        <Button onClick={onClose} disabled={pending}>Cancel</Button>
        <Button
          type="submit"
          variant="contained"
          disabled={submitDisabled || pending}
          startIcon={pending ? <CircularProgress size={16} color="inherit" aria-hidden /> : undefined}
        >
          {submitLabel}
        </Button>
      </DialogActions>
    </Dialog>
  );
}

export default FormDialog;
