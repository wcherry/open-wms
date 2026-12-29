import React, { useEffect, useState } from 'react';
import { TextField, Typography } from '@mui/material';
import type { WorkerSummary } from './api-types';
import { api } from './service';
import QRCode from './components/QRCode';
import { FormDialog, useNotify } from './ui';

interface UserRegisterModalProps {
  value: WorkerSummary,
  onCancel?: () => void;
  show: boolean;
}

/** Registers a worker's badge on a phone: the PIN and the device id shown in the mobile app's
 * Settings screen. Badge logins are accepted only from that phone. */
export default function UserRegisterModal({ value, onCancel, show }: UserRegisterModalProps) {
  const notify = useNotify();
  const [pin, setPin] = useState('');
  const [deviceId, setDeviceId] = useState('');
  useEffect(() => { setPin(''); setDeviceId(''); }, [show, value]);

  const pinIsValid = /^[0-9]{4,8}$/.test(pin);
  const save = async () => {
    await api('PATCH', `/api/workers/${value.id}/pin`, { badgeCode: value.badgeCode, badgePin: pin, deviceId: deviceId.trim() });
    notify(`Registered ${value.username}'s badge on the device`);
  };

  return (
    <FormDialog open={show} onClose={() => onCancel?.()} maxWidth="xs" title={`Register a handheld for ${value.username}`} submitLabel="Register device"
      onSubmit={save} submitDisabled={!pinIsValid || !deviceId.trim()}>
      {value.badgeCode ? <QRCode uuid={value.badgeCode} /> : <Typography>This worker has no badge yet. Registering makes one.</Typography>}
      <TextField label="PIN (4 to 8 digits)" value={pin} onChange={(e) => setPin(e.target.value.replace(/\D/g, ''))} required
        error={pin !== '' && !pinIsValid} helperText={pin !== '' && !pinIsValid ? 'Enter 4 to 8 digits' : undefined}
        slotProps={{ htmlInput: { maxLength: 8, inputMode: 'numeric' } }} />
      <TextField label="Device id" value={deviceId} onChange={(e) => setDeviceId(e.target.value)} required
        helperText="Shown in the mobile app under Settings. The badge works only on this device." />
    </FormDialog>
  );
}
