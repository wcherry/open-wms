import React from 'react';
import { Box, Typography } from '@mui/material';
import type { WarehouseLayout } from './api-types';
import type { Yard } from './api-types';
import { useAppTheme, type MapTokens } from './theme';
import { toneOf } from './ui/status';
import { humanize } from './ui/format';

/** A stable colour for each storage region, in the theme's fixed order (the last repeats past the end). */
function regionColor(region: string | null | undefined, regions: string[], map: MapTokens): string {
  if (!region) return map.unassigned;
  return map.regions[Math.min(regions.indexOf(region), map.regions.length - 1)];
}

/**
 * The warehouse floor drawn from warehouse_layouts: each placed storage space is coloured by its
 * region and filled in proportion to how many of its pallet places are used; docks are dark bars.
 * Spaces and docks without a map position are listed under the map.
 */
export default function FloorMap({ layout, onSelectStorage, yard, onSelectTrailer, cube }: {
  layout: WarehouseLayout,
  /** The volume layer (design.md §20.2): fill by % of cube used per location id; null where the size isn't known */
  cube?: Map<number, number | null>,
  onSelectStorage?: (id: number) => void,
  /** The yard layer (design.md §19.3): spots, and trailers on spots and at docks */
  yard?: Yard,
  onSelectTrailer?: (id: number) => void,
}) {
  const { map, status } = useAppTheme().tokens;
  // The yard may lie outside the building: the map grows to take in its spots
  const spots = (yard?.spots ?? []).filter((s) => s.mapX != null);
  const width = Math.max(layout.layoutWidth ?? 0, ...spots.map((s) => s.mapX! + s.mapWidth!));
  // Trailers at docks are drawn just outside them
  const dockBottoms = yard ? layout.docks.filter((d) => d.mapX != null).map((d) => d.mapY! + d.mapHeight! + Math.max(60, d.mapHeight!)) : [];
  const height = Math.max(layout.layoutHeight ?? 0, ...spots.map((s) => s.mapY! + s.mapHeight!), ...dockBottoms);
  const trailers = new Map((yard?.trailers ?? []).map((t) => [t.id, t]));
  const trailerMark = (id: number | null | undefined, x: number, y: number, w: number, h: number) => {
    const t = id != null ? trailers.get(id) : undefined;
    if (!t) return null;
    const late = t.detentionMinutes > 0;
    const tone = status[toneOf(t.state, 'trailer')];
    return (
      <g key={`t${t.id}`} style={{ cursor: onSelectTrailer ? 'pointer' : undefined }} onClick={() => onSelectTrailer?.(t.id)}>
        <title>{`Trailer ${t.trailerNumber} (${humanize(t.state)})${t.carrierName ? `, ${t.carrierName}` : ''}: ${Math.floor(t.dwellMinutes / 60)} h ${t.dwellMinutes % 60} min${late ? `, detention ${Math.round(t.detentionMinutes / 6) / 10} h` : ''}`}</title>
        <rect x={x + w * 0.1} y={y + h * 0.15} width={w * 0.8} height={h * 0.7} rx={6} fill={tone.fill}
          stroke={late ? status.danger.fill : map.outline} strokeWidth={late ? 5 : 2} />
        <text x={x + w / 2} y={y + h / 2 + 6} fontSize={16} fill={tone.onFill} textAnchor="middle">{t.trailerNumber}</text>
      </g>
    );
  };
  if (!width || !height) {
    return <Typography color="text.secondary">Set the floor size to draw the map.</Typography>;
  }
  const regions = [...new Set(layout.storage.map((s) => s.storageRegion).filter((r): r is string => !!r))].sort();
  const placed = layout.storage.filter((s) => s.mapX != null);
  const unplaced = [...layout.storage.filter((s) => s.mapX == null).map((s) => s.name), ...layout.docks.filter((d) => d.mapX == null).map((d) => `Dock ${d.name}`)];

  return (
    <Box>
      <svg viewBox={`0 0 ${width} ${height}`} style={{ width: '100%', maxHeight: 560, background: map.background, border: `1px solid ${map.border}` }} role="img" aria-label="Warehouse floor map">
        {placed.map((s) => {
          const cubePct = cube?.get(s.id);
          const fill = cube ? Math.min(1, (cubePct ?? 0) / 100) : s.capacity > 0 ? Math.min(1, s.occupied / s.capacity) : 0;
          const full = cube ? (cubePct ?? 0) >= 90 : s.occupied >= s.capacity;
          const used = cube ? (cubePct == null ? 'size unknown' : `${cubePct}% of volume`) : `${s.occupied}/${s.capacity}`;
          return (
            <g key={`s${s.id}`} style={{ cursor: onSelectStorage ? 'pointer' : undefined }} onClick={() => onSelectStorage?.(s.id)}>
              <title>{`${s.name}${s.storageRegion ? ` (${s.storageRegion})` : ''}: ${s.occupied} of ${s.capacity} pallets${cube ? `, ${used}` : ''}${s.temperature != null ? `, ${s.temperature}°` : ''}`}</title>
              <rect x={s.mapX!} y={s.mapY!} width={s.mapWidth!} height={s.mapHeight!} fill={regionColor(s.storageRegion, regions, map)} fillOpacity={0.35}
                stroke={full ? status.danger.fill : map.outline} strokeWidth={full ? 4 : 2} />
              <rect x={s.mapX!} y={s.mapY! + s.mapHeight! * (1 - fill)} width={s.mapWidth!} height={s.mapHeight! * fill}
                fill={regionColor(s.storageRegion, regions, map)} fillOpacity={0.9} />
              <text x={s.mapX! + 8} y={s.mapY! + 24} fontSize={20} fontWeight={700} fill={map.label}>{s.name}</text>
              <text x={s.mapX! + 8} y={s.mapY! + 48} fontSize={16} fill={map.label}>{used}{s.temperature != null ? ` · ${s.temperature}°` : ''}</text>
            </g>
          );
        })}
        {spots.map((s) => (
          <g key={`y${s.id}`}>
            <title>{`Yard spot ${s.name} (${humanize(s.spotType)})${s.trailerNumber ? `: trailer ${s.trailerNumber}` : ': free'}`}</title>
            <rect x={s.mapX!} y={s.mapY!} width={s.mapWidth!} height={s.mapHeight!} fill={map.yard.fill} stroke={map.yard.stroke} strokeWidth={2} strokeDasharray="8 6" />
            <text x={s.mapX! + 6} y={s.mapY! + 18} fontSize={14} fill={map.yard.label}>{s.name}</text>
            {trailerMark(s.trailerId, s.mapX!, s.mapY!, s.mapWidth!, s.mapHeight!)}
          </g>
        ))}
        {layout.docks.filter((d) => d.mapX != null).map((d) => (
          <g key={`d${d.id}`}>
            <title>{`Dock ${d.name}: ${d.openLoads} open loads`}</title>
            <rect x={d.mapX!} y={d.mapY!} width={d.mapWidth!} height={d.mapHeight!} fill={d.openLoads > 0 ? map.door.busy : map.door.idle} />
            <text x={d.mapX! + d.mapWidth! / 2} y={d.mapY! + d.mapHeight! / 2 + 6} fontSize={18} fill={map.door.onDoor} textAnchor="middle">
              {d.name}{d.openLoads > 0 ? ` (${d.openLoads})` : ''}
            </text>
            {trailerMark(yard?.docks.find((y) => y.id === d.id)?.trailerId, d.mapX!, d.mapY! + d.mapHeight!, d.mapWidth!, Math.max(60, d.mapHeight!))}
          </g>
        ))}
      </svg>
      <Box sx={{ display: 'flex', gap: 2, mt: 1, flexWrap: 'wrap' }}>
        {regions.map((r) => (
          <Box key={r} sx={{ display: 'flex', alignItems: 'center', gap: 0.5 }}>
            <Box sx={{ width: 14, height: 14, backgroundColor: regionColor(r, regions, map) }} /><Typography variant="body2">{r}</Typography>
          </Box>
        ))}
      </Box>
      {unplaced.length > 0 && (
        <Typography variant="body2" color="text.secondary" sx={{ mt: 1 }}>Not on the map: {unplaced.join(', ')}</Typography>
      )}
    </Box>
  );
}
