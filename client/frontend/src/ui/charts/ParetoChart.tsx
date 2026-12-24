import React from 'react';
import { useAppTheme } from '../../theme';
import { EmptyState } from '../EmptyState';
import { ChartFrame } from './ChartFrame';
import { Crosshair, H, PAD, PercentAxes, W, pointAt, px, py } from './axes';

export interface ParetoPoint {
  rank: number;
  label: string;
  cumulativePct: number;
  /** The point's class (A, B, C), for the readout. */
  group?: string;
}

export interface ParetoChartProps {
  points: ParetoPoint[];
  /** Where the bands end, by cumulative share: A to 80%, B to 95%. */
  bands: { label: string; upToPct: number }[];
  /** What the share is of: "pick lines". */
  basis: string;
  /** What is ranked: "SKUs". */
  ranked?: string;
}

/** A Pareto curve: the cumulative share of `basis` by rank, over shaded bands (the ABC classes). */
export function ParetoChart({ points, bands, basis, ranked = 'SKUs' }: ParetoChartProps) {
  const { chart, surface, surfaceMuted } = useAppTheme().tokens;
  const [hover, setHover] = React.useState<number | null>(null);
  if (points.length === 0) return <EmptyState compact title="Nothing picked in the window yet." />;
  const color = chart.series[0];
  const path = points.map((p, i) => `${i ? 'L' : 'M'}${px(i, points.length)},${py(p.cumulativePct)}`).join(' ');
  const h = hover == null ? null : points[hover];
  const edges = [0, ...bands.map((b) => b.upToPct), 100];
  return (
    <ChartFrame
      title={`Cumulative share of ${basis} by rank`}
      readout={h ? `${h.label} (rank ${h.rank}${h.group ? `, class ${h.group}` : ''}): up to here take ${h.cumulativePct}%` : `${points.length} ${ranked} ranked`}
      table={{ columns: ['Rank', 'Name', 'Class', 'Cumulative %'], rows: points.map((p) => [p.rank, p.label, p.group ?? '', p.cumulativePct]) }}
    >
      <svg viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label={`Pareto curve of ${points.length} ${ranked}`}
        onMouseLeave={() => setHover(null)} onMouseMove={(e) => setHover(pointAt(e, points.length))}>
        {/* The first band shaded: everything in it is the top class. */}
        {bands[0] && <rect x={PAD.l} width={W - PAD.l - PAD.r} y={py(bands[0].upToPct)} height={py(0) - py(bands[0].upToPct)} fill={surfaceMuted} />}
        <g fontSize={11} fill={chart.axis}>
          {[...bands, { label: 'rest', upToPct: 100 }].map((b, i) => (
            <text key={b.label} x={W - PAD.r - 4} y={py((edges[i] + edges[i + 1]) / 2) + 4} textAnchor="end">
              {i < bands.length ? `${b.label} · to ${b.upToPct}%` : String.fromCharCode(65 + bands.length)}
            </text>
          ))}
        </g>
        <PercentAxes n={points.length} label={(i) => `#${points[i].rank}`} />
        <path d={path} fill="none" stroke={color} strokeWidth={2} strokeLinejoin="round" />
        {h && hover != null && (
          <g>
            <Crosshair x={px(hover, points.length)} />
            <circle cx={px(hover, points.length)} cy={py(h.cumulativePct)} r={4} fill={color} stroke={surface} strokeWidth={2} />
          </g>
        )}
      </svg>
    </ChartFrame>
  );
}

export default ParetoChart;
