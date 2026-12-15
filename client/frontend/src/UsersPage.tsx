/** Admin → Users: add users, edit them, change roles, disable and enable, set a new password and lift a lockout (design.md §15.2). Needs MANAGE_USERS. */
import React from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle, FormControlLabel, IconButton,
  MenuItem, Paper, Select, Stack, Switch, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField, Tooltip,
} from '@mui/material';
import { Block, Edit, LockOpen, LockReset, PersonAdd, Search, CheckCircleOutlined } from '@mui/icons-material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps } from './schema';
import { api, errorMessage } from './service';
import { MIN_PASSWORD_LENGTH, useAuth } from './auth';
import { formatDateTime } from './locale';
import type { RoleInfo, UserAccount } from './api-types';
import Page from './components/Page';
import PanelBar from './components/PanelBar';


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
  const save = useMutation({
    mutationFn: () => adding
      ? api<Done>('POST', '/api/users', form)
      : api<Done>('PUT', `/api/users/${user.id}`, { firstName: form.firstName, lastName: form.lastName, emailAddress: form.emailAddress }),
    onSuccess: (r) => onSaved(adding ? r.message : `Saved ${user!.username}`),
  });
  const shortPassword = adding && form.password !== '' && form.password.length < MIN_PASSWORD_LENGTH;
  const ready = form.firstName.trim() && form.lastName.trim() && form.emailAddress.trim()
    && (!adding || (form.username.trim() && form.password.length >= MIN_PASSWORD_LENGTH));

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm">
      <Box component="form" noValidate onSubmit={(e) => { e.preventDefault(); save.mutate(); }}>
        <DialogTitle>{adding ? 'Add user' : `Edit ${user.username}`}</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            {save.isError && <Alert severity="error">{errorMessage(save.error)}</Alert>}
            <TextField label="Username" value={form.username} onChange={set('username')} required={adding} disabled={!adding}
              autoComplete="off" helperText={adding ? 'Used to log in; no spaces' : undefined} />
            <Stack direction={{ xs: 'column', sm: 'row' }} spacing={2}>
              <TextField label="First name" value={form.firstName} onChange={set('firstName')} required fullWidth />
              <TextField label="Last name" value={form.lastName} onChange={set('lastName')} required fullWidth />
            </Stack>
            <TextField label="Email" type="email" value={form.emailAddress} onChange={set('emailAddress')} required />
            {adding && (
              <>
                <TextField select label="Role" value={form.role} onChange={set('role')}
                  helperText={roles.find((r) => r.role === form.role)?.description}>
                  {roles.map((r) => <MenuItem key={r.role} value={r.role}>{r.role}</MenuItem>)}
                </TextField>
                <TextField label="Password" type="password" value={form.password} onChange={set('password')} required
                  autoComplete="new-password" error={shortPassword}
                  helperText={`At least ${MIN_PASSWORD_LENGTH} characters. Share it with the user; they can change it under Settings.`} />
              </>
            )}
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" variant="contained" disabled={!ready || save.isPending}>{adding ? 'Add user' : 'Save'}</Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}

/** Sets a new password for a user who forgot theirs. */
function PasswordDialog({ user, onClose, onSaved }: { user: UserAccount; onClose: () => void; onSaved: (message: string) => void }) {
  const [password, setPassword] = React.useState('');
  const save = useMutation({
    mutationFn: () => api<Done>('PUT', `/api/users/${user.id}/password`, { password }),
    onSuccess: () => onSaved(`New password set for ${user.username}`),
  });
  const short = password !== '' && password.length < MIN_PASSWORD_LENGTH;
  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="xs">
      <Box component="form" noValidate onSubmit={(e) => { e.preventDefault(); save.mutate(); }}>
        <DialogTitle>Set a new password</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            <DialogContentText>For {fullName(user) || user.username} ({user.username}).</DialogContentText>
            {save.isError && <Alert severity="error">{errorMessage(save.error)}</Alert>}
            <TextField label="New password" type="password" value={password} onChange={(e) => setPassword(e.target.value)}
              required autoFocus autoComplete="new-password" error={short} helperText={`At least ${MIN_PASSWORD_LENGTH} characters`} />
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" variant="contained" disabled={password.length < MIN_PASSWORD_LENGTH || save.isPending}>Set password</Button>
        </DialogActions>
      </Box>
    </Dialog>
  );
}

