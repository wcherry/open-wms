import React from 'react';
import { MenuItem, TextField, type TextFieldProps } from '@mui/material';
import { humanizeTitle } from './format';

export type SelectOption<V extends string | number> = { value: V; label: string; disabled?: boolean };

export interface SelectFieldProps<V extends string | number> {
  label: string;
  value: V | null;
  onChange: (value: V | null) => void;
  /** `{ value, label }` pairs, or enum values shown humanized (`IN_PROGRESS` → "in progress"). */
  options: readonly SelectOption<V>[] | readonly V[];
  /** Offer an empty choice, in words: "Any warehouse", "No template: use the rules". Chosen, it gives null. */
  none?: string;
  required?: boolean;
  disabled?: boolean;
  error?: string;
  helperText?: React.ReactNode;
  size?: TextFieldProps['size'];
  fullWidth?: boolean;
  minWidth?: number;
}

/**
 * A select with its label, its options and an optional "none" choice in words
 * (ui-ux-standards.md §7). Empty is null, never '' or 0. Use it instead of
 * `TextField select` + `MenuItem`.
 */
export function SelectField<V extends string | number>({
  label, value, onChange, options, none, required, disabled, error, helperText, size = 'small', fullWidth, minWidth = 160,
}: SelectFieldProps<V>) {
  const list: SelectOption<V>[] = options.map((o) => (typeof o === 'object' ? o : { value: o, label: typeof o === 'string' ? humanizeTitle(o) : String(o) }));
  const NONE = '__none__';
  const encoded = value === null || value === undefined ? (none !== undefined ? NONE : '') : String(value);
  return (
    <TextField
      select
      label={label}
      value={encoded}
      onChange={(e) => {
        if (e.target.value === NONE || e.target.value === '') return onChange(null);
        const picked = list.find((o) => String(o.value) === e.target.value);
        onChange(picked ? picked.value : null);
      }}
      required={required}
      disabled={disabled}
      error={!!error}
      helperText={error ?? helperText}
      size={size}
      fullWidth={fullWidth}
      sx={{ minWidth }}
    >
      {none !== undefined && <MenuItem value={NONE}>{none}</MenuItem>}
      {list.map((o) => <MenuItem key={String(o.value)} value={String(o.value)} disabled={o.disabled}>{o.label}</MenuItem>)}
    </TextField>
  );
}

export default SelectField;
