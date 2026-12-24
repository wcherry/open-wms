import React from 'react';
import { Alert, AlertTitle, Button, type SxProps, type Theme } from '@mui/material';
import { errorMessage } from '../service';

export interface ErrorAlertProps {
  /** The error itself (an ApiError, an Error, a message, or a list of them, such as an import's bad lines); nothing is shown while it's empty. */
  error: unknown;
  /** Offer Retry: for a failed load, where trying again could help. */
  onRetry?: () => void;
  onClose?: () => void;
  /** A short heading, when the message alone wouldn't say what failed: "Couldn't load the waves". */
  title?: string;
  sx?: SxProps<Theme>;
}

/**
 * A failed load or save, in the server's words (ui-ux-standards.md §8): beside what failed, with
 * Retry where it helps. Use it for every error shown on a page or in a form; a failed row action
 * goes in a toast (useNotify) instead.
 */
export function ErrorAlert({ error, onRetry, onClose, title, sx }: ErrorAlertProps) {
  if (error === null || error === undefined || error === '' || error === false || (Array.isArray(error) && error.length === 0)) return null;
  return (
    <Alert
      severity="error"
      onClose={onClose}
      sx={sx}
      action={onRetry ? <Button color="inherit" size="small" onClick={onRetry}>Retry</Button> : undefined}
    >
      {title && <AlertTitle>{title}</AlertTitle>}
      {Array.isArray(error)
        ? error.map((e, i) => <div key={i}>{typeof e === 'string' ? e : errorMessage(e)}</div>)
        : typeof error === 'string' ? error : errorMessage(error)}
    </Alert>
  );
}

export default ErrorAlert;
