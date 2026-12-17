/** The live overlays on the published plan (design.md §25.7): the picker, the legend, and an object's locations. */
import React from 'react';
import { Box, List, ListItem, ListItemText, MenuItem, Stack, TextField, Typography } from '@mui/material';
import type { Level, Overlay } from '../api-types';
import { formatNumber, formatTime } from '../locale';
import { useAppTheme } from '../theme';
import { levelColor, Shade } from './PlanCanvas';

export type OverlayKind = 'NONE' | 'OCCUPANCY' | 'EXPIRY' | 'ACTIVITY' | 'TASKS' | 'HOLDS' | 'TEMPERATURE' | 'VALUE' | 'REPLENISHMENT';

type Info = {
  label: string;
  /** What the shading means, for the legend */
  legend: Partial<Record<Level, string>>;
  /** Filled from the bottom by the percentage */
  gauge?: boolean;
  /** Tinted by size, relative to the busiest object */
  heat?: boolean;
  financial?: boolean;
};

export const OVERLAYS: Record<Exclude<OverlayKind, 'NONE'>, Info> = {
  OCCUPANCY: { label: 'Occupancy', gauge: true, legend: { OK: 'Under 85% full', WARN: '85% full or more', ALERT: 'Full' } },
  EXPIRY: { label: 'Expiry', legend: { OK: 'Dated stock, not due soon', WARN: 'Best-by within the warning days', ALERT: 'Expired or due today' } },
  ACTIVITY: { label: 'Pick activity', heat: true, legend: { NONE: 'Darker: more picks' } },
  TASKS: { label: 'Tasks and exceptions', legend: { OK: 'Open tasks', WARN: 'A warning exception', ALERT: 'An error exception' } },
  HOLDS: { label: 'Holds', legend: { ALERT: 'Stock on hold' } },
  TEMPERATURE: { label: 'Temperature', legend: { ALERT: 'Stock outside its temperature range' } },
  VALUE: { label: 'Value', heat: true, financial: true, legend: { NONE: 'Darker: more value' } },
  REPLENISHMENT: { label: 'Pick faces', gauge: true, legend: { OK: 'Above its min', WARN: 'At or below its min', ALERT: 'Empty' } },
};

/** An overlay's shading per layout object. */
export function shadesOf(overlay: Overlay | undefined): Map<string, Shade> {
  const map = new Map<string, Shade>();
  if (!overlay) return map;
  const info = OVERLAYS[overlay.kind as keyof typeof OVERLAYS];
  const top = Math.max(0, ...overlay.objects.map((o) => o.value));
  for (const o of overlay.objects) {
    if (info?.gauge) map.set(o.objectKey, { level: o.level, label: o.label, ratio: Math.max(0.02, o.value / 100), intensity: 1 });
    else if (info?.heat) map.set(o.objectKey, { level: o.level, label: o.label, intensity: top > 0 ? o.value / top : 0 });
    else map.set(o.objectKey, { level: o.level, label: o.label, intensity: 0.5 });
  }
  return map;
}

const LEVEL_ORDER: Record<Level, number> = { ALERT: 3, WARN: 2, OK: 1, NONE: 0 };

export function OverlayPicker({ kind, period, onKind, onPeriod, canSeeValue }: {
  kind: OverlayKind; period: string; onKind: (k: OverlayKind) => void; onPeriod: (p: string) => void; canSeeValue: boolean;
}) {
  return (
    <Stack direction="row" spacing={1}>
      <TextField select size="small" label="Overlay" value={kind} sx={{ minWidth: 190 }} onChange={(e) => onKind(e.target.value as OverlayKind)}>
        <MenuItem value="NONE">None</MenuItem>
        {(Object.keys(OVERLAYS) as (keyof typeof OVERLAYS)[])
          .filter((k) => canSeeValue || !OVERLAYS[k].financial)
          .map((k) => <MenuItem key={k} value={k}>{OVERLAYS[k].label}</MenuItem>)}
      </TextField>
      {kind === 'ACTIVITY' && (
        <TextField select size="small" label="Period" value={period} sx={{ minWidth: 130 }} onChange={(e) => onPeriod(e.target.value)}>
          <MenuItem value="24h">Last 24 hours</MenuItem>
          <MenuItem value="7d">Last 7 days</MenuItem>
        </TextField>
      )}
    </Stack>
  );
}

