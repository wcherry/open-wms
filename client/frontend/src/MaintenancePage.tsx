import React, { useEffect, useState } from 'react';
import {
  Alert, Box, Button, Chip, Dialog, DialogActions, DialogContent, DialogTitle, FormControl, InputLabel, MenuItem,
  Paper, Select, Stack, TextField, Typography,
} from '@mui/material';
import PhotoCameraIcon from '@mui/icons-material/PhotoCamera';
import { BaseProps, MaintenanceIssue, Warehouse, WorkerSummary } from './schema';
import { api, errorMessage, fetchAll } from './service';
import { formatShortDateTime } from './helper';
import BasicTable from './components/BasicTable';
import Title from './components/Title';
import Page from './components/Page';

const ISSUE_TYPES = ['EQUIPMENT', 'FACILITY', 'DOCK', 'SAFETY', 'OTHER'];
const PRIORITIES = ['LOW', 'MEDIUM', 'HIGH', 'CRITICAL'];
const STATUSES = ['ALL', 'OPEN', 'ASSIGNED', 'RESOLVED'];

function StatusChip({ status }: { status: string }) {
  const color = status === 'RESOLVED' ? 'success' : status === 'ASSIGNED' ? 'info' : 'warning';
  return <Chip size="small" color={color} label={status} />;
}

type NewIssue = { warehouseId: number, issueType: string, priority: string, description: string, photo?: File };

/** Reports a new issue, with an optional photo. */
function ReportIssueDialog({ show, warehouses, onClose, setNotification }: {
  show: boolean, warehouses: Warehouse[], onClose: (created: boolean) => void, setNotification: (m: string) => void,
}) {
  const blank = (): NewIssue => ({ warehouseId: warehouses[0]?.id ?? 0, issueType: 'EQUIPMENT', priority: 'MEDIUM', description: '' });
  const [issue, setIssue] = useState<NewIssue>(blank());
  const [error, setError] = useState('');

  useEffect(() => {
    if (show) {
      setIssue(blank());
      setError('');
    }
  }, [show, warehouses]);

  const save = async () => {
    try {
      const created = await api<{ id: number }>('POST', '/api/maintenance', {
        warehouseId: issue.warehouseId, issueType: issue.issueType, priority: issue.priority, description: issue.description,
      });
      if (issue.photo) await api('PUT', `/api/maintenance/${created.id}/photo`, issue.photo);
      setNotification(`Reported issue ${created.id}`);
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <Dialog open={show} maxWidth="sm" fullWidth onClose={() => onClose(false)}>
      <DialogTitle>Report a maintenance issue</DialogTitle>
      <DialogContent dividers>
        <Stack spacing={2} sx={{ mt: 1 }}>
          <FormControl>
            <InputLabel id="issue-warehouse">Warehouse</InputLabel>
            <Select labelId="issue-warehouse" label="Warehouse" value={issue.warehouseId || ''} onChange={(e) => setIssue({ ...issue, warehouseId: Number(e.target.value) })}>
              {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
            </Select>
          </FormControl>
          <Stack direction="row" spacing={2}>
            <FormControl fullWidth>
              <InputLabel id="issue-type">Type</InputLabel>
              <Select labelId="issue-type" label="Type" value={issue.issueType} onChange={(e) => setIssue({ ...issue, issueType: e.target.value })}>
                {ISSUE_TYPES.map((t) => <MenuItem key={t} value={t}>{t}</MenuItem>)}
              </Select>
            </FormControl>
            <FormControl fullWidth>
              <InputLabel id="issue-priority">Priority</InputLabel>
              <Select labelId="issue-priority" label="Priority" value={issue.priority} onChange={(e) => setIssue({ ...issue, priority: e.target.value })}>
                {PRIORITIES.map((p) => <MenuItem key={p} value={p}>{p}</MenuItem>)}
              </Select>
            </FormControl>
          </Stack>
          <TextField label="What's wrong?" multiline minRows={3} value={issue.description} onChange={(e) => setIssue({ ...issue, description: e.target.value })} />
          <Button component="label" variant="outlined" startIcon={<PhotoCameraIcon />}>
            {issue.photo ? issue.photo.name : 'Attach a photo'}
            <input hidden type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => setIssue({ ...issue, photo: e.target.files?.[0] })} />
          </Button>
          {error && <Alert severity="error">{error}</Alert>}
        </Stack>
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onClose(false)}>Cancel</Button>
        <Button variant="contained" disabled={!issue.description.trim() || !issue.warehouseId} onClick={save}>Report</Button>
      </DialogActions>
    </Dialog>
  );
}

