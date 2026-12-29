/**
 * /platform: the platform console (design.md §24.6). Platform admins sign in with a password and
 * an authenticator code, then add, suspend and resume organizations (tenants). It is separate
 * from the warehouse app: its own sign-in, no navigation bar, and nothing of any tenant's data.
 */
import React, { useState } from 'react';
import { Alert, Box, Button, Paper, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { CreatedTenant, PlatformSession, TenantInfo } from './api-types';
import { ApiError, api, errorMessage } from './service';
import { DataTable, DateTime, FormDialog, PageHeader, StatusChip, useConfirm, type Column } from './ui';

const TENANTS = ['platform', 'tenants'];

function SignIn({ onSignedIn }: { onSignedIn: (s: PlatformSession) => void }) {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [code, setCode] = useState('');
  const [error, setError] = useState('');
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    try {
      onSignedIn(await api<PlatformSession>('POST', '/api/platform/login', { username: username.trim(), password, code: code.trim() }));
    } catch (err) {
      setError(errorMessage(err));
    }
  };
  return (
    <Box sx={{ display: 'flex', justifyContent: 'center', p: 4 }}>
      <Paper component="form" onSubmit={submit} sx={{ p: 4, width: 380 }} aria-label="Platform sign-in">
        <Typography variant="h5" sx={{ mb: 1 }}>OpenWMS platform</Typography>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>For platform admins. Warehouse staff sign in at the usual page.</Typography>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2}>
          <TextField label="Username" value={username} onChange={(e) => setUsername(e.target.value)} autoComplete="username" required />
          <TextField label="Password" type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="current-password" required />
          <TextField label="Authenticator code" value={code} onChange={(e) => setCode(e.target.value.replace(/\D/g, '').slice(0, 6))}
            slotProps={{ htmlInput: { inputMode: 'numeric', autoComplete: 'one-time-code' } }} helperText="The 6 digits from your authenticator app" required />
          <Button type="submit" variant="contained" disabled={!username.trim() || !password || code.length !== 6}>Sign in</Button>
        </Stack>
      </Paper>
    </Box>
  );
}

function bytes(n?: number | null) {
  if (n == null) return '—';
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function NewTenantDialog({ open, onClose, onCreated }: { open: boolean, onClose: () => void, onCreated: (t: CreatedTenant) => void }) {
  const [form, setForm] = useState({ code: '', name: '', adminEmail: '', databaseUrl: '' });
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch });
  return (
    <FormDialog open={open} title="New organization" onClose={onClose} submitLabel="Create"
      submitDisabled={!form.code.trim() || !form.name.trim() || !form.adminEmail.trim()}
      onSubmit={async () => {
        const created = await api<CreatedTenant>('POST', '/api/platform/tenants', { ...form, databaseUrl: form.databaseUrl.trim() || null });
        setForm({ code: '', name: '', adminEmail: '', databaseUrl: '' });
        onCreated(created);
      }}>
      <Stack spacing={2} sx={{ pt: 1 }}>
        <TextField label="Code" value={form.code} onChange={(e) => set({ code: e.target.value.toLowerCase() })} required
          helperText="What its users type as their organization: lowercase letters, digits and dashes" />
        <TextField label="Name" value={form.name} onChange={(e) => set({ name: e.target.value })} required />
        <TextField label="First admin's email" type="email" value={form.adminEmail} onChange={(e) => set({ adminEmail: e.target.value })} required
          helperText="They get a link to set their password" />
        <TextField label="Database URL (optional)" value={form.databaseUrl} onChange={(e) => set({ databaseUrl: e.target.value })}
          helperText="Leave empty for a new SQLite file on the server" />
      </Stack>
    </FormDialog>
  );
}

