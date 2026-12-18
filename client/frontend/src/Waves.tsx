/** Waves for supervisors (design.md §17.6): plan a wave of orders from a template or rules,
 * preview it, release it to the floor, and watch it by zone and picker. */
import React, { useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, Grid, LinearProgress, MenuItem, Paper, Stack, Table, TableBody,
  TableCell, TableHead, TableRow, TextField, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import { SHIP_METHODS } from './orders';
import type { ReleasedWave, Wave, WaveDetail, WaveDto, WavePreview, WaveProgress, WaveTemplate, WaveTemplateDto } from './api-types';

export const STRATEGIES = ['DISCRETE', 'BATCH', 'CLUSTER', 'ZONE'] as const;
const OPEN = 'PLANNED,RELEASED,PICKING';

const statusColor = (s: string) =>
  s === 'PICKING' ? 'primary' : s === 'RELEASED' ? 'info' : s === 'DONE' ? 'success' : s === 'CANCELLED' ? 'default' : 'warning';
const num = (s: string) => (s.trim() === '' ? null : Number(s));
const when = (s?: string | null) => (s ? new Date(s).toLocaleString([], { dateStyle: 'short', timeStyle: 'short' }) : '');

interface Props { warehouseId: number; setNotification: (m: string) => void }

/** A wave's progress: tasks done of total. */
function Progress({ done, short, total }: { done: number; short: number; total: number }) {
  const pct = total ? Math.round(((done + short) * 100) / total) : 0;
  return (
    <Box sx={{ minWidth: 120 }}>
      <LinearProgress variant="determinate" value={pct} />
      <Typography variant="caption">{done}/{total}{short ? ` · ${short} short` : ''}</Typography>
    </Box>
  );
}

function ProgressTable({ title, rows, none }: { title: string; rows: WaveProgress[]; none: string }) {
  return (
    <Box>
      <Typography variant="subtitle2">{title}</Typography>
      <Table size="small">
        <TableBody>
          {rows.map((r) => (
            <TableRow key={r.key ?? ''}>
              <TableCell>{r.key ?? none}</TableCell>
              <TableCell><Progress done={r.done} short={r.short} total={r.total} /></TableCell>
              <TableCell>{r.left} left</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Box>
  );
}

function Detail({ id, onClose }: { id: number; onClose: () => void }) {
  const detail = useQuery({ queryKey: ['wave', id], queryFn: () => api<WaveDetail>('GET', `/api/waves/${id}`), refetchInterval: 15_000 });
  const d = detail.data;
  return (
    <Dialog open onClose={onClose} maxWidth="md" fullWidth>
      <DialogTitle>{d ? `${d.wave.name} · ${d.wave.strategy.toLowerCase()}` : 'Wave'}</DialogTitle>
      <DialogContent>
        {detail.error && <Alert severity="error">{errorMessage(detail.error)}</Alert>}
        {d && (
          <Grid container spacing={2}>
            <Grid size={{ xs: 12, md: 6 }}>
              <Typography variant="subtitle2">Orders</Typography>
              <Table size="small">
                <TableBody>
                  {d.orders.map((o) => (
                    <TableRow key={o.orderId}>
                      <TableCell>{o.orderNumber}</TableCell>
                      <TableCell>{o.status.toLowerCase()}</TableCell>
                      <TableCell>{o.toteScanCode ? `tote ${o.toteScanCode}` : ''}</TableCell>
                      <TableCell>{o.tasksTotal - o.tasksLeft}/{o.tasksTotal}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </Grid>
            <Grid size={{ xs: 12, md: 6 }}>
              <Stack spacing={2}>
                <ProgressTable title="By zone" rows={d.byZone} none="No zone" />
                <ProgressTable title="By picker" rows={d.byPicker} none="Not taken" />
              </Stack>
            </Grid>
          </Grid>
        )}
      </DialogContent>
      <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
    </Dialog>
  );
}

/** Plan a wave: from a template, or rules. Preview shows the orders it would take now. */
function Planner({ warehouseId, templates, onDone }: { warehouseId: number; templates: WaveTemplate[]; onDone: (w: WaveDetail) => void }) {
  const [form, setForm] = useState({ templateId: '' as number | '', name: '', strategy: '', cutoffAt: '', maxOrders: '', maxPriority: '', shipMethod: '', shipBy: '' });
  const [preview, setPreview] = useState<WavePreview | null>(null);
  const [error, setError] = useState('');
  const set = (patch: Partial<typeof form>) => { setForm({ ...form, ...patch }); setPreview(null); };

  const dto = (): WaveDto => ({
    templateId: form.templateId === '' ? null : form.templateId,
    name: form.name.trim() || null,
    strategy: form.strategy || null,
    cutoffAt: form.cutoffAt ? new Date(form.cutoffAt).toISOString() : null,
    rules: form.templateId !== '' ? null : {
      warehouseId,
      maxOrders: num(form.maxOrders),
      maxPriority: num(form.maxPriority),
      shipMethod: form.shipMethod || null,
      shipBy: form.shipBy || null,
    },
  });
  const run = async (create: boolean) => {
    setError('');
    try {
      if (create) onDone(await api<WaveDetail>('POST', '/api/waves', dto()));
      else setPreview(await api<WavePreview>('POST', '/api/waves/preview', dto()));
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Paper sx={{ p: 2, mb: 2 }}>
      <Typography variant="h6">Plan a wave</Typography>
      {error && <Alert severity="error" sx={{ my: 1 }}>{error}</Alert>}
      <Grid container spacing={1} sx={{ mt: 1 }}>
        <Grid size={{ xs: 12, md: 3 }}>
          <TextField select fullWidth size="small" label="Template" value={form.templateId} onChange={(e) => set({ templateId: e.target.value === '' ? '' : Number(e.target.value) })}>
            <MenuItem value="">None: use the rules</MenuItem>
            {templates.map((t) => <MenuItem key={t.id} value={t.id}>{t.name}</MenuItem>)}
          </TextField>
        </Grid>
        <Grid size={{ xs: 12, md: 3 }}><TextField fullWidth size="small" label="Name" value={form.name} onChange={(e) => set({ name: e.target.value })} /></Grid>
        <Grid size={{ xs: 6, md: 3 }}>
          <TextField select fullWidth size="small" label="Strategy" value={form.strategy} onChange={(e) => set({ strategy: e.target.value })}>
            <MenuItem value="">{form.templateId === '' ? 'Discrete' : "The template's"}</MenuItem>
            {STRATEGIES.map((s) => <MenuItem key={s} value={s}>{s.toLowerCase()}</MenuItem>)}
          </TextField>
        </Grid>
        <Grid size={{ xs: 6, md: 3 }}>
          <TextField fullWidth size="small" type="datetime-local" label="Cutoff" slotProps={{ inputLabel: { shrink: true } }} value={form.cutoffAt} onChange={(e) => set({ cutoffAt: e.target.value })} />
        </Grid>
        {form.templateId === '' && (
          <>
            <Grid size={{ xs: 6, md: 3 }}><TextField fullWidth size="small" label="Max orders" value={form.maxOrders} onChange={(e) => set({ maxOrders: e.target.value })} /></Grid>
            <Grid size={{ xs: 6, md: 3 }}><TextField fullWidth size="small" label="Priority up to" value={form.maxPriority} onChange={(e) => set({ maxPriority: e.target.value })} /></Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <TextField select fullWidth size="small" label="Ship method" value={form.shipMethod} onChange={(e) => set({ shipMethod: e.target.value })}>
                <MenuItem value="">Any</MenuItem>
                {SHIP_METHODS.map((m) => <MenuItem key={m} value={m}>{m}</MenuItem>)}
              </TextField>
            </Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <TextField fullWidth size="small" type="date" label="Ship by" slotProps={{ inputLabel: { shrink: true } }} value={form.shipBy} onChange={(e) => set({ shipBy: e.target.value })} />
            </Grid>
          </>
        )}
      </Grid>
      <Stack direction="row" spacing={1} sx={{ mt: 1 }}>
        <Button onClick={() => run(false)} disabled={!warehouseId}>Preview</Button>
        <Button variant="contained" onClick={() => run(true)} disabled={!preview || preview.orders.length === 0}>Plan wave</Button>
      </Stack>
      {preview && (
        <Box sx={{ mt: 1 }} data-testid="wave-preview">
          <Typography>{preview.orders.length} orders · {preview.lines} lines · {preview.qty} units · about {preview.estimatedTasks} picks</Typography>
          <Table size="small">
            <TableBody>
              {preview.orders.map((o) => (
                <TableRow key={o.orderId}>
                  <TableCell>{o.orderNumber}</TableCell><TableCell>{o.customerName ?? ''}</TableCell><TableCell>P{o.priority}</TableCell>
                  <TableCell>{o.shipMethod ?? ''}</TableCell><TableCell>{o.qty} units</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Box>
      )}
    </Paper>
  );
}

const emptyTemplate = { name: '', strategy: 'DISCRETE', shipMethod: '', shipWithinDays: '', maxPriority: '', maxOrders: '', maxLines: '', cutoffTime: '', clusterSize: '' };
type TemplateForm = typeof emptyTemplate;

function Templates({ warehouseId, templates, setNotification }: Props & { templates: WaveTemplate[] }) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState<{ id: number | null; form: TemplateForm } | null>(null);
  const [error, setError] = useState('');
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['wave-templates'] });

  const save = async () => {
    if (!editing) return;
    const f = editing.form;
    const body: WaveTemplateDto = {
      warehouseId, name: f.name.trim(), strategy: f.strategy, shipMethod: f.shipMethod || null, shipWithinDays: num(f.shipWithinDays),
      maxPriority: num(f.maxPriority), maxOrders: num(f.maxOrders), maxLines: num(f.maxLines), cutoffTime: f.cutoffTime || null, clusterSize: num(f.clusterSize),
    };
    try {
      await api(editing.id ? 'PUT' : 'POST', editing.id ? `/api/wave-templates/${editing.id}` : '/api/wave-templates', body);
      setNotification(`Saved template ${body.name}`);
      setEditing(null);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const retire = async (t: WaveTemplate) => {
    try {
      await api('DELETE', `/api/wave-templates/${t.id}`);
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };
  const str = (v?: number | string | null) => (v === null || v === undefined ? '' : String(v));

  return (
    <Paper sx={{ p: 2, mt: 2 }}>
      <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
        <Typography variant="h6" sx={{ flexGrow: 1 }}>Templates</Typography>
        {can('MANAGE_OPERATIONS') && <Button onClick={() => { setError(''); setEditing({ id: null, form: emptyTemplate }); }}>New template</Button>}
      </Stack>
      {error && !editing && <Alert severity="error">{error}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>Name</TableCell><TableCell>Strategy</TableCell><TableCell>Takes</TableCell><TableCell>Cutoff</TableCell><TableCell /></TableRow>
        </TableHead>
        <TableBody>
          {templates.map((t) => (
            <TableRow key={t.id}>
              <TableCell>{t.name}</TableCell>
              <TableCell>{t.strategy.toLowerCase()}{t.strategy === 'CLUSTER' && t.clusterSize ? ` (${t.clusterSize} totes)` : ''}</TableCell>
              <TableCell>
                {[t.shipMethod, t.shipWithinDays !== null && t.shipWithinDays !== undefined ? `ships within ${t.shipWithinDays}d` : null,
                  t.maxPriority ? `P1–${t.maxPriority}` : null, t.maxOrders ? `≤ ${t.maxOrders} orders` : null, t.maxLines ? `≤ ${t.maxLines} lines` : null]
                  .filter(Boolean).join(' · ') || 'Everything'}
              </TableCell>
              <TableCell>{t.cutoffTime ?? ''}</TableCell>
              <TableCell>
                {can('MANAGE_OPERATIONS') && (
                  <>
                    <Button size="small" onClick={() => {
                      setError('');
                      setEditing({ id: t.id, form: { name: t.name, strategy: t.strategy, shipMethod: t.shipMethod ?? '', shipWithinDays: str(t.shipWithinDays), maxPriority: str(t.maxPriority),
                        maxOrders: str(t.maxOrders), maxLines: str(t.maxLines), cutoffTime: t.cutoffTime ?? '', clusterSize: str(t.clusterSize) } });
                    }}>Edit</Button>
                    <Button size="small" color="error" onClick={() => retire(t)}>Retire</Button>
                  </>
                )}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {editing && (
        <Dialog open onClose={() => setEditing(null)}>
          <DialogTitle>{editing.id ? 'Edit wave template' : 'New wave template'}</DialogTitle>
          <DialogContent>
            {error && <Alert severity="error" sx={{ mb: 1 }}>{error}</Alert>}
            <Grid container spacing={1} sx={{ mt: 1 }}>
              <Grid size={8}><TextField fullWidth size="small" label="Name" value={editing.form.name} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, name: e.target.value } })} /></Grid>
              <Grid size={4}>
                <TextField select fullWidth size="small" label="Strategy" value={editing.form.strategy} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, strategy: e.target.value } })}>
                  {STRATEGIES.map((s) => <MenuItem key={s} value={s}>{s.toLowerCase()}</MenuItem>)}
                </TextField>
              </Grid>
              <Grid size={4}>
                <TextField select fullWidth size="small" label="Ship method" value={editing.form.shipMethod} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, shipMethod: e.target.value } })}>
                  <MenuItem value="">Any</MenuItem>
                  {SHIP_METHODS.map((m) => <MenuItem key={m} value={m}>{m}</MenuItem>)}
                </TextField>
              </Grid>
              {([['shipWithinDays', 'Ships within days'], ['maxPriority', 'Priority up to'], ['maxOrders', 'Max orders'], ['maxLines', 'Max lines'],
                ['cutoffTime', 'Cutoff (HH:MM)'], ['clusterSize', 'Totes per cluster']] as const).map(([k, l]) => (
                <Grid key={k} size={4}>
                  <TextField fullWidth size="small" label={l} value={editing.form[k]} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, [k]: e.target.value } })} />
                </Grid>
              ))}
            </Grid>
          </DialogContent>
          <DialogActions>
            <Button onClick={() => setEditing(null)}>Cancel</Button>
            <Button variant="contained" disabled={!editing.form.name.trim()} onClick={save}>Save</Button>
          </DialogActions>
        </Dialog>
      )}
    </Paper>
  );
}

