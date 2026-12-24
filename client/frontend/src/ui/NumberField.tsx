import React from 'react';
import { InputAdornment, TextField, type TextFieldProps } from '@mui/material';

export interface NumberFieldProps {
  label: string;
  /** null when empty: never 0 or NaN for "not entered" (ui-ux-standards.md §7). */
  value: number | null;
  onChange: (value: number | null) => void;
  min?: number;
  max?: number;
  /** Whole numbers only (counts, quantities in each). */
  integer?: boolean;
  /** Shown after the number: "ea", "lb", "in". */
  unit?: string;
  required?: boolean;
  disabled?: boolean;
  /** A problem found elsewhere (the server), shown under the field. */
  error?: string;
  helperText?: React.ReactNode;
  size?: TextFieldProps['size'];
  fullWidth?: boolean;
  autoFocus?: boolean;
}

/**
 * A number field that keeps what's typed (so "1." isn't lost), gives null when empty, and says
 * what's wrong in words: "Enter a whole number", "Enter a number from 1 to 99".
 */
export function NumberField({
  label, value, onChange, min, max, integer, unit, required, disabled, error, helperText, size = 'small', fullWidth, autoFocus,
}: NumberFieldProps) {
  const [text, setText] = React.useState(value === null || value === undefined ? '' : String(value));
  // A new value from outside (a reset, a loaded record) replaces what's typed.
  React.useEffect(() => {
    const typed = text.trim() === '' ? null : Number(text);
    if (typed !== value) setText(value === null || value === undefined ? '' : String(value));
  }, [value]);

  const problem = (t: string): string | null => {
    if (t.trim() === '') return required ? 'Enter a number' : null;
    const n = Number(t);
    if (!Number.isFinite(n)) return integer ? 'Enter a whole number' : 'Enter a number';
    if (integer && !Number.isInteger(n)) return 'Enter a whole number';
    if ((min !== undefined && n < min) || (max !== undefined && n > max)) {
      if (min !== undefined && max !== undefined) return `Enter a number from ${min} to ${max}`;
      return min !== undefined ? `Enter ${min} or more` : `Enter ${max} or less`;
    }
    return null;
  };
  const [touched, setTouched] = React.useState(false);
  const own = touched ? problem(text) : null;

  return (
    <TextField
      label={label}
      value={text}
      onChange={(e) => {
        const t = e.target.value;
        setText(t);
        if (t.trim() === '') return onChange(null);
        const n = Number(t);
        if (!problem(t)) onChange(n);
      }}
      onBlur={() => setTouched(true)}
      required={required}
      disabled={disabled}
      error={!!(error || own)}
      helperText={error ?? own ?? helperText}
      size={size}
      fullWidth={fullWidth}
      autoFocus={autoFocus}
      slotProps={{
        htmlInput: { inputMode: integer ? 'numeric' : 'decimal', style: { textAlign: 'right', fontVariantNumeric: 'tabular-nums' } },
        input: unit ? { endAdornment: <InputAdornment position="end">{unit}</InputAdornment> } : undefined,
      }}
    />
  );
}

export default NumberField;
