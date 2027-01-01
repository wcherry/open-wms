import React, { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useWarehouses } from './queries';
import { Box, Button, ButtonBase, Chip, IconButton, Stack, TextField, Typography } from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useNavigate } from 'react-router';
import type { NotificationFeed, Subscription as NotificationSubscription } from './api-types';
import { api } from './service';
import Page from './components/Page';
import { DataTable, DateTime, EmptyState, ErrorAlert, PageHeader, Section, SelectField, StatusChip, WarehouseSelect, useNotify, type Column } from './ui';

/** Tells the nav bar the unread count changed. */
export const NOTIFICATIONS_CHANGED = 'openwms:notifications-changed';

const CHANNELS = [
  { id: 'IN_APP', label: 'In the app (web and mobile)' },
  { id: 'EMAIL', label: 'Email' },
  { id: 'WEBHOOK', label: 'Webhook (admins)' },
];

type NewSubscription = { channel: string, target: string, warehouseId: number, maxLevel: number };

/** The user's notification feed and their subscriptions (design.md §14.3). */
export default function NotificationsPage() {
  const notify = useNotify();
  const nav = useNavigate();
  const queryClient = useQueryClient();
  const feedQuery = useQuery({ queryKey: ['notifications'], queryFn: () => api<NotificationFeed>('GET', '/api/notifications') });
  const subscriptionsQuery = useQuery({ queryKey: ['notification-subscriptions'], queryFn: () => api<NotificationSubscription[]>('GET', '/api/notifications/subscriptions') });
  const warehousesQuery = useWarehouses();
  const feed = feedQuery.data ?? { unread: 0, items: [] };
  const subscriptions = subscriptionsQuery.data ?? [];
  const warehouses = warehousesQuery.data ?? [];
  const [draft, setDraft] = useState<NewSubscription>({ channel: 'IN_APP', target: '', warehouseId: 0, maxLevel: 0 });
  const [error, setError] = useState<unknown>(null);

  const refresh = async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ['notifications'] }),
      queryClient.invalidateQueries({ queryKey: ['notification-subscriptions'] }),
    ]);
    window.dispatchEvent(new Event(NOTIFICATIONS_CHANGED));
  };
  const loadError = feedQuery.error ?? subscriptionsQuery.error ?? warehousesQuery.error;

  const act = async (call: () => Promise<unknown>, message?: string) => {
    try {
      await call();
      if (message) notify(message);
      setError(null);
      await refresh();
    } catch (e) {
      setError(e);
    }
  };

  const warehouseName = (id: number) => id === 0 ? 'All warehouses' : warehouses.find((w) => w.id === id)?.name ?? `Warehouse ${id}`;
  const needsTarget = draft.channel !== 'IN_APP';

  const columns: Column<NotificationSubscription>[] = [
    { id: 'channel', header: 'Channel', cell: (s) => CHANNELS.find((c) => c.id === s.channel)?.label ?? s.channel },
    { id: 'target', header: 'To', cell: (s) => s.target ?? '—' },
    { id: 'warehouseId', header: 'Warehouse', cell: (s) => warehouseName(s.warehouseId) },
    { id: 'maxLevel', header: 'Levels', cell: (s) => (s.maxLevel === 0 ? 'Errors' : 'Errors and warnings') },
    { id: 'lastDelivery', header: 'Last delivery', cell: (s) => (
      <Typography variant="body2" component="span" sx={{ color: s.lastDelivery?.startsWith('FAILED') ? 'error.main' : undefined }}>{s.lastDelivery ?? '—'}</Typography>
    ) },
  ];

  return (
    <Page>
      <PageHeader title="Notifications"
        actions={<Button disabled={feed.unread === 0} onClick={() => act(() => api('PUT', '/api/notifications/read-all'))}>Mark all read</Button>} />
      <ErrorAlert error={error ?? loadError} onClose={() => setError(null)} sx={{ mb: 2 }} />

      <Stack spacing={2}>
        <Section title={<>Feed {feed.unread > 0 && <Chip size="small" color="primary" label={`${feed.unread} unread`} />}</>}>
          {feed.items.length === 0 && <EmptyState title="Nothing yet.">Subscribe below to hear about new exceptions.</EmptyState>}
          <Box component="ul" sx={{ listStyle: 'none', m: 0, p: 0 }}>
            {feed.items.map((n) => (
              <Box component="li" key={n.id} sx={{ display: 'flex', alignItems: 'center', gap: 1, py: 1, borderBottom: 1, borderColor: 'divider', opacity: n.readAt ? 0.6 : 1 }}>
                <StatusChip status={n.level === 0 ? 'error' : 'warning'} tone={n.level === 0 ? 'danger' : 'warning'} />
                <ButtonBase onClick={() => nav('/exceptions')} sx={{ flexGrow: 1, justifyContent: 'flex-start', textAlign: 'left', borderRadius: 1, display: 'block' }}>
                  <Typography variant="body2" sx={{ fontWeight: n.readAt ? 400 : 700 }}>{n.message}</Typography>
                  <Typography variant="caption" color="text.secondary">
                    {warehouseName(n.warehouseId)}{n.createdAt && <> · <DateTime value={n.createdAt} warehouseId={n.warehouseId} /></>}
                  </Typography>
                </ButtonBase>
                {!n.readAt && <Button size="small" onClick={() => act(() => api('PUT', `/api/notifications/${n.id}/read`))}>Mark read</Button>}
              </Box>
            ))}
          </Box>
        </Section>

        <Section title="Subscriptions" subtitle="You're told about each new exception that matches a subscription. Email needs the server's SMTP_URL to be set.">
          <DataTable label="Subscriptions" columns={columns} rows={subscriptions} rowKey={(s) => s.id} empty="No subscriptions."
            actions={(s) => (
              <>
                {s.channel !== 'IN_APP' && (
                  <Button size="small" onClick={() => act(() => api('POST', `/api/notifications/subscriptions/${s.id}/test`), 'Test notification sent')}>Test</Button>
                )}
                <IconButton size="small" aria-label="Remove" onClick={() => act(() => api('DELETE', `/api/notifications/subscriptions/${s.id}`), 'Unsubscribed')}>
                  <DeleteIcon fontSize="small" />
                </IconButton>
              </>
            )} />

          <Stack direction="row" spacing={2} sx={{ alignItems: 'center', mt: 2, flexWrap: 'wrap', rowGap: 1 }}>
            <SelectField label="Channel" value={draft.channel} onChange={(v) => setDraft({ ...draft, channel: v ?? 'IN_APP', target: '' })} minWidth={200}
              options={CHANNELS.map((c) => ({ value: c.id, label: c.label }))} />
            {needsTarget && (
              <TextField size="small" sx={{ minWidth: 240 }} label={draft.channel === 'EMAIL' ? 'Email address' : 'https:// URL'}
                type={draft.channel === 'EMAIL' ? 'email' : 'url'} value={draft.target} onChange={(e) => setDraft({ ...draft, target: e.target.value })} />
            )}
            <WarehouseSelect value={draft.warehouseId || null} onChange={(v) => setDraft({ ...draft, warehouseId: v ?? 0 })} all="All warehouses" />
            <SelectField label="Levels" value={draft.maxLevel} onChange={(v) => setDraft({ ...draft, maxLevel: v ?? 0 })} minWidth={180}
              options={[{ value: 0, label: 'Errors' }, { value: 1, label: 'Errors and warnings' }]} />
            <Button variant="contained" disabled={needsTarget && !draft.target.trim()}
              onClick={() => act(() => api('POST', '/api/notifications/subscriptions', { ...draft, target: needsTarget ? draft.target.trim() : undefined }), 'Subscribed')}>
              Subscribe
            </Button>
          </Stack>
        </Section>
      </Stack>
    </Page>
  );
}
