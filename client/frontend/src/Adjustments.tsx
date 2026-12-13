/** Stock adjustments with reason codes (design.md §16.3): adjust a lot, approve or reject
 * large adjustments, edit the reasons, and the adjustments report. */
import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Checkbox, Chip, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, FormControlLabel, InputLabel, MenuItem,
  Paper, Select, Stack, Table, TableBody, TableCell, TableHead, TableRow, TextField, ToggleButton, ToggleButtonGroup, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { api, errorMessage } from './service';
import { useAuth } from './auth';
import Page from './components/Page';
import PanelBar from './components/PanelBar';
import type { Adjustment, AdjustmentReason, AdjustmentReportRow } from './api-types';
import type { BaseProps, Warehouse } from './schema';

const useReasons = (all = false) =>
  useQuery({ queryKey: ['adjustment-reasons', all], queryFn: () => api<AdjustmentReason[]>('GET', `/api/adjustment-reasons${all ? '?all=true' : ''}`) });
const signed = (n: number) => (n > 0 ? `+${n}` : String(n));
const money = (v?: number | null) => (v == null ? '–' : v.toLocaleString(undefined, { style: 'currency', currency: 'USD' }));
const when = (d?: string | null) => (d ? new Date(d).toLocaleString() : '–');

export type AdjustableLot = { id: number; sku: string; qty: number; scanCode?: string | null };

/** Adjust one lot: add or remove a quantity, with a reason. */
export function AdjustLotDialog({ lot, onClose, onDone }: { lot: AdjustableLot | null; onClose: () => void; onDone?: (a: Adjustment) => void }) {
  const reasons = useReasons();
  const queryClient = useQueryClient();
  const [direction, setDirection] = useState<'OUT' | 'IN'>('OUT');
  const [qty, setQty] = useState('');
  const [reason, setReason] = useState('');
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => { setQty(''); setReason(''); setNote(''); setError(''); setDirection('OUT'); }, [lot?.id]);
  const choices = (reasons.data ?? []).filter((r) => r.direction === 'BOTH' || r.direction === direction);

  const save = async () => {
    if (!lot) return;
    setBusy(true);
    setError('');
    try {
      const n = Number(qty);
      const a = await api<Adjustment>('POST', '/api/inventory/adjustments', { lotId: lot.id, qtyDelta: direction === 'IN' ? n : -n, reasonCode: reason, note: note.trim() || undefined });
      queryClient.invalidateQueries({ queryKey: ['adjustments'] });
      onDone?.(a);
      onClose();
    } catch (e) { setError(errorMessage(e)); } finally { setBusy(false); }
  };

  return (
    <Dialog open={!!lot} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>Adjust lot {lot?.scanCode ?? lot?.id}</DialogTitle>
      <DialogContent>
        <Typography color="text.secondary" sx={{ mb: 2 }}>{lot?.sku}: {lot?.qty} on hand</Typography>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <Stack spacing={2}>
          <ToggleButtonGroup exclusive size="small" value={direction} onChange={(_, v) => { if (v) { setDirection(v); setReason(''); } }}>
            <ToggleButton value="OUT">Remove</ToggleButton>
            <ToggleButton value="IN">Add</ToggleButton>
          </ToggleButtonGroup>
          <TextField label="Quantity (base units)" value={qty} onChange={(e) => setQty(e.target.value.replace(/\D/g, ''))} />
          <TextField select label="Reason" value={reason} onChange={(e) => setReason(e.target.value)}>
            {choices.map((r) => <MenuItem key={r.code} value={r.code}>{r.code}: {r.description}</MenuItem>)}
          </TextField>
          <TextField label="Note" value={note} onChange={(e) => setNote(e.target.value)} multiline />
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="contained" disabled={busy || !Number(qty) || !reason} onClick={save}>Adjust</Button>
      </DialogActions>
    </Dialog>
  );
}

