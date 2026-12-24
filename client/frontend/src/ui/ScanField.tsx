import React from 'react';
import { InputAdornment, TextField, Typography } from '@mui/material';
import CenterFocusStrong from '@mui/icons-material/CenterFocusStrong';

export interface ScanFieldProps {
  /** What to scan: "Scan the pallet". */
  label: string;
  /**
   * Handles a scan (a scanner's Enter, or typed and Enter). Throw (or reject) with a reason the
   * user can act on, "A-01-04 isn't the pick location: go to A-01-03", to refuse it.
   */
  onScan: (code: string) => unknown | Promise<unknown>;
  disabled?: boolean;
  autoFocus?: boolean;
  /** A hint under the field before the first scan. */
  helperText?: React.ReactNode;
  fullWidth?: boolean;
}

/**
 * A field for a scanner (ui-ux-standards.md §1 and §13): it keeps focus, takes Enter from a
 * hardware scanner, clears after a good scan, says why a bad one was refused, and shows the last
 * good scan. Works the way the handheld's `scan_field.dart` does.
 */
export function ScanField({ label, onScan, disabled, autoFocus = true, helperText, fullWidth = true }: ScanFieldProps) {
  const [code, setCode] = React.useState('');
  const [busy, setBusy] = React.useState(false);
  const [last, setLast] = React.useState<string | null>(null);
  const [error, setError] = React.useState<string | null>(null);
  const input = React.useRef<HTMLInputElement>(null);

  const submit = async () => {
    const scanned = code.trim();
    if (!scanned || busy) return;
    setBusy(true);
    setError(null);
    try {
      await onScan(scanned);
      setLast(scanned);
      setCode('');
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      // Keep the refused code, selected at once (not a frame later, or the next scan's first
      // characters are lost), so the next scan replaces it.
      input.current?.focus();
      input.current?.select();
    } finally {
      setBusy(false);
    }
  };

  return (
    <TextField
      label={label}
      value={code}
      inputRef={input}
      onChange={(e) => setCode(e.target.value)}
      onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void submit(); } }}
      disabled={disabled}
      autoFocus={autoFocus}
      fullWidth={fullWidth}
      autoComplete="off"
      error={!!error}
      helperText={error ?? (last ? <Typography component="span" variant="caption">Last scan: {last}</Typography> : helperText)}
      slotProps={{
        htmlInput: { spellCheck: false, autoCapitalize: 'off', 'aria-busy': busy || undefined, style: { fontFamily: 'monospace' } },
        input: { startAdornment: <InputAdornment position="start"><CenterFocusStrong fontSize="small" aria-hidden /></InputAdornment> },
      }}
    />
  );
}

export default ScanField;
