import React, { useState } from 'react';
import { Box, Button, Stack, TextField } from '@mui/material';
import { useQueryClient } from '@tanstack/react-query';
import type { MeDto } from './api-types';
import { api, errorMessage } from './service';
import { MIN_PASSWORD_LENGTH, useAuth } from './auth';
import { useHasAppearance } from './theme';
import { AppearanceControls } from './AppearanceMenu';
import Page from './components/Page';
import { ErrorAlert, PageHeader, Section, useNotify } from './ui';


function ProfileForm() {
  const notify = useNotify();
  const { session, setSession } = useAuth();
  const queryClient = useQueryClient();
  const user = session!.user;
  const [firstName, setFirstName] = useState(user.firstName ?? '');
  const [lastName, setLastName] = useState(user.lastName ?? '');
  const [email, setEmail] = useState(user.emailAddress ?? '');
  const [error, setError] = useState<unknown>(null);
  const [saving, setSaving] = useState(false);

  const changed = firstName.trim() !== (user.firstName ?? '') || lastName.trim() !== (user.lastName ?? '')
    || email.trim() !== (user.emailAddress ?? '');
  const complete = firstName.trim() !== '' && lastName.trim() !== '' && email.trim() !== '';

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      const me = await api<MeDto>('PUT', '/api/me', { firstName, lastName, emailAddress: email });
      queryClient.setQueryData(['me'], me);
      setSession({ user: me.user, permissions: me.permissions, tenant: me.tenant });
      setFirstName(me.user.firstName ?? '');
      setLastName(me.user.lastName ?? '');
      setEmail(me.user.emailAddress);
      setError(null);
      notify('Profile saved');
    } catch (err) {
      setError(err);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Box component="form" onSubmit={save} noValidate>
      <Stack spacing={2}>
        <ErrorAlert error={error} onClose={() => setError(null)} />
        <Stack direction={{ xs: 'column', sm: 'row' }} spacing={2}>
          <TextField label="Username" value={user.username} disabled fullWidth helperText="Ask an admin to change it" />
          <TextField label="Role" value={user.role} disabled fullWidth />
        </Stack>
        <Stack direction={{ xs: 'column', sm: 'row' }} spacing={2}>
          <TextField label="First name" value={firstName} onChange={(e) => setFirstName(e.target.value)} required fullWidth autoComplete="given-name" />
          <TextField label="Last name" value={lastName} onChange={(e) => setLastName(e.target.value)} required fullWidth autoComplete="family-name" />
        </Stack>
        <TextField label="Email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} required fullWidth autoComplete="email" />
        <Box>
          <Button type="submit" variant="contained" disabled={!changed || !complete || saving}>Save profile</Button>
        </Box>
      </Stack>
    </Box>
  );
}

function PasswordForm() {
  const notify = useNotify();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [error, setError] = useState<unknown>(null);
  const [saving, setSaving] = useState(false);

  const tooShort = next !== '' && next.length < MIN_PASSWORD_LENGTH;
  const mismatch = confirm !== '' && confirm !== next;
  const ready = current !== '' && next.length >= MIN_PASSWORD_LENGTH && confirm === next;

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await api('PUT', '/api/me/password', { currentPassword: current, newPassword: next });
      setCurrent('');
      setNext('');
      setConfirm('');
      setError(null);
      notify('Password changed');
    } catch (err) {
      setError(err);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Box component="form" onSubmit={save} noValidate>
      <Stack spacing={2} sx={{ maxWidth: 420 }}>
        <ErrorAlert error={error} onClose={() => setError(null)} />
        <TextField label="Current password" type="password" value={current} onChange={(e) => setCurrent(e.target.value)}
          required autoComplete="current-password" />
        <TextField label="New password" type="password" value={next} onChange={(e) => setNext(e.target.value)}
          required autoComplete="new-password" error={tooShort}
          helperText={`At least ${MIN_PASSWORD_LENGTH} characters`} />
        <TextField label="Confirm new password" type="password" value={confirm} onChange={(e) => setConfirm(e.target.value)}
          required autoComplete="new-password" error={mismatch} helperText={mismatch ? "The passwords don't match" : ' '} />
        <Box>
          <Button type="submit" variant="contained" disabled={!ready || saving}>Change password</Button>
        </Box>
      </Stack>
    </Box>
  );
}

/** Ends every sign-in of the user, on every device; this one included. */
function SessionsForm() {
  const { session } = useAuth();
  const notify = useNotify();
  const [busy, setBusy] = React.useState(false);
  const run = async () => {
    if (!session) return;
    setBusy(true);
    try {
      const done = await api<{ message: string }>('POST', `/api/users/${session.user.id}/logout-everywhere`);
      notify(done.message);
    } catch (err) {
      notify.error(errorMessage(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Box>
      <Button variant="outlined" onClick={run} disabled={busy}>Log out everywhere</Button>
    </Box>
  );
}

/** The logged-in user's own settings: name and email, password, and appearance. */
export default function AccountSettingsPage() {
  const hasAppearance = useHasAppearance();
  return (
    <Page>
      <Box sx={{ maxWidth: 760, width: '100%', display: 'flex', flexDirection: 'column', gap: 2 }}>
        <PageHeader title="Account settings" />
        <Section title="Profile">
          <ProfileForm />
        </Section>
        <Section title="Password" subtitle="You stay logged in on this device after changing it.">
          <PasswordForm />
        </Section>
        <Section title="Sessions" subtitle="Ends your sign-ins on every browser and handheld, this one included, within a few minutes.">
          <SessionsForm />
        </Section>
        {hasAppearance && (
          <Section title="Appearance" subtitle="Saved in this browser.">
            <Box sx={{ mx: -2, mb: -2 }}><AppearanceControls width="100%" /></Box>
          </Section>
        )}
      </Box>
    </Page>
  );
}
