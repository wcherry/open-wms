import React, { useState, useEffect } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Alert, Button, List, ListItem, ListItemButton, ListItemText, TextField, Typography } from '@mui/material';
import type { Exception, ExceptionCodeInfo, ResolveAction } from './api-types';
import { api } from './service';
import { DateTime, DetailDialog, ErrorAlert, StatusChip, humanize } from './ui';

interface ExceptionsDetailsModalProps {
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
  const [selected, setSelected] = useState(-1);
  const [note, setNote] = useState('');
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setSelected(-1);
    setNote('');
    setError(null);
  }, [show, value]);
  const actionsQuery = useQuery({
    queryKey: ['exception-actions', value?.id],
    enabled: show && !!value,
    queryFn: () => api<ResolveAction[]>('GET', `/api/exceptions/${value!.id}/actions`),
  });
  const actions = actionsQuery.data ?? [];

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
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <DetailDialog open={show} maxWidth="sm" onClose={() => onCancel?.()} title={`Exception ${value.id}`}
      status={<>
        <StatusChip status={value.level === 0 ? 'error' : 'warning'} tone={value.level === 0 ? 'danger' : 'warning'} label={value.level === 0 ? 'Error' : 'Warning'} />
        <StatusChip status={value.status} kind="exception" />
      </>}
      actions={open && <Button variant="outlined" onClick={resolve} disabled={selected < 0 || busy}>Resolve</Button>}>
      <Typography sx={{ mb: 1 }}>{value.message}</Typography>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>
        {code ? `${code.name} — ${code.description}` : `Code ${value.code}`}
        {value.refId ? ` · ${code?.refKind ? humanize(code.refKind) : 'ref'} ${value.refId}` : ''}
        {value.timestamp && <> · raised <DateTime value={value.timestamp as unknown as string} warehouseId={value.warehouseId} /></>}
      </Typography>
      {open ? (
        <>
          <Typography variant="subtitle2" component="h3" id={`resolve-${value.id}`}>Resolve by</Typography>
          <List dense aria-labelledby={`resolve-${value.id}`}>
            {actions.map((it, index) => (
              <ListItem key={`${it.actionId}-${it.refId}`} disablePadding sx={{ mb: 1 }}>
                <ListItemButton selected={selected === index} onClick={() => setSelected(index)} aria-pressed={selected === index}
                  sx={{ border: 1, borderColor: selected === index ? 'primary.main' : 'divider', borderRadius: 1 }}>
                  <ListItemText primary={it.text} />
                </ListItemButton>
              </ListItem>
            ))}
          </List>
          <TextField fullWidth size="small" label="Note (optional)" value={note} onChange={(e) => setNote(e.target.value)} />
        </>
      ) : (
        <Alert severity="info">This exception is {humanize(value.status)}.</Alert>
      )}
      <ErrorAlert error={error ?? actionsQuery.error} onClose={() => setError(null)} sx={{ mt: 2 }} />
    </DetailDialog>
  );
}
