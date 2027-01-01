import React, { useEffect, useState } from 'react';
import { useWarehouses } from './queries';
import { Box, Button, Stack, TextField, Typography } from '@mui/material';
import PhotoCameraIcon from '@mui/icons-material/PhotoCamera';
import { useQuery } from '@tanstack/react-query';
import type { Mantainance as MaintenanceIssue, Warehouse, WorkerSummary } from './api-types';
import { api, errorMessage } from './service';
import Page from './components/Page';
import {
  DataTable, DateTime, DetailDialog, ErrorAlert, FormDialog, KeyValueList, PageHeader, SelectField, StatusChip, WarehouseSelect,
  humanizeTitle, useNotify, type Column,
} from './ui';

const ISSUE_TYPES = ['EQUIPMENT', 'FACILITY', 'DOCK', 'SAFETY', 'OTHER'] as const;
const PRIORITIES = ['LOW', 'MEDIUM', 'HIGH', 'CRITICAL'] as const;
const PHOTO_TYPES = 'image/jpeg,image/png,image/webp';

type NewIssue = { warehouseId: number | null; issueType: string; priority: string; description: string; photo?: File };

/** Reports a new issue, with an optional photo. */
function ReportIssueDialog({ open, warehouses, onClose }: { open: boolean; warehouses: Warehouse[]; onClose: (created: boolean) => void }) {
  const notify = useNotify();
  const blank = (): NewIssue => ({ warehouseId: warehouses[0]?.id ?? null, issueType: 'EQUIPMENT', priority: 'MEDIUM', description: '' });
  const [issue, setIssue] = useState<NewIssue>(blank);
  useEffect(() => { if (open) setIssue(blank()); }, [open, warehouses]);

  const save = async () => {
    const created = await api<{ id: number }>('POST', '/api/maintenance', {
      warehouseId: issue.warehouseId, issueType: issue.issueType, priority: issue.priority, description: issue.description.trim(),
    });
    if (issue.photo) await api('PUT', `/api/maintenance/${created.id}/photo`, issue.photo);
    notify(`Reported issue ${created.id}`);
    onClose(true);
  };

  return (
    <FormDialog open={open} onClose={() => onClose(false)} title="Report a maintenance issue" submitLabel="Report issue" onSubmit={save}
      submitDisabled={!issue.description.trim() || !issue.warehouseId}>
      <TextField label="What's wrong?" multiline minRows={3} required value={issue.description} onChange={(e) => setIssue({ ...issue, description: e.target.value })} />
      <WarehouseSelect value={issue.warehouseId} onChange={(id) => setIssue({ ...issue, warehouseId: id })} required fullWidth size="medium" />
      <Stack direction="row" spacing={2}>
        <SelectField label="Type" value={issue.issueType} onChange={(v) => v && setIssue({ ...issue, issueType: v })} options={ISSUE_TYPES} fullWidth size="medium" />
        <SelectField label="Priority" value={issue.priority} onChange={(v) => v && setIssue({ ...issue, priority: v })} options={PRIORITIES} fullWidth size="medium" />
      </Stack>
      <Box>
        <Button component="label" variant="outlined" startIcon={<PhotoCameraIcon />}>
          {issue.photo ? issue.photo.name : 'Attach a photo'}
          <input hidden type="file" accept={PHOTO_TYPES} onChange={(e) => setIssue({ ...issue, photo: e.target.files?.[0] })} />
        </Button>
      </Box>
    </FormDialog>
  );
}

