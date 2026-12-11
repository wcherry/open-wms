import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, FormHelperText, Input, InputLabel} from '@mui/material';
import { WorkerSummary } from './schema';
import { patch } from './service';
import QRCode from './components/QRCode';

interface UserRegisterModalProps {
  value: WorkerSummary,
  onCancel?: Function;
  show: boolean;
}

/// Registers a worker's badge on a phone: the PIN and the device id shown in the mobile app's
/// Settings screen. Badge logins are accepted only from that phone.
export default function UserRegisterModal({
  value,
  onCancel,
  show,
}: UserRegisterModalProps) {
  const [visible, setVisible] = useState(show);
  const [badgeCode, setBadgeCode] = useState<string | undefined>(value?.badgeCode);
  const [pin, setPin] = useState<string>('');
  const [deviceId, setDeviceId] = useState<string>('');
  const [error, setError] = useState<string>('');

  useEffect(() => {
    setVisible(show);
    setBadgeCode(value?.badgeCode);
    setPin('');
    setDeviceId('');
    setError('');
  }, [show, value]);

  const pinIsValid = /^[0-9]{4,8}$/.test(pin);
  const deviceIdIsValid = deviceId.trim().length > 0;

  const handleSave = async () => {
    const response = await patch(`/api/workers/${value.id}/pin`, {badgeCode, badgePin: pin, deviceId: deviceId.trim()});
    if (response) {
      setBadgeCode(response.badgeCode);
      setError('');
      setVisible(false);
      onCancel == null || onCancel();
    } else {
      setError('The badge could not be registered. Check the PIN and device id.');
    }
  };

  const handleClose = () => {
    setVisible(false);
    onCancel == null || onCancel();
  };

  return (
    <Dialog open={visible}>
      <DialogTitle>Register Device</DialogTitle>
      <DialogContent dividers>
        {badgeCode ? <QRCode uuid={badgeCode} /> : <p>This worker has no badge yet. Saving creates one.</p>}
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="badge-pin">PIN (4 to 8 digits)</InputLabel>
          <Input id="badge-pin" inputProps={{ maxLength: 8, inputMode: 'numeric' }} value={pin} onChange={(e) => setPin(e.currentTarget.value)} />
        </FormControl>
        <FormControl fullWidth margin='normal'>
          <InputLabel htmlFor="device-id">Device id</InputLabel>
          <Input id="device-id" aria-describedby="device-id-help" value={deviceId} onChange={(e) => setDeviceId(e.currentTarget.value)} />
          <FormHelperText id="device-id-help">Shown in the mobile app under Settings. The badge works only on this device.</FormHelperText>
        </FormControl>
        {error ? <FormHelperText error>{error}</FormHelperText> : ''}
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={!pinIsValid || !deviceIdIsValid}>Save</Button>
      </DialogActions>
    </Dialog>
  )
}
