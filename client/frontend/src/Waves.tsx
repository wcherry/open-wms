/** Waves for supervisors (design.md §17.6): plan a wave of orders from a template or rules,
 * preview it, release it to the floor, and watch it by zone and picker. */
import { timeZoneFor } from './locale';
import React, { useState } from 'react';
import { Box, Button, Grid, Stack, TextField, Typography } from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import { SHIP_METHODS } from './orders';
import {
  DataTable, DateField, DateTime, DateTimeField, DetailDialog, ErrorAlert, FormDialog, Loading, NumberField, Progress, Section, SelectField, StatusChip,
  humanize, humanizeTitle, useConfirm, useNotify, type Column,
} from './ui';
import type { ReleasedWave, Wave, WaveDetail, WaveDto, WavePreview, WaveProgress, WaveTemplate, WaveTemplateDto } from './api-types';

export const STRATEGIES = ['DISCRETE', 'BATCH', 'CLUSTER', 'ZONE'] as const;
const OPEN = 'PLANNED,RELEASED,PICKING';

const num = (s: string) => (s.trim() === '' ? null : Number(s));
const strategyOptions = STRATEGIES.map((v) => ({ value: v, label: humanizeTitle(v) }));
const shipOptions = SHIP_METHODS.map((v) => ({ value: v, label: v }));

interface Props { warehouseId: number }

function ProgressTable({ title, rows, none }: { title: string; rows: WaveProgress[]; none: string }) {
  const columns: Column<WaveProgress>[] = [
    { id: 'key', header: title.replace(/^By /, '').replace(/^\w/, (c) => c.toUpperCase()), cell: (r) => r.key ?? none },
    { id: 'progress', header: 'Done', cell: (r) => <Progress done={r.done} short={r.short} total={r.total} of="picks" /> },
    { id: 'left', header: 'Left', numeric: true },
  ];
  return (
    <Section title={title} plain>
      <DataTable label={`Progress ${title.toLowerCase()}`} columns={columns} rows={rows} rowKey={(r) => r.key ?? none} empty="Nothing to pick yet." />
    </Section>
  );
}

function Detail({ id, onClose }: { id: number; onClose: () => void }) {
  const detail = useQuery({ queryKey: ['wave', id], queryFn: () => api<WaveDetail>('GET', `/api/waves/${id}`), refetchInterval: 15_000 });
  const d = detail.data;
  return (
    <DetailDialog open onClose={onClose} maxWidth="md" title={d ? `${d.wave.name} · ${humanize(d.wave.strategy)}` : 'Wave'}
      status={d && <StatusChip status={d.wave.status} kind="wave" />}>
        <ErrorAlert error={detail.error} onRetry={() => detail.refetch()} />
        {detail.isPending && <Loading label="Loading the wave" />}
        {d && (
          <Grid container spacing={2}>
            <Grid size={{ xs: 12, md: 6 }}>
              <Section title="Orders" plain>
                <DataTable label="Orders in the wave" rowKey={(o) => o.orderId} rows={d.orders} empty="No orders."
                  columns={[
                    { id: 'orderNumber', header: 'Order' },
                    { id: 'status', header: 'Status', cell: (o) => <StatusChip status={o.status} kind="order" /> },
                    { id: 'toteScanCode', header: 'Tote', cell: (o) => o.toteScanCode ?? '' },
                    { id: 'picks', header: 'Picks', numeric: true, cell: (o) => `${o.tasksTotal - o.tasksLeft}/${o.tasksTotal}` },
                  ]} />
              </Section>
            </Grid>
            <Grid size={{ xs: 12, md: 6 }}>
              <Stack spacing={2}>
                <ProgressTable title="By zone" rows={d.byZone} none="No zone" />
                <ProgressTable title="By picker" rows={d.byPicker} none="Not taken" />
              </Stack>
            </Grid>
          </Grid>
        )}
    </DetailDialog>
  );
}