/** An issue's details and photo, and assigning and resolving it. */
function IssueDialog({ issue, workers, warehouseName, onClose }: {
  issue: MaintenanceIssue | null; workers: WorkerSummary[]; warehouseName: (id: number) => string; onClose: (changed: boolean) => void;
}) {
  const notify = useNotify();
  const [assignee, setAssignee] = useState<number | null>(null);
  const [resolver, setResolver] = useState<number | null>(null);
  const [note, setNote] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [photoVersion, setPhotoVersion] = useState(0);

  useEffect(() => {
    setAssignee(issue?.assignedTo ?? null);
    setResolver(issue?.assignedTo ?? null);
    setNote('');
    setError(null);
  }, [issue]);

  if (!issue) return null;
  const workerName = (id?: number | null) => {
    const w = workers.find((it) => it.id === id);
    return w ? `${w.firstName} ${w.lastName}` : id ? `Worker ${id}` : null;
  };
  const workerOptions = workers.map((w) => ({ value: w.id as number, label: `${w.firstName} ${w.lastName}` }));
  const act = async (action: () => Promise<unknown>, message: string) => {
    setBusy(true);
    try {
      await action();
      notify(message);
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  const uploadPhoto = async (file?: File) => {
    if (!file) return;
    try {
      await api('PUT', `/api/maintenance/${issue.id}/photo`, file);
      issue.hasPhoto = true;
      setPhotoVersion((v) => v + 1);
      notify('Photo saved');
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const open = issue.status !== 'RESOLVED';

  return (
    <DetailDialog open maxWidth="md" onClose={() => onClose(false)} title={`Issue ${issue.id}: ${humanizeTitle(issue.issueType)}`}
      status={<StatusChip status={issue.status} kind="maintenance" />}>
        <Stack spacing={2}>
          <Typography>{issue.description}</Typography>
          <KeyValueList columns={3} items={[
            { label: 'Warehouse', value: warehouseName(issue.warehouseId) },
            { label: 'Priority', value: humanizeTitle(issue.priority) },
            { label: 'Reported', value: <DateTime value={issue.createdAt as unknown as string} warehouseId={issue.warehouseId} /> },
            { label: 'Assigned to', value: workerName(issue.assignedTo) },
            { label: 'Resolved', value: issue.resolvedAt ? <DateTime value={issue.resolvedAt as unknown as string} warehouseId={issue.warehouseId} /> : null },
            { label: 'Resolved by', value: workerName(issue.resolvedBy) },
          ]} />
          {issue.resolvedNotes && <Typography>Resolution: {issue.resolvedNotes}</Typography>}
          <Box>
            {issue.hasPhoto
              ? <img alt={`Photo of issue ${issue.id}`} src={`/api/maintenance/${issue.id}/photo?v=${photoVersion}`} style={{ maxWidth: '100%', maxHeight: 360, display: 'block' }} />
              : <Typography variant="body2" color="text.secondary">No photo.</Typography>}
            <Button component="label" size="small" startIcon={<PhotoCameraIcon />} sx={{ mt: 1 }}>
              {issue.hasPhoto ? 'Replace photo' : 'Add photo'}
              <input hidden type="file" accept={PHOTO_TYPES} onChange={(e) => uploadPhoto(e.target.files?.[0])} />
            </Button>
          </Box>
          {open && (
            <>
              <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
                <SelectField label="Assign to" value={assignee} onChange={setAssignee} options={workerOptions} minWidth={220} />
                <Button variant="outlined" disabled={assignee === null || busy}
                  onClick={() => act(() => api('PUT', `/api/maintenance/${issue.id}/assign`, { assignee }), `Assigned issue ${issue.id}`)}>Assign</Button>
              </Stack>
              <Stack direction="row" spacing={2} sx={{ alignItems: 'center' }}>
                <SelectField label="Resolved by" value={resolver} onChange={setResolver} options={workerOptions} minWidth={220} />
                <TextField size="small" label="What was done" value={note} onChange={(e) => setNote(e.target.value)} sx={{ flexGrow: 1 }} />
                <Button variant="contained" disabled={resolver === null || !note.trim() || busy}
                  onClick={() => act(() => api('PUT', `/api/maintenance/${issue.id}/resolve`, { resolver, note: note.trim() }), `Resolved issue ${issue.id}`)}>Resolve</Button>
              </Stack>
            </>
          )}
          <ErrorAlert error={error} onClose={() => setError(null)} />
        </Stack>
    </DetailDialog>
  );
}

/** Operations → Maintenance: equipment and facility issues, from reported to resolved. */
export default function MaintenancePage() {
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [status, setStatus] = useState<string | null>('OPEN');
  const [reporting, setReporting] = useState(false);
  const [selected, setSelected] = useState<MaintenanceIssue | null>(null);

  const warehouses = useWarehouses();
  const workers = useQuery({ queryKey: ['workers', 0], queryFn: () => api<WorkerSummary[]>('GET', '/api/warehouses/0/workers') });
  const issues = useQuery({
    queryKey: ['maintenance', warehouseId ?? 0, status ?? 'ALL'],
    queryFn: () => api<MaintenanceIssue[]>('GET', `/api/maintenance?warehouseId=${warehouseId ?? 0}&status=${status ?? 'ALL'}`),
  });

  const warehouseName = (id: number) => warehouses.data?.find((w) => w.id === id)?.name ?? `Warehouse ${id}`;
  const workerName = (id?: number | null) => {
    const w = workers.data?.find((it) => it.id === id);
    return w ? `${w.firstName} ${w.lastName}` : '';
  };
  const columns: Column<MaintenanceIssue>[] = [
    { id: 'id', header: 'Issue', numeric: true, sortable: true },
    { id: 'createdAt', header: 'Reported', sortable: true, sortValue: (i) => String(i.createdAt ?? ''), cell: (i) => <DateTime value={i.createdAt as unknown as string} warehouseId={i.warehouseId} /> },
    { id: 'warehouseId', header: 'Warehouse', cell: (i) => warehouseName(i.warehouseId) },
    { id: 'issueType', header: 'Type', sortable: true, cell: (i) => humanizeTitle(i.issueType) },
    { id: 'priority', header: 'Priority', sortable: true, sortValue: (i) => PRIORITIES.indexOf(i.priority as typeof PRIORITIES[number]), cell: (i) => humanizeTitle(i.priority) },
    { id: 'description', header: 'Description' },
    { id: 'status', header: 'Status', cell: (i) => <StatusChip status={i.status} kind="maintenance" /> },
    { id: 'assignedTo', header: 'Assigned to', cell: (i) => workerName(i.assignedTo) },
    { id: 'hasPhoto', header: 'Photo', align: 'center', cell: (i) => (i.hasPhoto ? <PhotoCameraIcon fontSize="small" titleAccess="Has a photo" /> : null) },
  ];

  const refresh = () => { void issues.refetch(); };
  return (
    <Page>
      <ReportIssueDialog open={reporting} warehouses={warehouses.data ?? []} onClose={(created) => { setReporting(false); if (created) refresh(); }} />
      <IssueDialog issue={selected} workers={workers.data ?? []} warehouseName={warehouseName} onClose={(changed) => { setSelected(null); if (changed) refresh(); }} />
      <PageHeader title="Maintenance issues" actions={<Button variant="contained" onClick={() => setReporting(true)}>Report issue</Button>}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <SelectField label="Status" value={status} onChange={setStatus} none="Any status" options={['OPEN', 'ASSIGNED', 'RESOLVED']} />
      </PageHeader>
      <DataTable<MaintenanceIssue>
        label="Maintenance issues"
        columns={columns}
        rows={issues.data}
        rowKey={(i) => i.id}
        loading={issues.isPending}
        error={issues.error}
        onRetry={refresh}
        empty={status === 'OPEN' ? 'No open issues.' : 'No issues match these filters.'}
        onRowClick={setSelected}
        rowLabel={(i) => `issue ${i.id}`}
        rowTone={(i) => (i.priority === 'CRITICAL' && i.status !== 'RESOLVED' ? 'danger' : undefined)}
        defaultSort={{ id: 'createdAt', direction: 'desc' }}
        maxHeight="70vh"
      />
    </Page>
  );
}
