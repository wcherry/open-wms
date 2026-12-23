/** Pick tasks for supervisors (design.md §17.3): who is picking what, reassign, reprioritise. */
import React, { useState } from 'react';
import { Alert, Chip, Link, MenuItem, Paper, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, Typography } from '@mui/material';
import { Link as RouterLink } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import type { FloorWorker, PickTask } from './api-types';

export const TASK_STATUSES = ['OPEN', 'ASSIGNED', 'IN_PROGRESS', 'DONE', 'SHORT', 'CANCELLED'] as const;
const LIVE = 'OPEN,ASSIGNED,IN_PROGRESS';

const label = (s: string) => s.replace(/_/g, ' ').toLowerCase();
const color = (s: string) =>
  s === 'IN_PROGRESS' ? 'primary' : s === 'ASSIGNED' ? 'info' : s === 'DONE' ? 'success' : s === 'SHORT' ? 'warning' : 'default';

export default function PickTasks({ warehouseId, setNotification }: { warehouseId: number; setNotification: (m: string) => void }) {
  const { can } = useAuth();
  const manage = can('MANAGE_OPERATIONS');
  const queryClient = useQueryClient();
  const [status, setStatus] = useState(LIVE);
  const [assignee, setAssignee] = useState(0);
  const [error, setError] = useState('');

  const params = new URLSearchParams({ warehouseId: String(warehouseId) });
  if (status) params.set('status', status);
  if (assignee) params.set('assignedTo', String(assignee));
  const tasks = useQuery({ queryKey: ['pick-tasks', params.toString()], queryFn: () => api<PickTask[]>('GET', `/api/tasks/picks?${params}`), refetchInterval: 15_000 });
  const pickers = useQuery({ queryKey: ['task-workers', warehouseId], queryFn: () => api<FloorWorker[]>('GET', `/api/tasks/workers?warehouseId=${warehouseId}`) });

  const change = async (task: PickTask, path: 'assign' | 'priority', body: object, done: string) => {
    try {
      await api('PUT', `/api/tasks/${task.id}/${path}`, body);
      setNotification(done);
      queryClient.invalidateQueries({ queryKey: ['pick-tasks'] });
      queryClient.invalidateQueries({ queryKey: ['task-workers'] });
      queryClient.invalidateQueries({ queryKey: ['tasks'] });
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const live = (t: PickTask) => LIVE.split(',').includes(t.status);

  return (
    <Paper sx={{ p: 2 }}>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <TextField select size="small" label="Status" sx={{ minWidth: 160 }} value={status} onChange={(e) => setStatus(e.target.value)}>
          <MenuItem value={LIVE}>To do</MenuItem>
          {TASK_STATUSES.map((s) => <MenuItem key={s} value={s}>{label(s)}</MenuItem>)}
          <MenuItem value="">All</MenuItem>
        </TextField>
        <TextField select size="small" label="Picker" sx={{ minWidth: 180 }} value={assignee} onChange={(e) => setAssignee(Number(e.target.value))}>
          <MenuItem value={0}>Anyone</MenuItem>
          {(pickers.data ?? []).map((p) => <MenuItem key={p.id} value={p.id}>{p.name} ({p.queued + (p.currentTaskId ? 1 : 0)})</MenuItem>)}
        </TextField>
        <Typography variant="body2" color="text.secondary">In walk order; pickers get them from "Get next task" on the handheld. All floor work is on the <Link component={RouterLink} to="/tasks">Tasks board</Link>.</Typography>
      </Stack>
      {(error || tasks.error) && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error || errorMessage(tasks.error)}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>Task</TableCell><TableCell>Load</TableCell><TableCell>Order</TableCell><TableCell>Item</TableCell><TableCell>Qty</TableCell>
            <TableCell>From</TableCell><TableCell>Status</TableCell><TableCell>Picker</TableCell><TableCell>Priority</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {tasks.data?.length === 0 && <TableRow><TableCell colSpan={9}>No pick tasks.</TableCell></TableRow>}
          {(tasks.data ?? []).map((t) => (
            <TableRow key={t.id}>
              <TableCell>{t.id}</TableCell>
              <TableCell>{t.loadReference || t.loadId}</TableCell>
              <TableCell>{t.orderNumber ?? '–'}</TableCell>
              <TableCell>{t.sku}{t.itemName && <Typography component="span" variant="caption" color="text.secondary"> {t.itemName}</Typography>}</TableCell>
              <TableCell>{t.qtyDisplay ?? t.qty}</TableCell>
              <TableCell>{t.storageName ?? (t.palletScanCode ? `pallet ${t.palletScanCode}` : '–')}{t.lotScanCode && <Typography component="span" variant="caption" color="text.secondary"> lot {t.lotScanCode}</Typography>}</TableCell>
              <TableCell>
                <Chip size="small" color={color(t.status)} label={label(t.status)} />
                {t.status === 'SHORT' && <Typography variant="caption" sx={{ display: "block" }}>{t.shortQty} short: {t.shortReason}</Typography>}
              </TableCell>
              <TableCell>
                {manage && live(t) ? (
                  <TextField select size="small" variant="standard" value={t.assignedTo ?? 0} aria-label={`Picker for task ${t.id}`}
                    onChange={(e) => {
                      const userId = Number(e.target.value) || null;
                      const name = pickers.data?.find((p) => p.id === userId)?.name;
                      change(t, 'assign', { userId }, userId ? `Task ${t.id} given to ${name}` : `Task ${t.id} back in the queue`);
                    }}>
                    <MenuItem value={0}>Queue</MenuItem>
                    {(pickers.data ?? []).map((p) => <MenuItem key={p.id} value={p.id}>{p.name}</MenuItem>)}
                  </TextField>
                ) : (t.assignedToName ?? '–')}
              </TableCell>
              <TableCell>
                {manage && live(t) ? (
                  <TextField select size="small" variant="standard" value={t.priority} slotProps={{ select: { SelectDisplayProps: { 'aria-label': `Priority of task ${t.id}` } as React.HTMLAttributes<HTMLDivElement> } }}
                    onChange={(e) => change(t, 'priority', { priority: Number(e.target.value) }, `Task ${t.id} is priority ${e.target.value}`)}>
                    {[1, 2, 3, 4, 5].map((p) => <MenuItem key={p} value={p}>{p}</MenuItem>)}
                  </TextField>
                ) : t.priority}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Paper>
  );
}
