import React, { useState } from 'react';
import { TextField, Typography } from '@mui/material';
import { api } from './service';
import { FormDialog } from './ui';

/**
 * Where a vendor's receipt reports go (design.md §19.2): a returns or claims desk, or empty to
 * use the vendor's contact email.
 */
export default function VendorReportEmailDialog({ companyId, companyName, contactEmail, current, onClose }: {
  companyId: number, companyName: string, contactEmail?: string | null, current?: string | null, onClose: (saved: boolean) => void,
}) {
  const [email, setEmail] = useState(current ?? '');
  const save = async () => {
    await api('PUT', `/api/companies/${companyId}/receiving-report-email`, { receivingReportEmail: email.trim() || null });
    onClose(true);
  };
  return (
    <FormDialog open onClose={() => onClose(false)} title={`Receipt reports for ${companyName}`} submitLabel="Save" onSubmit={save} closeOnSuccess={false}>
      <Typography variant="body2">
        When a load from this vendor is received with differences, its receipt report is emailed here.
        Leave it empty to use the contact email{contactEmail ? ` (${contactEmail})` : ', which isn’t set'}.
      </Typography>
      <TextField fullWidth label="Receipt report email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
    </FormDialog>
  );
}
