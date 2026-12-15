import React, { useState } from 'react';
import { Alert, Box, Button, Paper, Stack, TextField, Typography } from '@mui/material';
import { useQueryClient } from '@tanstack/react-query';
import { BaseProps } from './schema';
import type { MeDto } from './api-types';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import { useHasAppearance } from './theme';
import { AppearanceControls } from './AppearanceMenu';
import Page from './components/Page';

/** Matches the server's minimum (MIN_PASSWORD_LENGTH in src/auth/mod.rs). */
export const MIN_PASSWORD_LENGTH = 8;

function Section({ title, description, children }: { title: string; description?: string; children: React.ReactNode }) {
  const id = `account-${title.toLowerCase().replace(/\W+/g, '-')}`;
  return (
    <Paper component="section" aria-labelledby={id} sx={{ p: 2 }}>
      <Typography id={id} variant="h2" sx={{ mb: description ? 0.5 : 2 }}>{title}</Typography>
      {description && <Typography variant="body2" color="text.secondary" sx={{ mb: 2 }}>{description}</Typography>}
      {children}
    </Paper>
  );
}

function ProfileForm({ setNotification }: BaseProps) {
  const { session, setSession } = useAuth();
  const queryClient = useQueryClient();
  const user = session!.user;
  const [firstName, setFirstName] = useState(user.firstName ?? '');
  const [lastName, setLastName] = useState(user.lastName ?? '');
  const [email, setEmail] = useState(user.emailAddress ?? '');
  const [error, setError] = useState('');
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
      setError('');
      setNotification('Profile saved');
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Box component="form" onSubmit={save} noValidate>
      <Stack spacing={2}>
        {error && <Alert severity="error">{error}</Alert>}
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

function PasswordForm({ setNotification }: BaseProps) {
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [error, setError] = useState('');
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
      setError('');
      setNotification('Password changed');
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Box component="form" onSubmit={save} noValidate>
      <Stack spacing={2} sx={{ maxWidth: 420 }}>
        {error && <Alert severity="error">{error}</Alert>}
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

/** The logged-in user's own settings: name and email, password, and appearance. */
export default function AccountSettingsPage({ setNotification }: BaseProps) {
  const hasAppearance = useHasAppearance();
  return (
    <Page>
      <Box sx={{ maxWidth: 760, width: '100%', display: 'flex', flexDirection: 'column', gap: 2 }}>
        <Typography variant="h1">Account settings</Typography>
        <Section title="Profile">
          <ProfileForm setNotification={setNotification} />
        </Section>
        <Section title="Password" description="You stay logged in on this device after changing it.">
          <PasswordForm setNotification={setNotification} />
        </Section>
        {hasAppearance && (
          <Section title="Appearance" description="Saved in this browser.">
            <Box sx={{ mx: -2, mb: -2 }}><AppearanceControls width="100%" /></Box>
          </Section>
        )}
      </Box>
    </Page>
  );
}
