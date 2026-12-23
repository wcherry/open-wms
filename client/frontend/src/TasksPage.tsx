/** Operations → Tasks (design.md §21.1): every piece of floor work on one board. Supervisors see
 * what is waiting, who has what and what is late; they reassign (drag a card onto a worker),
 * reprioritise, hold and release, one task or many. */
import React, { useEffect, useMemo, useState } from 'react';
import {
  Alert, Box, Button, Checkbox, Chip, FormControl, IconButton, InputLabel, MenuItem, Paper, Select, Stack, Table, TableBody, TableCell,
  TableHead, TableRow, TextField, ToggleButton, ToggleButtonGroup, Tooltip, Typography,
} from '@mui/material';
import { Pause, PlayArrow } from '@mui/icons-material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage, fetchAll } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { FloorWorker, Task } from './api-types';
import type { BaseProps, Warehouse } from './schema';

export const TASK_KINDS = ['PICK', 'REPLENISH', 'MOVE', 'RECEIVE', 'PUTAWAY', 'COUNT', 'YARD_MOVE'] as const;
const COLUMNS = ['OPEN', 'ASSIGNED', 'IN_PROGRESS'] as const;
const label = (s: string) => s.replace(/_/g, ' ').toLowerCase();
const kindLabel = (k: string) => (k === 'PUTAWAY' ? 'put away' : k === 'YARD_MOVE' ? 'yard move' : k.toLowerCase());
/** Moves, replenishments and counts can be cancelled here; the rest follow their cause. */
export const cancellable = (t: Task) => ['MOVE', 'REPLENISH', 'COUNT', 'YARD_MOVE'].includes(t.kind);

/** "12 min", "3 h 5 min" or "2 d" since `iso`. */
export function age(iso?: string | null, now = Date.now()): string {
  if (!iso) return '';
  const minutes = Math.max(0, Math.round((now - new Date(iso).getTime()) / 60_000));
  if (minutes < 60) return `${minutes} min`;
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${minutes % 60} min` : ''}`;
  return `${Math.floor(minutes / (24 * 60))} d`;
}

const due = (t: Task) => (t.dueAt ? new Date(t.dueAt).toLocaleString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }) : '');

type Change = { path: string; body?: object; done: string };

