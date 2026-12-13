/**
 * Integrations (design.md §15.5–15.6): API keys for an ERP or other system, and webhooks that
 * receive signed load, receipt and gate events. Secrets are shown once, when created.
 */
import React, { useState } from 'react';
import {
  Alert, Button, Checkbox, Chip, FormControl, FormControlLabel, FormGroup, InputLabel, MenuItem, Paper, Select, Stack,
  Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps } from './schema';
import { api, errorMessage } from './service';
import { formatDateTime } from './locale';
import type { ApiKey, CreatedApiKey, CreatedWebhook, OutboxEntry, RoleInfo, Webhook } from './api-types';

function Secret({ label, value }: { label: string; value: string }) {
  return (
    <Alert severity="warning">
      {label}: <code data-testid="secret">{value}</code>
      <Button size="small" onClick={() => navigator.clipboard?.writeText(value)} sx={{ ml: 1 }}>Copy</Button>
      <div>It won't be shown again.</div>
    </Alert>
  );
}

function ApiKeys({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const keys = useQuery({ queryKey: ['api-keys'], queryFn: () => api<ApiKey[]>('GET', '/api/api-keys') });
  const roles = useQuery({ queryKey: ['roles'], queryFn: () => api<RoleInfo[]>('GET', '/api/roles') });
  const [name, setName] = useState('');
  const [role, setRole] = useState('supervisor');
  const [created, setCreated] = useState<CreatedApiKey | null>(null);
  const create = useMutation({
    mutationFn: () => api<CreatedApiKey>('POST', '/api/api-keys', { name, role }),
    onSuccess: (k) => { setCreated(k); setName(''); queryClient.invalidateQueries({ queryKey: ['api-keys'] }); },
  });
  const revoke = useMutation({
    mutationFn: (id: number) => api('DELETE', `/api/api-keys/${id}`),
    onSuccess: () => { setNotification('Key revoked'); queryClient.invalidateQueries({ queryKey: ['api-keys'] }); },
  });

  return (
    <Paper sx={{ p: 2 }}>
      <Typography variant="h6">API keys</Typography>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>
        Systems send the key in the <code>X-Api-Key</code> header (and <code>X-Tenant</code> for another organization). A key acts with its role.
      </Typography>
      <Stack direction="row" spacing={2} sx={{ mb: 2 }}>
        <TextField size="small" label="Name" value={name} onChange={(e) => setName(e.target.value)} />
        <FormControl size="small" sx={{ minWidth: 180 }}>
          <InputLabel id="key-role">Role</InputLabel>
          <Select labelId="key-role" label="Role" value={role} onChange={(e) => setRole(e.target.value)}>
            {(roles.data ?? []).filter((r) => r.role !== 'admin').map((r) => <MenuItem key={r.role} value={r.role}>{r.role}</MenuItem>)}
          </Select>
        </FormControl>
        <Button variant="contained" disabled={!name.trim() || create.isPending} onClick={() => create.mutate()}>Create key</Button>
      </Stack>
      {create.isError && <Alert severity="error">{errorMessage(create.error)}</Alert>}
      {created && <Secret label="New key" value={created.key} />}
      <Table size="small">
        <TableHead><TableRow><TableCell>Name</TableCell><TableCell>Key</TableCell><TableCell>Role</TableCell><TableCell>Last used</TableCell><TableCell /></TableRow></TableHead>
        <TableBody>
          {(keys.data ?? []).map((k) => (
            <TableRow key={k.id}>
              <TableCell>{k.name}</TableCell><TableCell><code>{k.keyPrefix}…</code></TableCell><TableCell>{k.role}</TableCell>
              <TableCell>{k.lastUsedAt ? formatDateTime(k.lastUsedAt) : 'Never'}</TableCell>
              <TableCell><Button size="small" color="error" onClick={() => revoke.mutate(k.id)}>Revoke</Button></TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Paper>
  );
}

function Webhooks({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const hooks = useQuery({ queryKey: ['webhooks'], queryFn: () => api<Webhook[]>('GET', '/api/integrations/webhooks') });
  const events = useQuery({ queryKey: ['integration-events'], queryFn: () => api<string[]>('GET', '/api/integrations/events') });
  const [name, setName] = useState('');
  const [url, setUrl] = useState('');
  const [chosen, setChosen] = useState<string[]>([]);
  const [created, setCreated] = useState<CreatedWebhook | null>(null);
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['webhooks'] });
  const create = useMutation({
    mutationFn: () => api<CreatedWebhook>('POST', '/api/integrations/webhooks', { name, url, events: chosen }),
    onSuccess: (h) => { setCreated(h); setName(''); setUrl(''); setChosen([]); refresh(); },
  });
  const test = useMutation({
    mutationFn: (id: number) => api('POST', `/api/integrations/webhooks/${id}/test`),
    onSuccess: () => setNotification('Test event delivered'),
    onError: (e) => setNotification(errorMessage(e)),
    onSettled: refresh,
  });
  const remove = useMutation({ mutationFn: (id: number) => api('DELETE', `/api/integrations/webhooks/${id}`), onSuccess: refresh });

  return (
    <Paper sx={{ p: 2 }}>
      <Typography variant="h6">Webhooks</Typography>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>
        Events are POSTed as JSON with <code>X-OpenWMS-Event</code> and <code>X-OpenWMS-Signature: sha256=…</code>, an HMAC-SHA256 of the body keyed by the webhook's secret.
      </Typography>
      <Stack spacing={1} sx={{ mb: 2 }}>
        <Stack direction="row" spacing={2}>
          <TextField size="small" label="Name" value={name} onChange={(e) => setName(e.target.value)} />
          <TextField size="small" label="URL" value={url} onChange={(e) => setUrl(e.target.value)} sx={{ flexGrow: 1 }} />
          <Button variant="contained" disabled={!name.trim() || !url.trim() || create.isPending} onClick={() => create.mutate()}>Add webhook</Button>
        </Stack>
        <FormGroup row>
          {(events.data ?? []).map((e) => (
            <FormControlLabel key={e} label={e} control={<Checkbox size="small" checked={chosen.includes(e)} onChange={(ev) => setChosen(ev.target.checked ? [...chosen, e] : chosen.filter((c) => c !== e))} />} />
          ))}
          <Typography variant="caption" color="text.secondary" sx={{ alignSelf: 'center' }}>None ticked = every event</Typography>
        </FormGroup>
      </Stack>
      {create.isError && <Alert severity="error">{errorMessage(create.error)}</Alert>}
      {created && <Secret label="Signing secret" value={created.secret} />}
      <Table size="small">
        <TableHead><TableRow><TableCell>Name</TableCell><TableCell>URL</TableCell><TableCell>Events</TableCell><TableCell>Last delivery</TableCell><TableCell /></TableRow></TableHead>
        <TableBody>
          {(hooks.data ?? []).map((h) => (
            <TableRow key={h.id}>
              <TableCell>{h.name}</TableCell><TableCell sx={{ wordBreak: 'break-all' }}>{h.url}</TableCell><TableCell>{h.events}</TableCell>
              <TableCell>
                {h.lastStatus ? <Chip size="small" color={h.lastStatus === 'SENT' ? 'success' : 'error'} label={h.lastStatus} title={h.lastDetail ?? ''} /> : '–'}
              </TableCell>
              <TableCell>
                <Button size="small" onClick={() => test.mutate(h.id)}>Test</Button>
                <Button size="small" color="error" onClick={() => remove.mutate(h.id)}>Remove</Button>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Paper>
  );
}

/** Deliveries that failed every attempt (design.md §17.5), with a way to send them again. */
function DeadLetters({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const dead = useQuery({ queryKey: ['outbox', 'DEAD'], queryFn: () => api<OutboxEntry[]>('GET', '/api/integrations/outbox?status=DEAD') });
  const waiting = useQuery({ queryKey: ['outbox', 'PENDING'], queryFn: () => api<OutboxEntry[]>('GET', '/api/integrations/outbox?status=PENDING') });
  const retry = useMutation({
    mutationFn: (id: number) => api<OutboxEntry>('PUT', `/api/integrations/outbox/${id}/retry`),
    onSuccess: (e) => setNotification(e.status === 'SENT' ? `Delivery ${e.id} sent` : `Delivery ${e.id} failed again; it will be retried`),
    onError: (e) => setNotification(errorMessage(e)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['outbox'] }),
  });
  return (
    <Paper sx={{ p: 2 }}>
      <Typography variant="h6">Failed deliveries</Typography>
      <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>
        A failed delivery is retried after 30 s, 2 min, 8 min and so on, up to <code>webhook_max_attempts</code> tries. {waiting.data?.length ?? 0} waiting to retry.
      </Typography>
      {dead.error && <Alert severity="error">{errorMessage(dead.error)}</Alert>}
      <Table size="small">
        <TableHead><TableRow><TableCell>Webhook</TableCell><TableCell>Event</TableCell><TableCell>Tries</TableCell><TableCell>Last error</TableCell><TableCell /></TableRow></TableHead>
        <TableBody>
          {dead.data?.length === 0 && <TableRow><TableCell colSpan={5}>No failed deliveries.</TableCell></TableRow>}
          {(dead.data ?? []).map((e) => (
            <TableRow key={e.id}>
              <TableCell>{e.webhookName}</TableCell><TableCell>{e.event}</TableCell><TableCell>{e.attempts}</TableCell>
              <TableCell sx={{ wordBreak: 'break-all' }}>{e.lastError}</TableCell>
              <TableCell><Button size="small" disabled={retry.isPending} onClick={() => retry.mutate(e.id)}>Send again</Button></TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Paper>
  );
}

export default function IntegrationsPage(props: BaseProps) {
  return (
    <Stack spacing={2} sx={{ m: 3, width: '100%', maxWidth: 1100 }}>
      <Typography variant="h4">Integrations</Typography>
      <ApiKeys {...props} />
      <Webhooks {...props} />
      <DeadLetters {...props} />
    </Stack>
  );
}