function Status({ user }: { user: UserAccount }) {
  if (!user.active) return <Chip size="small" label="Disabled" />;
  if (user.locked) return <Chip size="small" color="warning" label="Locked" />;
  return <Chip size="small" color="success" variant="outlined" label="Active" />;
}

type Open = { kind: 'add' } | { kind: 'edit' | 'password' | 'disable'; user: UserAccount } | null;

export default function UsersPage({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const { session } = useAuth();
  const [search, setSearch] = React.useState('');
  const [showDisabled, setShowDisabled] = React.useState(false);
  const [open, setOpen] = React.useState<Open>(null);

  const users = useQuery({ queryKey: ['users'], queryFn: () => api<UserAccount[]>('GET', '/api/users') });
  const roles = useQuery({ queryKey: ['roles'], queryFn: () => api<RoleInfo[]>('GET', '/api/roles') });

  const refresh = (message: string) => {
    setNotification(message);
    setOpen(null);
    queryClient.invalidateQueries({ queryKey: ['users'] });
  };
  const action = useMutation({
    mutationFn: ({ method, url, body }: { method: string; url: string; body?: unknown }) => api<Done>(method, url, body),
    onSuccess: (r) => refresh(r.message),
    onError: (e) => setNotification(errorMessage(e)),
  });
  const setRole = (u: UserAccount, role: string) => action.mutate({ method: 'PUT', url: `/api/users/${u.id}/role`, body: { role } });
  const setActive = (u: UserAccount, active: boolean) =>
    action.mutate({ method: 'PUT', url: `/api/users/${u.id}/active`, body: { active } });
  const unlock = (u: UserAccount) => action.mutate({ method: 'POST', url: `/api/users/${u.id}/unlock` });

  const describe = (role: string) => roles.data?.find((r) => r.role === role)?.description ?? '';
  const needle = search.trim().toLowerCase();
  const all = users.data ?? [];
  const disabledCount = all.filter((u) => !u.active).length;
  const shown = all.filter((u) => (showDisabled || u.active)
    && (!needle || [u.username, fullName(u), u.emailAddress, u.role].some((v) => v.toLowerCase().includes(needle))));

  return (
    <Page>
      <PanelBar title="Users">
        <TextField size="small" placeholder="Search users" value={search} onChange={(e) => setSearch(e.target.value)}
          slotProps={{ input: { startAdornment: <Search fontSize="small" sx={{ mr: 1, color: 'text.secondary' }} /> }, htmlInput: { 'aria-label': 'Search users' } }} />
        <FormControlLabel control={<Switch checked={showDisabled} onChange={(e) => setShowDisabled(e.target.checked)} />}
          label={`Show disabled (${disabledCount})`} />
        <Button variant="contained" startIcon={<PersonAdd />} onClick={() => setOpen({ kind: 'add' })} disabled={!roles.data}>Add user</Button>
      </PanelBar>
      {users.isError && <Alert severity="error" sx={{ mb: 2 }}>{errorMessage(users.error)}</Alert>}
      <Paper>
        <TableContainer>
          <Table>
            <TableHead>
              <TableRow>
                <TableCell>Username</TableCell><TableCell>Name</TableCell><TableCell>Email</TableCell><TableCell>Role</TableCell>
                <TableCell>Status</TableCell><TableCell>Last login</TableCell><TableCell align="right">Actions</TableCell>
              </TableRow>
            </TableHead>
            <TableBody>
              {shown.map((u) => {
                const self = u.id === session?.user.id;
                return (
                  <TableRow key={u.id} hover sx={{ opacity: u.active ? 1 : 0.6 }}>
                    <TableCell sx={{ fontWeight: 600 }}>{u.username}{self && ' (you)'}</TableCell>
                    <TableCell>{fullName(u)}</TableCell>
                    <TableCell>{u.emailAddress}</TableCell>
                    <TableCell>
                      <Tooltip title={self ? "You can't change your own role" : describe(u.role)} placement="left">
                        <span>
                          <Select size="small" value={u.role} disabled={self || action.isPending}
                            onChange={(e) => setRole(u, e.target.value)} inputProps={{ 'aria-label': `Role of ${u.username}` }}>
                            {(roles.data ?? []).map((r) => <MenuItem key={r.role} value={r.role}>{r.role}</MenuItem>)}
                          </Select>
                        </span>
                      </Tooltip>
                    </TableCell>
                    <TableCell><Status user={u} /></TableCell>
                    <TableCell sx={{ whiteSpace: 'nowrap' }}>{u.lastLoginAt ? formatDateTime(u.lastLoginAt) : 'Never'}</TableCell>
                    <TableCell align="right" sx={{ whiteSpace: 'nowrap' }}>
                      <Tooltip title="Edit name and email">
                        <IconButton aria-label={`Edit ${u.username}`} onClick={() => setOpen({ kind: 'edit', user: u })}><Edit /></IconButton>
                      </Tooltip>
                      <Tooltip title="Set a new password">
                        <IconButton aria-label={`Set a new password for ${u.username}`} onClick={() => setOpen({ kind: 'password', user: u })}><LockReset /></IconButton>
                      </Tooltip>
                      {u.locked && u.active && (
                        <Tooltip title="Unlock (after too many failed logins)">
                          <IconButton aria-label={`Unlock ${u.username}`} onClick={() => unlock(u)} disabled={action.isPending}><LockOpen /></IconButton>
                        </Tooltip>
                      )}
                      {u.active ? (
                        <Tooltip title={self ? "You can't disable your own account" : 'Disable'}>
                          <span>
                            <IconButton aria-label={`Disable ${u.username}`} color="error" disabled={self}
                              onClick={() => setOpen({ kind: 'disable', user: u })}><Block /></IconButton>
                          </span>
                        </Tooltip>
                      ) : (
                        <Tooltip title="Enable">
                          <IconButton aria-label={`Enable ${u.username}`} color="success" onClick={() => setActive(u, true)}
                            disabled={action.isPending}><CheckCircleOutlined /></IconButton>
                        </Tooltip>
                      )}
                    </TableCell>
                  </TableRow>
                );
              })}
              {users.isSuccess && shown.length === 0 && (
                <TableRow><TableCell colSpan={7} sx={{ color: 'text.secondary' }}>No users match.</TableCell></TableRow>
              )}
            </TableBody>
          </Table>
        </TableContainer>
      </Paper>

      {open?.kind === 'add' && <UserDialog user={null} roles={roles.data ?? []} onClose={() => setOpen(null)} onSaved={refresh} />}
      {open?.kind === 'edit' && <UserDialog user={open.user} roles={roles.data ?? []} onClose={() => setOpen(null)} onSaved={refresh} />}
      {open?.kind === 'password' && <PasswordDialog user={open.user} onClose={() => setOpen(null)} onSaved={refresh} />}
      {open?.kind === 'disable' && (
        <Dialog open onClose={() => setOpen(null)} maxWidth="xs">
          <DialogTitle>Disable {open.user.username}?</DialogTitle>
          <DialogContent>
            <DialogContentText>
              They are logged out at once and can't log in by password, badge or single sign-on. API keys they created stop
              working. You can enable them again later.
            </DialogContentText>
          </DialogContent>
          <DialogActions>
            <Button onClick={() => setOpen(null)}>Cancel</Button>
            <Button color="error" variant="contained" disabled={action.isPending} onClick={() => setActive(open.user, false)}>Disable</Button>
          </DialogActions>
        </Dialog>
      )}
    </Page>
  );
}
