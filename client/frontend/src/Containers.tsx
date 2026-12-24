/** License plates and nested containers (design.md §16.7): look up an LPN, see what is in it,
 * make new LPNs, put containers on a pallet or take them off. */
import React, { useState } from 'react';
import { Alert, Box, Button, Chip, Stack, TextField } from '@mui/material';
import { api } from './service';
import Page from './components/Page';
import { PrintLabelsDialog } from './LabelParts';
import type { ContainerView as Container } from './api-types';
import { DataTable, EmptyState, ErrorAlert, FormDialog, NumberField, PageHeader, Section, SelectField, StatusChip, WarehouseSelect, humanize, useNotify, type Column } from './ui';

const TYPES = ['PALLET', 'CASE', 'TOTE', 'CARTON'] as const;

/** One line of the container tree: a container, or a lot in it. */
type Line =
  | { key: string; depth: number; container: Container; lot?: undefined }
  | { key: string; depth: number; container?: undefined; lot: Container['lots'][number] };

const lines = (c: Container, depth = 0): Line[] => [
  { key: `c-${c.id}`, depth, container: c },
  ...c.lots.map((lot) => ({ key: `l-${lot.lotId}`, depth: depth + 1, lot })),
  ...(depth === 0 ? c.children.flatMap((child) => lines(child, depth + 1)) : []),
];

const columns: Column<Line>[] = [
  { id: 'what', header: 'LPN / lot', cell: (l) => (
    <Box sx={{ pl: l.depth * 3 }}>
      {l.container ? <strong>{l.container.lpn}</strong> : `Lot ${l.lot.lotId}${l.lot.lotCode ? ` (${l.lot.lotCode})` : ''}: ${l.lot.sku}`}
    </Box>
  ) },
  { id: 'type', header: 'Type', cell: (l) => (l.container ? <Chip size="small" variant="outlined" label={humanize(l.container.containerType)} /> : '') },
  { id: 'status', header: 'Status', cell: (l) => <StatusChip status={l.container ? l.container.status : l.lot.status} /> },
  { id: 'location', header: 'Location', cell: (l) => l.container?.storageName ?? '' },
  { id: 'qty', header: 'Quantity', numeric: true, cell: (l) => (l.container ? l.container.totalQty : l.lot.qty) },
];

function NewDialog({ open, onClose, onDone }: { open: boolean; onClose: () => void; onDone: (c: Container[]) => void }) {
  const [form, setForm] = useState<{ warehouseId: number | null; containerType: string; count: number | null; parentLpn: string }>(
    { warehouseId: null, containerType: 'PALLET', count: 1, parentLpn: '' },
  );
  const save = async () => {
    onDone(await api<Container[]>('POST', '/api/containers', {
      warehouseId: form.warehouseId, containerType: form.containerType, count: form.count, parentLpn: form.parentLpn.trim() || undefined,
    }));
  };
  return (
    <FormDialog open={open} onClose={onClose} maxWidth="xs" title="New LPNs" submitLabel="Create LPNs" onSubmit={save} submitDisabled={!form.warehouseId || !form.count}>
      <WarehouseSelect value={form.warehouseId} onChange={(warehouseId) => setForm({ ...form, warehouseId })} pickFirst required size="medium" />
      <SelectField label="Type" value={form.containerType} onChange={(v) => v && setForm({ ...form, containerType: v })} options={TYPES} size="medium" />
      <NumberField label="How many" value={form.count} onChange={(count) => setForm({ ...form, count })} integer min={1} max={100} required size="medium" />
      {form.containerType !== 'PALLET' && <TextField label="On pallet (LPN, optional)" value={form.parentLpn} onChange={(e) => setForm({ ...form, parentLpn: e.target.value })} />}
    </FormDialog>
  );
}

/** Inventory → Containers. */
export default function ContainersPage() {
  const notify = useNotify();
  const [lpn, setLpn] = useState('');
  const [container, setContainer] = useState<Container | null>(null);
  const [child, setChild] = useState('');
  const [creating, setCreating] = useState(false);
  // LPN labels (design.md §19.4): the containers just made, or the one found
  const [made, setMade] = useState<number[]>([]);
  const [printing, setPrinting] = useState<number[] | null>(null);
  const [error, setError] = useState<unknown>(null);

  const look = async (code = lpn) => {
    setError(null);
    try { setContainer(await api<Container>('GET', `/api/containers/${encodeURIComponent(code.trim())}`)); } catch (e) { setContainer(null); setError(e); }
  };
  const putOn = async () => {
    if (!container) return;
    setError(null);
    try {
      const c = await api<Container>('GET', `/api/containers/${encodeURIComponent(child.trim())}`);
      setContainer(await api<Container>('PUT', `/api/containers/${c.id}/nest`, { parentLpn: container.lpn }));
      notify(`Put ${c.lpn} on ${container.lpn}`);
      setChild('');
    } catch (e) { setError(e); }
  };
  const takeOff = async (c: Container) => {
    setError(null);
    try { await api('PUT', `/api/containers/${c.id}/unnest`); notify(`Took ${c.lpn} off ${container?.lpn}`); look(container?.lpn); } catch (e) { setError(e); }
  };

  return (
    <Page>
      <PageHeader title="Containers" subtitle="Scanning a pallet's LPN to receive, put away, move or hold it covers the cases, totes and cartons on it.">
        <TextField size="small" label="LPN" value={lpn} onChange={(e) => setLpn(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') look(); }} />
        <Button onClick={() => look()} disabled={!lpn.trim()}>Find</Button>
        <Button variant="contained" onClick={() => setCreating(true)}>New LPNs</Button>
        {made.length > 0 && <Button onClick={() => setPrinting(made)}>Print LPN labels ({made.length})</Button>}
        {container && <Button onClick={() => setPrinting([container.id])}>Print label</Button>}
      </PageHeader>
      <ErrorAlert error={error} onClose={() => setError(null)} sx={{ mb: 2 }} />
      {container ? (
        <Section title={`${humanize(container.containerType)} ${container.lpn}`}>
          {container.parentLpn && <Alert severity="info" sx={{ mb: 2 }}>On pallet <Button size="small" onClick={() => { setLpn(container.parentLpn!); look(container.parentLpn!); }}>{container.parentLpn}</Button></Alert>}
          <DataTable label={`Contents of ${container.lpn}`} columns={columns} rows={lines(container)} rowKey={(l) => l.key} empty="Empty." />
          {container.containerType === 'PALLET' && (
            <Stack direction="row" spacing={1} sx={{ mt: 2, alignItems: 'center', flexWrap: 'wrap', rowGap: 1 }}>
              <TextField size="small" label="Put on it (LPN)" value={child} onChange={(e) => setChild(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && child.trim()) putOn(); }} />
              <Button onClick={putOn} disabled={!child.trim()}>Put on</Button>
              {container.children.map((c) => <Button key={c.id} size="small" color="inherit" onClick={() => takeOff(c)}>Take off {c.lpn}</Button>)}
            </Stack>
          )}
        </Section>
      ) : <EmptyState title="Scan or type an LPN to see what is in it." />}
      <NewDialog open={creating} onClose={() => setCreating(false)}
        onDone={(cs) => { notify(`Created ${cs.map((c) => c.lpn).join(', ')}`); setMade(cs.map((c) => c.id)); if (cs.length === 1) { setLpn(cs[0].lpn); setContainer(cs[0]); } }} />
      {printing && <PrintLabelsDialog ids={printing} onClose={() => setPrinting(null)} />}
    </Page>
  );
}
