/**
 * The yard (design.md §19.3): every trailer on site, where it is, whether it is loaded and how
 * long it has waited, on a list and on the floor map; Move makes a yard move for the jockey.
 * The Dwell tab reports dwell and detention by carrier and month.
 */
import React, { useState } from 'react';
import { Alert, Box, Button, Chip, Stack, Tab, Tabs, TextField, Typography } from '@mui/material';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { WarehouseLayout } from './api-types';
import { api, errorMessage } from './service';
import { localeSettings } from './locale';
import { addDays, localToday } from './zonedTime';
import Page from './components/Page';
import FloorMap from './FloorMap';
import type { DwellRow, Yard, YardTrailer } from './api-types';
import {
  DataTable, DateField, DateTime, ErrorAlert, FormDialog, PageHeader, Section, SelectField, StatusChip, WarehouseSelect, humanize, useNotify, type Column,
} from './ui';

/** "3 h 05 min" */
export function hoursMinutes(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return h > 0 ? `${h} h ${String(m).padStart(2, '0')} min` : `${m} min`;
}


/** Choose where a trailer goes: a free dock or spot, and how urgent. */
export function MoveDialog({ yard, trailer, onClose, onDone }: { yard: Yard, trailer: YardTrailer, onClose: () => void, onDone: (message: string) => void }) {
  const [to, setTo] = useState<string | null>(null);
  const [priority, setPriority] = useState<number | null>(3);
  const docks = yard.docks.filter((d) => d.trailerId == null);
  const spots = yard.spots.filter((s) => s.trailerId == null);
  const save = async () => {
    const [kind, id] = (to ?? '').split(':');
    const r = await api<{ id: number, message: string }>('POST', '/api/yard/moves', {
      trailerId: trailer.id, priority, toDockId: kind === 'dock' ? Number(id) : null, toSpotId: kind === 'spot' ? Number(id) : null,
    });
    onDone(r.message);
  };
  return (
    <FormDialog open onClose={onClose} maxWidth="xs" title={`Move trailer ${trailer.trailerNumber}`} submitLabel="Make the move" onSubmit={save}
      submitDisabled={!to} closeOnSuccess={false}>
      <Typography variant="body2" color="text.secondary">Now at {trailer.location}. The move goes to the jockey&apos;s handheld.</Typography>
      <SelectField label="To" value={to} onChange={setTo} fullWidth size="medium" options={[
        ...docks.map((d) => ({ value: `dock:${d.id}`, label: `Dock ${d.name} (${d.direction.toLowerCase()})` })),
        ...spots.map((s) => ({ value: `spot:${s.id}`, label: `Spot ${s.name} (${s.spotType.toLowerCase()})` })),
      ]} />
      <SelectField label="Priority" value={priority} onChange={setPriority} fullWidth size="medium"
        options={[1, 2, 3, 4, 5].map((p) => ({ value: p, label: `${p}${p === 1 ? ' (most urgent)' : ''}` }))} />
      {docks.length + spots.length === 0 && <Alert severity="info">No dock or spot is free.</Alert>}
    </FormDialog>
  );
}

/** Correct a trailer's state, seal or note. */
function TrailerDialog({ trailer, onClose, onDone }: { trailer: YardTrailer, onClose: () => void, onDone: (message: string) => void }) {
  const [state, setState] = useState<string | null>(trailer.state);
  const [seal, setSeal] = useState(trailer.sealNumber ?? '');
  const [note, setNote] = useState(trailer.note ?? '');
  const save = async () => {
    await api('PUT', `/api/yard/trailers/${trailer.id}`, { state, sealNumber: seal.trim() || null, note });
    onDone(`Saved trailer ${trailer.trailerNumber}`);
  };
  return (
    <FormDialog open onClose={onClose} maxWidth="xs" title={`Trailer ${trailer.trailerNumber}`} submitLabel="Save trailer" onSubmit={save} closeOnSuccess={false}>
      <SelectField label="State" value={state} onChange={setState} options={['EMPTY', 'PARTIAL', 'LOADED']} fullWidth size="medium" />
      <TextField label="Seal number" value={seal} onChange={(e) => setSeal(e.target.value)} />
      <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} multiline />
    </FormDialog>
  );
}

/** Dwell and detention by carrier and month. */
export function DwellReport({ warehouseId }: { warehouseId: number }) {
  const [today] = useState(() => localToday(localeSettings().timeZone));
  const [from, setFrom] = useState<string | null>(() => addDays(today, -89));
  const [to, setTo] = useState<string | null>(today);
  const query = `/api/reports/yard-dwell?warehouseId=${warehouseId}&from=${from ?? ''}&to=${to ?? ''}`;
  const rows = useQuery({ queryKey: ['yard-dwell', query], queryFn: () => api<DwellRow[]>('GET', query), enabled: warehouseId > 0 && !!from && !!to });
  return (
    <Box>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <DateField label="From" value={from} onChange={setFrom} max={to ?? undefined} />
        <DateField label="To" value={to} onChange={setTo} min={from ?? undefined} />
      </Stack>
      <DataTable label="Dwell and detention" rows={rows.data} rowKey={(r) => `${r.carrierName}-${r.month}`} csvHref={`${query}&format=csv`}
        loading={rows.isPending && warehouseId > 0} error={rows.error} onRetry={() => rows.refetch()} empty="No trailers arrived in these dates."
        rowTone={(r) => (r.detentionHours > 0 ? 'danger' : undefined)}
        columns={[
          { id: 'carrierName', header: 'Carrier', sortable: true },
          { id: 'month', header: 'Month', sortable: true },
          { id: 'trailers', header: 'Trailers', numeric: true },
          { id: 'onSite', header: 'On site', numeric: true },
          { id: 'avgDwellHours', header: 'Average dwell', unit: 'h', numeric: true, sortable: true },
          { id: 'maxDwellHours', header: 'Longest', unit: 'h', numeric: true },
          { id: 'detained', header: 'Detained', numeric: true },
          { id: 'detentionHours', header: 'Detention', unit: 'h', numeric: true, sortable: true },
        ]} />
    </Box>
  );
}

