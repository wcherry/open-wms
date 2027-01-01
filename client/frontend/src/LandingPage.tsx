import React, { useEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useNavigate } from 'react-router';
import { Button, Chip, Grid, List, ListItem, ListItemButton, ListItemText, Stack } from '@mui/material';
import type { User as AuthUser } from './api-types';
import type { Dashboard } from './api-types';
import { api, errorMessage } from './service';
import Page from './components/Page';
import {
  DataTable, DateTime, EmptyState, ErrorAlert, Loading, PageHeader, Section, StatTile, StatusChip, WarehouseSelect,
  formatNumber, humanizeTitle, type Column,
} from './ui';
import { DashboardKpis } from './KpisPage';

const REFRESH_MS = 60_000;

const openTasks = (d: Dashboard) => d.tasks.reduce((n, t) => n + t.waiting + t.inProgress, 0);

/** "pick 12 · put away 3 · 2 late · oldest 45 min" */
export function taskDetail(d: Dashboard): string {
  const kinds = d.tasks.map((t) => `${t.kind === 'PUTAWAY' ? 'put away' : t.kind.toLowerCase()} ${t.waiting + t.inProgress}`);
  const late = d.tasks.reduce((n, t) => n + t.late, 0);
  const oldest = Math.max(0, ...d.tasks.map((t) => t.oldestMinutes ?? 0));
  const age = oldest >= 60 ? `${Math.floor(oldest / 60)} h` : `${oldest} min`;
  return [...kinds, late ? `${late} late` : '', d.tasks.length ? `oldest ${age}` : 'nothing waiting'].filter(Boolean).join(' · ');
}

