/** Users and their roles (design.md §15.2). Needs MANAGE_USERS. */
import React from 'react';
import { Alert, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell, TableHead, TableRow, Tooltip, Typography } from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { BaseProps } from './schema';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import type { RoleInfo, User } from './api-types';

export default function UsersPage({ setNotification }: BaseProps) {
  const queryClient = useQueryClient();
  const { session } = useAuth();
  const users = useQuery({ queryKey: ['users'], queryFn: () => api<User[]>('GET', '/api/users') });
  const roles = useQuery({ queryKey: ['roles'], queryFn: () => api<RoleInfo[]>('GET', '/api/roles') });
  const change = useMutation({
    mutationFn: ({ id, role }: { id: number; role: string }) => api<{ message: string }>('PUT', `/api/users/${id}/role`, { role }),
    onSuccess: (r) => { setNotification(r.message); queryClient.invalidateQueries({ queryKey: ['users'] }); },
    onError: (e) => setNotification(errorMessage(e)),
  });
  const describe = (role: string) => roles.data?.find((r) => r.role === role)?.description ?? '';

  return (
    <Stack spacing={2} sx={{ m: 3, width: '100%', maxWidth: 1000 }}>
      <Typography variant="h4">Users & roles</Typography>
      {users.isError && <Alert severity="error">{errorMessage(users.error)}</Alert>}
      <Paper>
        <Table size="small">
          <TableHead><TableRow><TableCell>User</TableCell><TableCell>Name</TableCell><TableCell>Email</TableCell><TableCell>Role</TableCell></TableRow></TableHead>
          <TableBody>
            {(users.data ?? []).map((u) => (
              <TableRow key={u.id}>
                <TableCell>{u.username}</TableCell>
                <TableCell>{u.firstName} {u.lastName}</TableCell>
                <TableCell>{u.emailAddress}</TableCell>
                <TableCell>
                  <Tooltip title={describe(u.role)} placement="left">
                    <Select
                      size="small"
                      value={u.role}
                      disabled={u.id === session?.user.id || change.isPending}
                      onChange={(e) => change.mutate({ id: u.id, role: e.target.value })}
                      inputProps={{ 'aria-label': `Role of ${u.username}` }}
                    >
                      {(roles.data ?? []).map((r) => <MenuItem key={r.role} value={r.role}>{r.role}</MenuItem>)}
                    </Select>
                  </Tooltip>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Paper>
    </Stack>
  );
}
