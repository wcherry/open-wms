/** A carrier company's portal users (design.md §19.1): invite, send a new link, deactivate. */
import React, { useState } from 'react';
import {
  Alert, Button, Dialog, DialogActions, DialogContent, DialogTitle, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import { formatDateTime } from './locale';
import type { CarrierUser, Invitation } from './api-types';

/** The full link to give a carrier user, from the invitation's path. */
export const inviteLink = (inv: Pick<Invitation, 'invitePath'>) => `${window.location.origin}${inv.invitePath}`;

export default function CarrierUsersDialog({ companyId, companyName, freeHours, onClose }: { companyId: number; companyName: string; freeHours?: number; onClose: () => void }) {
  const { can } = useAuth();
  const client = useQueryClient();
  const key = ['carrier-users', companyId];
  const users = useQuery({ queryKey: key, queryFn: () => api<CarrierUser[]>('GET', `/api/companies/${companyId}/users`) });
  const [form, setForm] = useState({ emailAddress: '', firstName: '', lastName: '' });
  const [invitation, setInvitation] = useState<Invitation | null>(null);
  const [error, setError] = useState('');
  const run = async (f: () => Promise<unknown>) => {
    setError('');
    try { await f(); client.invalidateQueries({ queryKey: key }); } catch (e) { setError(errorMessage(e)); }
  };
  const invite = () => run(async () => {
    setInvitation(await api<Invitation>('POST', `/api/companies/${companyId}/users`, form));
    setForm({ emailAddress: '', firstName: '', lastName: '' });
  });
  const resend = (id: number) => run(async () => setInvitation(await api<Invitation>('POST', `/api/companies/${companyId}/users/${id}/invite`)));
  const setActive = (id: number, active: boolean) => run(() => api('PUT', `/api/users/${id}/active`, { active }));
  const manage = can('MANAGE_USERS');
  // Free time in the yard before detention (design.md §19.3)
  const [hours, setHours] = useState(String(freeHours ?? 2));
  const [savedHours, setSavedHours] = useState('');
  const saveHours = () => run(async () => {
    await api('PUT', `/api/companies/${companyId}/detention-free-hours`, { detentionFreeHours: Number(hours) });
    setSavedHours(`Free time is ${hours} hours`);
  });
  return (
    <Dialog open onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle>{companyName}: portal users</DialogTitle>
      <DialogContent>
        <Typography variant="body2" color="text.secondary" sx={{ mb: 1 }}>
          Carrier users sign in to book dock appointments for this company's loads, and see nothing else.
        </Typography>
        {can('MANAGE_OPERATIONS') && (
          <Stack direction="row" spacing={1} sx={{ mb: 2, alignItems: 'center' }}>
            <TextField size="small" type="number" label="Free time in the yard (hours)" value={hours} onChange={(e) => setHours(e.target.value)}
              helperText={savedHours || 'Past this, a trailer with unfinished loads is in detention'} slotProps={{ htmlInput: { min: 0, max: 72 } }} />
            <Button onClick={saveHours} disabled={hours.trim() === ''}>Save</Button>
          </Stack>
        )}
        {error && <Alert severity="error" sx={{ mb: 1 }}>{error}</Alert>}
        {invitation && (
          <Alert severity="success" sx={{ mb: 1 }}>
            {invitation.message} {!invitation.emailed && <>Send them this link (it works once, until {formatDateTime(invitation.expiresAt)}): <code>{inviteLink(invitation)}</code></>}
          </Alert>
        )}
        <Table size="small">
          <TableHead><TableRow><TableCell>Name</TableCell><TableCell>Email</TableCell><TableCell>Status</TableCell><TableCell /></TableRow></TableHead>
          <TableBody>
            {users.data?.length === 0 && <TableRow><TableCell colSpan={4}>No portal users yet.</TableCell></TableRow>}
            {users.data?.map((u) => (
              <TableRow key={u.id}>
                <TableCell>{u.firstName} {u.lastName}</TableCell>
                <TableCell>{u.emailAddress}</TableCell>
                <TableCell>{!u.active ? 'deactivated' : u.accepted ? 'active' : u.invitationExpiresAt ? `invited, until ${formatDateTime(u.invitationExpiresAt)}` : 'invitation expired'}</TableCell>
                <TableCell align="right">
                  {manage && u.active && <Button size="small" onClick={() => resend(u.id)}>New link</Button>}
                  {manage && <Button size="small" color={u.active ? 'error' : 'primary'} onClick={() => setActive(u.id, !u.active)}>{u.active ? 'Deactivate' : 'Reactivate'}</Button>}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {manage && (
          <Stack direction="row" spacing={1} sx={{ mt: 2 }}>
            <TextField size="small" label="Email" value={form.emailAddress} onChange={(e) => setForm({ ...form, emailAddress: e.target.value })} />
            <TextField size="small" label="First name" value={form.firstName} onChange={(e) => setForm({ ...form, firstName: e.target.value })} />
            <TextField size="small" label="Last name" value={form.lastName} onChange={(e) => setForm({ ...form, lastName: e.target.value })} />
            <Button variant="contained" onClick={invite} disabled={!form.emailAddress}>Invite</Button>
          </Stack>
        )}
      </DialogContent>
      <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
    </Dialog>
  );
}
