/** Admin → Users: add users, edit them, change roles, disable and enable, set a new password and lift a lockout (design.md §15.2). Needs MANAGE_USERS. */
import React from 'react';
import { Button, FormControlLabel, IconButton, MenuItem, Select, Stack, Switch, TextField, Tooltip, Typography } from '@mui/material';
import { Block, Edit, LockOpen, LockReset, Logout, PersonAdd, CheckCircleOutlined } from '@mui/icons-material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { MIN_PASSWORD_LENGTH, useAuth } from './auth';
import type { RoleInfo, UserAccount } from './api-types';
import Page from './components/Page';
import { DataTable, DateTime, FormDialog, PageHeader, SearchField, Section, SelectField, StatusChip, useConfirm, useNotify, type Column } from './ui';


type Done = { id: number; message: string };
type Form = { username: string; firstName: string; lastName: string; emailAddress: string; role: string; password: string };

const fullName = (u: UserAccount) => `${u.firstName ?? ''} ${u.lastName ?? ''}`.trim();

/** Adds a user (`user` absent) or edits one's name and email. */
function UserDialog({ user, roles, onClose, onSaved }: {
  user: UserAccount | null; roles: RoleInfo[]; onClose: () => void; onSaved: (message: string) => void;
}) {
  const adding = user === null;
  const [form, setForm] = React.useState<Form>({
    username: user?.username ?? '', firstName: user?.firstName ?? '', lastName: user?.lastName ?? '',
    emailAddress: user?.emailAddress ?? '', role: user?.role ?? 'user', password: '',
  });
  const set = (key: keyof Form) => (e: React.ChangeEvent<HTMLInputElement>) => setForm((f) => ({ ...f, [key]: e.target.value }));
  const save = async () => {
    const r = adding
      ? await api<Done>('POST', '/api/users', form)
      : await api<Done>('PUT', `/api/users/${user.id}`, { firstName: form.firstName, lastName: form.lastName, emailAddress: form.emailAddress });
    onSaved(adding ? r.message : `Saved ${user!.username}`);
  };
  const shortPassword = adding && form.password !== '' && form.password.length < MIN_PASSWORD_LENGTH;
  const ready = form.firstName.trim() && form.lastName.trim() && form.emailAddress.trim()
    && (!adding || (form.username.trim() && form.password.length >= MIN_PASSWORD_LENGTH));

  return (
    <FormDialog open onClose={onClose} title={adding ? 'Add user' : `Edit ${user.username}`} submitLabel={adding ? 'Add user' : 'Save'}
      onSubmit={save} submitDisabled={!ready} closeOnSuccess={false}>
      <TextField label="Username" value={form.username} onChange={set('username')} required={adding} disabled={!adding}
        autoComplete="off" helperText={adding ? 'Used to log in; no spaces' : undefined} />
      <Stack direction={{ xs: 'column', sm: 'row' }} spacing={2}>
        <TextField label="First name" value={form.firstName} onChange={set('firstName')} required fullWidth />
        <TextField label="Last name" value={form.lastName} onChange={set('lastName')} required fullWidth />
      </Stack>
      <TextField label="Email" type="email" value={form.emailAddress} onChange={set('emailAddress')} required />
      {adding && (
        <>
          <SelectField label="Role" value={form.role} onChange={(v) => setForm((f) => ({ ...f, role: v ?? 'user' }))} size="medium" fullWidth
            helperText={roles.find((r) => r.role === form.role)?.description} options={roles.map((r) => ({ value: r.role, label: r.role }))} />
          <TextField label="Password" type="password" value={form.password} onChange={set('password')} required
            autoComplete="new-password" error={shortPassword}
            helperText={`At least ${MIN_PASSWORD_LENGTH} characters. Share it with the user; they can change it under Settings.`} />
        </>
      )}
    </FormDialog>
  );
}

