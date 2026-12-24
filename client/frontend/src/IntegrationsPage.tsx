/**
 * Integrations (design.md §15.5–15.6): API keys for an ERP or other system, and webhooks that
 * receive signed load, receipt and gate events. Secrets are shown once, when created.
 */
import React, { useState } from 'react';
import { Alert, Button, Checkbox, FormControlLabel, FormGroup, Stack, TextField, Tooltip, Typography } from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import Page from './components/Page';
import type { ApiKey, CreatedApiKey, CreatedWebhook, OutboxEntry, RoleInfo, Webhook } from './api-types';
import { DataTable, DateTime, ErrorAlert, PageHeader, Section, SelectField, StatusChip, useConfirm, useNotify } from './ui';

function Secret({ label, value }: { label: string; value: string }) {
  return (
    <Alert severity="warning" sx={{ mb: 2 }}>
      {label}: <code data-testid="secret">{value}</code>
      <Button size="small" onClick={() => navigator.clipboard?.writeText(value)} sx={{ ml: 1 }} aria-label={`Copy the ${label.toLowerCase()}`}>Copy</Button>
      <div>It won't be shown again.</div>
    </Alert>
  );
}

function ApiKeys() {
  const notify = useNotify();
  const confirm = useConfirm();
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
    onSuccess: () => { notify('Key revoked'); queryClient.invalidateQueries({ queryKey: ['api-keys'] }); },
    onError: (e) => notify.error(errorMessage(e)),
  });
  const askRevoke = async (k: ApiKey) => {
    if (await confirm({ title: `Revoke the key ${k.name}?`, confirmLabel: 'Revoke key', cancelLabel: 'Keep key',
      body: 'Systems using it are refused at once. This cannot be undone; make a new key to connect again.' })) revoke.mutate(k.id);
  };

  return (
    <Section title="API keys"
      subtitle={<>Systems send the key in the <code>X-Api-Key</code> header (and <code>X-Tenant</code> for another organization). A key acts with its role. A <b>reporting</b> key is for BI tools: it reads the documented reporting views and the KPIs at <code>/api/reporting</code>, and nothing else.</>}>
      <Stack direction="row" spacing={2} sx={{ mb: 2 }}>
        <TextField size="small" label="Name" value={name} onChange={(e) => setName(e.target.value)} />
        <SelectField label="Role" value={role} onChange={(v) => setRole(v ?? 'supervisor')} minWidth={180}
          helperText={role === 'reporting' ? 'For BI tools: reads /api/reporting only' : undefined}
          options={(roles.data ?? []).filter((r) => r.role !== 'admin' && r.role !== 'carrier').map((r) => ({ value: r.role, label: r.role }))} />
        <Button variant="contained" disabled={!name.trim() || create.isPending} onClick={() => create.mutate()}>Create key</Button>
      </Stack>
      <ErrorAlert error={create.error} sx={{ mb: 2 }} />
      {created && <Secret label="New key" value={created.key} />}
      <DataTable label="API keys" rows={keys.data} rowKey={(k) => k.id} loading={keys.isPending} error={keys.error} onRetry={() => keys.refetch()}
        empty="No API keys yet."
        columns={[
          { id: 'name', header: 'Name', sortable: true },
          { id: 'keyPrefix', header: 'Key', cell: (k) => <code>{k.keyPrefix}…</code> },
          { id: 'role', header: 'Role', sortable: true },
          { id: 'lastUsedAt', header: 'Last used', sortable: true, cell: (k) => (k.lastUsedAt ? <DateTime value={k.lastUsedAt} /> : 'Never') },
        ]}
        actions={(k) => <Button size="small" color="error" onClick={() => askRevoke(k)}>Revoke</Button>} />
    </Section>
  );
}

