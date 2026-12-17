/**
 * Pick paths on the layout (design.md §25.9): choose an open wave, and its route through the
 * aisles is drawn on the plan (and in 3D), with the stops listed in walking order.
 */
import React from 'react';
import { Box, MenuItem, Stack, TextField, Typography } from '@mui/material';
import type { Route, Wave } from '../api-types';
import { formatLength, Units } from './units';

/** Waves a route can be drawn for: not done or cancelled. */
export const OPEN_WAVES = 'PLANNED,RELEASED,PICKING';

export function RoutePicker({ waves, waveId, onWave }: { waves: Wave[]; waveId: number | null; onWave: (id: number | null) => void }) {
  return (
    <TextField select size="small" label="Route" value={waveId ?? ''} sx={{ minWidth: 170 }}
      onChange={(e) => onWave(e.target.value === '' ? null : Number(e.target.value))}>
      <MenuItem value="">None</MenuItem>
      {waves.length === 0 && <MenuItem disabled value="-">No open waves</MenuItem>}
      {waves.map((w) => <MenuItem key={w.id} value={w.id}>Wave {w.name}</MenuItem>)}
    </TextField>
  );
}

/** How much shorter the route is than the walk order, in words. */
export function saving(route: Route): string | null {
  if (route.walkOrderLength <= 0 || route.length >= route.walkOrderLength) return null;
  return `${Math.round((1 - route.length / route.walkOrderLength) * 100)}% shorter than the walk order`;
}

export function RoutePanel({ route, name, units, error }: { route?: Route; name: string; units: Units; error?: string }) {
  if (error) return <Box sx={{ p: 2 }}><Typography variant="body2" color="error">{error}</Typography></Box>;
  if (!route) return <Box sx={{ p: 2 }}><Typography variant="body2" color="text.secondary">Working out the route…</Typography></Box>;
  const placed = route.stops.filter((s) => s.x != null);
  const off = route.stops.length - placed.length;
  const shorter = saving(route);
  return (
    <Box sx={{ p: 2, borderBottom: 1, borderColor: 'divider' }} aria-label="Pick route">
      <Typography variant="subtitle2">Route for wave {name}</Typography>
      {route.stops.length === 0 ? (
        <Typography variant="body2" color="text.secondary">The wave has no open picks.</Typography>
      ) : (
        <>
          <Typography variant="body2">
            {route.stops.length} stop{route.stops.length === 1 ? '' : 's'} · {formatLength(route.length, units)}
          </Typography>
          <Typography variant="body2" color="text.secondary">
            {shorter ?? `The walk order is as short (${formatLength(route.walkOrderLength, units)})`}
            {!route.usesAisles && ' · straight lines: the layout has no aisles'}
          </Typography>
          {off > 0 && <Typography variant="body2" color="text.secondary">{off} not on the plan, visited last</Typography>}
          <Stack component="ol" sx={{ pl: 4, my: 1, maxHeight: 220, overflowY: 'auto' }}>
            {route.stops.map((s) => (
              <Typography component="li" key={s.storageId} variant="body2" sx={{ fontFamily: 'monospace' }}>
                {s.name}{s.taskIds.length > 1 ? ` (${s.taskIds.length} picks)` : ''}
              </Typography>
            ))}
          </Stack>
        </>
      )}
    </Box>
  );
}

/** The route drawn on the 2D plan: the walk, and each stop numbered. */
export function RouteLayer({ route, mmPerPx, color, text }: { route: Route; mmPerPx: number; color: string; text: string }) {
  const points = route.path.map((p) => `${p[0]},${p[1]}`).join(' ');
  const r = 9 * mmPerPx;
  const placed = route.stops.filter((s) => s.x != null && s.y != null);
  return (
    <g data-testid="route" pointerEvents="none">
      <polyline points={points} fill="none" stroke={color} strokeWidth={3 * mmPerPx} strokeLinejoin="round" strokeOpacity={0.9} />
      {placed.map((s, i) => (
        <g key={s.storageId}>
          <circle cx={s.x!} cy={s.y!} r={r} fill={color} />
          <text x={s.x!} y={s.y!} fontSize={r * 1.1} fontWeight={700} fill={text} textAnchor="middle" dominantBaseline="central">{i + 1}</text>
        </g>
      ))}
    </g>
  );
}
