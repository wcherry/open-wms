import React, { useState, useEffect } from 'react';
import {
  Alert, Button, Chip, Dialog, DialogTitle, DialogContent, DialogActions, List, ListItemButton, ListItemText, Stack,
  TextField, Typography,
} from '@mui/material';
import { BaseProps, Exception, ExceptionCodeInfo, ResolveAction } from './schema';
import { api, errorMessage } from './service';
import { formatShortDateTime } from './helper';

interface ExceptionsDetailsModalProps extends BaseProps {
  value: Exception | null;
  /** Called after the exception is resolved, with what the server says was done. */
  onSubmit: (done: string) => void;
  onCancel?: () => void;
  show: boolean;
  codes?: ExceptionCodeInfo[];
}

/**
 * An exception and the actions that resolve it (design.md §14.2). The actions depend on the
 * exception's code; choosing one makes the change (moves a lot, reschedules a load, ...) and
 * resolves the exception.
 */
export default function ExceptionsDetailsModal({ value, onSubmit, onCancel, show, codes = [] }: ExceptionsDetailsModalProps) {
  const [actions, setActions] = useState<ResolveAction[]>([]);
  const [selected, setSelected] = useState(-1);
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setSelected(-1);
    setNote('');
    setError('');
    setActions([]);
    if (show && value) {
      api<ResolveAction[]>('GET', `/api/exceptions/${value.id}/actions`).then(setActions).catch((e) => setError(errorMessage(e)));
    }
  }, [show, value]);

  if (!value) return null;
  const code = codes.find((c) => c.code === value.code);
  const open = value.status === 'NEW';

  const resolve = async () => {
    const action = actions[selected];
    if (!action) return;
    setBusy(true);
    try {
      const done = await api<{ id: number, message: string }>('PUT', `/api/exceptions/${value.id}`, {
        actionId: action.actionId, refId: action.refId, note: note.trim() || undefined,
      });
      onSubmit(done.message);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={show} maxWidth="sm" fullWidth onClose={() => onCancel?.()}>
      <DialogTitle>
        <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
          <span>Exception {value.id}</span>
          <Chip size="small" color={value.level === 0 ? 'error' : 'warning'} label={value.level === 0 ? 'Error' : 'Warning'} />
          <Chip size="small" variant="outlined" label={value.status} />
        </Stack>
      </DialogTitle>
      <DialogContent dividers>
        <Typography sx={{ mb: 1 }}>{value.message}</Typography>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>
          {code ? `${code.name} — ${code.description}` : `Code ${value.code}`}
          {value.refId ? ` · ${code?.refKind?.toLowerCase().replace('_', ' ') ?? 'ref'} ${value.refId}` : ''}
          {value.timestamp ? ` · raised ${formatShortDateTime(value.timestamp)}` : ''}
        </Typography>
        {open ? (
          <>
            <Typography variant="subtitle2">Resolve by</Typography>
            <List dense>
              {actions.map((it, index) => (
                <ListItemButton key={`${it.actionId}-${it.refId}`} selected={selected === index} onClick={() => setSelected(index)}
                  sx={{ border: 1, borderColor: selected === index ? 'primary.main' : 'divider', borderRadius: 1, mb: 1 }}>
                  <ListItemText primary={it.text} />
                </ListItemButton>
              ))}
            </List>
            <TextField fullWidth size="small" label="Note (optional)" value={note} onChange={(e) => setNote(e.target.value)} />
          </>
        ) : (
          <Alert severity="info">This exception is {value.status.toLowerCase()}.</Alert>
        )}
        {error && <Alert severity="error" sx={{ mt: 2 }} onClose={() => setError('')}>{error}</Alert>}
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onCancel?.()}>Close</Button>
        {open && <Button variant="contained" onClick={resolve} disabled={selected < 0 || busy}>Resolve</Button>}
      </DialogActions>
    </Dialog>
  );
}