/** Sets a new password for a user who forgot theirs. */
function PasswordDialog({ user, onClose, onSaved }: { user: UserAccount; onClose: () => void; onSaved: (message: string) => void }) {
  const [password, setPassword] = React.useState('');
  const save = async () => {
    await api<Done>('PUT', `/api/users/${user.id}/password`, { password });
    onSaved(`New password set for ${user.username}`);
  };
  const short = password !== '' && password.length < MIN_PASSWORD_LENGTH;
  return (
    <FormDialog open onClose={onClose} maxWidth="xs" title="Set a new password" submitLabel="Set password" onSubmit={save}
      submitDisabled={password.length < MIN_PASSWORD_LENGTH} closeOnSuccess={false}>
      <Typography>For {fullName(user) || user.username} ({user.username}).</Typography>
      <TextField label="New password" type="password" value={password} onChange={(e) => setPassword(e.target.value)}
        required autoFocus autoComplete="new-password" error={short} helperText={`At least ${MIN_PASSWORD_LENGTH} characters`} />
    </FormDialog>
  );
}

/** Disabled, locked or active. */
function Status({ user }: { user: UserAccount }) {
  if (!user.active) return <StatusChip status="disabled" tone="neutral" label="Disabled" />;
  if (user.locked) return <StatusChip status="locked" tone="warning" label="Locked" />;
  return <StatusChip status="active" tone="success" label="Active" />;
}

type Open = { kind: 'add' } | { kind: 'edit' | 'password'; user: UserAccount } | null;

