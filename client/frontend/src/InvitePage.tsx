/** /invite/:token: a carrier user sets their password from the invitation link (design.md §19.1). */
import React, { useState } from 'react';
import { Alert, Box, Button, Paper, TextField, Typography } from '@mui/material';
import { Link, useParams, useSearchParams } from 'react-router';
import { api, errorMessage } from './service';
import { MIN_PASSWORD_LENGTH } from './auth';
import type { Accepted } from './api-types';

export default function InvitePage() {
  const { token = '' } = useParams();
  // A new organization's first admin: the link names their tenant (design.md §24.6).
  const [params] = useSearchParams();
  const tenant = params.get('tenant') ?? '';
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [error, setError] = useState('');
  const [done, setDone] = useState<Accepted | null>(null);
  const tooShort = password.length < MIN_PASSWORD_LENGTH;
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    try { setDone(await api<Accepted>('POST', '/api/invitations/accept', { token, password }, tenant ? { 'X-Tenant': tenant } : {})); } catch (err) { setError(errorMessage(err)); }
  };
  return (
    <Box sx={{ display: 'flex', justifyContent: 'center', p: 4 }}>
      <Paper sx={{ p: 4, width: 420 }}>
        <Typography variant="h5" sx={{ mb: 2 }}>Set your password</Typography>
        {done ? (
          <>
            <Alert severity="success" sx={{ mb: 2 }}>Your password is set. Sign in as {done.username}{tenant ? ` with organization ${tenant}` : ''}.</Alert>
            <Button variant="contained" component={Link} to="/login">Sign in</Button>
          </>
        ) : (
          <form onSubmit={submit}>
            {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
            <TextField label="Password" type="password" fullWidth sx={{ mb: 2 }} value={password} onChange={(e) => setPassword(e.target.value)}
              helperText={`At least ${MIN_PASSWORD_LENGTH} characters`} />
            <TextField label="Password again" type="password" fullWidth sx={{ mb: 2 }} value={again} onChange={(e) => setAgain(e.target.value)}
              error={again !== '' && again !== password} helperText={again !== '' && again !== password ? "The passwords don't match" : ' '} />
            <Button type="submit" variant="contained" disabled={tooShort || again !== password}>Set password</Button>
          </form>
        )}
      </Paper>
    </Box>
  );
}