/** Plan a wave: from a template, or rules. Preview shows the orders it would take now. */
function Planner({ warehouseId, templates, onDone }: { warehouseId: number; templates: WaveTemplate[]; onDone: (w: WaveDetail) => void }) {
  const [form, setForm] = useState({ templateId: '' as number | '', name: '', strategy: '', cutoffAt: '', maxOrders: '', maxPriority: '', shipMethod: '', shipBy: '' });
  const [preview, setPreview] = useState<WavePreview | null>(null);
  const [error, setError] = useState<unknown>(null);
  const set = (patch: Partial<typeof form>) => { setForm({ ...form, ...patch }); setPreview(null); };

  const dto = (): WaveDto => ({
    templateId: form.templateId === '' ? null : form.templateId,
    name: form.name.trim() || null,
    strategy: form.strategy || null,
    cutoffAt: form.cutoffAt || null,
    rules: form.templateId !== '' ? null : {
      warehouseId,
      maxOrders: num(form.maxOrders),
      maxPriority: num(form.maxPriority),
      shipMethod: form.shipMethod || null,
      shipBy: form.shipBy || null,
    },
  });
  const run = async (create: boolean) => {
    setError(null);
    try {
      if (create) onDone(await api<WaveDetail>('POST', '/api/waves', dto()));
      else setPreview(await api<WavePreview>('POST', '/api/waves/preview', dto()));
    } catch (e) { setError(e); }
  };

  return (
    <Section title="Plan a wave">
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 1 }} />
      <Grid container spacing={1} sx={{ mt: 1 }}>
        <Grid size={{ xs: 12, md: 3 }}>
          <SelectField<number> fullWidth label="Template" value={form.templateId === '' ? null : form.templateId} onChange={(v) => set({ templateId: v ?? '' })}
            none="None: use the rules" options={templates.map((t) => ({ value: t.id, label: t.name }))} />
        </Grid>
        <Grid size={{ xs: 12, md: 3 }}><TextField fullWidth size="small" label="Name" value={form.name} onChange={(e) => set({ name: e.target.value })} /></Grid>
        <Grid size={{ xs: 6, md: 3 }}>
          <SelectField<string> fullWidth label="Strategy" value={form.strategy || null} onChange={(v) => set({ strategy: v ?? '' })}
            none={form.templateId === '' ? 'Discrete' : "The template's"} options={strategyOptions} />
        </Grid>
        <Grid size={{ xs: 6, md: 3 }}>
          <DateTimeField fullWidth label="Cutoff" value={form.cutoffAt || null} onChange={(v) => set({ cutoffAt: v ?? '' })} timeZone={timeZoneFor(warehouseId)} />
        </Grid>
        {form.templateId === '' && (
          <>
            <Grid size={{ xs: 6, md: 3 }}><NumberField fullWidth integer min={1} label="Max orders" value={num(form.maxOrders)} onChange={(v) => set({ maxOrders: v === null ? '' : String(v) })} /></Grid>
            <Grid size={{ xs: 6, md: 3 }}><NumberField fullWidth integer min={1} label="Priority up to" value={num(form.maxPriority)} onChange={(v) => set({ maxPriority: v === null ? '' : String(v) })} /></Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <SelectField<string> fullWidth label="Ship method" value={form.shipMethod || null} onChange={(v) => set({ shipMethod: v ?? '' })} none="Any" options={shipOptions} />
            </Grid>
            <Grid size={{ xs: 6, md: 3 }}>
              <DateField fullWidth label="Ship by" value={form.shipBy || null} onChange={(v) => set({ shipBy: v ?? '' })} />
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
          <DataTable label="Orders in the preview" rowKey={(o) => o.orderId} rows={preview.orders} empty="No orders match these rules."
            columns={[
              { id: 'orderNumber', header: 'Order' },
              { id: 'customerName', header: 'Customer', cell: (o) => o.customerName ?? '' },
              { id: 'priority', header: 'Priority', cell: (o) => `P${o.priority}` },
              { id: 'shipMethod', header: 'Ship method', cell: (o) => o.shipMethod ?? '' },
              { id: 'qty', header: 'Units', numeric: true },
            ]} />
        </Box>
      )}
    </Section>
  );
}

const emptyTemplate = { name: '', strategy: 'DISCRETE', shipMethod: '', shipWithinDays: '', maxPriority: '', maxOrders: '', maxLines: '', cutoffTime: '', clusterSize: '' };
type TemplateForm = typeof emptyTemplate;

