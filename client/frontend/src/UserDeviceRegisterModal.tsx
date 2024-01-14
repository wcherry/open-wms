import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions, FormControl, Input, InputLabel} from '@material-ui/core';
import { makeStyles } from '@material-ui/core/styles'; 
import { BaseProps, WorkerSummary } from './schema';
import { patch } from './service';
import QRCode from './components/QRCode';

// const useStyles = makeStyles((theme) => ({ 
//   root: { 
//     textAlign: "center", 
//     marginTop: "50px"
//   }, 
//   btns:{ 
//       '& > *': { 
//       margin: theme.spacing(1), 
//     }, 
//       marginTop: "40px"
//   } 
// })); 

interface UserRegisterModalProps {
  value: WorkerSummary,
  onCancel?: Function;
  show: boolean;
}

export default function UserRegisterModal({
  value,
  onCancel,
  show,
}: UserRegisterModalProps) {
  // const classes = useStyles(); 
  const [visible, setVisible] = useState(show);
  const [worker, setWorker] = useState<WorkerSummary>(value);
  const [pin, setPin] = useState<string>(value?.badgePin || '');

  const saveWorkerPin = async () => {
    const response = await patch(`/api/workers/${value.id}/pin`, {badgeCode: worker.badgeCode, badgePin: pin});
    if (response.ok) {
      console.log('Worker updated');
    } else {
      console.log('Worker update failed');
    }
  }

  useEffect(() => {
    setVisible(show);
  }, [show]);

  const handleSave = () => {
    saveWorkerPin();
    setVisible(false);
  };

  const handleClose = () => {
    setVisible(false);
    onCancel == null || onCancel();
  };

  return (
    <Dialog open={visible}>
      <DialogTitle>Register Device</DialogTitle>
      <DialogContent dividers>
        {value?.badgeCode ? <>
        <QRCode uuid={value.badgeCode} />
        <FormControl>
          <InputLabel htmlFor="my-input">Pin Code</InputLabel>
          <Input id="my-input" aria-describedby="my-helper-text" inputProps={{ maxLength: 4 }} value={pin} onChange={(e) => setPin(e.currentTarget.value)} />
        </FormControl></>
        : '' }
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={pin.length !==4 || worker?.badgePin === pin}>Save</Button>
      </DialogActions>
    </Dialog>
  )
}