/** An issue's details, photo, and assigning and resolving it. */
function IssueDialog({ issue, workers, warehouseName, onClose, setNotification }: {
  issue: MaintenanceIssue | null, workers: WorkerSummary[], warehouseName: (id: number) => string,
  onClose: (changed: boolean) => void, setNotification: (m: string) => void,
}) {
  const [assignee, setAssignee] = useState<number | ''>('');
  const [resolver, setResolver] = useState<number | ''>('');
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  const [photoVersion, setPhotoVersion] = useState(0);

  useEffect(() => {
    setAssignee(issue?.assignedTo ?? '');
    setResolver(issue?.assignedTo ?? '');
    setNote('');
    setError('');
  }, [issue]);

  if (!issue) return null;
  const workerName = (id?: number) => {
    const w = workers.find((it) => it.id === id);
    return w ? `${w.firstName} ${w.lastName}` : id ? `Worker ${id}` : '–';
  };
  const act = async (action: () => Promise<unknown>, message: string) => {
    try {
      await action();
      setNotification(message);
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const uploadPhoto = async (file?: File) => {
    if (!file) return;
    try {
      await api('PUT', `/api/maintenance/${issue.id}/photo`, file);
      issue.hasPhoto = true;
      setPhotoVersion((v) => v + 1);
      setNotification('Photo saved');
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const open = issue.status !== 'RESOLVED';
  const workerSelect = (label: string, value: number | '', set: (v: number) => void) => (
    <FormControl sx={{ minWidth: 220 }}>
      <InputLabel id={`${label}-label`}>{label}</InputLabel>
      <Select labelId={`${label}-label`} label={label} value={value} onChange={(e) => set(Number(e.target.value))}>
        {workers.map((w) => <MenuItem key={w.id} value={w.id}>{w.firstName} {w.lastName}</MenuItem>)}
      </Select>
    </FormControl>
  );

  return (
    <Dialog open maxWidth="md" fullWidth onClose={() => onClose(false)}>
      <DialogTitle>
        <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
          <span>Issue {issue.id} · {issue.issueType}</span><StatusChip status={issue.status} /><Chip size="small" label={issue.priority} />
        </Stack>
      </DialogTitle>
      <DialogContent dividers>
        <Typography sx={{ mb: 1 }}>{issue.description}</Typography>
        <Typography variant="body2" color="text.secondary">
          {warehouseName(issue.warehouseId)} · reported {formatShortDateTime(issue.createdAt as Date)}
          {issue.assignedTo ? ` · assigned to ${workerName(issue.assignedTo)}` : ''}
          {issue.resolvedAt ? ` · resolved ${formatShortDateTime(issue.resolvedAt)} by ${workerName(issue.resolvedBy)}` : ''}
        </Typography>
        {issue.resolvedNotes && <Typography sx={{ mt: 1 }}>Resolution: {issue.resolvedNotes}</Typography>}
        <Box sx={{ my: 2 }}>
          {issue.hasPhoto
            ? <img alt={`Issue ${issue.id}`} src={`/api/maintenance/${issue.id}/photo?v=${photoVersion}`} style={{ maxWidth: '100%', maxHeight: 360 }} />
            : <Typography variant="body2" color="text.secondary">No photo.</Typography>}
          <Button component="label" size="small" startIcon={<PhotoCameraIcon />} sx={{ ml: 1 }}>
            {issue.hasPhoto ? 'Replace photo' : 'Add photo'}
            <input hidden type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => uploadPhoto(e.target.files?.[0])} />
          </Button>
        </Box>
        {open && (
          <Stack spacing={2}>
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
              {workerSelect('Assign to', assignee, setAssignee)}
              <Button variant="contained" disabled={assignee === ''}
                onClick={() => act(() => api('PUT', `/api/maintenance/${issue.id}/assign`, { assignee }), `Assigned issue ${issue.id}`)}>Assign</Button>
            </Stack>
            <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
              {workerSelect('Resolved by', resolver, setResolver)}
              <TextField label="What was done" value={note} onChange={(e) => setNote(e.target.value)} sx={{ flexGrow: 1 }} />
              <Button variant="contained" color="success" disabled={resolver === '' || !note.trim()}
                onClick={() => act(() => api('PUT', `/api/maintenance/${issue.id}/resolve`, { resolver, note }), `Resolved issue ${issue.id}`)}>Resolve</Button>
            </Stack>
          </Stack>
        )}
        {error && <Alert severity="error" sx={{ mt: 2 }}>{error}</Alert>}
      </DialogContent>
      <DialogActions><Button onClick={() => onClose(false)}>Close</Button></DialogActions>
    </Dialog>
  );
}

export default function MaintenancePage({ setNotification }: BaseProps) {
  const [issues, setIssues] = useState<MaintenanceIssue[]>([]);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [workers, setWorkers] = useState<WorkerSummary[]>([]);
  const [warehouseId, setWarehouseId] = useState(0);
  const [status, setStatus] = useState('OPEN');
  const [loading, setLoading] = useState(true);
  const [showReport, setShowReport] = useState(false);
  const [selected, setSelected] = useState<MaintenanceIssue | null>(null);

  const refresh = async () => {
    setLoading(true);
    setIssues(await fetchAll('/api/maintenance', { warehouseId, status }));
    setLoading(false);
  };

  useEffect(() => {
    fetchAll('/api/warehouses').then(setWarehouses);
    fetchAll('/api/warehouses/0/workers').then(setWorkers);
  }, []);
  useEffect(() => { refresh(); }, [warehouseId, status]);

  const warehouseName = (id: number) => warehouses.find((w) => w.id === id)?.name ?? `Warehouse ${id}`;
  const workerName = (id?: number) => {
    const w = workers.find((it) => it.id === id);
    return w ? `${w.firstName} ${w.lastName}` : '';
  };

  const headers = [
    { id: 'id', label: '#' },
    { id: 'createdAt', label: 'Reported', format: (v: Date) => formatShortDateTime(v) },
    { id: 'warehouseId', label: 'Warehouse', format: warehouseName },
    { id: 'issueType', label: 'Type' },
    { id: 'priority', label: 'Priority' },
    { id: 'description', label: 'Description' },
    { id: 'status', label: 'Status', format: (v: string) => <StatusChip status={v} /> },
    { id: 'assignedTo', label: 'Assigned to', format: workerName },
    { id: 'hasPhoto', label: 'Photo', format: (v: boolean) => (v ? <PhotoCameraIcon fontSize="small" /> : '') },
  ];

  return (
    <Page display="column" width="calc(100% - 360px)">
      <ReportIssueDialog show={showReport} warehouses={warehouses} setNotification={setNotification}
        onClose={(created) => { setShowReport(false); if (created) refresh(); }} />
      <IssueDialog issue={selected} workers={workers} warehouseName={warehouseName} setNotification={setNotification}
        onClose={(changed) => { setSelected(null); if (changed) refresh(); }} />
      <Paper sx={{ mt: 2 }}>
        <Title>Maintenance Issues</Title>
        <Stack direction="row" spacing={2} sx={{ p: 2, alignItems: 'center' }}>
          <FormControl sx={{ minWidth: 180 }}>
            <InputLabel id="m-warehouse">Warehouse</InputLabel>
            <Select labelId="m-warehouse" label="Warehouse" value={warehouseId} onChange={(e) => setWarehouseId(Number(e.target.value))}>
              <MenuItem value={0}>All</MenuItem>
              {warehouses.map((w) => <MenuItem key={w.id} value={w.id}>{w.name}</MenuItem>)}
            </Select>
          </FormControl>
          <FormControl sx={{ minWidth: 160 }}>
            <InputLabel id="m-status">Status</InputLabel>
            <Select labelId="m-status" label="Status" value={status} onChange={(e) => setStatus(e.target.value)}>
              {STATUSES.map((s) => <MenuItem key={s} value={s}>{s === 'ALL' ? 'All' : s}</MenuItem>)}
            </Select>
          </FormControl>
          <span style={{ flexGrow: 1 }} />
          <Button variant="contained" onClick={() => setShowReport(true)}>Report issue</Button>
        </Stack>
        <BasicTable headers={headers} data={issues} loading={loading} refreshData={refresh} onRowClick={setSelected} />
      </Paper>
    </Page>
  );
}