export function OverlayLegend({ overlay, error }: { overlay?: Overlay; error?: string }) {
  const { tokens } = useAppTheme();
  if (error) return <Typography variant="caption" color="error">{error}</Typography>;
  if (!overlay) return null;
  const info = OVERLAYS[overlay.kind as keyof typeof OVERLAYS];
  return (
    <Stack direction="row" aria-label="Overlay legend" sx={{ alignItems: 'center', gap: 2, flexWrap: 'wrap', mt: 0.5 }}>
      {(Object.entries(info?.legend ?? {}) as [Level, string][]).map(([level, text]) => (
        <Stack key={level} direction="row" sx={{ alignItems: 'center', gap: 0.75 }}>
          <Box sx={{ width: 12, height: 12, borderRadius: 0.5, bgcolor: levelColor(level, tokens), opacity: 0.7 }} />
          <Typography variant="caption">{text}</Typography>
        </Stack>
      ))}
      <Typography variant="caption" color="text.secondary" sx={{ ml: 'auto' }}>
        Updated {formatTime(overlay.generatedAt)}; refreshes every 30 seconds
      </Typography>
    </Stack>
  );
}

/** The counts by level, for the panel when nothing is selected. */
export function OverlaySummary({ overlay }: { overlay?: Overlay }) {
  if (!overlay) return null;
  const info = OVERLAYS[overlay.kind as keyof typeof OVERLAYS];
  const count = (level: Level) => overlay.locations.filter((l) => l.level === level).length;
  const alerts = count('ALERT');
  const warns = count('WARN');
  const fmt = (v: number) => (overlay.unit === 'currency' ? formatNumber(v, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) : formatNumber(v));
  const total = overlay.locations.reduce((n, l) => n + l.value, 0);
  return (
    <Stack spacing={0.5} aria-label="Overlay summary">
      <Typography variant="body2" sx={{ fontWeight: 600 }}>{info?.label}</Typography>
      {info?.legend.ALERT && <Typography variant="body2">{alerts.toLocaleString()} {alerts === 1 ? 'location' : 'locations'}: {info.legend.ALERT.toLowerCase()}</Typography>}
      {info?.legend.WARN && <Typography variant="body2">{warns.toLocaleString()} {warns === 1 ? 'location' : 'locations'}: {info.legend.WARN.toLowerCase()}</Typography>}
      {info?.heat && <Typography variant="body2">Total: {fmt(total)} {overlay.unit === 'currency' ? '' : overlay.unit}</Typography>}
      <Typography variant="body2" color="text.secondary">Click an object to see its locations.</Typography>
    </Stack>
  );
}

/** The selected object's locations, worst first. */
export function OverlayLocations({ overlay, objectKey, limit = 50 }: { overlay: Overlay; objectKey: string; limit?: number }) {
  const { tokens } = useAppTheme();
  const object = overlay.objects.find((o) => o.objectKey === objectKey);
  const rows = overlay.locations
    .filter((l) => l.objectKey === objectKey)
    .sort((a, b) => LEVEL_ORDER[b.level] - LEVEL_ORDER[a.level] || b.value - a.value || a.name.localeCompare(b.name));
  const info = OVERLAYS[overlay.kind as keyof typeof OVERLAYS];
  return (
    <Box sx={{ px: 2, pb: 2 }} aria-label="Overlay locations">
      <Typography variant="h3" sx={{ mb: 0.5 }}>{info?.label}</Typography>
      <Typography variant="body2" sx={{ mb: 1 }}>{object ? object.label : 'Nothing to show for this object.'}</Typography>
      <List dense disablePadding>
        {rows.slice(0, limit).map((l) => (
          <ListItem key={l.storageId} disableGutters sx={{ gap: 1 }}>
            <Box sx={{ width: 10, height: 10, borderRadius: '50%', flexShrink: 0, bgcolor: levelColor(l.level, tokens) }} />
            <ListItemText primary={l.name} secondary={l.label} slotProps={{ primary: { variant: 'body2', sx: { fontFamily: 'monospace' } } }} />
          </ListItem>
        ))}
      </List>
      {rows.length > limit && <Typography variant="caption" color="text.secondary">and {(rows.length - limit).toLocaleString()} more</Typography>}
    </Box>
  );
}
