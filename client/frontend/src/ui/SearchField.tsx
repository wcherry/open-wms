import React from 'react';
import { IconButton, InputAdornment, TextField, type TextFieldProps } from '@mui/material';
import SearchIcon from '@mui/icons-material/Search';
import CloseIcon from '@mui/icons-material/Close';

export interface SearchFieldProps {
  value: string;
  /** Called a moment after typing stops (and at once on clear or Enter). */
  onChange: (value: string) => void;
  label?: string;
  /** An example, not a label: "Order, PO or ship-to". */
  placeholder?: string;
  /** How long to wait after the last key, in ms. */
  delay?: number;
  size?: TextFieldProps['size'];
  fullWidth?: boolean;
}

/** A search box that waits for the user to stop typing, with a clear button. The last filter in a header. */
export function SearchField({ value, onChange, label = 'Search', placeholder, delay = 300, size = 'small', fullWidth }: SearchFieldProps) {
  const [text, setText] = React.useState(value);
  React.useEffect(() => { setText(value); }, [value]);
  React.useEffect(() => {
    if (text === value) return;
    const t = setTimeout(() => onChange(text), delay);
    return () => clearTimeout(t);
  }, [text]);
  return (
    <TextField
      type="search"
      label={label}
      placeholder={placeholder}
      value={text}
      size={size}
      fullWidth={fullWidth}
      onChange={(e) => setText(e.target.value)}
      onKeyDown={(e) => { if (e.key === 'Enter') onChange(text); }}
      slotProps={{
        input: {
          startAdornment: <InputAdornment position="start"><SearchIcon fontSize="small" aria-hidden /></InputAdornment>,
          endAdornment: text ? (
            <InputAdornment position="end">
              <IconButton size="small" aria-label={`Clear ${label.toLowerCase()}`} onClick={() => { setText(''); onChange(''); }}>
                <CloseIcon fontSize="small" />
              </IconButton>
            </InputAdornment>
          ) : undefined,
        },
      }}
    />
  );
}

export default SearchField;