export default function YardPage() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [tab, setTab] = useState<'trailers' | 'dwell'>('trailers');
  const [moving, setMoving] = useState<YardTrailer | null>(null);
  const [editing, setEditing] = useState<YardTrailer | null>(null);
  const warehouse = warehouseId ?? 0;
  const yard = useQuery({ queryKey: ['yard', warehouse], queryFn: () => api<Yard>('GET', `/api/yard?warehouseId=${warehouse}`), enabled: warehouse > 0, refetchInterval: 30_000 });
  const layout = useQuery({ queryKey: ['layout', warehouse], queryFn: () => api<WarehouseLayout>('GET', `/api/warehouses/${warehouse}/layout`), enabled: warehouse > 0 });
  const cancel = useMutation({
    mutationFn: (taskId: number) => api('PUT', `/api/tasks/${taskId}/cancel`),
    onSuccess: () => { notify('Cancelled the yard move'); queryClient.invalidateQueries({ queryKey: ['yard'] }); },
    onError: (e) => notify.error(errorMessage(e)),
  });
  const done = (message: string) => {
    notify(message);
    setMoving(null);
    setEditing(null);
    queryClient.invalidateQueries({ queryKey: ['yard'] });
  };
  const trailers = yard.data?.trailers ?? [];
  const columns: Column<YardTrailer>[] = [
    { id: 'trailerNumber', header: 'Trailer', sortable: true, cell: (t) => <>{t.trailerNumber}{t.departedVisitId ? <Chip size="small" variant="outlined" label="Being collected" sx={{ ml: 1 }} /> : null}</> },
    { id: 'carrierName', header: 'Carrier', sortable: true },
    { id: 'state', header: 'State', cell: (t) => <StatusChip status={t.state} kind="trailer" /> },
    { id: 'location', header: 'Where', sortable: true },
    { id: 'loads', header: 'Loads', cell: (t) => t.loads.map((l) => <StatusChip key={l.id} status={l.status} kind="load" sx={{ mr: 0.5 }} label={`${l.referenceNumber || `#${l.id}`} · ${humanize(l.status)}`} />) },
    { id: 'arrivedAt', header: 'Arrived', cell: (t) => <DateTime value={t.arrivedAt} warehouseId={t.warehouseId} /> },
    { id: 'dwellMinutes', header: 'Waiting', sortable: true, cell: (t) => hoursMinutes(t.dwellMinutes) },
    { id: 'detentionMinutes', header: 'Detention', sortable: true, cell: (t) => (t.detentionMinutes > 0 ? hoursMinutes(t.detentionMinutes) : `${t.freeHours} h free`) },
    { id: 'move', header: 'Move', cell: (t) => (t.moveTaskId
      ? <>To {t.moveTo} <Button size="small" onClick={() => cancel.mutate(t.moveTaskId!)}>Cancel</Button></>
      : <Button size="small" onClick={() => setMoving(t)}>Move</Button>) },
  ];

  return (
    <Page>
      <PageHeader title="Yard">
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst />
      </PageHeader>
      <Tabs value={tab} onChange={(_, v) => setTab(v)} sx={{ mb: 2 }}>
        <Tab value="trailers" label={`Trailers (${trailers.length})`} />
        <Tab value="dwell" label="Dwell and detention" />
      </Tabs>
      <ErrorAlert error={yard.error} onRetry={() => yard.refetch()} sx={{ mb: 2 }} />
      {tab === 'trailers' && (
        <Stack spacing={2}>
          <Section>
            <DataTable label="Trailers on site" columns={columns} rows={yard.data?.trailers} rowKey={(t) => t.id} loading={yard.isPending && warehouse > 0}
              rowTone={(t) => (t.detentionMinutes > 0 ? 'danger' : undefined)}
              empty={{ title: 'No trailers on site.', children: 'Trailers come in at the gate.' }}
              actions={(t) => <Button size="small" onClick={() => setEditing(t)}>Edit</Button>} />
          </Section>
          <Section title="Map" subtitle="Trailers are grey when empty, orange when partly loaded and green when loaded; a red outline is past its free time. Place yard spots on the Warehouses page.">
            {layout.data && yard.data && (
              <FloorMap layout={layout.data} yard={yard.data} onSelectTrailer={(id) => { const t = trailers.find((x) => x.id === id); if (t && !t.moveTaskId) setMoving(t); }} />
            )}
          </Section>
        </Stack>
      )}
      {tab === 'dwell' && <Section><DwellReport warehouseId={warehouse} /></Section>}
      {moving && yard.data && <MoveDialog yard={yard.data} trailer={moving} onClose={() => setMoving(null)} onDone={done} />}
      {editing && <TrailerDialog trailer={editing} onClose={() => setEditing(null)} onDone={done} />}
    </Page>
  );
}