function TaskCard({ task, workers, manage, onChange }: { task: Task; workers: FloorWorker[]; manage: boolean; onChange: (t: Task, c: Change) => void }) {
  return (
    <Paper variant="outlined" draggable={manage} aria-label={`Task ${task.id}: ${task.title}`}
      onDragStart={(e) => { e.dataTransfer.setData('text/task', String(task.id)); e.dataTransfer.effectAllowed = 'move'; }}
      sx={{ p: 1.25, mb: 1, cursor: manage ? 'grab' : 'default', opacity: task.held ? 0.6 : 1, borderColor: task.late ? 'error.main' : undefined }}>
      <Stack direction="row" spacing={0.75} sx={{ alignItems: 'center', mb: 0.5, flexWrap: 'wrap', rowGap: 0.5 }}>
        <Chip size="small" label={kindLabel(task.kind)} />
        <Typography variant="caption" color="text.secondary">#{task.id}</Typography>
        {task.late && <Chip size="small" color="error" label="late" />}
        {task.held && <Chip size="small" color="warning" label="held" />}
        <Box sx={{ flex: 1 }} />
        <Typography variant="caption" color="text.secondary">P{task.priority}</Typography>
      </Stack>
      <Typography variant="body2" sx={{ fontWeight: 600 }}>{task.title}</Typography>
      <Typography variant="caption" color="text.secondary" component="div">
        {[task.fromLocation && `from ${task.fromLocation}`, task.toLocation && `to ${task.toLocation}`, task.orderNumber && `order ${task.orderNumber}`,
          task.waveName && `wave ${task.waveName}`].filter(Boolean).join(' · ')}
      </Typography>
      <Typography variant="caption" color="text.secondary" component="div">
        {task.assignedToName ?? 'In the queue'}{task.dueAt ? ` · due ${due(task)}` : ''} · {age(task.createdAt)} old
      </Typography>
      {manage && (
        <Stack direction="row" spacing={1} sx={{ mt: 0.75, alignItems: 'center' }}>
          <TextField select size="small" variant="standard" value={task.assignedTo ?? 0} slotProps={{ select: { SelectDisplayProps: { 'aria-label': `Worker for task ${task.id}` } as React.HTMLAttributes<HTMLDivElement> } }} sx={{ flex: 1 }}
            onChange={(e) => {
              const userId = Number(e.target.value) || null;
              const name = workers.find((w) => w.id === userId)?.name;
              onChange(task, { path: 'assign', body: { userId }, done: userId ? `Task ${task.id} given to ${name}` : `Task ${task.id} back in the queue` });
            }}>
            <MenuItem value={0}>Queue</MenuItem>
            {workers.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </TextField>
          <TextField select size="small" variant="standard" value={task.priority} slotProps={{ select: { SelectDisplayProps: { 'aria-label': `Priority of task ${task.id}` } as React.HTMLAttributes<HTMLDivElement> } }}
            onChange={(e) => onChange(task, { path: 'priority', body: { priority: Number(e.target.value) }, done: `Task ${task.id} is priority ${e.target.value}` })}>
            {[1, 2, 3, 4, 5].map((p) => <MenuItem key={p} value={p}>P{p}</MenuItem>)}
          </TextField>
          <Tooltip title={task.held ? 'Release' : 'Hold'}>
            <span>
              <IconButton size="small" aria-label={task.held ? `Release task ${task.id}` : `Hold task ${task.id}`} disabled={!task.held && task.status === 'IN_PROGRESS'}
                onClick={() => onChange(task, { path: task.held ? 'release' : 'hold', done: `Task ${task.id} ${task.held ? 'released' : 'held'}` })}>
                {task.held ? <PlayArrow fontSize="small" /> : <Pause fontSize="small" />}
              </IconButton>
            </span>
          </Tooltip>
        </Stack>
      )}
    </Paper>
  );
}

function WorkersPanel({ workers, manage, onDropTask }: { workers: FloorWorker[]; manage: boolean; onDropTask: (taskId: number, w: FloorWorker | null) => void }) {
  const [over, setOver] = useState<number | null>(null);
  const drop = (w: FloorWorker | null) => ({
    onDragOver: (e: React.DragEvent) => { if (manage) { e.preventDefault(); setOver(w?.id ?? 0); } },
    onDragLeave: () => setOver(null),
    onDrop: (e: React.DragEvent) => { e.preventDefault(); setOver(null); const id = Number(e.dataTransfer.getData('text/task')); if (id) onDropTask(id, w); },
  });
  return (
    <Paper sx={{ p: 2, minWidth: 240 }} aria-label="Workers">
      <Typography variant="subtitle2" sx={{ mb: 1 }}>Workers</Typography>
      {manage && (
        <Box {...drop(null)} sx={{ p: 1, mb: 1, border: 1, borderStyle: 'dashed', borderRadius: 1, borderColor: over === 0 ? 'primary.main' : 'divider' }}>
          <Typography variant="caption" color="text.secondary">Drop a task here to put it back in the queue</Typography>
        </Box>
      )}
      {workers.length === 0 && <Typography variant="body2" color="text.secondary">No one does floor work yet.</Typography>}
      {workers.map((w) => (
        <Box key={w.id} {...drop(w)} aria-label={`Worker ${w.name}`}
          sx={{ p: 1, mb: 0.5, borderRadius: 1, border: 1, borderColor: over === w.id ? 'primary.main' : 'transparent', bgcolor: over === w.id ? 'action.hover' : undefined }}>
          <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
            <Box sx={{ width: 8, height: 8, borderRadius: '50%', bgcolor: w.clockedIn ? 'success.main' : 'text.disabled' }} role="img" aria-label={w.clockedIn ? 'Clocked in' : 'Not clocked in'} />
            <Typography variant="body2" sx={{ fontWeight: 600, flex: 1 }}>{w.name}</Typography>
            {w.queued > 0 && <Chip size="small" label={`${w.queued} queued`} />}
          </Stack>
          <Typography variant="caption" color="text.secondary" component="div" sx={{ pl: 2 }}>
            {w.currentTaskId ? `${w.currentTitle} · ${age(w.currentSince)}` : w.clockedIn ? 'Free' : 'Off the clock'}
          </Typography>
        </Box>
      ))}
    </Paper>
  );
}

/** Operations → Tasks. */
export default function TasksPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const manage = can('MANAGE_OPERATIONS');
  const queryClient = useQueryClient();
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [warehouseId, setWarehouseId] = useState(0);
  const [view, setView] = useState<'board' | 'list'>('board');
  const [kinds, setKinds] = useState<string[]>([]);
  const [dueFilter, setDueFilter] = useState('');
  const [zone, setZone] = useState('');
  const [selected, setSelected] = useState<number[]>([]);
  const [bulkUser, setBulkUser] = useState(0);
  const [error, setError] = useState('');

  useEffect(() => {
    fetchAll('/api/warehouses').then((ws: Warehouse[]) => { setWarehouses(ws); if (ws.length) setWarehouseId((id) => id || ws[0].id); }).catch((e) => setError(errorMessage(e)));
  }, []);

  const params = new URLSearchParams({ warehouseId: String(warehouseId) });
  if (kinds.length) params.set('kind', kinds.join(','));
  if (dueFilter) params.set('due', dueFilter);
  if (zone.trim()) params.set('zone', zone.trim());
  const tasks = useQuery({
    queryKey: ['tasks', params.toString()], enabled: warehouseId > 0, refetchInterval: 15_000,
    queryFn: () => api<Task[]>('GET', `/api/tasks?${params}`),
  });
  const workers = useQuery({
    queryKey: ['task-workers', warehouseId], enabled: warehouseId > 0, refetchInterval: 15_000,
    queryFn: () => api<FloorWorker[]>('GET', `/api/tasks/workers?warehouseId=${warehouseId}`),
  });
  const all = tasks.data ?? [];
  const people = workers.data ?? [];
  const late = all.filter((t) => t.late).length;
  const byStatus = useMemo(() => Object.fromEntries(COLUMNS.map((c) => [c, all.filter((t) => t.status === c)])), [all]);

  const refresh = () => {
    queryClient.invalidateQueries({ queryKey: ['tasks'] });
    queryClient.invalidateQueries({ queryKey: ['task-workers'] });
    queryClient.invalidateQueries({ queryKey: ['pick-tasks'] });
  };
  const change = async (t: Task, c: Change) => {
    setError('');
    try { await api('PUT', `/api/tasks/${t.id}/${c.path}`, c.body); setNotification(c.done); refresh(); } catch (e) { setError(errorMessage(e)); }
  };
  const dropped = (taskId: number, w: FloorWorker | null) => {
    const task = all.find((t) => t.id === taskId);
    if (!task || (task.assignedTo ?? null) === (w?.id ?? null)) return;
    change(task, { path: 'assign', body: { userId: w?.id ?? null }, done: w ? `Task ${taskId} given to ${w.name}` : `Task ${taskId} back in the queue` });
  };
  const bulk = async (action: string, extra: object, done: string) => {
    setError('');
    try {
      await api('PUT', '/api/tasks/bulk', { ids: selected, action, ...extra });
      setNotification(done);
      setSelected([]);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const cancel = async (t: Task) => change(t, { path: 'cancel', done: `Cancelled task ${t.id}` });
  const toggle = (id: number) => setSelected((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]));

  return (
    <Page>
      <PanelBar title="Tasks">
        <FormControl size="small" sx={{ minWidth: 180 }}>
          <InputLabel id="tasks-warehouse">Warehouse</InputLabel>
          <Select labelId="tasks-warehouse" label="Warehouse" value={warehouseId || ''} onChange={(e) => { setWarehouseId(Number(e.target.value)); setSelected([]); }}>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
        <ToggleButtonGroup exclusive size="small" value={view} onChange={(_, v) => v && setView(v)} aria-label="View">
          <ToggleButton value="board">Board</ToggleButton>
          <ToggleButton value="list">List</ToggleButton>
        </ToggleButtonGroup>
      </PanelBar>
      <Stack direction="row" spacing={1} sx={{ mb: 2, flexWrap: 'wrap', rowGap: 1, alignItems: 'center' }}>
        {TASK_KINDS.map((k) => (
          <Chip key={k} label={kindLabel(k)} color={kinds.includes(k) ? 'primary' : 'default'} variant={kinds.includes(k) ? 'filled' : 'outlined'}
            onClick={() => setKinds((ks) => (ks.includes(k) ? ks.filter((x) => x !== k) : [...ks, k]))} aria-pressed={kinds.includes(k)} />
        ))}
        <TextField select size="small" label="Due" value={dueFilter} onChange={(e) => setDueFilter(e.target.value)} sx={{ minWidth: 130 }}>
          <MenuItem value="">Any time</MenuItem>
          <MenuItem value="LATE">Late</MenuItem>
          <MenuItem value="TODAY">Due today</MenuItem>
        </TextField>
        <TextField size="small" label="Zone" value={zone} onChange={(e) => setZone(e.target.value)} sx={{ width: 140 }} />
        <Typography variant="body2" color="text.secondary">
          {all.length} to do{late ? `, ${late} late` : ''}. Workers get them from "Get next task" on the handheld.
        </Typography>
      </Stack>
      {(error || tasks.error) && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error || errorMessage(tasks.error)}</Alert>}
      <Stack direction={{ xs: 'column', md: 'row' }} spacing={2} sx={{ alignItems: 'flex-start' }}>
        <Box sx={{ flex: 1, minWidth: 0, width: '100%' }}>
          {view === 'board' ? (
            <Stack direction={{ xs: 'column', sm: 'row' }} spacing={2}>
              {COLUMNS.map((c) => (
                <Paper key={c} sx={{ p: 1.5, flex: 1, minWidth: 0, bgcolor: 'background.default' }} aria-label={`${label(c)} tasks`}>
                  <Typography variant="subtitle2" sx={{ mb: 1, textTransform: 'capitalize' }}>{label(c)} ({byStatus[c].length})</Typography>
                  {byStatus[c].length === 0 && <Typography variant="body2" color="text.secondary">None.</Typography>}
                  {byStatus[c].map((t) => <TaskCard key={t.id} task={t} workers={people} manage={manage} onChange={change} />)}
                </Paper>
              ))}
            </Stack>
          ) : (
            <Paper sx={{ p: 2 }}>
              {manage && (
                <Stack direction="row" spacing={1} sx={{ mb: 1, alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }} aria-label="Bulk actions">
                  <Typography variant="body2" sx={{ mr: 1 }}>{selected.length} selected</Typography>
                  <TextField select size="small" label="Give to" value={bulkUser} onChange={(e) => setBulkUser(Number(e.target.value))} sx={{ minWidth: 160 }}>
                    <MenuItem value={0}>The queue</MenuItem>
                    {people.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
                  </TextField>
                  <Button size="small" disabled={!selected.length}
                    onClick={() => bulk('ASSIGN', { userId: bulkUser || null }, `${selected.length} tasks ${bulkUser ? `given to ${people.find((w) => w.id === bulkUser)?.name}` : 'back in the queue'}`)}>Assign</Button>
                  {[1, 3].map((p) => (
                    <Button key={p} size="small" disabled={!selected.length} onClick={() => bulk('PRIORITY', { priority: p }, `${selected.length} tasks are priority ${p}`)}>Priority {p}</Button>
                  ))}
                  <Button size="small" disabled={!selected.length} onClick={() => bulk('HOLD', {}, `${selected.length} tasks held`)}>Hold</Button>
                  <Button size="small" disabled={!selected.length} onClick={() => bulk('RELEASE', {}, `${selected.length} tasks released`)}>Release</Button>
                </Stack>
              )}
              <Box sx={{ overflowX: 'auto' }}>
                <Table size="small">
                  <TableHead>
                    <TableRow>
                      {manage && (
                        <TableCell padding="checkbox">
                          <Checkbox size="small" slotProps={{ input: { 'aria-label': 'Select all' } }} checked={all.length > 0 && selected.length === all.length}
                            indeterminate={selected.length > 0 && selected.length < all.length}
                            onChange={(e) => setSelected(e.target.checked ? all.map((t) => t.id) : [])} />
                        </TableCell>
                      )}
                      <TableCell>Task</TableCell><TableCell>Kind</TableCell><TableCell>What</TableCell><TableCell>Zone</TableCell><TableCell>Status</TableCell>
                      <TableCell>Who</TableCell><TableCell>Priority</TableCell><TableCell>Due</TableCell><TableCell>Age</TableCell><TableCell />
                    </TableRow>
                  </TableHead>
                  <TableBody>
                    {all.length === 0 && <TableRow><TableCell colSpan={11}>Nothing to do.</TableCell></TableRow>}
                    {all.map((t) => (
                      <TableRow key={t.id} selected={selected.includes(t.id)}>
                        {manage && <TableCell padding="checkbox"><Checkbox size="small" slotProps={{ input: { 'aria-label': `Select task ${t.id}` } }} checked={selected.includes(t.id)} onChange={() => toggle(t.id)} /></TableCell>}
                        <TableCell>{t.id}</TableCell>
                        <TableCell>{kindLabel(t.kind)}</TableCell>
                        <TableCell>{t.title}</TableCell>
                        <TableCell>{t.zone ?? '–'}</TableCell>
                        <TableCell>
                          {label(t.status)}
                          {t.held && <Chip size="small" color="warning" label="held" sx={{ ml: 0.5 }} />}
                        </TableCell>
                        <TableCell>{t.assignedToName ?? 'Queue'}</TableCell>
                        <TableCell>{t.priority}</TableCell>
                        <TableCell sx={{ color: t.late ? 'error.main' : undefined }}>{due(t) || '–'}</TableCell>
                        <TableCell>{age(t.createdAt)}</TableCell>
                        <TableCell>{manage && cancellable(t) && <Button size="small" onClick={() => cancel(t)}>Cancel</Button>}</TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </Box>
            </Paper>
          )}
        </Box>
        <WorkersPanel workers={people} manage={manage} onDropTask={dropped} />
      </Stack>
    </Page>
  );
}
