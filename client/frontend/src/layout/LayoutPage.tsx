/**
 * A warehouse's layout (design.md §25): the published plan with how full each object is, and for
 * MANAGE_SETTINGS the draft editor. Edit the draft, check it, see what it does to the locations,
 * and publish it as the next version. Older versions are rolled back to through a new draft.
 */
import React from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle, Divider, List, ListItemButton,
  ListItemText, MenuItem, Paper, Stack, TextField, ToggleButton, ToggleButtonGroup, Tooltip, Typography,
} from '@mui/material';
import { Check, CloudUpload, Download, Edit, Publish, Redo, Save, Undo, Upload, DeleteOutlined, ContentCopy } from '@mui/icons-material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link as RouterLink, useParams } from 'react-router';
import type { LayoutCheck, LayoutDetail, Overlay, LayoutExport, LayoutTemplate, LayoutVersion, PublishResult, Route, Wave } from '../api-types';
import { OPEN_WAVES, RoutePanel, RoutePicker } from './route';
import type { BaseProps, Dock, WarehouseLayout } from '../schema';
import { api, errorMessage } from '../service';
import { useAuth } from '../auth';
import { formatDateTime } from '../locale';
import Page from '../components/Page';
import PanelBar from '../components/PanelBar';
import PlanCanvas from './PlanCanvas';
import type { PickedSlot } from './View3D';

// three.js is large: it loads only when the 3D tab opens.
const View3D = React.lazy(() => import('./View3D'));
import PropertiesPanel from './PropertiesPanel';
import { useHistory } from './history';
import { OverlayKind, OverlayLegend, OverlayLocations, OverlayPicker, OverlaySummary, shadesOf } from './overlays';
import {
  BUILT_IN, fromServer, KINDS, newKey, place, PlanObject, rotate, ShapeTemplate, slotCount, toServer,
} from './shapes';
import { fromDisplay, snap, snapStep, toDisplay, unitLabel, Units } from './units';

type Plan = { units: Units; floorWidth: number; floorDepth: number; clearHeight: number; note: string; objects: PlanObject[] };

const planOf = (d: LayoutDetail): Plan => ({
  units: (d.version.units === 'M' ? 'M' : 'FT'),
  floorWidth: d.version.floorWidth,
  floorDepth: d.version.floorDepth,
  clearHeight: d.version.clearHeight,
  note: d.version.note ?? '',
  objects: d.objects.map(fromServer),
});

const STATUS_COLOR: Record<string, 'success' | 'warning' | 'default'> = { PUBLISHED: 'success', DRAFT: 'warning', ARCHIVED: 'default' };

function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable || el.getAttribute('role') === 'combobox');
}

