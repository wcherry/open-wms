import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import {
  Alert, Box, Chip, LinearProgress, Paper, Stack, Table, TableBody, TableCell, TableHead, TableRow, Typography,
} from '@mui/material';
import { AuthUser, Warehouse } from './schema';
import type { Dashboard } from './api-types';
import { api, errorMessage } from './service';
import { formatShortDateTime } from './helper';
import PanelBar from './components/PanelBar';
import Page from './components/Page';
import WarehouseDropdown from './components/WarehouseDropdown';

const REFRESH_MS = 60_000;

/** One KPI: a big number, a label, and an optional line under it. */
function Kpi({ label, value, detail, tone, onClick }: {
  label: string, value: React.ReactNode, detail?: React.ReactNode, tone?: 'error' | 'warning' | 'success', onClick?: () => void,
}) {
  return (
    <Paper onClick={onClick} sx={{ p: 2, flex: 1, minWidth: 160, cursor: onClick ? 'pointer' : 'default' }}>
      <Typography variant="body2" color="text.secondary">{label}</Typography>
      <Typography sx={{ fontSize: 36, fontWeight: 800, color: tone ? `${tone}.main` : 'text.primary', lineHeight: 1.2 }}>{value}</Typography>
      {detail && <Typography variant="body2" color="text.secondary">{detail}</Typography>}
    </Paper>
  );
}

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
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);
  const [error, setError] = useState('');

  useEffect(() => {
    if (user == null) nav('/login');
  }, [user]);

  useEffect(() => {
    if (user == null) return;
    let live = true;
    const load = () => api<Dashboard>('GET', `/api/dashboard?warehouseId=${warehouseId}`)
      .then((d) => { if (live) { setDashboard(d); setError(''); } })
      .catch((e) => { if (live) setError(errorMessage(e)); });
    load();
    const timer = window.setInterval(load, REFRESH_MS);
    return () => { live = false; window.clearInterval(timer); };
  }, [user, warehouseId]);

  if (user == null) return null;
  const d = dashboard;

  return (
    <Page>
      <PanelBar title="Dashboard">
        <WarehouseDropdown onWarehouseChange={(w: Warehouse) => setWarehouseId(w.id)} />
      </PanelBar>
      {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
      {!d ? <LinearProgress /> : (
        <Stack spacing={2}>
          <Stack direction="row" spacing={2} useFlexGap sx={{ flexWrap: 'wrap' }}>
            <Kpi label="Open errors" value={d.exceptions.errors} tone={d.exceptions.errors ? 'error' : 'success'}
              detail={`${d.exceptions.warnings} warnings`} onClick={() => nav('/exceptions')} />
            <Kpi label="Inbound today" value={d.inbound.total}
              detail={`${d.inbound.completed} done · ${d.inbound.open} open${d.inbound.late ? ` · ${d.inbound.late} late` : ''}`}
              tone={d.inbound.late ? 'warning' : undefined} onClick={() => nav('/ship-receive')} />
            <Kpi label="Outbound today" value={d.outbound.total}
              detail={`${d.outbound.completed} done · ${d.outbound.open} open${d.outbound.late ? ` · ${d.outbound.late} late` : ''}`}
              tone={d.outbound.late ? 'warning' : undefined} onClick={() => nav('/ship-receive')} />
            <Kpi label="Dock utilization" value={`${d.docks.utilizationPct}%`} detail={`${d.docks.occupied} of ${d.docks.total} docks busy`} />
          </Stack>
          <Stack direction="row" spacing={2} useFlexGap sx={{ flexWrap: 'wrap' }}>
            <Kpi label="Near expiry" value={d.inventory.nearExpiry} tone={d.inventory.nearExpiry ? 'warning' : undefined}
              detail={`${d.inventory.expired} past best-by`} onClick={() => nav('/inventory')} />
            <Kpi label="Low-stock items" value={d.inventory.lowStockItems} tone={d.inventory.lowStockItems ? 'warning' : undefined}
              detail={`${d.inventory.units} units in ${d.inventory.lots} lots`} />
            <Kpi label="Awaiting putaway" value={d.inventory.awaitingPutaway} detail="pallets received" />
            <Kpi label="On shift now" value={d.workers.onShift} detail={`${d.workers.clockedIn} clocked in`} onClick={() => nav('/schedule')} />
            <Kpi label="Workers busy" value={d.workers.busy} tone={d.workers.idle ? 'warning' : undefined}
              detail={`${d.workers.idle} idle of ${d.workers.clockedIn} clocked in`} onClick={() => nav('/labor')} />
            <Kpi label="Open tasks" value={openTasks(d)} tone={d.tasks.some((t) => t.late) ? 'warning' : undefined}
              detail={taskDetail(d)} onClick={() => nav('/tasks')} />
            <Kpi label="Cycle counts due" value={d.cycleCounts.due} detail={`${d.cycleCounts.pending} pending`} onClick={() => nav('/cycle-counts')} />
          </Stack>
          <Stack direction="row" spacing={2} sx={{ alignItems: 'flex-start' }}>
            <Paper sx={{ p: 2, flex: 3 }}>
              <Typography variant="h6">Next loads</Typography>
              <Table size="small">
                <TableHead><TableRow><TableCell>Load</TableCell><TableCell>Type</TableCell><TableCell>Status</TableCell><TableCell>Dock</TableCell><TableCell>Expected</TableCell></TableRow></TableHead>
                <TableBody>
                  {d.upcomingLoads.length === 0 && <TableRow><TableCell colSpan={5}>No open loads.</TableCell></TableRow>}
                  {d.upcomingLoads.map((l) => (
                    <TableRow key={l.id} hover sx={{ cursor: 'pointer' }} onClick={() => nav('/ship-receive')}>
                      <TableCell>{l.referenceNumber || l.id}</TableCell>
                      <TableCell>{l.loadType === 'SHIPPING' ? 'Out' : 'In'}</TableCell>
                      <TableCell>{l.status.replace('_', ' ').toLowerCase()}</TableCell>
                      <TableCell>{l.dockName ?? '–'}</TableCell>
                      <TableCell sx={{ color: new Date(l.expectedDelivery) < new Date() ? 'error.main' : undefined }}>
                        {formatShortDateTime(new Date(l.expectedDelivery))}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </Paper>
            <Paper sx={{ p: 2, flex: 2 }}>
              <Typography variant="h6">Open exceptions</Typography>
              <Stack direction="row" spacing={1} useFlexGap sx={{ flexWrap: 'wrap', my: 1 }}>
                {d.exceptions.byCode.map((c) => <Chip key={c.code} size="small" label={`${c.name.replaceAll('_', ' ').toLowerCase()} ${c.count}`} />)}
              </Stack>
              {d.recentExceptions.length === 0 && <Typography variant="body2">Nothing open.</Typography>}
              {d.recentExceptions.map((e) => (
                <Box key={e.id} sx={{ py: 0.5, borderBottom: 1, borderColor: 'divider', cursor: 'pointer' }} onClick={() => nav('/exceptions')}>
                  <Typography variant="body2" sx={{ color: e.level === 0 ? 'error.main' : 'text.primary' }}>{e.message}</Typography>
                </Box>
              ))}
            </Paper>
          </Stack>
        </Stack>
      )}
    </Page>
  );
}