export default function UsersPage() {
  const notify = useNotify();
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const { session } = useAuth();
  const [search, setSearch] = React.useState('');
  const [showDisabled, setShowDisabled] = React.useState(false);
  const [open, setOpen] = React.useState<Open>(null);

  const users = useQuery({ queryKey: ['users'], queryFn: () => api<UserAccount[]>('GET', '/api/users') });
  const roles = useQuery({ queryKey: ['roles'], queryFn: () => api<RoleInfo[]>('GET', '/api/roles') });

  const refresh = (message: string) => {
    notify(message);
    setOpen(null);
    queryClient.invalidateQueries({ queryKey: ['users'] });
  };
  const action = useMutation({
    mutationFn: ({ method, url, body }: { method: string; url: string; body?: unknown }) => api<Done>(method, url, body),
    onSuccess: (r) => refresh(r.message),
    onError: (e) => notify.error(errorMessage(e)),
  });
  const setRole = (u: UserAccount, role: string) => action.mutate({ method: 'PUT', url: `/api/users/${u.id}/role`, body: { role } });
  const setActive = (u: UserAccount, active: boolean) =>
    action.mutate({ method: 'PUT', url: `/api/users/${u.id}/active`, body: { active } });
  const unlock = (u: UserAccount) => action.mutate({ method: 'POST', url: `/api/users/${u.id}/unlock` });
  const logoutEverywhere = (u: UserAccount) => action.mutate({ method: 'POST', url: `/api/users/${u.id}/logout-everywhere` });
  const disable = async (u: UserAccount) => {
    if (await confirm({ title: `Disable ${u.username}?`, confirmLabel: 'Disable', cancelLabel: 'Cancel',
      body: "They are logged out within a few minutes and can't log in by password, badge or single sign-on. API keys they created stop working. You can enable them again later." })) {
      setActive(u, false);
    }
  };

  const describe = (role: string) => roles.data?.find((r) => r.role === role)?.description ?? '';
  const needle = search.trim().toLowerCase();
  const all = users.data ?? [];
  const disabledCount = all.filter((u) => !u.active).length;
  const shown = all.filter((u) => (showDisabled || u.active)
    && (!needle || [u.username, fullName(u), u.emailAddress, u.role].some((v) => v.toLowerCase().includes(needle))));

  const columns: Column<UserAccount>[] = [
    { id: 'username', header: 'Username', sortable: true, cell: (u) => <strong>{u.username}{u.id === session?.user.id && ' (you)'}</strong> },
    { id: 'name', header: 'Name', sortable: true, sortValue: fullName, cell: fullName },
    { id: 'emailAddress', header: 'Email', sortable: true },
    { id: 'role', header: 'Role', sortable: true, cell: (u) => {
      const self = u.id === session?.user.id;
      return (
        <Tooltip title={self ? "You can't change your own role" : describe(u.role)} placement="left">
          <span>
            <Select size="small" value={u.role} disabled={self || action.isPending}
              onChange={(e) => setRole(u, e.target.value)} inputProps={{ 'aria-label': `Role of ${u.username}` }}>
              {(roles.data ?? []).filter((r) => r.role !== 'reporting').map((r) => <MenuItem key={r.role} value={r.role}>{r.role}</MenuItem>)}
            </Select>
          </span>
        </Tooltip>
      );
    } },
    { id: 'status', header: 'Status', cell: (u) => <Status user={u} /> },
    { id: 'lastLoginAt', header: 'Last login', sortable: true, cell: (u) => (u.lastLoginAt ? <DateTime value={u.lastLoginAt} /> : 'Never') },
  ];

  return (
    <Page>
      <PageHeader title="Users"
        actions={<Button variant="contained" startIcon={<PersonAdd />} onClick={() => setOpen({ kind: 'add' })} disabled={!roles.data}>Add user</Button>}>
        <SearchField value={search} onChange={setSearch} label="Search users" />
        <FormControlLabel control={<Switch checked={showDisabled} onChange={(e) => setShowDisabled(e.target.checked)} />}
          label={`Show disabled (${disabledCount})`} />
      </PageHeader>
      <Section>
        <DataTable label="Users" columns={columns} rows={users.data && shown} rowKey={(u) => u.id} loading={users.isPending}
          error={users.error} onRetry={() => users.refetch()} empty="No users match." pageSize={50}
          actions={(u) => {
            const self = u.id === session?.user.id;
            return (
              <>
                <Tooltip title="Edit name and email">
                  <IconButton aria-label={`Edit ${u.username}`} onClick={() => setOpen({ kind: 'edit', user: u })}><Edit /></IconButton>
                </Tooltip>
                <Tooltip title="Set a new password">
                  <IconButton aria-label={`Set a new password for ${u.username}`} onClick={() => setOpen({ kind: 'password', user: u })}><LockReset /></IconButton>
                </Tooltip>
                {u.active && !self && (
                  <Tooltip title="Log out on every device">
                    <IconButton aria-label={`Log ${u.username} out everywhere`} onClick={() => logoutEverywhere(u)} disabled={action.isPending}><Logout /></IconButton>
                  </Tooltip>
                )}
                {u.locked && u.active && (
                  <Tooltip title="Unlock (after too many failed logins)">
                    <IconButton aria-label={`Unlock ${u.username}`} onClick={() => unlock(u)} disabled={action.isPending}><LockOpen /></IconButton>
                  </Tooltip>
                )}
                {u.active ? (
                  <Tooltip title={self ? "You can't disable your own account" : 'Disable'}>
                    <span>
                      <IconButton aria-label={`Disable ${u.username}`} color="error" disabled={self} onClick={() => disable(u)}><Block /></IconButton>
                    </span>
                  </Tooltip>
                ) : (
                  <Tooltip title="Enable">
                    <IconButton aria-label={`Enable ${u.username}`} color="success" onClick={() => setActive(u, true)}
                      disabled={action.isPending}><CheckCircleOutlined /></IconButton>
                  </Tooltip>
                )}
              </>
            );
          }} />
      </Section>

      {open?.kind === 'add' && <UserDialog user={null} roles={roles.data ?? []} onClose={() => setOpen(null)} onSaved={refresh} />}
      {open?.kind === 'edit' && <UserDialog user={open.user} roles={roles.data ?? []} onClose={() => setOpen(null)} onSaved={refresh} />}
      {open?.kind === 'password' && <PasswordDialog user={open.user} onClose={() => setOpen(null)} onSaved={refresh} />}
    </Page>
  );
}
