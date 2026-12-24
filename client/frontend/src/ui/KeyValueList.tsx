import React from 'react';
import { Box, IconButton, Tooltip, Typography } from '@mui/material';
import ContentCopy from '@mui/icons-material/ContentCopy';

export interface KeyValue {
  label: string;
  /** "—" when there's none: unknown is not zero. */
  value: React.ReactNode;
  /** Text to copy, for scan codes and keys: shows a copy button. */
  copy?: string;
  /** The mono font, for codes and SKUs. */
  mono?: boolean;
}

/**
 * The facts of a record, as label and value pairs (a detail dialog's summary). A description list,
 * so a screen reader reads each label with its value.
 */
export function KeyValueList({ items, columns = 2 }: { items: KeyValue[]; columns?: 1 | 2 | 3 }) {
  const [copied, setCopied] = React.useState<string | null>(null);
  return (
    <Box component="dl" sx={{ display: 'grid', gridTemplateColumns: { xs: '1fr', sm: `repeat(${columns}, minmax(0, 1fr))` }, columnGap: 3, rowGap: 1.5, m: 0 }}>
      {items.map((item) => {
        const empty = item.value === null || item.value === undefined || item.value === '';
        return (
          <Box key={item.label} sx={{ minWidth: 0 }}>
            <Typography component="dt" variant="caption" color="text.secondary">{item.label}</Typography>
            <Typography component="dd" sx={{ m: 0, display: 'flex', alignItems: 'center', gap: 0.5, fontFamily: item.mono ? 'monospace' : undefined, overflowWrap: 'anywhere' }}>
              {empty ? '—' : item.value}
              {item.copy && (
                <Tooltip title={copied === item.label ? 'Copied' : `Copy ${item.label.toLowerCase()}`}>
                  <IconButton size="small" aria-label={`Copy ${item.label.toLowerCase()}`}
                    onClick={() => { void navigator.clipboard?.writeText(item.copy!); setCopied(item.label); }}>
                    <ContentCopy fontSize="inherit" />
                  </IconButton>
                </Tooltip>
              )}
            </Typography>
          </Box>
        );
      })}
    </Box>
  );
}

export default KeyValueList;