function Tenants({ onSignedOut }: { onSignedOut: () => void }) {
  const queryClient = useQueryClient();
  const confirm = useConfirm();
  const [creating, setCreating] = useState(false);
  const [created, setCreated] = useState<CreatedTenant | null>(null);
  const [error, setError] = useState('');
  const tenants = useQuery({ queryKey: TENANTS, queryFn: () => api<TenantInfo[]>('GET', '/api/platform/tenants'), retry: false });
  const signedOut = tenants.error instanceof ApiError && tenants.error.status === 401;
  React.useEffect(() => { if (signedOut) onSignedOut(); }, [signedOut, onSignedOut]);
  const refresh = () => queryClient.invalidateQueries({ queryKey: TENANTS });
  const setStatus = async (t: TenantInfo, suspend: boolean) => {
    if (suspend && !(await confirm({
      title: `Suspend ${t.name}?`, confirmLabel: 'Suspend', cancelLabel: 'Keep running',
      body: 'Its users are refused ("This organization is suspended") and its scheduled work stops until it is resumed. No data is removed.',
    }))) return;
    setError('');
    try {
      await api('PUT', `/api/platform/tenants/${t.code}/${suspend ? 'suspend' : 'resume'}`);
      await refresh();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const columns: Column<TenantInfo>[] = [
    { id: 'code', header: 'Code' },
    { id: 'name', header: 'Name' },
    { id: 'status', header: 'Status', cell: (t) => <StatusChip status={t.status} tone={t.status === 'ACTIVE' ? 'success' : 'warning'} label={t.status === 'ACTIVE' ? 'Active' : 'Suspended'} /> },
    { id: 'users', header: 'Users', numeric: true, cell: (t) => t.users ?? '—' },
    { id: 'databaseBytes', header: 'Database', numeric: true, cell: (t) => bytes(t.databaseBytes) },
    { id: 'lastActivity', header: 'Last activity', cell: (t) => (t.lastActivity ? <DateTime value={t.lastActivity} /> : '—') },
  ];
  const signOut = async () => {
    await api('POST', '/api/platform/logout').catch(() => undefined);
    onSignedOut();
  };
  return (
    <Box sx={{ p: 3, maxWidth: 1100, mx: 'auto', width: '100%' }}>
      <PageHeader title="Organizations" actions={<>
        <Button variant="contained" onClick={() => setCreating(true)}>New organization</Button>
        <Button onClick={signOut}>Sign out</Button>
      </>} />
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}
      {created && (
        <Alert severity="success" sx={{ mb: 2 }} onClose={() => setCreated(null)}>
          {created.tenant.name} is ready. {created.emailed ? 'The invitation was emailed to its first admin.' : 'Email isn\'t set up: give its first admin this link (shown once):'}
          {!created.emailed && <Box component="code" sx={{ display: 'block', mt: 1, wordBreak: 'break-all' }}>{`${window.location.origin}${created.invitePath}`}</Box>}
        </Alert>
      )}
      <DataTable label="Organizations" columns={columns} rows={tenants.data} rowKey={(t) => t.code} loading={tenants.isPending}
        error={tenants.error instanceof ApiError && tenants.error.status === 401 ? null : tenants.error} onRetry={refresh} empty="No organizations."
        actions={(t) => t.code === 'default' ? null : (t.status === 'ACTIVE'
          ? <Button size="small" color="warning" onClick={() => setStatus(t, true)}>Suspend</Button>
          : <Button size="small" onClick={() => setStatus(t, false)}>Resume</Button>)} />
      <NewTenantDialog open={creating} onClose={() => setCreating(false)} onCreated={(t) => { setCreated(t); setCreating(false); refresh(); }} />
    </Box>
  );
}

export default function PlatformPage() {
  // The cookie is HttpOnly: whether we are signed in is what the API says.
  const [signedIn, setSignedIn] = useState<boolean | null>(null);
  const queryClient = useQueryClient();
  const signOut = React.useCallback(() => { queryClient.removeQueries({ queryKey: TENANTS }); setSignedIn(false); }, [queryClient]);
  if (signedIn === false) return <SignIn onSignedIn={() => { setSignedIn(true); queryClient.invalidateQueries({ queryKey: TENANTS }); }} />;
  return <Tenants onSignedOut={signOut} />;
}