function Webhooks() {
  const notify = useNotify();
  const confirm = useConfirm();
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
    onSuccess: () => notify('Test event delivered'),
    onError: (e) => notify.error(errorMessage(e)),
    onSettled: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: number) => api('DELETE', `/api/integrations/webhooks/${id}`),
    onSuccess: refresh,
    onError: (e) => notify.error(errorMessage(e)),
  });
  const askRemove = async (h: Webhook) => {
    if (await confirm({ title: `Remove the webhook ${h.name}?`, confirmLabel: 'Remove webhook', cancelLabel: 'Keep webhook',
      body: 'No more events are sent to it, and deliveries waiting to retry are dropped.' })) remove.mutate(h.id);
  };

  return (
    <Section title="Webhooks"
      subtitle={<>Events are POSTed as JSON with <code>X-OpenWMS-Event</code> and <code>X-OpenWMS-Signature: sha256=…</code>, an HMAC-SHA256 of the body keyed by the webhook's secret.</>}>
      <Stack spacing={1} sx={{ mb: 2 }}>
        <Stack direction="row" spacing={2}>
          <TextField size="small" label="Name" value={name} onChange={(e) => setName(e.target.value)} />
          <TextField size="small" label="URL" value={url} onChange={(e) => setUrl(e.target.value)} sx={{ flexGrow: 1 }} />
          <Button variant="contained" disabled={!name.trim() || !url.trim() || create.isPending} onClick={() => create.mutate()}>Add webhook</Button>
        </Stack>
        <FormGroup row aria-label="Events to send">
          {(events.data ?? []).map((e) => (
            <FormControlLabel key={e} label={e} control={<Checkbox size="small" checked={chosen.includes(e)} onChange={(ev) => setChosen(ev.target.checked ? [...chosen, e] : chosen.filter((c) => c !== e))} />} />
          ))}
          <Typography variant="caption" color="text.secondary" sx={{ alignSelf: 'center' }}>None ticked = every event</Typography>
        </FormGroup>
      </Stack>
      <ErrorAlert error={create.error} sx={{ mb: 2 }} />
      {created && <Secret label="Signing secret" value={created.secret} />}
      <DataTable label="Webhooks" rows={hooks.data} rowKey={(h) => h.id} loading={hooks.isPending} error={hooks.error} onRetry={() => hooks.refetch()}
        empty="No webhooks yet."
        columns={[
          { id: 'name', header: 'Name', sortable: true },
          { id: 'url', header: 'URL', cell: (h) => <Typography variant="body2" component="span" sx={{ wordBreak: 'break-all' }}>{h.url}</Typography> },
          { id: 'events', header: 'Events', cell: (h) => h.events || 'every event' },
          { id: 'lastStatus', header: 'Last delivery', cell: (h) => (h.lastStatus ? (
            <Tooltip title={h.lastDetail ?? ''}><span><StatusChip status={h.lastStatus} tone={h.lastStatus === 'SENT' ? 'success' : 'danger'} /></span></Tooltip>
          ) : '—') },
        ]}
        actions={(h) => (
          <>
            <Button size="small" onClick={() => test.mutate(h.id)} disabled={test.isPending}>Test</Button>
            <Button size="small" color="error" onClick={() => askRemove(h)}>Remove</Button>
          </>
        )} />
    </Section>
  );
}

/** Deliveries that failed every attempt (design.md §17.5), with a way to send them again. */
function DeadLetters() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const dead = useQuery({ queryKey: ['outbox', 'DEAD'], queryFn: () => api<OutboxEntry[]>('GET', '/api/integrations/outbox?status=DEAD') });
  const waiting = useQuery({ queryKey: ['outbox', 'PENDING'], queryFn: () => api<OutboxEntry[]>('GET', '/api/integrations/outbox?status=PENDING') });
  const retry = useMutation({
    mutationFn: (id: number) => api<OutboxEntry>('PUT', `/api/integrations/outbox/${id}/retry`),
    onSuccess: (e) => notify(e.status === 'SENT' ? `Delivery ${e.id} sent` : `Delivery ${e.id} failed again; it will be retried`),
    onError: (e) => notify.error(errorMessage(e)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: ['outbox'] }),
  });
  return (
    <Section title="Failed deliveries"
      subtitle={<>A failed delivery is retried after 30 s, 2 min, 8 min and so on, up to <code>webhook_max_attempts</code> tries. {waiting.data?.length ?? 0} waiting to retry.</>}>
      <DataTable label="Failed deliveries" rows={dead.data} rowKey={(e) => e.id} loading={dead.isPending} error={dead.error} onRetry={() => dead.refetch()}
        empty="No failed deliveries."
        columns={[
          { id: 'webhookName', header: 'Webhook', sortable: true },
          { id: 'event', header: 'Event', sortable: true },
          { id: 'attempts', header: 'Tries', numeric: true },
          { id: 'lastError', header: 'Last error', cell: (e) => <Typography variant="body2" component="span" sx={{ wordBreak: 'break-all' }}>{e.lastError}</Typography> },
        ]}
        actions={(e) => <Button size="small" disabled={retry.isPending} onClick={() => retry.mutate(e.id)}>Send again</Button>} />
    </Section>
  );
}

export default function IntegrationsPage() {
  return (
    <Page>
      <PageHeader title="Integrations" subtitle="API keys and webhooks for other systems. Secrets are shown once, when created." />
      <Stack spacing={2}>
        <ApiKeys />
        <Webhooks />
        <DeadLetters />
      </Stack>
    </Page>
  );
}
