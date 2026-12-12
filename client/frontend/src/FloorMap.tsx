import React from 'react';
import { Box, Typography } from '@mui/material';
import { WarehouseLayout } from './schema';

const REGION_COLORS = ['#90caf9', '#a5d6a7', '#ffcc80', '#ce93d8', '#80cbc4', '#f48fb1', '#e6ee9c', '#bcaaa4'];

/** A stable colour for each storage region. */
function regionColor(region: string | undefined, regions: string[]): string {
  if (!region) return '#e0e0e0';
  return REGION_COLORS[regions.indexOf(region) % REGION_COLORS.length];
}

/**
 * The warehouse floor drawn from warehouse_layouts: each placed storage space is coloured by its
 * region and filled in proportion to how many of its pallet places are used; docks are dark bars.
 * Spaces and docks without a map position are listed under the map.
 */
export default function FloorMap({ layout, onSelectStorage }: { layout: WarehouseLayout, onSelectStorage?: (id: number) => void }) {
  const width = layout.layoutWidth ?? 0;
  const height = layout.layoutHeight ?? 0;
  if (!width || !height) {
    return <Typography color="text.secondary">Set the floor size to draw the map.</Typography>;
  }
  const regions = [...new Set(layout.storage.map((s) => s.storageRegion).filter((r): r is string => !!r))].sort();
  const placed = layout.storage.filter((s) => s.mapX != null);
  const unplaced = [...layout.storage.filter((s) => s.mapX == null).map((s) => s.name), ...layout.docks.filter((d) => d.mapX == null).map((d) => `Dock ${d.name}`)];

  return (
    <Box>
      <svg viewBox={`0 0 ${width} ${height}`} style={{ width: '100%', maxHeight: 560, background: '#fafafa', border: '1px solid #ccc' }} role="img" aria-label="Warehouse floor map">
        {placed.map((s) => {
          const fill = s.capacity > 0 ? Math.min(1, s.occupied / s.capacity) : 0;
          const full = s.occupied >= s.capacity;
          return (
            <g key={`s${s.id}`} style={{ cursor: onSelectStorage ? 'pointer' : undefined }} onClick={() => onSelectStorage?.(s.id)}>
              <title>{`${s.name}${s.storageRegion ? ` (${s.storageRegion})` : ''}: ${s.occupied} of ${s.capacity} pallets${s.temperature != null ? `, ${s.temperature}°` : ''}`}</title>
              <rect x={s.mapX!} y={s.mapY!} width={s.mapWidth!} height={s.mapHeight!} fill={regionColor(s.storageRegion, regions)} fillOpacity={0.35}
                stroke={full ? '#c62828' : '#555'} strokeWidth={full ? 4 : 2} />
              <rect x={s.mapX!} y={s.mapY! + s.mapHeight! * (1 - fill)} width={s.mapWidth!} height={s.mapHeight! * fill}
                fill={regionColor(s.storageRegion, regions)} fillOpacity={0.9} />
              <text x={s.mapX! + 8} y={s.mapY! + 24} fontSize={20} fontWeight={700}>{s.name}</text>
              <text x={s.mapX! + 8} y={s.mapY! + 48} fontSize={16}>{s.occupied}/{s.capacity}{s.temperature != null ? ` · ${s.temperature}°` : ''}</text>
            </g>
          );
        })}
        {layout.docks.filter((d) => d.mapX != null).map((d) => (
          <g key={`d${d.id}`}>
            <title>{`Dock ${d.name}: ${d.openLoads} open loads`}</title>
            <rect x={d.mapX!} y={d.mapY!} width={d.mapWidth!} height={d.mapHeight!} fill={d.openLoads > 0 ? '#37474f' : '#90a4ae'} />
            <text x={d.mapX! + d.mapWidth! / 2} y={d.mapY! + d.mapHeight! / 2 + 6} fontSize={18} fill="white" textAnchor="middle">
              {d.name}{d.openLoads > 0 ? ` (${d.openLoads})` : ''}
            </text>
          </g>
        ))}
      </svg>
      <Box sx={{ display: 'flex', gap: 2, mt: 1, flexWrap: 'wrap' }}>
        {regions.map((r) => (
          <Box key={r} sx={{ display: 'flex', alignItems: 'center', gap: 0.5 }}>
            <Box sx={{ width: 14, height: 14, backgroundColor: regionColor(r, regions) }} /><Typography variant="body2">{r}</Typography>
          </Box>
        ))}
      </Box>
      {unplaced.length > 0 && (
        <Typography variant="body2" color="text.secondary" sx={{ mt: 1 }}>Not on the map: {unplaced.join(', ')}</Typography>
      )}
    </Box>
  );
}
