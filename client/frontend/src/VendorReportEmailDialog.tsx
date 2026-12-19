import React, { useState } from 'react';
import { Alert, Button, Dialog, DialogActions, DialogContent, DialogTitle, TextField, Typography } from '@mui/material';
import { api, errorMessage } from './service';

/**
 * Where a vendor's receipt reports go (design.md §19.2): a returns or claims desk, or empty to
 * use the vendor's contact email.
 */
export default function VendorReportEmailDialog({ companyId, companyName, contactEmail, current, onClose }: {
  companyId: number, companyName: string, contactEmail?: string | null, current?: string | null, onClose: (saved: boolean) => void,
}) {
  const [email, setEmail] = useState(current ?? '');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const save = async () => {
    setBusy(true);
    setError('');
    try {
      await api('PUT', `/api/companies/${companyId}/receiving-report-email`, { receivingReportEmail: email.trim() || null });
      onClose(true);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog open onClose={() => onClose(false)} maxWidth="sm" fullWidth>
      <DialogTitle>Receipt reports for {companyName}</DialogTitle>
      <DialogContent>
        <Typography variant="body2" sx={{ mb: 2 }}>
          When a load from this vendor is received with differences, its receipt report is emailed here.
          Leave it empty to use the contact email{contactEmail ? ` (${contactEmail})` : ', which isn’t set'}.
        </Typography>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <TextField fullWidth label="Receipt report email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoFocus />
      </DialogContent>
      <DialogActions>
        <Button onClick={() => onClose(false)}>Cancel</Button>
        <Button variant="contained" disabled={busy} onClick={save}>Save</Button>
      </DialogActions>
    </Dialog>
  );
}
