import React from 'react';
import { Box, Button, TextField, Typography } from '@mui/material';
import UploadFile from '@mui/icons-material/UploadFile';
import { FormDialog } from './FormDialog';

export interface CsvImportDialogProps {
  open: boolean;
  onClose: () => void;
  /** What is imported: "Import items". */
  title: string;
  /** The columns and rules, in a sentence or two. */
  description: React.ReactNode;
  /** The header line the text starts with. */
  header: string;
  /**
   * Sends the CSV. Return the problems, one per line ("Line 4: no location B-09"), to keep the
   * dialog open and show them all; return nothing, or an empty list, when it went through.
   */
  onImport: (csv: string) => Promise<string[] | void>;
  submitLabel?: string;
}

/**
 * Paste CSV, or load a file, and import it (ui-ux-standards.md §7). The server checks every line
 * and changes nothing if any is wrong; the dialog lists them all and stays open to fix them.
 */
export function CsvImportDialog({ open, onClose, title, description, header, onImport, submitLabel = 'Import' }: CsvImportDialogProps) {
  const [csv, setCsv] = React.useState(`${header}\n`);
  const [errors, setErrors] = React.useState<string[]>([]);
  const [file, setFile] = React.useState<string | null>(null);
  React.useEffect(() => { if (open) { setErrors([]); setCsv(`${header}\n`); setFile(null); } }, [open, header]);
  const lines = csv.split(/\r?\n/).filter((l) => l.trim()).length - 1;

  const send = async () => {
    setErrors([]);
    const problems = (await onImport(csv)) ?? [];
    if (problems.length) { setErrors(problems); return; }
    onClose();
  };

  return (
    <FormDialog open={open} onClose={onClose} title={title} submitLabel={submitLabel} onSubmit={send}
      closeOnSuccess={false} submitDisabled={lines < 1} error={errors} maxWidth="md">
      <Typography variant="body2" color="text.secondary">{description}</Typography>
      <TextField multiline minRows={8} maxRows={20} fullWidth value={csv} onChange={(e) => { setCsv(e.target.value); setFile(null); }}
        helperText={file ? `${file}: ${lines} lines` : `${Math.max(0, lines)} lines`}
        slotProps={{ htmlInput: { 'aria-label': 'CSV', spellCheck: false, style: { fontFamily: 'monospace' } } }} />
      <Box>
        <Button component="label" startIcon={<UploadFile />}>
          Load a file
          <input hidden type="file" accept=".csv,text/csv"
            onChange={(e) => { const f = e.target.files?.[0]; if (f) void f.text().then((t) => { setCsv(t); setFile(f.name); }); }} />
        </Button>
      </Box>
    </FormDialog>
  );
}

export default CsvImportDialog;
