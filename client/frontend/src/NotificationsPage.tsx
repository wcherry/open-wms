import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, FormControl, IconButton, InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import DeleteIcon from '@mui/icons-material/Delete';
import { useNavigate } from 'react-router';
import { BaseProps, NotificationFeed, NotificationSubscription, Warehouse } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { formatShortDateTime } from './helper';
import PanelBar from './components/PanelBar';
import Page from './components/Page';

/** Tells the nav bar the unread count changed. */
export const NOTIFICATIONS_CHANGED = 'openwms:notifications-changed';

const CHANNELS = [
  { id: 'IN_APP', label: 'In the app (web and mobile)' },
  { id: 'EMAIL', label: 'Email' },
  { id: 'WEBHOOK', label: 'Webhook (admins)' },
];

type NewSubscription = { channel: string, target: string, warehouseId: number, maxLevel: number };

/** The user's notification feed and their subscriptions (design.md §14.3). */
export default function NotificationsPage(props: BaseProps) {
  const nav = useNavigate();
  const [feed, setFeed] = useState<NotificationFeed>({ unread: 0, items: [] });
  const [subscriptions, setSubscriptions] = useState<NotificationSubscription[]>([]);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [draft, setDraft] = useState<NewSubscription>({ channel: 'IN_APP', target: '', warehouseId: 0, maxLevel: 0 });
  const [error, setError] = useState('');

  const refresh = async () => {
    try {
      const [f, s] = await Promise.all([
        api<NotificationFeed>('GET', '/api/notifications'),
        api<NotificationSubscription[]>('GET', '/api/notifications/subscriptions'),
      ]);
      setFeed(f);
      setSubscriptions(s);
      window.dispatchEvent(new Event(NOTIFICATIONS_CHANGED));
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  useEffect(() => {
    refresh();
    fetchAll('/api/warehouses').then(setWarehouses);
  }, []);

  const act = async (call: () => Promise<unknown>, message?: string) => {
    try {
      await call();
      if (message) props.setNotification(message);
      setError('');
      await refresh();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const warehouseName = (id: number) => id === 0 ? 'All warehouses' : warehouses.find((w) => w.id === id)?.name ?? `Warehouse ${id}`;
  const needsTarget = draft.channel !== 'IN_APP';

  return (
    <Page>
      <PanelBar title="Notifications">
        <Button disabled={feed.unread === 0} onClick={() => act(() => api('PUT', '/api/notifications/read-all'))}>Mark all read</Button>
      </PanelBar>
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}

      <Paper sx={{ p: 2, mb: 2 }}>
        <Typography variant="h6">Feed {feed.unread > 0 && <Chip size="small" color="primary" label={`${feed.unread} unread`} />}</Typography>
        {feed.items.length === 0 && <Typography variant="body2" sx={{ mt: 1 }}>Nothing yet. Subscribe below to hear about new exceptions.</Typography>}
        {feed.items.map((n) => (
          <Box key={n.id} sx={{ display: 'flex', alignItems: 'center', gap: 1, py: 1, borderBottom: 1, borderColor: 'divider', opacity: n.readAt ? 0.6 : 1 }}>
            <Chip size="small" color={n.level === 0 ? 'error' : 'warning'} label={n.level === 0 ? 'Error' : 'Warning'} />
            <Box sx={{ flexGrow: 1, cursor: 'pointer' }} onClick={() => nav('/exceptions')}>
              <Typography variant="body2" sx={{ fontWeight: n.readAt ? 400 : 700 }}>{n.message}</Typography>
              <Typography variant="caption" color="text.secondary">
                {warehouseName(n.warehouseId)} · {n.createdAt ? formatShortDateTime(new Date(n.createdAt)) : ''}
              </Typography>
            </Box>
            {!n.readAt && <Button size="small" onClick={() => act(() => api('PUT', `/api/notifications/${n.id}/read`))}>Mark read</Button>}
          </Box>
        ))}
      </Paper>

      <Paper sx={{ p: 2 }}>
        <Typography variant="h6">Subscriptions</Typography>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          You're told about each new exception that matches a subscription. Email needs the server's SMTP_URL to be set.
        </Typography>
        <Table size="small" sx={{ mb: 2 }}>
          <TableHead><TableRow><TableCell>Channel</TableCell><TableCell>To</TableCell><TableCell>Warehouse</TableCell><TableCell>Levels</TableCell><TableCell>Last delivery</TableCell><TableCell /></TableRow></TableHead>
          <TableBody>
            {subscriptions.length === 0 && <TableRow><TableCell colSpan={6}>No subscriptions.</TableCell></TableRow>}
            {subscriptions.map((s) => (
              <TableRow key={s.id}>
                <TableCell>{CHANNELS.find((c) => c.id === s.channel)?.label ?? s.channel}</TableCell>
                <TableCell>{s.target ?? '–'}</TableCell>
                <TableCell>{warehouseName(s.warehouseId)}</TableCell>
                <TableCell>{s.maxLevel === 0 ? 'Errors' : 'Errors and warnings'}</TableCell>
                <TableCell sx={{ color: s.lastDelivery?.startsWith('FAILED') ? 'error.main' : undefined }}>{s.lastDelivery ?? '–'}</TableCell>
                <TableCell>
                  <Stack direction="row">
                    {s.channel !== 'IN_APP' && (
                      <Button size="small" onClick={() => act(() => api('POST', `/api/notifications/subscriptions/${s.id}/test`), 'Test notification sent')}>Test</Button>
                    )}
                    <IconButton size="small" aria-label="Remove" onClick={() => act(() => api('DELETE', `/api/notifications/subscriptions/${s.id}`), 'Unsubscribed')}>
                      <DeleteIcon fontSize="small" />
                    </IconButton>
                  </Stack>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>

        <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
          <FormControl size="small" sx={{ minWidth: 200 }}>
            <InputLabel id="sub-channel">Channel</InputLabel>
            <Select labelId="sub-channel" label="Channel" value={draft.channel} onChange={(e) => setDraft({ ...draft, channel: e.target.value, target: '' })}>
              {CHANNELS.map((c) => <MenuItem key={c.id} value={c.id}>{c.label}</MenuItem>)}
            </Select>
          </FormControl>
          {needsTarget && (
            <TextField size="small" sx={{ minWidth: 240 }} label={draft.channel === 'EMAIL' ? 'Email address' : 'https:// URL'}
              value={draft.target} onChange={(e) => setDraft({ ...draft, target: e.target.value })} />
          )}
          <FormControl size="small" sx={{ minWidth: 160 }}>
            <InputLabel id="sub-warehouse">Warehouse</InputLabel>
            <Select labelId="sub-warehouse" label="Warehouse" value={draft.warehouseId} onChange={(e) => setDraft({ ...draft, warehouseId: Number(e.target.value) })}>
              <MenuItem value={0}>All warehouses</MenuItem>
              {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
            </Select>
          </FormControl>
          <FormControl size="small" sx={{ minWidth: 180 }}>
            <InputLabel id="sub-level">Levels</InputLabel>
            <Select labelId="sub-level" label="Levels" value={draft.maxLevel} onChange={(e) => setDraft({ ...draft, maxLevel: Number(e.target.value) })}>
              <MenuItem value={0}>Errors</MenuItem>
              <MenuItem value={1}>Errors and warnings</MenuItem>
            </Select>
          </FormControl>
          <Button variant="contained" disabled={needsTarget && !draft.target.trim()}
            onClick={() => act(() => api('POST', '/api/notifications/subscriptions', { ...draft, target: needsTarget ? draft.target.trim() : undefined }), 'Subscribed')}>
            Subscribe
          </Button>
        </Stack>
      </Paper>
    </Page>
  );
}
