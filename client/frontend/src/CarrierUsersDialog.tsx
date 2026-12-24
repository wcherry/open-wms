/** A carrier company's portal users (design.md §19.1): invite, send a new link, deactivate. */
import React, { useState } from 'react';
import { Alert, Button, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import { formatDateTime } from './locale';
import type { CarrierUser, Invitation } from './api-types';
import { DataTable, DetailDialog, ErrorAlert, NumberField, StatusChip, useConfirm, type Column } from './ui';

/** The full link to give a carrier user, from the invitation's path. */
export const inviteLink = (inv: Pick<Invitation, 'invitePath'>) => `${window.location.origin}${inv.invitePath}`;

export default function CarrierUsersDialog({ companyId, companyName, freeHours, onClose }: { companyId: number; companyName: string; freeHours?: number; onClose: () => void }) {
  const { can } = useAuth();
  const client = useQueryClient();
  const key = ['carrier-users', companyId];
  const users = useQuery({ queryKey: key, queryFn: () => api<CarrierUser[]>('GET', `/api/companies/${companyId}/users`) });
  const [form, setForm] = useState({ emailAddress: '', firstName: '', lastName: '' });
  const [invitation, setInvitation] = useState<Invitation | null>(null);
  const confirm = useConfirm();
  const [error, setError] = useState<unknown>(null);
  const run = async (f: () => Promise<unknown>) => {
    setError(null);
    try { await f(); client.invalidateQueries({ queryKey: key }); } catch (e) { setError(e); }
  };
  const invite = () => run(async () => {
    setInvitation(await api<Invitation>('POST', `/api/companies/${companyId}/users`, form));
    setForm({ emailAddress: '', firstName: '', lastName: '' });
  });
  const resend = (id: number) => run(async () => setInvitation(await api<Invitation>('POST', `/api/companies/${companyId}/users/${id}/invite`)));
  const setActive = async (u: CarrierUser, active: boolean) => {
    if (!active && !(await confirm({ title: `Deactivate ${u.emailAddress}?`, confirmLabel: 'Deactivate', cancelLabel: 'Cancel',
      body: 'They are signed out at once and can no longer book for this company. You can reactivate them later.' }))) return;
    run(() => api('PUT', `/api/users/${u.id}/active`, { active }));
  };
  const manage = can('MANAGE_USERS');
  // Free time in the yard before detention (design.md §19.3)
  const [hours, setHours] = useState<number | null>(freeHours ?? 2);
  const [savedHours, setSavedHours] = useState('');
  const saveHours = () => run(async () => {
    await api('PUT', `/api/companies/${companyId}/detention-free-hours`, { detentionFreeHours: hours });
    setSavedHours(`Free time is ${hours} hours`);
  });
  const status = (u: CarrierUser) => (!u.active ? <StatusChip status="deactivated" tone="neutral" />
    : u.accepted ? <StatusChip status="active" tone="success" />
      : u.invitationExpiresAt ? <StatusChip status="invited" tone="info" label={`invited, until ${formatDateTime(u.invitationExpiresAt)}`} />
        : <StatusChip status="expired" tone="warning" label="invitation expired" />);
  const columns: Column<CarrierUser>[] = [
    { id: 'name', header: 'Name', cell: (u) => [u.firstName, u.lastName].filter(Boolean).join(' ') },
    { id: 'emailAddress', header: 'Email', sortable: true },
    { id: 'status', header: 'Status', cell: status },
  ];
  return (
    <DetailDialog open onClose={onClose} maxWidth="md" title={`${companyName}: portal users`}>
      <Stack spacing={2}>
        <Typography variant="body2" color="text.secondary">
          Carrier users sign in to book dock appointments for this company's loads, and see nothing else.
        </Typography>
        {can('MANAGE_OPERATIONS') && (
          <Stack direction="row" spacing={1} sx={{ alignItems: 'flex-start' }}>
            <NumberField label="Free time in the yard (hours)" value={hours} onChange={setHours} min={0} max={72}
              helperText={savedHours || 'Past this, a trailer with unfinished loads is in detention'} />
            <Button onClick={saveHours} disabled={hours == null}>Save</Button>
          </Stack>
        )}
        <ErrorAlert error={error} onClose={() => setError(null)} />
        {invitation && (
          <Alert severity="success">
            {invitation.message} {!invitation.emailed && <>Send them this link (it works once, until {formatDateTime(invitation.expiresAt)}): <code>{inviteLink(invitation)}</code></>}
          </Alert>
        )}
        <DataTable label="Portal users" columns={columns} rows={users.data} rowKey={(u) => u.id} loading={users.isPending}
          error={users.error} onRetry={() => users.refetch()} empty="No portal users yet."
          actions={manage ? (u) => (
            <>
              {u.active && <Button size="small" onClick={() => resend(u.id)}>New link</Button>}
              <Button size="small" color={u.active ? 'error' : 'primary'} onClick={() => setActive(u, !u.active)}>{u.active ? 'Deactivate' : 'Reactivate'}</Button>
            </>
          ) : undefined} />
        {manage && (
          <Stack direction="row" spacing={1}>
            <TextField size="small" label="Email" type="email" value={form.emailAddress} onChange={(e) => setForm({ ...form, emailAddress: e.target.value })} />
            <TextField size="small" label="First name" value={form.firstName} onChange={(e) => setForm({ ...form, firstName: e.target.value })} />
            <TextField size="small" label="Last name" value={form.lastName} onChange={(e) => setForm({ ...form, lastName: e.target.value })} />
            <Button variant="contained" onClick={invite} disabled={!form.emailAddress}>Invite</Button>
          </Stack>
        )}
      </Stack>
    </DetailDialog>
  );
}