function Templates({ warehouseId, templates }: Props & { templates: WaveTemplate[] }) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const notify = useNotify();
  const confirm = useConfirm();
  const [editing, setEditing] = useState<{ id: number | null; form: TemplateForm } | null>(null);
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['wave-templates'] });

  const save = async () => {
    if (!editing) return;
    const f = editing.form;
    const body: WaveTemplateDto = {
      warehouseId, name: f.name.trim(), strategy: f.strategy, shipMethod: f.shipMethod || null, shipWithinDays: num(f.shipWithinDays),
      maxPriority: num(f.maxPriority), maxOrders: num(f.maxOrders), maxLines: num(f.maxLines), cutoffTime: f.cutoffTime || null, clusterSize: num(f.clusterSize),
    };
    await api(editing.id ? 'PUT' : 'POST', editing.id ? `/api/wave-templates/${editing.id}` : '/api/wave-templates', body);
    notify.success(`Saved template ${body.name}`);
    refresh();
  };
  const retire = async (t: WaveTemplate) => {
    const yes = await confirm({
      title: `Retire template ${t.name}?`, confirmLabel: 'Retire template',
      body: 'Waves already planned from it keep their orders; it is no longer offered for new waves.',
    });
    if (!yes) return;
    try {
      await api('DELETE', `/api/wave-templates/${t.id}`);
      notify.success(`Retired template ${t.name}`);
      refresh();
    } catch (e) { notify.error(errorMessage(e)); }
  };
  const str = (v?: number | string | null) => (v === null || v === undefined ? '' : String(v));
  const setField = (patch: Partial<TemplateForm>) => editing && setEditing({ ...editing, form: { ...editing.form, ...patch } });

  const edit = (t: WaveTemplate) => setEditing({ id: t.id, form: { name: t.name, strategy: t.strategy, shipMethod: t.shipMethod ?? '', shipWithinDays: str(t.shipWithinDays), maxPriority: str(t.maxPriority),
    maxOrders: str(t.maxOrders), maxLines: str(t.maxLines), cutoffTime: t.cutoffTime ?? '', clusterSize: str(t.clusterSize) } });
  const columns: Column<WaveTemplate>[] = [
    { id: 'name', header: 'Name', sortable: true },
    { id: 'strategy', header: 'Strategy', cell: (t) => `${humanizeTitle(t.strategy)}${t.strategy === 'CLUSTER' && t.clusterSize ? ` (${t.clusterSize} totes)` : ''}` },
    { id: 'takes', header: 'Takes', cell: (t) => [t.shipMethod, t.shipWithinDays !== null && t.shipWithinDays !== undefined ? `ships within ${t.shipWithinDays}d` : null,
      t.maxPriority ? `P1–${t.maxPriority}` : null, t.maxOrders ? `≤ ${t.maxOrders} orders` : null, t.maxLines ? `≤ ${t.maxLines} lines` : null].filter(Boolean).join(' · ') || 'Everything' },
    { id: 'cutoffTime', header: 'Cutoff', cell: (t) => t.cutoffTime ?? '' },
  ];

  return (
    <Box sx={{ mt: 2 }}>
    <Section title="Templates" actions={can('MANAGE_OPERATIONS') && <Button onClick={() => setEditing({ id: null, form: emptyTemplate })}>New template</Button>}>
      <DataTable label="Wave templates" columns={columns} rows={templates} rowKey={(t) => t.id}
        empty={{ title: 'No templates yet.', children: "A template saves a wave's rules, strategy and cutoff for reuse." }}
        actions={can('MANAGE_OPERATIONS') ? (t) => (
          <>
            <Button size="small" onClick={() => edit(t)}>Edit</Button>
            <Button size="small" color="error" onClick={() => retire(t)}>Retire</Button>
          </>
        ) : undefined} />
      <FormDialog open={!!editing} title={editing?.id ? 'Edit wave template' : 'New wave template'} submitLabel="Save template"
        submitDisabled={!editing?.form.name.trim()} onClose={() => setEditing(null)} onSubmit={save}>
        {editing && (
          <Grid container spacing={1}>
            <Grid size={8}><TextField fullWidth size="small" label="Name" required value={editing.form.name} onChange={(e) => setField({ name: e.target.value })} /></Grid>
            <Grid size={4}>
              <SelectField<string> fullWidth label="Strategy" value={editing.form.strategy} onChange={(v) => v && setField({ strategy: v })} options={strategyOptions} />
            </Grid>
            <Grid size={4}>
              <SelectField<string> fullWidth label="Ship method" value={editing.form.shipMethod || null} onChange={(v) => setField({ shipMethod: v ?? '' })} none="Any" options={shipOptions} />
            </Grid>
            {([['shipWithinDays', 'Ships within days'], ['maxPriority', 'Priority up to'], ['maxOrders', 'Max orders'], ['maxLines', 'Max lines'],
              ['cutoffTime', 'Cutoff (HH:MM)'], ['clusterSize', 'Totes per cluster']] as const).map(([k, l]) => (
              <Grid key={k} size={4}>
                <TextField fullWidth size="small" label={l} value={editing.form[k]} onChange={(e) => setField({ [k]: e.target.value })} />
              </Grid>
            ))}
          </Grid>
        )}
      </FormDialog>
    </Section>
    </Box>
  );
}