export default function Waves({ warehouseId, setNotification }: Props) {
  const { can } = useAuth();
  const manage = can('MANAGE_OPERATIONS');
  const queryClient = useQueryClient();
  const [status, setStatus] = useState(OPEN);
  const [open, setOpen] = useState<number | null>(null);
  const [error, setError] = useState('');

  const params = new URLSearchParams({ warehouseId: String(warehouseId) });
  if (status) params.set('status', status);
  const waves = useQuery({ queryKey: ['waves', params.toString()], queryFn: () => api<Wave[]>('GET', `/api/waves?${params}`), refetchInterval: 15_000 });
  const templates = useQuery({ queryKey: ['wave-templates', warehouseId], queryFn: () => api<WaveTemplate[]>('GET', `/api/wave-templates?warehouseId=${warehouseId}`) });
  const refresh = () => { queryClient.invalidateQueries({ queryKey: ['waves'] }); queryClient.invalidateQueries({ queryKey: ['pick-tasks'] }); queryClient.invalidateQueries({ queryKey: ['tasks'] }); };

  const act = async (w: Wave, action: 'release' | 'cancel') => {
    setError('');
    try {
      if (action === 'release') {
        const r = await api<ReleasedWave>('PUT', `/api/waves/${w.id}/release`);
        const short = r.shortages.reduce((n, s) => n + s.qty, 0);
        setNotification(`Released ${w.name}: ${r.wave.wave.tasksTotal} picks${short ? `; ${short} units couldn't be allocated` : ''}`);
      } else {
        await api('PUT', `/api/waves/${w.id}/cancel`);
        setNotification(`Cancelled ${w.name}`);
      }
      refresh();
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <>
      {manage && (
        <Planner warehouseId={warehouseId} templates={templates.data ?? []}
          onDone={(w) => { setNotification(`Planned ${w.wave.name}: ${w.wave.orders} orders`); refresh(); }} />
      )}
      <Paper sx={{ p: 2 }}>
        <Stack direction="row" spacing={1} sx={{ alignItems: 'center', mb: 1 }}>
          <Typography variant="h6" sx={{ flexGrow: 1 }}>Waves</Typography>
          <TextField select size="small" label="Show" sx={{ minWidth: 160 }} value={status} onChange={(e) => setStatus(e.target.value)}>
            <MenuItem value={OPEN}>Open</MenuItem>
            <MenuItem value="DONE">Done</MenuItem>
            <MenuItem value="CANCELLED">Cancelled</MenuItem>
            <MenuItem value="">All</MenuItem>
          </TextField>
        </Stack>
        {(error || waves.error) && <Alert severity="error" onClose={() => setError('')}>{error || errorMessage(waves.error)}</Alert>}
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell>Wave</TableCell><TableCell>Strategy</TableCell><TableCell>Status</TableCell><TableCell>Orders</TableCell>
              <TableCell>Cutoff</TableCell><TableCell>Progress</TableCell><TableCell />
            </TableRow>
          </TableHead>
          <TableBody>
            {(waves.data ?? []).map((w) => (
              <TableRow key={w.id} hover>
                <TableCell><Button size="small" onClick={() => setOpen(w.id)}>{w.name}</Button></TableCell>
                <TableCell>{w.strategy.toLowerCase()}</TableCell>
                <TableCell><Chip size="small" color={statusColor(w.status)} label={w.status.toLowerCase()} /></TableCell>
                <TableCell>{w.orders}</TableCell>
                <TableCell>{when(w.cutoffAt)}</TableCell>
                <TableCell>{w.status === 'PLANNED' ? '' : <Progress done={w.tasksDone} short={w.tasksShort} total={w.tasksTotal} />}</TableCell>
                <TableCell>
                  {manage && w.status === 'PLANNED' && <Button size="small" variant="contained" onClick={() => act(w, 'release')}>Release</Button>}
                  {manage && ['PLANNED', 'RELEASED', 'PICKING'].includes(w.status) && <Button size="small" color="error" onClick={() => act(w, 'cancel')}>Cancel</Button>}
                </TableCell>
              </TableRow>
            ))}
            {waves.data?.length === 0 && <TableRow><TableCell colSpan={7}>No waves</TableCell></TableRow>}
          </TableBody>
        </Table>
      </Paper>
      <Templates warehouseId={warehouseId} templates={templates.data ?? []} setNotification={setNotification} />
      {open !== null && <Detail id={open} onClose={() => setOpen(null)} />}
    </>
  );
}
