import React, { useEffect, useState } from 'react';
import { Autocomplete, Button, Stack, TextField, Typography } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import type { User as AuthUser, Worker, WorkerSummary } from './api-types';

/** Settings by warehouse, then by name. */
type Dictionary<T> = Record<string, T>;
import { api } from './service';
import { formatPhoneNumberLive, getDict } from './helper';
import { useAuth } from './auth';
import { DetailDialog, FormDialog, KeyValueList, SelectField, WarehouseSelect, useNotify } from './ui';

const SKILLS = ['Forklift', 'Pallet jack', 'Maintenance'];
const SHIFTS = [{ n: 1, name: 'Daytime' }, { n: 2, name: 'Swing' }, { n: 3, name: 'Overnight' }];

interface WorkerDetailsModalProps {
  /** The worker to show, or null to add one. */
  value: WorkerSummary | null;
  show: boolean;
  /** `changed` when a worker was added. */
  onClose: (changed: boolean) => void;
  /** Register a handheld for the worker shown. */
  onRegister?: (worker: WorkerSummary) => void;
}

/**
 * A worker: adding one from a user account, or the facts of one. A worker's name and email are
 * the user account's; the server has no update for a worker yet (known-issues.md), so an
 * existing worker is shown, not edited.
 */
export default function WorkerDetailsModal({ value, show, onClose, onRegister }: WorkerDetailsModalProps) {
  if (value) {
    return (
      <DetailDialog open={show} onClose={() => onClose(false)} maxWidth="sm" title={`Worker ${value.username}`}
        actions={onRegister && <Button onClick={() => onRegister(value)}>Register a handheld</Button>}>
        <KeyValueList columns={2} items={[
          { label: 'Name', value: [value.firstName, value.lastName].filter(Boolean).join(' ') },
          { label: 'Email', value: value.emailAddress },
          { label: 'Phone', value: value.phoneNumber },
          { label: 'Role', value: value.role },
          { label: 'Warehouse', value: value.warehouse },
          { label: 'Shift', value: value.shift },
          { label: 'Skills', value: value.skills },
          { label: 'Badge', value: value.badgeCode ? 'Registered' : 'None yet', copy: value.badgeCode ?? undefined },
        ]} />
      </DetailDialog>
    );
  }
  return <AddWorkerDialog show={show} onClose={onClose} />;
}

function AddWorkerDialog({ show, onClose }: { show: boolean; onClose: (changed: boolean) => void }) {
  const notify = useNotify();
  const { can } = useAuth();
  const [userId, setUserId] = useState<number | null>(null);
  const [phone, setPhone] = useState('');
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [shift, setShift] = useState<number | null>(1);
  const [skills, setSkills] = useState<string[]>([]);
  const users = useQuery({ queryKey: ['users', 'workers'], enabled: show, queryFn: () => api<AuthUser[]>('GET', '/api/users?filter=workers') });
  const settings = useQuery({ queryKey: ['settings', 'warehouse'], enabled: show, queryFn: () => api<Dictionary<Dictionary<string>>>('GET', '/api/settings/warehouse') });
  useEffect(() => { if (show) { setUserId(null); setPhone(''); setShift(1); setSkills([]); } }, [show]);
  const user = users.data?.find((u) => u.id === userId);

  const save = async () => {
    const worker: Worker = {
      firstName: user?.firstName ?? '', lastName: user?.lastName ?? '', emailAddress: user?.emailAddress ?? '',
      phoneNumber: phone, skills: skills.join(','), defaultWarehouseId: warehouseId!, defaultShiftNumber: shift!, userId: userId!, defaultRole: 'worker',
    } as Worker;
    await api('POST', '/api/workers', worker);
    notify(`Added ${user?.username ?? 'the worker'} as a worker`);
    onClose(true);
  };
  const hours = (n: number) => {
    const w = String(warehouseId ?? 0);
    const from = getDict(settings.data ?? null, w, `shift_${n}_start_time`);
    const to = getDict(settings.data ?? null, w, `shift_${n}_end_time`);
    return from && to ? ` ${from}–${to}` : '';
  };

  return (
    <FormDialog open={show} onClose={() => onClose(false)} title="Add a worker" submitLabel="Add worker" onSubmit={save} closeOnSuccess={false}
      submitDisabled={!userId || !warehouseId || !shift || !can('MANAGE_WORKFORCE')}>
      <SelectField label="User" value={userId} onChange={setUserId} required size="medium" fullWidth
        helperText={user ? `${[user.firstName, user.lastName].filter(Boolean).join(' ')} · ${user.emailAddress}` : 'Make the user account on the Users page first.'}
        options={(users.data ?? []).map((u) => ({ value: u.id!, label: u.username }))} />
      <TextField label="Phone number" type="tel" value={phone} onChange={(e) => setPhone(formatPhoneNumberLive(e.target.value))} />
      <Stack direction="row" spacing={2}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst required size="medium" fullWidth />
        <SelectField label="Shift" value={shift} onChange={setShift} required size="medium" fullWidth
          options={SHIFTS.map((s) => ({ value: s.n, label: `${s.name}${hours(s.n)}` }))} />
      </Stack>
      <Autocomplete multiple options={SKILLS} value={skills} onChange={(_, v) => setSkills(v)} freeSolo
        renderInput={(params) => <TextField {...params} label="Skills" placeholder="Add a skill" />} />
      <Typography variant="caption" color="text.secondary">Register the worker's handheld from the list once they are added.</Typography>
    </FormDialog>
  );
}