export default function Waves({ warehouseId }: Props) {
  const { can } = useAuth();
  const manage = can('MANAGE_OPERATIONS');
  const queryClient = useQueryClient();
  const notify = useNotify();
  const confirm = useConfirm();
  const [status, setStatus] = useState(OPEN);
  const [open, setOpen] = useState<number | null>(null);

  const params = new URLSearchParams({ warehouseId: String(warehouseId) });
  if (status) params.set('status', status);
  const waves = useQuery({ queryKey: ['waves', params.toString()], queryFn: () => api<Wave[]>('GET', `/api/waves?${params}`), refetchInterval: 15_000 });
  const templates = useQuery({ queryKey: ['wave-templates', warehouseId], queryFn: () => api<WaveTemplate[]>('GET', `/api/wave-templates?warehouseId=${warehouseId}`) });
  const refresh = () => { queryClient.invalidateQueries({ queryKey: ['waves'] }); queryClient.invalidateQueries({ queryKey: ['pick-tasks'] }); queryClient.invalidateQueries({ queryKey: ['tasks'] }); };

  const release = async (w: Wave) => {
    try {
      const r = await api<ReleasedWave>('PUT', `/api/waves/${w.id}/release`);
      const short = r.shortages.reduce((n, s) => n + s.qty, 0);
      notify.success(`Released ${w.name}: ${r.wave.wave.tasksTotal} picks${short ? `; ${short} units couldn't be allocated` : ''}`);
      refresh();
    } catch (e) { notify.error(errorMessage(e)); }
  };
  const cancel = async (w: Wave) => {
    const yes = await confirm({
      title: `Cancel wave ${w.name}?`, confirmLabel: 'Cancel wave', cancelLabel: 'Keep wave',
      body: w.status === 'PLANNED'
        ? 'Its orders go back to waiting for a wave.'
        : `Its ${w.tasksLeft} open picks are cancelled and its orders stop where they are. This can't be undone.`,
    });
    if (!yes) return;
    try {
      await api('PUT', `/api/waves/${w.id}/cancel`);
      notify.success(`Cancelled ${w.name}`);
      refresh();
    } catch (e) { notify.error(errorMessage(e)); }
  };

  const waveColumns: Column<Wave>[] = [
    { id: 'name', header: 'Wave', sortable: true },
    { id: 'strategy', header: 'Strategy', cell: (w) => humanizeTitle(w.strategy) },
    { id: 'status', header: 'Status', cell: (w) => <StatusChip status={w.status} kind="wave" /> },
    { id: 'orders', header: 'Orders', numeric: true, sortable: true },
    { id: 'cutoffAt', header: 'Cutoff', sortable: true, sortValue: (w) => w.cutoffAt ?? null, cell: (w) => <DateTime value={w.cutoffAt} warehouseId={w.warehouseId} /> },
    { id: 'progress', header: 'Progress', cell: (w) => (w.status === 'PLANNED' ? '' : <Progress done={w.tasksDone} short={w.tasksShort} total={w.tasksTotal} of="picks" />) },
  ];

  return (
    <>
      {manage && (
        <Planner warehouseId={warehouseId} templates={templates.data ?? []}
          onDone={(w) => { notify.success(`Planned ${w.wave.name}: ${w.wave.orders} orders`); refresh(); }} />
      )}
      <Box sx={{ mt: manage ? 2 : 0 }}>
      <Section title="Waves" actions={
        <SelectField<string> label="Show" value={status || null} onChange={(v) => setStatus(v ?? '')} none="All"
          options={[{ value: OPEN, label: 'Open' }, { value: 'DONE', label: 'Done' }, { value: 'CANCELLED', label: 'Cancelled' }]} />
      }>
        <DataTable<Wave>
          label="Waves"
          columns={waveColumns}
          rows={waves.data}
          rowKey={(w) => w.id}
          loading={waves.isPending}
          error={waves.error}
          onRetry={() => waves.refetch()}
          empty={{ title: status === OPEN ? 'No waves are open.' : 'No waves match this filter.', children: status === OPEN && manage ? 'Plan one from the orders waiting, above.' : undefined }}
          onRowClick={(w) => setOpen(w.id)}
          rowLabel={(w) => `wave ${w.name}`}
          actions={manage ? (w) => (
            <>
              {w.status === 'PLANNED' && <Button size="small" variant="contained" onClick={() => release(w)}>Release</Button>}
              {['PLANNED', 'RELEASED', 'PICKING'].includes(w.status) && <Button size="small" color="error" onClick={() => cancel(w)}>Cancel</Button>}
            </>
          ) : undefined}
        />
      </Section>
      </Box>
      <Templates warehouseId={warehouseId} templates={templates.data ?? []} />
      {open !== null && <Detail id={open} onClose={() => setOpen(null)} />}
    </>
  );
}
