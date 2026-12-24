/** Pick tasks for supervisors (design.md §17.3): who is picking what, reassign, reprioritise. */
import React, { useState } from 'react';
import { Link, MenuItem, Stack, TextField, Typography } from '@mui/material';
import { Link as RouterLink } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from './service';
import { useAuth } from './auth';
import type { FloorWorker, PickTask } from './api-types';
import { DataTable, ErrorAlert, Section, SelectField, StatusChip, humanizeTitle, useNotify, type Column } from './ui';

export const TASK_STATUSES = ['OPEN', 'ASSIGNED', 'IN_PROGRESS', 'DONE', 'SHORT', 'CANCELLED'] as const;
const LIVE = 'OPEN,ASSIGNED,IN_PROGRESS';


export default function PickTasks({ warehouseId }: { warehouseId: number }) {
  const notify = useNotify();
  const { can } = useAuth();
  const manage = can('MANAGE_OPERATIONS');
  const queryClient = useQueryClient();
  const [status, setStatus] = useState(LIVE);
  const [assignee, setAssignee] = useState(0);
  const [error, setError] = useState<unknown>(null);

  const params = new URLSearchParams({ warehouseId: String(warehouseId) });
  if (status) params.set('status', status);
  if (assignee) params.set('assignedTo', String(assignee));
  const tasks = useQuery({ queryKey: ['pick-tasks', params.toString()], queryFn: () => api<PickTask[]>('GET', `/api/tasks/picks?${params}`), refetchInterval: 15_000 });
  const pickers = useQuery({ queryKey: ['task-workers', warehouseId], queryFn: () => api<FloorWorker[]>('GET', `/api/tasks/workers?warehouseId=${warehouseId}`) });

  const change = async (task: PickTask, path: 'assign' | 'priority', body: object, done: string) => {
    try {
      await api('PUT', `/api/tasks/${task.id}/${path}`, body);
      notify(done);
      queryClient.invalidateQueries({ queryKey: ['pick-tasks'] });
      queryClient.invalidateQueries({ queryKey: ['task-workers'] });
      queryClient.invalidateQueries({ queryKey: ['tasks'] });
    } catch (e) {
      setError(e);
    }
  };

  const live = (t: PickTask) => LIVE.split(',').includes(t.status);

  const columns: Column<PickTask>[] = [
    { id: 'id', header: 'Task', numeric: true },
    { id: 'load', header: 'Load', cell: (t) => t.loadReference || t.loadId },
    { id: 'orderNumber', header: 'Order', cell: (t) => t.orderNumber ?? '—' },
    { id: 'sku', header: 'Item', cell: (t) => <>{t.sku}{t.itemName && <Typography component="span" variant="caption" color="text.secondary"> {t.itemName}</Typography>}</> },
    { id: 'qty', header: 'Qty', numeric: true, cell: (t) => t.qtyDisplay ?? t.qty },
    { id: 'from', header: 'From', cell: (t) => <>{t.storageName ?? (t.palletScanCode ? `pallet ${t.palletScanCode}` : '—')}{t.lotScanCode && <Typography component="span" variant="caption" color="text.secondary"> lot {t.lotScanCode}</Typography>}</> },
    { id: 'status', header: 'Status', cell: (t) => (
      <>
        <StatusChip status={t.status} kind="task" />
        {t.status === 'SHORT' && <Typography variant="caption" sx={{ display: 'block' }}>{t.shortQty} short: {t.shortReason}</Typography>}
      </>
    ) },
    { id: 'picker', header: 'Picker', cell: (t) => (manage && live(t) ? (
      <TextField select size="small" variant="standard" value={t.assignedTo ?? 0} aria-label={`Picker for task ${t.id}`}
        onChange={(e) => {
          const userId = Number(e.target.value) || null;
          const name = pickers.data?.find((p) => p.id === userId)?.name;
          change(t, 'assign', { userId }, userId ? `Task ${t.id} given to ${name}` : `Task ${t.id} back in the queue`);
        }}>
        <MenuItem value={0}>Queue</MenuItem>
        {(pickers.data ?? []).map((p) => <MenuItem key={p.id} value={p.id}>{p.name}</MenuItem>)}
      </TextField>
    ) : (t.assignedToName ?? '—')) },
    { id: 'priority', header: 'Priority', cell: (t) => (manage && live(t) ? (
      <TextField select size="small" variant="standard" value={t.priority} slotProps={{ select: { SelectDisplayProps: { 'aria-label': `Priority of task ${t.id}` } as React.HTMLAttributes<HTMLDivElement> } }}
        onChange={(e) => change(t, 'priority', { priority: Number(e.target.value) }, `Task ${t.id} is priority ${e.target.value}`)}>
        {[1, 2, 3, 4, 5].map((p) => <MenuItem key={p} value={p}>{p}</MenuItem>)}
      </TextField>
    ) : t.priority) },
  ];

  return (
    <Section title="Pick tasks" subtitle={<>In walk order; pickers get them from "Get next task" on the handheld. All floor work is on the <Link component={RouterLink} to="/tasks">Tasks board</Link>.</>}>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <SelectField<string> label="Status" value={status || null} onChange={(v) => setStatus(v ?? '')} none="All"
          options={[{ value: LIVE, label: 'To do' }, ...TASK_STATUSES.map((s) => ({ value: s, label: humanizeTitle(s) }))]} />
        <SelectField<number> label="Picker" value={assignee || null} onChange={(v) => setAssignee(v ?? 0)} none="Anyone" minWidth={180}
          options={(pickers.data ?? []).map((p) => ({ value: p.id, label: `${p.name} (${p.queued + (p.currentTaskId ? 1 : 0)})` }))} />
      </Stack>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      <DataTable<PickTask>
        label="Pick tasks"
        columns={columns}
        rows={tasks.data}
        rowKey={(t) => t.id}
        loading={tasks.isPending}
        error={tasks.error}
        onRetry={() => tasks.refetch()}
        empty={status === LIVE ? 'Nothing to pick: every task is done.' : 'No pick tasks match these filters.'}
        maxHeight="65vh"
      />
    </Section>
  );
}