/** The landing page: today's KPIs for one warehouse or all of them (design.md §14.4). */
export default function LandingPage({ user }: { user: AuthUser | null }) {
  const nav = useNavigate();
  const [warehouseId, setWarehouseId] = useState(0);

  useEffect(() => {
    if (user == null) nav('/login');
  }, [user]);

  const dashboardQuery = useQuery({
    queryKey: ['dashboard', warehouseId],
    enabled: user != null,
    queryFn: () => api<Dashboard>('GET', `/api/dashboard?warehouseId=${warehouseId}`),
    refetchInterval: REFRESH_MS,
    placeholderData: (previous) => previous,
  });
  const dashboard = dashboardQuery.data ?? null;
  const error = dashboardQuery.error ? errorMessage(dashboardQuery.error) : '';

  if (user == null) return null;
  const d = dashboard;

  const tile = (size: number) => ({ xs: 12, sm: 6, md: size });
  const loadColumns: Column<Dashboard['upcomingLoads'][number]>[] = [
    { id: 'load', header: 'Load', cell: (l) => l.referenceNumber || l.id },
    { id: 'loadType', header: 'Direction', cell: (l) => (l.loadType === 'SHIPPING' ? 'Out' : 'In') },
    { id: 'status', header: 'Status', cell: (l) => <StatusChip status={l.status} kind="load" /> },
    { id: 'dockName', header: 'Dock', cell: (l) => l.dockName ?? '—' },
    { id: 'expectedDelivery', header: 'Expected', cell: (l) => <DateTime value={l.expectedDelivery as unknown as string} warehouseId={warehouseId || null} /> },
  ];

  return (
    <Page>
      <PageHeader title="Dashboard" subtitle="Today, refreshed every minute">
        <WarehouseSelect value={warehouseId || null} onChange={(id) => setWarehouseId(id ?? 0)} all="All warehouses" />
      </PageHeader>
      <ErrorAlert error={error || null} sx={{ mb: 2 }} />
      {!d ? <Loading variant="block" label="Loading today's numbers" /> : (
        <Stack spacing={3}>
          <Grid container spacing={2}>
            <Grid size={tile(3)}><StatTile label="Open errors" value={d.exceptions.errors} tone={d.exceptions.errors ? 'danger' : undefined}
              hint={`${d.exceptions.warnings} warnings`} onClick={() => nav('/exceptions')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Inbound today" value={d.inbound.total} tone={d.inbound.late ? 'warning' : undefined}
              hint={`${d.inbound.completed} done · ${d.inbound.open} open${d.inbound.late ? ` · ${d.inbound.late} late` : ''}`} onClick={() => nav('/ship-receive')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Outbound today" value={d.outbound.total} tone={d.outbound.late ? 'warning' : undefined}
              hint={`${d.outbound.completed} done · ${d.outbound.open} open${d.outbound.late ? ` · ${d.outbound.late} late` : ''}`} onClick={() => nav('/ship-receive')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Dock utilization" value={d.docks.utilizationPct} unit="%" hint={`${d.docks.occupied} of ${d.docks.total} docks busy`} /></Grid>
            <Grid size={tile(3)}><StatTile label="Near expiry" value={d.inventory.nearExpiry} tone={d.inventory.nearExpiry ? 'warning' : undefined}
              hint={`${d.inventory.expired} past best-by`} onClick={() => nav('/inventory')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Low-stock items" value={d.inventory.lowStockItems} tone={d.inventory.lowStockItems ? 'warning' : undefined}
              hint={`${formatNumber(d.inventory.units)} units in ${formatNumber(d.inventory.lots)} lots`} /></Grid>
            <Grid size={tile(3)}><StatTile label="Awaiting putaway" value={d.inventory.awaitingPutaway} hint="pallets received" /></Grid>
            <Grid size={tile(3)}><StatTile label="Cycle counts due" value={d.cycleCounts.due} hint={`${d.cycleCounts.pending} pending`} onClick={() => nav('/cycle-counts')} /></Grid>
            <Grid size={tile(3)}><StatTile label="On shift now" value={d.workers.onShift} hint={`${d.workers.clockedIn} clocked in`} onClick={() => nav('/schedule')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Workers busy" value={d.workers.busy} tone={d.workers.idle ? 'warning' : undefined}
              hint={`${d.workers.idle} idle of ${d.workers.clockedIn} clocked in`} onClick={() => nav('/labor')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Open tasks" value={openTasks(d)} tone={d.tasks.some((t) => t.late) ? 'warning' : undefined}
              hint={taskDetail(d)} onClick={() => nav('/tasks')} /></Grid>
            <Grid size={tile(3)}><StatTile label="Returns to decide" value={d.returns.awaitingDisposition}
              tone={d.returns.recalls ? 'danger' : d.returns.awaitingDisposition ? 'warning' : undefined}
              hint={`${d.returns.openRmas} open RMA${d.returns.openRmas === 1 ? '' : 's'}${d.returns.recalls ? ` · ${d.returns.recalls} recall${d.returns.recalls === 1 ? '' : 's'} in force` : ''}`} onClick={() => nav('/returns')} /></Grid>
          </Grid>
          <DashboardKpis warehouseId={warehouseId} />
          <Grid container spacing={2}>
            <Grid size={{ xs: 12, md: 7 }}>
              <Section title="Next loads">
                <DataTable label="Next loads" columns={loadColumns} rows={d.upcomingLoads} rowKey={(l) => l.id} empty="No open loads."
                  onRowClick={() => nav('/ship-receive')} rowLabel={(l) => `load ${l.referenceNumber || l.id}`}
                  rowTone={(l) => (new Date(l.expectedDelivery) < new Date() ? 'danger' : undefined)} />
              </Section>
            </Grid>
            <Grid size={{ xs: 12, md: 5 }}>
              <Section title="Open exceptions" actions={<Button size="small" onClick={() => nav('/exceptions')}>All exceptions</Button>}>
                <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', rowGap: 1, mb: 1 }}>
                  {d.exceptions.byCode.map((c) => <Chip key={c.code} size="small" variant="outlined" label={`${humanizeTitle(c.name)} ${c.count}`} />)}
                </Stack>
                {d.recentExceptions.length === 0
                  ? <EmptyState compact title="Nothing open." />
                  : (
                    <List dense disablePadding>
                      {d.recentExceptions.map((e) => (
                        <ListItem key={e.id} disablePadding divider>
                          <ListItemButton onClick={() => nav('/exceptions')}>
                            <ListItemText primary={e.message} secondary={e.level === 0 ? 'Error' : 'Warning'} />
                          </ListItemButton>
                        </ListItem>
                      ))}
                    </List>
                  )}
              </Section>
            </Grid>
          </Grid>
        </Stack>
      )}
    </Page>
  );
}
