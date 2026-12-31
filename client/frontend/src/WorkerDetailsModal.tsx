import React, { useEffect, useState } from 'react';
import { Autocomplete, Button, Stack, Tab, Tabs, TextField, Typography } from '@mui/material';
import { useQuery } from '@tanstack/react-query';
import type { User as AuthUser, Worker, WorkerSummary, WorkerUpdateDto } from './api-types';

/** Settings by warehouse, then by name. */
type Dictionary<T> = Record<string, T>;
import { api } from './service';
import { formatPhoneNumberLive, getDict } from './helper';
import { useAuth } from './auth';
import { PerformanceView } from './LaborPage';
import { DetailDialog, FormDialog, KeyValueList, SelectField, WarehouseSelect, useNotify } from './ui';

const SKILLS = ['Forklift', 'Pallet jack', 'Maintenance'];
const SHIFTS = [{ n: 1, name: 'Daytime' }, { n: 2, name: 'Swing' }, { n: 3, name: 'Overnight' }];

interface WorkerDetailsModalProps {
  /** The worker to change, or null to add one. */
  value: WorkerSummary | null;
  show: boolean;
  /** `changed` when a worker was added or saved. */
  onClose: (changed: boolean) => void;
  /** Register a handheld for the worker shown. */
  onRegister?: (worker: WorkerSummary) => void;
}

/**
 * A worker: adding one from a user account, or changing one's phone, warehouse, shift and
 * skills. Their name and email are the user account's (Admin → Users), so they are shown, not
 * edited. Without MANAGE_WORKFORCE a worker is only shown.
 */
export default function WorkerDetailsModal({ value, show, onClose, onRegister }: WorkerDetailsModalProps) {
  const { can } = useAuth();
  if (value && !can('MANAGE_WORKFORCE')) {
    return (
      <DetailDialog open={show} onClose={() => onClose(false)} maxWidth="sm" title={`Worker ${value.username}`}>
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
  return <WorkerForm value={value} show={show} onClose={onClose} onRegister={onRegister} />;
}

function WorkerForm({ value, show, onClose, onRegister }: WorkerDetailsModalProps) {
  const notify = useNotify();
  const editing = value !== null;
  const [userId, setUserId] = useState<number | null>(null);
  const [phone, setPhone] = useState('');
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [shift, setShift] = useState<number | null>(1);
  const [skills, setSkills] = useState<string[]>([]);
  const [tab, setTab] = useState<'details' | 'performance'>('details');
  const users = useQuery({ queryKey: ['users', 'workers'], enabled: show && !editing, queryFn: () => api<AuthUser[]>('GET', '/api/users?filter=workers') });
  const settings = useQuery({ queryKey: ['settings', 'warehouse'], enabled: show, queryFn: () => api<Dictionary<Dictionary<string>>>('GET', '/api/settings/warehouse') });
  useEffect(() => {
    if (!show) return;
    setTab('details');
    setUserId(value?.userId ?? null);
    setPhone(value?.phoneNumber ?? '');
    setWarehouseId(value?.defaultWarehouseId ?? null);
    setShift(value?.defaultShiftNumber || 1);
    setSkills((value?.skills ?? '').split(',').map((s) => s.trim()).filter(Boolean));
  }, [show, value]);
  const user = users.data?.find((u) => u.id === userId);

  const save = async () => {
    if (value) {
      const change: WorkerUpdateDto = { phoneNumber: phone, defaultWarehouseId: warehouseId!, defaultShiftNumber: shift!, skills: skills.join(',') };
      await api('PUT', `/api/workers/${value.id}`, change);
      notify(`Saved ${value.username}`);
    } else {
      const worker: Worker = {
        firstName: user?.firstName ?? '', lastName: user?.lastName ?? '', emailAddress: user?.emailAddress ?? '',
        phoneNumber: phone, skills: skills.join(','), defaultWarehouseId: warehouseId!, defaultShiftNumber: shift!, userId: userId!, defaultRole: 'worker',
      } as Worker;
      await api('POST', '/api/workers', worker);
      notify(`Added ${user?.username ?? 'the worker'} as a worker`);
    }
    onClose(true);
  };
  const hours = (n: number) => {
    const w = String(warehouseId ?? 0);
    const from = getDict(settings.data ?? null, w, `shift_${n}_start_time`);
    const to = getDict(settings.data ?? null, w, `shift_${n}_end_time`);
    return from && to ? ` ${from}–${to}` : '';
  };

  return (
    <FormDialog open={show} onClose={() => onClose(false)} title={value ? `Worker ${value.username}` : 'Add a worker'}
      submitLabel={value ? 'Save worker' : 'Add worker'} onSubmit={save} closeOnSuccess={false}
      submitDisabled={!userId || !warehouseId || !shift} maxWidth={value ? 'md' : 'sm'}>
      {value && (
        <Tabs value={tab} onChange={(_, t) => setTab(t)} aria-label="Worker">
          <Tab value="details" label="Details" />
          <Tab value="performance" label="Performance" />
        </Tabs>
      )}
      {value && tab === 'performance' ? <PerformanceView warehouseId={0} manage={false} userId={value.userId} /> : <>
      {value ? (
        <Typography>
          {[value.firstName, value.lastName].filter(Boolean).join(' ') || value.username} · {value.emailAddress}
          <Typography component="span" variant="body2" color="text.secondary" sx={{ display: 'block' }}>
            The name and email are the user account's: change them on the Users page.
          </Typography>
        </Typography>
      ) : (
        <SelectField label="User" value={userId} onChange={setUserId} required size="medium" fullWidth
          helperText={user ? `${[user.firstName, user.lastName].filter(Boolean).join(' ')} · ${user.emailAddress}` : 'Make the user account on the Users page first.'}
          options={(users.data ?? []).map((u) => ({ value: u.id!, label: u.username }))} />
      )}
      <TextField label="Phone number" type="tel" value={phone} onChange={(e) => setPhone(formatPhoneNumberLive(e.target.value))} />
      <Stack direction="row" spacing={2}>
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} pickFirst={!editing} required size="medium" fullWidth />
        <SelectField label="Shift" value={shift} onChange={setShift} required size="medium" fullWidth
          options={SHIFTS.map((s) => ({ value: s.n, label: `${s.name}${hours(s.n)}` }))} />
      </Stack>
      <Autocomplete multiple options={SKILLS} value={skills} onChange={(_, v) => setSkills(v)} freeSolo
        renderInput={(params) => <TextField {...params} label="Skills" placeholder="Add a skill" />} />
      {value ? (
        <Stack direction="row" spacing={1} sx={{ alignItems: 'center' }}>
          <Typography variant="body2" color="text.secondary">Badge: {value.badgeCode ? 'registered' : 'none yet'}</Typography>
          {onRegister && <Button onClick={() => onRegister(value)}>Register a handheld</Button>}
        </Stack>
      ) : (
        <Typography variant="caption" color="text.secondary">Register the worker's handheld from the list once they are added.</Typography>
      )}
      </>}
    </FormDialog>
  );
}