function AdjustmentsTable({ rows, actions }: { rows: Adjustment[]; actions?: (a: Adjustment) => React.ReactNode }) {
  return (
    <Table size="small">
      <TableHead>
        <TableRow>
          <TableCell>When</TableCell><TableCell>SKU</TableCell><TableCell>Lot</TableCell><TableCell>Location</TableCell><TableCell>Change</TableCell>
          <TableCell>Value</TableCell><TableCell>Reason</TableCell><TableCell>By</TableCell><TableCell>Status</TableCell>{actions && <TableCell />}
        </TableRow>
      </TableHead>
      <TableBody>
        {rows.length === 0 && <TableRow><TableCell colSpan={10}>None.</TableCell></TableRow>}
        {rows.map((a) => (
          <TableRow key={a.id}>
            <TableCell>{when(a.postedAt ?? a.createdAt)}</TableCell><TableCell>{a.sku}</TableCell><TableCell>{a.lotScanCode ?? a.lotId}</TableCell>
            <TableCell>{a.storageName ?? '–'}</TableCell><TableCell><b>{signed(a.qtyDelta)}</b> ({a.qtyBefore} → {a.qtyAfter ?? a.qtyBefore + a.qtyDelta})</TableCell>
            <TableCell>{money(a.value)}</TableCell>
            <TableCell>{a.reasonCode}{a.note ? `: ${a.note}` : ''}</TableCell>
            <TableCell>{a.requestedByName}{a.decidedByName ? ` / ${a.decidedByName}` : ''}</TableCell>
            <TableCell><Chip size="small" label={a.status.replace('_', ' ').toLowerCase()} color={a.status === 'POSTED' ? 'success' : a.status === 'REJECTED' ? 'default' : 'warning'} /></TableCell>
            {actions && <TableCell>{actions(a)}</TableCell>}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** Adjustments waiting for approval, and the latest ones. */
export default function AdjustmentsPage({ setNotification }: BaseProps) {
  const { can } = useAuth();
  const queryClient = useQueryClient();
  const [error, setError] = useState('');
  const pending = useQuery({ queryKey: ['adjustments', 'pending'], queryFn: () => api<Adjustment[]>('GET', '/api/inventory/adjustments?status=PENDING_APPROVAL') });
  const recent = useQuery({ queryKey: ['adjustments', 'all'], queryFn: () => api<Adjustment[]>('GET', '/api/inventory/adjustments') });

  const decide = async (a: Adjustment, approve: boolean) => {
    setError('');
    try {
      await api('PUT', `/api/inventory/adjustments/${a.id}/${approve ? 'approve' : 'reject'}`, {});
      setNotification(`${approve ? 'Approved' : 'Rejected'} the ${a.sku} adjustment`);
      queryClient.invalidateQueries({ queryKey: ['adjustments'] });
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Page>
      <PanelBar title="Adjustments"><span /></PanelBar>
      {error && <Alert severity="error" onClose={() => setError('')} sx={{ mb: 2 }}>{error}</Alert>}
      <Paper sx={{ p: 2, mb: 2 }}>
        <Typography variant="h6">Waiting for approval</Typography>
        <AdjustmentsTable
          rows={pending.data ?? []}
          actions={can('APPROVE_ADJUSTMENTS') ? (a) => (
            <Stack direction="row" spacing={1}>
              <Button size="small" variant="contained" onClick={() => decide(a, true)}>Approve</Button>
              <Button size="small" onClick={() => decide(a, false)}>Reject</Button>
            </Stack>
          ) : undefined}
        />
      </Paper>
      <Paper sx={{ p: 2 }}>
        <Typography variant="h6">Latest</Typography>
        <AdjustmentsTable rows={(recent.data ?? []).filter((a) => a.status !== 'PENDING_APPROVAL').slice(0, 100)} />
      </Paper>
    </Page>
  );
}

/** The reasons editor (Settings). */
export function AdjustmentReasonsEditor({ setNotification }: BaseProps) {
  const reasons = useReasons(true);
  const queryClient = useQueryClient();
  const blank: AdjustmentReason = { code: '', description: '', direction: 'OUT', requiresApproval: false, active: true };
  const [form, setForm] = useState<AdjustmentReason>(blank);
  const [error, setError] = useState('');

  const save = async (r: AdjustmentReason) => {
    setError('');
    try {
      await api('PUT', `/api/adjustment-reasons/${encodeURIComponent(r.code.trim())}`, r);
      setNotification(`Saved reason ${r.code.trim().toUpperCase()}`);
      setForm(blank);
      queryClient.invalidateQueries({ queryKey: ['adjustment-reasons'] });
    } catch (e) { setError(errorMessage(e)); }
  };

  return (
    <Paper sx={{ mt: 2, width: 900, p: 2 }}>
      <Typography variant="h6">Adjustment reasons</Typography>
      {error && <Alert severity="error" onClose={() => setError('')} sx={{ my: 1 }}>{error}</Alert>}
      <Table size="small">
        <TableHead><TableRow><TableCell>Code</TableCell><TableCell>Description</TableCell><TableCell>Direction</TableCell><TableCell>Always needs approval</TableCell><TableCell>Active</TableCell></TableRow></TableHead>
        <TableBody>
          {(reasons.data ?? []).map((r) => (
            <TableRow key={r.code} hover sx={{ cursor: 'pointer' }} onClick={() => setForm(r)}>
              <TableCell>{r.code}</TableCell><TableCell>{r.description}</TableCell><TableCell>{r.direction.toLowerCase()}</TableCell>
              <TableCell>{r.requiresApproval ? 'yes' : ''}</TableCell><TableCell>{r.active ? 'yes' : 'retired'}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <Stack direction="row" spacing={1} sx={{ mt: 2, alignItems: 'center' }}>
        <TextField size="small" label="Code" value={form.code} onChange={(e) => setForm({ ...form, code: e.target.value.toUpperCase() })} sx={{ width: 160 }} />
        <TextField size="small" label="Description" value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} sx={{ flexGrow: 1 }} />
        <TextField select size="small" label="Direction" value={form.direction} onChange={(e) => setForm({ ...form, direction: e.target.value })} sx={{ width: 120 }}>
          <MenuItem value="OUT">Out</MenuItem><MenuItem value="IN">In</MenuItem><MenuItem value="BOTH">Both</MenuItem>
        </TextField>
        <FormControlLabel control={<Checkbox checked={!!form.requiresApproval} onChange={(e) => setForm({ ...form, requiresApproval: e.target.checked })} />} label="Approval" />
        <FormControlLabel control={<Checkbox checked={form.active !== false} onChange={(e) => setForm({ ...form, active: e.target.checked })} />} label="Active" />
        <Button variant="contained" disabled={!form.code.trim() || !form.description.trim()} onClick={() => save(form)}>Save</Button>
      </Stack>
    </Paper>
  );
}

/** Posted adjustments by reason, SKU and person (Reports). */
export function AdjustmentsReport({ warehouses }: { warehouses: Warehouse[] }) {
  const today = new Date().toISOString().slice(0, 10);
  const monthAgo = new Date(Date.now() - 30 * 86400000).toISOString().slice(0, 10);
  const [warehouseId, setWarehouseId] = useState(0);
  const [start, setStart] = useState(monthAgo);
  const [end, setEnd] = useState(today);
  const url = `/api/reports/adjustments?warehouseId=${warehouseId}&startDate=${start}&endDate=${end}`;
  const rows = useQuery({ queryKey: ['adjustments', 'report', url], queryFn: () => api<AdjustmentReportRow[]>('GET', url) });
  const total = (rows.data ?? []).reduce((s, r) => s + (r.netValue ?? 0), 0);

  return (
    <Box>
      <Stack direction="row" spacing={2} sx={{ mb: 2, alignItems: 'center' }}>
        <FormControl size="small" sx={{ minWidth: 180 }}>
          <InputLabel id="adj-warehouse">Warehouse</InputLabel>
          <Select labelId="adj-warehouse" label="Warehouse" value={warehouseId} onChange={(e) => setWarehouseId(Number(e.target.value))}>
            <MenuItem value={0}>All</MenuItem>
            {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
          </Select>
        </FormControl>
        <TextField size="small" type="date" label="From" value={start} onChange={(e) => setStart(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <TextField size="small" type="date" label="To" value={end} onChange={(e) => setEnd(e.target.value)} slotProps={{ inputLabel: { shrink: true } }} />
        <Button href={`${url}&format=csv`}>CSV</Button>
      </Stack>
      {rows.error && <Alert severity="error">{errorMessage(rows.error)}</Alert>}
      <Table size="small">
        <TableHead>
          <TableRow><TableCell>Reason</TableCell><TableCell>SKU</TableCell><TableCell>Item</TableCell><TableCell>By</TableCell><TableCell>Count</TableCell><TableCell>In</TableCell><TableCell>Out</TableCell><TableCell>Net</TableCell><TableCell>Net value</TableCell></TableRow>
        </TableHead>
        <TableBody>
          {(rows.data ?? []).map((r, i) => (
            <TableRow key={i}>
              <TableCell>{r.reasonCode}</TableCell><TableCell>{r.sku}</TableCell><TableCell>{r.itemName}</TableCell><TableCell>{r.userName}</TableCell>
              <TableCell>{r.adjustments}</TableCell><TableCell>{r.unitsIn}</TableCell><TableCell>{r.unitsOut}</TableCell><TableCell>{signed(r.netUnits)}</TableCell>
              <TableCell>{money(r.netValue)}</TableCell>
            </TableRow>
          ))}
          <TableRow><TableCell colSpan={8}><b>Total</b></TableCell><TableCell><b>{money(total)}</b></TableCell></TableRow>
        </TableBody>
      </Table>
    </Box>
  );
}