export default function LayoutPage({ setNotification }: BaseProps) {
  const { warehouseId } = useParams();
  const wid = Number(warehouseId);
  const { can } = useAuth();
  const mayEdit = can('MANAGE_SETTINGS');
  const queryClient = useQueryClient();
  const namingKey = `layout-naming-${wid}`;

  const warehouse = useQuery({ queryKey: ['warehouse', wid], queryFn: () => api<{ name: string }>('GET', `/api/warehouses/${wid}`) });
  const versions = useQuery({ queryKey: ['layouts', wid], queryFn: () => api<LayoutVersion[]>('GET', `/api/warehouses/${wid}/layouts`) });
  const floorMap = useQuery({ queryKey: ['floor-map', wid], queryFn: () => api<WarehouseLayout>('GET', `/api/warehouses/${wid}/layout`) });
  const docks = useQuery({ queryKey: ['docks', wid], queryFn: () => api<Dock[]>('GET', `/api/warehouses/${wid}/docks`), enabled: mayEdit });
  const saved = useQuery({ queryKey: ['layout-templates', wid], queryFn: () => api<LayoutTemplate[]>('GET', `/api/warehouses/${wid}/layout-templates`), enabled: mayEdit });

  const draft = versions.data?.find((v) => v.status === 'DRAFT');
  const published = versions.data?.find((v) => v.status === 'PUBLISHED');
  const [chosen, setChosen] = React.useState<number | null>(null);
  const shownId = chosen ?? (mayEdit ? draft?.id : undefined) ?? published?.id ?? null;
  const shown = versions.data?.find((v) => v.id === shownId);
  const editing = mayEdit && shown?.status === 'DRAFT';

  const detail = useQuery({
    queryKey: ['layout', shownId],
    queryFn: () => api<LayoutDetail>('GET', `/api/layouts/${shownId}`),
    enabled: shownId != null,
  });

  const history = useHistory<Plan | null>(null);
  const plan = history.value;
  const [revision, setRevision] = React.useState(0);
  const [dirty, setDirty] = React.useState(false);
  const [selected, setSelected] = React.useState<string[]>([]);
  const [placing, setPlacing] = React.useState<ShapeTemplate | null>(null);
  const [view, setView] = React.useState<'2D' | '3D'>('2D');
  const [picked, setPicked] = React.useState<PickedSlot | null>(null);
  const [check, setCheck] = React.useState<LayoutCheck | null>(null);
  const [error, setError] = React.useState('');
  const [busy, setBusy] = React.useState(false);
  const [confirm, setConfirm] = React.useState<'publish' | 'discard' | null>(null);
  const [templateName, setTemplateName] = React.useState<string | null>(null);
  const clipboard = React.useRef<PlanObject[]>([]);
  const fileInput = React.useRef<HTMLInputElement>(null);

  // A freshly loaded version starts a new history.
  React.useEffect(() => {
    if (detail.data) {
      history.reset(planOf(detail.data));
      setRevision(detail.data.version.revision);
      setDirty(false);
      setSelected([]);
      setPicked(null);
      setCheck(null);
    }
  }, [detail.data, history.reset]);

  const update = React.useCallback((next: (p: Plan) => Plan, commit = true) => {
    history.set((p) => (p ? next(p) : p), commit);
    setDirty(true);
    if (commit) setCheck(null);
  }, [history.set]);

  const setObjects = (objects: PlanObject[], commit = true) => update((p) => ({ ...p, objects }), commit);
  const units: Units = plan?.units ?? 'FT';
  const s = (mm: number) => snap(mm, units);
  const lastNaming = () => localStorage.getItem(namingKey) ?? undefined;

  const reloadVersions = async () => {
    await queryClient.invalidateQueries({ queryKey: ['layouts', wid] });
    await queryClient.invalidateQueries({ queryKey: ['floor-map', wid] });
  };

  const run = async <T,>(work: () => Promise<T>, message?: string): Promise<T | undefined> => {
    setBusy(true);
    try {
      const result = await work();
      if (message) setNotification(message);
      setError('');
      return result;
    } catch (e) {
      setError(errorMessage(e));
      return undefined;
    } finally {
      setBusy(false);
    }
  };

  const save = async (): Promise<boolean> => {
    if (!plan || !shown || !editing) return false;
    if (!dirty) return true;
    const body = {
      revision, units: plan.units, floorWidth: plan.floorWidth, floorDepth: plan.floorDepth, clearHeight: plan.clearHeight,
      note: plan.note, objects: plan.objects.map(toServer),
    };
    const result = await run(() => api<LayoutDetail>('PUT', `/api/layouts/${shown.id}/objects`, body), 'Saved the draft');
    if (!result) return false;
    setRevision(result.version.revision);
    setDirty(false);
    queryClient.setQueryData(['layout', shown.id], undefined);
    return true;
  };

  const runCheck = async () => {
    if (!shown || !(await save())) return null;
    const result = await run(() => api<LayoutCheck>('POST', `/api/layouts/${shown.id}/check`));
    if (result) setCheck(result);
    return result ?? null;
  };

  const openDraft = async (fromVersionId?: number) => {
    const created = await run(() => api<LayoutDetail>('POST', `/api/warehouses/${wid}/layouts/draft`, fromVersionId ? { fromVersionId } : {}),
      fromVersionId ? 'Copied the version into a new draft' : 'Opened a draft');
    if (created) {
      await reloadVersions();
      setChosen(created.version.id);
    }
  };

  const publish = async () => {
    if (!shown) return;
    const result = await run(() => api<PublishResult>('POST', `/api/layouts/${shown.id}/publish`));
    setConfirm(null);
    if (result) {
      setNotification(`Published version ${result.version.version}: ${result.added} locations added, ${result.changed} changed, ${result.removed} removed`);
      setChosen(null);
      await reloadVersions();
    }
  };

  const discard = async () => {
    if (!shown) return;
    const ok = await run(() => api('DELETE', `/api/layouts/${shown.id}`), 'Discarded the draft');
    setConfirm(null);
    if (ok) {
      setChosen(null);
      await reloadVersions();
    }
  };

  const exportLayout = async () => {
    if (!shown) return;
    const data = await run(() => api<LayoutExport>('GET', `/api/layouts/${shown.id}/export`));
    if (!data) return;
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `layout-${(warehouse.data?.name ?? wid).toString().toLowerCase().replace(/\W+/g, '-')}-v${shown.version}.json`;
    a.click();
    URL.revokeObjectURL(a.href);
  };

  const importLayout = async (file: File) => {
    let data: unknown;
    try {
      data = JSON.parse(await file.text());
    } catch {
      setError(`${file.name} isn't JSON`);
      return;
    }
    const created = await run(() => api<LayoutDetail>('POST', `/api/warehouses/${wid}/layouts/import`, data), 'Imported the layout as a draft');
    if (created) {
      await reloadVersions();
      setChosen(created.version.id);
    }
  };

  const placeAt = (t: ShapeTemplate, at: [number, number]) => {
    const o = place(t, at, s, lastNaming());
    setObjects([...(plan?.objects ?? []), o]);
    setSelected([o.objectKey]);
    setPlacing(null);
  };

  const templates: ShapeTemplate[] = [
    ...BUILT_IN,
    ...(saved.data ?? []).map((t) => ({ id: `saved-${t.id}`, label: t.name, kind: t.kind as ShapeTemplate['kind'], width: t.width, depth: t.depth, height: t.height, props: t.props as ShapeTemplate['props'], saved: t.id })),
  ];

  const selectedObjects = plan?.objects.filter((o) => selected.includes(o.objectKey)) ?? [];
  const one = selectedObjects.length === 1 ? selectedObjects[0] : undefined;

  const removeSelected = () => {
    if (!selected.length) return;
    setObjects((plan?.objects ?? []).filter((o) => !selected.includes(o.objectKey)));
    setSelected([]);
  };
  const changeSelected = (fn: (o: PlanObject) => PlanObject) => setObjects((plan?.objects ?? []).map((o) => (selected.includes(o.objectKey) ? fn(o) : o)));

  // Keyboard: delete, rotate, nudge, copy and paste, undo and redo.
  React.useEffect(() => {
    if (!editing) return;
    const onKey = (e: KeyboardEvent) => {
      if (isTyping(e.target)) return;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === 'z') { e.preventDefault(); if (e.shiftKey) history.redo(); else history.undo(); setDirty(true); return; }
      if (mod && e.key.toLowerCase() === 'y') { e.preventDefault(); history.redo(); setDirty(true); return; }
      if (mod && e.key.toLowerCase() === 'c' && selectedObjects.length) { clipboard.current = selectedObjects; return; }
      if (mod && e.key.toLowerCase() === 'v' && clipboard.current.length) {
        e.preventDefault();
        const offset = snapStep(units) * 4;
        const copies = clipboard.current.map((o) => ({ ...o, objectKey: newKey(), x: o.x + offset, y: o.y + offset, name: o.name ? `${o.name} copy` : '' }));
        setObjects([...(plan?.objects ?? []), ...copies]);
        setSelected(copies.map((c) => c.objectKey));
        clipboard.current = copies;
        return;
      }
      if (e.key === 'Escape') { setPlacing(null); setSelected([]); return; }
      if (!selected.length) return;
      if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); removeSelected(); return; }
      if (e.key === 'r' || e.key === 'R') { e.preventDefault(); changeSelected(rotate); return; }
      const step = snapStep(units) * (e.shiftKey ? 10 : 1);
      const move: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
      if (move[e.key]) {
        e.preventDefault();
        const [dx, dy] = move[e.key];
        changeSelected((o) => ({ ...o, x: Math.max(0, Math.round(o.x + dx)), y: Math.max(0, Math.round(o.y + dy)) }));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  // The live overlay, on the published version only.
  const [overlayKind, setOverlayKind] = React.useState<OverlayKind>('OCCUPANCY');
  const [period, setPeriod] = React.useState('24h');
  const live = !editing && shown?.status === 'PUBLISHED' && overlayKind !== 'NONE';
  const overlay = useQuery({
    queryKey: ['layout-overlay', wid, overlayKind, overlayKind === 'ACTIVITY' ? period : null],
    queryFn: () => api<Overlay>('GET', `/api/warehouses/${wid}/layout/overlay?kind=${overlayKind}${overlayKind === 'ACTIVITY' ? `&period=${period}` : ''}`),
    enabled: live,
    refetchInterval: 30_000,
  });
  const liveOverlay = live ? overlay.data : undefined;

  // A wave's pick route, on the published version only, for those who do floor work.
  const mayRoute = can('FLOOR_WORK');
  const [routeWave, setRouteWave] = React.useState<number | null>(null);
  const waves = useQuery({
    queryKey: ['waves', wid, OPEN_WAVES],
    queryFn: () => api<Wave[]>('GET', `/api/waves?warehouseId=${wid}&status=${OPEN_WAVES}`),
    enabled: mayRoute && !editing && shown?.status === 'PUBLISHED',
  });
  const routing = mayRoute && !editing && shown?.status === 'PUBLISHED' && routeWave != null;
  const routeQuery = useQuery({
    queryKey: ['layout-route', wid, routeWave],
    queryFn: () => api<Route>('POST', `/api/warehouses/${wid}/layout/route`, { waveId: routeWave }),
    enabled: routing,
    refetchInterval: 30_000,
  });
  const route = routing ? routeQuery.data : undefined;
  const routeName = waves.data?.find((w) => w.id === routeWave)?.name ?? String(routeWave);
  const shade = React.useMemo(() => shadesOf(liveOverlay), [liveOverlay]);

  const flagged = React.useMemo(() => new Set(check?.problems.filter((p) => p.severity === 'ERROR').flatMap((p) => p.objectKeys) ?? []), [check]);
  const problemsFor = (key: string) => check?.problems.filter((p) => p.objectKeys.includes(key)).map((p) => p.message) ?? [];
  const totalLocations = plan?.objects.reduce((n, o) => n + slotCount(o), 0) ?? 0;
  // Published locations by name, to open a slot clicked in 3D.
  const storageByName = React.useMemo(() => new Map((floorMap.data?.storage ?? []).map((st) => [st.name, st])), [floorMap.data]);
  const spaces = (floorMap.data?.storage ?? []).filter((st) => !st.layoutObjectKey).map((st) => ({ id: st.id, name: st.name }));
  const dockOptions = (docks.data ?? []).map((d) => ({ id: d.id, name: d.name }));

  const saveTemplate = async () => {
    if (!one || !templateName?.trim()) return;
    const ok = await run(() => api('POST', `/api/warehouses/${wid}/layout-templates`, {
      name: templateName.trim(), kind: one.kind, width: one.width, depth: one.depth, height: one.height, props: one.props,
    }), `Saved the template ${templateName.trim()}`);
    if (ok) {
      setTemplateName(null);
      queryClient.invalidateQueries({ queryKey: ['layout-templates', wid] });
    }
  };

  const deleteTemplate = async (t: ShapeTemplate) => {
    if (!t.saved) return;
    const ok = await run(() => api('DELETE', `/api/layout-templates/${t.saved}`), `Removed the template ${t.label}`);
    if (ok) queryClient.invalidateQueries({ queryKey: ['layout-templates', wid] });
  };

  const title = `Layout${warehouse.data?.name ? `: ${warehouse.data.name}` : ''}`;
  const noLayout = versions.isSuccess && versions.data.length === 0;

  return (
    <Page>
      <PanelBar title={title}>
        <Button component={RouterLink} to={`/warehouse/${wid}`}>Back to the warehouse</Button>
        {versions.data && versions.data.length > 0 && (
          <TextField select size="small" label="Version" value={shownId ?? ''} sx={{ minWidth: 220 }}
            onChange={(e) => { if (dirty && !window.confirm('Leave the draft without saving its changes?')) return; setChosen(Number(e.target.value)); }}>
            {versions.data.map((v) => (
              <MenuItem key={v.id} value={v.id}>Version {v.version} · {v.status.toLowerCase()}{v.publishedAt ? ` · ${formatDateTime(v.publishedAt)}` : ''}</MenuItem>
            ))}
          </TextField>
        )}
        {mayEdit && !draft && !noLayout && <Button variant="contained" startIcon={<Edit />} disabled={busy} onClick={() => openDraft()}>Edit layout</Button>}
        {mayEdit && draft && shown?.status !== 'DRAFT' && <Button variant="contained" startIcon={<Edit />} onClick={() => setChosen(draft.id)}>Open the draft</Button>}
        {mayEdit && !draft && shown?.status === 'ARCHIVED' && (
          <Button startIcon={<ContentCopy />} disabled={busy} onClick={() => openDraft(shown.id)}>Copy into a new draft</Button>
        )}
      </PanelBar>
      {error && <Alert severity="error" sx={{ mb: 2 }} onClose={() => setError('')}>{error}</Alert>}

      {noLayout && (
        <Paper sx={{ p: 3 }}>
          <Typography variant="h2" sx={{ mb: 1 }}>No layout yet</Typography>
          <Typography color="text.secondary" sx={{ mb: 2 }}>
            Draw the floor with racks, aisles, docks and zones. Publishing creates the storage locations from the racks.
          </Typography>
          {mayEdit
            ? <Button variant="contained" startIcon={<Edit />} disabled={busy} onClick={() => openDraft()}>Start a layout</Button>
            : <Typography color="text.secondary">Ask an admin to draw it.</Typography>}
        </Paper>
      )}

      {plan && shown && (
        <Paper sx={{ overflow: 'hidden' }}>
          <Stack direction="row" sx={{ alignItems: 'center', gap: 1, px: 2, py: 1, flexWrap: 'wrap', borderBottom: 1, borderColor: 'divider' }}>
            <Chip size="small" color={STATUS_COLOR[shown.status] ?? 'default'} label={`Version ${shown.version} · ${shown.status.toLowerCase()}`} />
            <Typography variant="body2" color="text.secondary" sx={{ flex: 1 }}>
              {plan.objects.length} objects · {totalLocations.toLocaleString()} generated locations
              {editing && dirty ? ' · unsaved changes' : ''}
            </Typography>
            <ToggleButtonGroup size="small" exclusive value={view} aria-label="View"
              onChange={(_, v) => { if (v) { setView(v); setPlacing(null); setPicked(null); } }}>
              <ToggleButton value="2D">2D plan</ToggleButton>
              <ToggleButton value="3D">3D view</ToggleButton>
            </ToggleButtonGroup>
            {!editing && shown.status === 'PUBLISHED' && (
              <OverlayPicker kind={overlayKind} period={period} onKind={setOverlayKind} onPeriod={setPeriod} canSeeValue={can('VIEW_FINANCIALS')} />
            )}
            {mayRoute && !editing && shown.status === 'PUBLISHED' && (
              <RoutePicker waves={waves.data ?? []} waveId={routeWave} onWave={setRouteWave} />
            )}
            {editing && (
              <>
                <Tooltip title="Undo (Ctrl+Z)"><span><Button size="small" startIcon={<Undo />} disabled={!history.canUndo} onClick={() => { history.undo(); setDirty(true); }}>Undo</Button></span></Tooltip>
                <Tooltip title="Redo (Ctrl+Shift+Z)"><span><Button size="small" startIcon={<Redo />} disabled={!history.canRedo} onClick={() => { history.redo(); setDirty(true); }}>Redo</Button></span></Tooltip>
                <Button size="small" startIcon={<Save />} disabled={!dirty || busy} onClick={save}>Save</Button>
                <Button size="small" startIcon={<Check />} disabled={busy} onClick={runCheck}>Check</Button>
                <Button size="small" variant="contained" startIcon={<Publish />} disabled={busy}
                  onClick={async () => { const c = await runCheck(); if (c) setConfirm('publish'); }}>Publish</Button>
                <Button size="small" color="error" startIcon={<DeleteOutlined />} disabled={busy} onClick={() => setConfirm('discard')}>Discard</Button>
              </>
            )}
            {mayEdit && <Button size="small" startIcon={<Download />} onClick={exportLayout}>Export</Button>}
            {mayEdit && !draft && (
              <>
                <Button size="small" startIcon={<Upload />} onClick={() => fileInput.current?.click()}>Import</Button>
                <input ref={fileInput} type="file" accept="application/json,.json" hidden aria-label="Import a layout file"
                  onChange={(e) => { const f = e.target.files?.[0]; if (f) importLayout(f); e.target.value = ''; }} />
              </>
            )}
          </Stack>

          <Box sx={{ display: 'grid', gridTemplateColumns: { xs: '1fr', lg: editing && view === '2D' ? '200px 1fr 340px' : '1fr 340px' }, minHeight: 600 }}>
            {editing && view === '2D' && (
              <Box sx={{ borderRight: { lg: 1 }, borderColor: 'divider', maxHeight: 640, overflowY: 'auto' }} aria-label="Shapes">
                <Typography variant="caption" sx={{ px: 2, pt: 1.5, display: 'block', fontWeight: 700, color: 'text.secondary', textTransform: 'uppercase' }}>
                  Shapes: click, then click the plan, or drag
                </Typography>
                <List dense>
                  {templates.map((t) => (
                    <ListItemButton key={t.id} selected={placing?.id === t.id} draggable
                      onDragStart={(e) => e.dataTransfer.setData('application/x-layout-template', t.id)}
                      onClick={() => setPlacing(placing?.id === t.id ? null : t)}>
                      <Box sx={{ width: 14, height: 14, mr: 1, borderRadius: 0.5, bgcolor: KINDS[t.kind]?.fill, border: 1, borderColor: KINDS[t.kind]?.stroke, flexShrink: 0 }} />
                      <ListItemText primary={t.label} secondary={t.saved ? 'Saved template' : undefined} />
                      {t.saved && (
                        <Button size="small" aria-label={`Remove the template ${t.label}`} onClick={(e) => { e.stopPropagation(); deleteTemplate(t); }}>Remove</Button>
                      )}
                    </ListItemButton>
                  ))}
                </List>
              </Box>
            )}
            <Box sx={{ p: 1.5, minWidth: 0 }}>
              {view === '3D' ? (
                <React.Suspense fallback={<Box sx={{ height: 600, display: 'grid', placeItems: 'center' }}><Typography color="text.secondary">Loading the 3D view…</Typography></Box>}>
                  <View3D
                    floor={{ width: plan.floorWidth, depth: plan.floorDepth }}
                    clearHeight={plan.clearHeight}
                    objects={plan.objects}
                    units={units}
                    selected={selected}
                    onSelect={setSelected}
                    editable={editing}
                    onChange={(objects, commit) => setObjects(objects, commit)}
                    overlay={liveOverlay}
                    onPickSlot={setPicked}
                    route={route}
                    height={600}
                  />
                </React.Suspense>
              ) : (
              <PlanCanvas
                floor={{ width: plan.floorWidth, depth: plan.floorDepth }}
                objects={plan.objects}
                units={units}
                selected={selected}
                onSelect={setSelected}
                editable={editing}
                onChange={(objects, commit) => setObjects(objects, commit)}
                placing={placing}
                onPlace={placeAt}
                onDropTemplate={(id, at) => { const t = templates.find((x) => x.id === id); if (t) placeAt(t, at); }}
                flagged={flagged}
                shade={live ? shade : undefined}
                route={route}
                height={600}
              />
              )}
              {live && <OverlayLegend overlay={liveOverlay} error={overlay.error ? errorMessage(overlay.error) : undefined} />}
              {editing && view === '2D' && (
                <Typography variant="caption" color="text.secondary">
                  Drag to move, corners to resize, R to rotate, arrows to nudge ({toDisplay(snapStep(units), units)} {unitLabel(units)}; Shift for 10×), Delete to remove, Ctrl+C / Ctrl+V to copy.
                </Typography>
              )}
            </Box>
            <Box sx={{ borderLeft: { lg: 1 }, borderColor: 'divider', maxHeight: 640, overflowY: 'auto' }}>
              {routing && (
                <RoutePanel route={route} name={routeName} units={units} error={routeQuery.error ? errorMessage(routeQuery.error) : undefined} />
              )}
              {picked && view === '3D' && (
                <SlotPanel slot={picked} storageId={shown.status === 'PUBLISHED' ? storageByName.get(picked.name)?.id : undefined} warehouseId={wid} />
              )}
              {one ? (
                <PropertiesPanel
                  object={one}
                  units={units}
                  editable={editing}
                  docks={dockOptions}
                  spaces={spaces}
                  problems={problemsFor(one.objectKey)}
                  onChange={(next) => setObjects(plan.objects.map((o) => (o.objectKey === next.objectKey ? next : o)))}
                  onDelete={removeSelected}
                  onRotate={() => changeSelected(rotate)}
                  onSaveTemplate={() => setTemplateName(one.name || KINDS[one.kind].label)}
                  onNamingTemplate={(t) => localStorage.setItem(namingKey, t)}
                />
              ) : (
                <FloorPanel plan={plan} editing={editing} selectedCount={selectedObjects.length} version={shown}
                  onChange={(changes) => update((p) => ({ ...p, ...changes }))} overlay={liveOverlay} />
              )}
              {one && liveOverlay && <OverlayLocations overlay={liveOverlay} objectKey={one.objectKey} />}
              {check && (
                <CheckPanel check={check} onSelect={(keys) => setSelected(keys)} />
              )}
            </Box>
          </Box>
        </Paper>
      )}

      <Dialog open={confirm === 'publish'} onClose={() => setConfirm(null)} maxWidth="sm" fullWidth>
        <DialogTitle>Publish version {shown?.version}?</DialogTitle>
        <DialogContent>
          {check && <DiffSummary check={check} />}
          {check && !check.canPublish && (
            <Alert severity="error" sx={{ mt: 2 }}>
              Fix the problems first{check.diff.removed.some((r) => r.inUse.length) ? ', and keep the locations that are still in use' : ''}.
            </Alert>
          )}
        </DialogContent>
        <DialogActions>
          <Button onClick={() => setConfirm(null)}>Cancel</Button>
          <Button variant="contained" startIcon={<CloudUpload />} disabled={!check?.canPublish || busy} onClick={publish}>Publish</Button>
        </DialogActions>
      </Dialog>

      <Dialog open={confirm === 'discard'} onClose={() => setConfirm(null)} maxWidth="xs">
        <DialogTitle>Discard the draft?</DialogTitle>
        <DialogContent><DialogContentText>Its changes are lost. The published layout stays as it is.</DialogContentText></DialogContent>
        <DialogActions>
          <Button onClick={() => setConfirm(null)}>Cancel</Button>
          <Button color="error" variant="contained" disabled={busy} onClick={discard}>Discard</Button>
        </DialogActions>
      </Dialog>

      <Dialog open={templateName !== null} onClose={() => setTemplateName(null)} maxWidth="xs" fullWidth>
        <Box component="form" onSubmit={(e) => { e.preventDefault(); saveTemplate(); }}>
          <DialogTitle>Save as a template</DialogTitle>
          <DialogContent>
            <TextField autoFocus fullWidth label="Template name" value={templateName ?? ''} onChange={(e) => setTemplateName(e.target.value)} sx={{ mt: 1 }}
              helperText="It appears in the shapes list for this warehouse" />
          </DialogContent>
          <DialogActions>
            <Button onClick={() => setTemplateName(null)}>Cancel</Button>
            <Button type="submit" variant="contained" disabled={!templateName?.trim() || busy}>Save</Button>
          </DialogActions>
        </Box>
      </Dialog>
    </Page>
  );
}

/** With nothing selected: the floor's size and units (in a draft), or how full the warehouse is. */
function FloorPanel({ plan, editing, selectedCount, version, onChange, overlay }: {
  plan: Plan; editing: boolean; selectedCount: number; version: LayoutVersion; onChange: (changes: Partial<Plan>) => void; overlay?: Overlay;
}) {
  const u = unitLabel(plan.units);
  const [w, setW] = React.useState(String(toDisplay(plan.floorWidth, plan.units)));
  const [d, setD] = React.useState(String(toDisplay(plan.floorDepth, plan.units)));
  const [h, setH] = React.useState(String(toDisplay(plan.clearHeight, plan.units)));
  React.useEffect(() => {
    setW(String(toDisplay(plan.floorWidth, plan.units)));
    setD(String(toDisplay(plan.floorDepth, plan.units)));
    setH(String(toDisplay(plan.clearHeight, plan.units)));
  }, [plan.floorWidth, plan.floorDepth, plan.clearHeight, plan.units]);
  const commit = (field: 'floorWidth' | 'floorDepth' | 'clearHeight', text: string) => {
    const n = Number(text);
    if (!Number.isNaN(n) && n >= 0 && (field === 'clearHeight' || n > 0)) onChange({ [field]: fromDisplay(n, plan.units) });
  };
  return (
    <Stack spacing={1.5} sx={{ p: 2 }}>
      <Typography variant="h3">{selectedCount > 1 ? `${selectedCount} objects selected` : 'Floor'}</Typography>
      {editing ? (
        <>
          <TextField select size="small" label="Units" value={plan.units} onChange={(e) => onChange({ units: e.target.value as Units })}
            helperText="Only how sizes are shown; they are stored exactly">
            <MenuItem value="FT">Feet</MenuItem>
            <MenuItem value="M">Metres</MenuItem>
          </TextField>
          <Stack direction="row" spacing={1}>
            <TextField size="small" type="number" label={`Width (${u})`} value={w} onChange={(e) => setW(e.target.value)} onBlur={() => commit('floorWidth', w)} />
            <TextField size="small" type="number" label={`Depth (${u})`} value={d} onChange={(e) => setD(e.target.value)} onBlur={() => commit('floorDepth', d)} />
          </Stack>
          <TextField size="small" type="number" label={`Clear height (${u})`} value={h} onChange={(e) => setH(e.target.value)} onBlur={() => commit('clearHeight', h)} />
          <TextField size="small" label="Note" value={plan.note} multiline minRows={2} onChange={(e) => onChange({ note: e.target.value })}
            helperText="What this version changes" />
          <Typography variant="body2" color="text.secondary">Select an object to change it, or pick a shape on the left to place one.</Typography>
        </>
      ) : (
        <>
          <Typography variant="body2">{toDisplay(plan.floorWidth, plan.units)} × {toDisplay(plan.floorDepth, plan.units)} {u}</Typography>
          {version.note && <Typography variant="body2" color="text.secondary">{version.note}</Typography>}
          {overlay ? (
            <>
              <Divider />
              <OverlaySummary overlay={overlay} />
            </>
          ) : (
            <Typography variant="body2" color="text.secondary">Click an object to see it.</Typography>
          )}
        </>
      )}
    </Stack>
  );
}

/** A location clicked in the 3D view. */
function SlotPanel({ slot, storageId, warehouseId }: { slot: PickedSlot; storageId?: number; warehouseId: number }) {
  const where = slot.level > 0 ? `Bay ${slot.bay}, level ${slot.level}, position ${slot.position}` : 'A lane or area';
  return (
    <Box sx={{ p: 2, borderBottom: 1, borderColor: 'divider' }} aria-label="Selected location">
      <Typography variant="h3" sx={{ fontFamily: 'monospace' }}>{slot.name || 'Unnamed location'}</Typography>
      <Typography variant="body2" color="text.secondary">{where}</Typography>
      {slot.overlayLabel && <Typography variant="body2" sx={{ mt: 0.5 }}>{slot.overlayLabel}</Typography>}
      {storageId
        ? <Button size="small" component={RouterLink} to={`/warehouse/${warehouseId}/storage?storage=${storageId}`} sx={{ mt: 1 }}>Open the location</Button>
        : <Typography variant="caption" color="text.secondary">Made when this version is published.</Typography>}
    </Box>
  );
}

function CheckPanel({ check, onSelect }: { check: LayoutCheck; onSelect: (keys: string[]) => void }) {
  const errors = check.problems.filter((p) => p.severity === 'ERROR');
  const warnings = check.problems.filter((p) => p.severity !== 'ERROR');
  return (
    <Box sx={{ p: 2, borderTop: 1, borderColor: 'divider' }} aria-label="Check results">
      <Typography variant="h3" sx={{ mb: 1 }}>Check</Typography>
      {check.problems.length === 0 && <Alert severity="success" sx={{ mb: 1 }}>No problems.</Alert>}
      <List dense disablePadding>
        {[...errors, ...warnings].map((p, i) => (
          <ListItemButton key={`${p.code}-${i}`} onClick={() => onSelect(p.objectKeys)} disabled={p.objectKeys.length === 0}>
            <ListItemText primary={p.message} secondary={p.severity === 'ERROR' ? 'Must be fixed' : 'Warning'}
              slotProps={{ primary: { color: p.severity === 'ERROR' ? 'error' : 'warning.main', variant: 'body2' } }} />
          </ListItemButton>
        ))}
      </List>
      <DiffSummary check={check} />
    </Box>
  );
}

function DiffSummary({ check }: { check: LayoutCheck }) {
  const { added, changed, removed, unchanged } = check.diff;
  const blocked = removed.filter((r) => r.inUse.length > 0);
  const names = (list: { name: string }[]) => list.slice(0, 8).map((x) => x.name).join(', ') + (list.length > 8 ? `, and ${list.length - 8} more` : '');
  return (
    <Stack spacing={0.75} sx={{ mt: 1 }} aria-label="Location changes">
      <Typography variant="body2" sx={{ fontWeight: 600 }}>What publishing does to the locations</Typography>
      <Typography variant="body2">Added: {added.length.toLocaleString()}{added.length ? ` (${names(added)})` : ''}</Typography>
      <Typography variant="body2">Changed: {changed.length.toLocaleString()}{changed.length ? ` (${names(changed)})` : ''}</Typography>
      <Typography variant="body2">Removed: {removed.length.toLocaleString()}{removed.length ? ` (${names(removed)})` : ''}</Typography>
      <Typography variant="body2" color="text.secondary">Unchanged: {unchanged.toLocaleString()}</Typography>
      {blocked.length > 0 && (
        <Alert severity="error">
          Still in use, so they can't be removed: {blocked.slice(0, 10).map((r) => `${r.name} (${r.inUse.join(', ')})`).join('; ')}
          {blocked.length > 10 ? `; and ${blocked.length - 10} more` : ''}
        </Alert>
      )}
    </Stack>
  );
}

