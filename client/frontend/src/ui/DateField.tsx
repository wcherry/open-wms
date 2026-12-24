import React from 'react';
import { DatePicker, DateTimePicker } from '@mui/x-date-pickers';
import dayjs, { type Dayjs } from 'dayjs';
import { localeSettings } from '../locale';
import { localHHMM, localParts, zonedToUtc } from '../zonedTime';

interface Common {
  label: string;
  required?: boolean;
  disabled?: boolean;
  /** A problem found elsewhere (the server), shown under the field. */
  error?: string;
  helperText?: React.ReactNode;
  size?: 'small' | 'medium';
  fullWidth?: boolean;
}

export interface DateFieldProps extends Common {
  /** A calendar day, YYYY-MM-DD, or null when empty. */
  value: string | null;
  onChange: (value: string | null) => void;
  /** The earliest and latest days that can be picked, YYYY-MM-DD. */
  min?: string;
  max?: string;
}

const fieldProps = (p: Common) => ({
  textField: { size: p.size ?? 'small', required: p.required, error: !!p.error, helperText: p.error ?? p.helperText, fullWidth: p.fullWidth },
});

/**
 * A day (a ship-by date, a report's start), as YYYY-MM-DD. One date control for the whole app
 * (ui-ux-standards.md §7): use it instead of `type="date"`.
 */
export function DateField({ value, onChange, min, max, ...rest }: DateFieldProps) {
  const parsed = value ? dayjs(value) : null;
  return (
    <DatePicker
      label={rest.label}
      value={parsed && parsed.isValid() ? parsed : null}
      onChange={(d: Dayjs | null) => onChange(d && d.isValid() ? d.format('YYYY-MM-DD') : null)}
      minDate={min ? dayjs(min) : undefined}
      maxDate={max ? dayjs(max) : undefined}
      disabled={rest.disabled}
      format="YYYY-MM-DD"
      slotProps={fieldProps(rest)}
    />
  );
}

export interface DateTimeFieldProps extends Common {
  /** A moment as a UTC ISO string, or null when empty. */
  value: string | null;
  onChange: (value: string | null) => void;
  /** The zone the user reads and types in; the warehouse's (`time_zone` setting) by default. */
  timeZone?: string;
}

/**
 * A date and time, read and typed on the warehouse's clock (never the browser's, KI-43), kept as
 * UTC. Use it instead of `type="datetime-local"`.
 */
export function DateTimeField({ value, onChange, timeZone, ...rest }: DateTimeFieldProps) {
  const tz = timeZone ?? localeSettings().timeZone;
  // The picker works in "wall clock" times: show the zone's clock reading, convert back on change.
  const shown = value ? dayjs(`${localParts(value, tz).date}T${localHHMM(value, tz)}`) : null;
  return (
    <DateTimePicker
      label={rest.label}
      value={shown}
      onChange={(d: Dayjs | null) => onChange(d && d.isValid() ? zonedToUtc(d.format('YYYY-MM-DD'), d.format('HH:mm'), tz) : null)}
      disabled={rest.disabled}
      ampm={false}
      format="YYYY-MM-DD HH:mm"
      slotProps={{ ...fieldProps(rest), textField: { ...fieldProps(rest).textField, helperText: rest.error ?? rest.helperText ?? `Time in ${tz}` } }}
    />
  );
}
