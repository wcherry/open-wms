import React from 'react';
import { Alert, Button, IconButton, Snackbar } from '@mui/material';
import CloseIcon from '@mui/icons-material/Close';

export type NoticeSeverity = 'success' | 'info' | 'warning' | 'error';

export interface Notice {
  message: string;
  severity?: NoticeSeverity;
  /** One action, such as Undo, where the API can undo the change. */
  action?: { label: string; onClick: () => void };
}

export interface Notify {
  (notice: Notice | string): void;
  success: (message: string, action?: Notice['action']) => void;
  error: (message: string) => void;
  info: (message: string) => void;
}

const NotifyContext = React.createContext<Notify | null>(null);

/** How long a success or a note stays; errors stay until dismissed (ui-ux-standards.md §8). */
const AUTO_HIDE_MS = 6000;

/**
 * Toasts, for the whole app (App.tsx) and every story. One shows at a time: a new one replaces a
 * success or a note, and waits behind an error until it is dismissed.
 */
export function NotificationProvider({ children }: { children: React.ReactNode }) {
  const [queue, setQueue] = React.useState<(Notice & { key: number })[]>([]);
  const counter = React.useRef(0);
  const push = React.useCallback((n: Notice) => {
    if (!n.message?.trim()) return;
    counter.current += 1;
    const key = counter.current;
    // The newest message replaces a success or a note on screen; an error stays, and the new one waits behind it.
    setQueue((q) => (q.length && q[0].severity !== 'error' ? [] : q).concat({ severity: 'success', ...n, key }));
  }, []);
  const notify = React.useMemo(() => {
    const fn = ((n: Notice | string) => push(typeof n === 'string' ? { message: n } : n)) as Notify;
    fn.success = (message, action) => push({ message, severity: 'success', action });
    fn.error = (message) => push({ message, severity: 'error' });
    fn.info = (message) => push({ message, severity: 'info' });
    return fn;
  }, [push]);
  const current = queue[0];
  const close = (_?: unknown, reason?: string) => {
    if (reason === 'clickaway') return;
    setQueue((q) => q.slice(1));
  };
  return (
    <NotifyContext.Provider value={notify}>
      {children}
      <Snackbar
        key={current?.key}
        open={!!current}
        onClose={close}
        autoHideDuration={current && current.severity !== 'error' ? AUTO_HIDE_MS : null}
        anchorOrigin={{ vertical: 'top', horizontal: 'right' }}
      >
        {current ? (
          <Alert
            variant="filled"
            severity={current.severity}
            onClose={close}
            action={current.action ? (
              <>
                <Button color="inherit" size="small" onClick={() => { current.action!.onClick(); close(); }}>{current.action.label}</Button>
                {/* With an action, the alert drops its own close button: put it back. */}
                <IconButton color="inherit" size="small" aria-label="Close" onClick={() => close()}><CloseIcon fontSize="small" /></IconButton>
              </>
            ) : undefined}
            sx={{ minWidth: 280 }}
          >
            {current.message}
          </Alert>
        ) : undefined}
      </Snackbar>
    </NotifyContext.Provider>
  );
}

/**
 * Tell the user what happened, when the screen doesn't already show it:
 * `notify.success('Wave W-12 released: 34 picks')`, `notify.error(errorMessage(e))`.
 */
export function useNotify(): Notify {
  const notify = React.useContext(NotifyContext);
  if (!notify) throw new Error('useNotify needs a NotificationProvider above it');
  return notify;
}
