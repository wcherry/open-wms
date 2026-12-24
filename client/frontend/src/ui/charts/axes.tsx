import React from 'react';
import { useAppTheme } from '../../theme';

/** The plot area every percentage chart shares. */
export const W = 560, H = 220, PAD = { l: 40, r: 16, t: 12, b: 28 };
export const px = (i: number, n: number) => PAD.l + (n <= 1 ? 0 : (i / (n - 1)) * (W - PAD.l - PAD.r));
export const py = (pct: number) => PAD.t + (1 - Math.max(0, Math.min(100, pct)) / 100) * (H - PAD.t - PAD.b);

/** Which point the pointer is over, from a mouse event on the svg. */
export function pointAt(e: React.MouseEvent<SVGSVGElement>, n: number): number {
  const box = e.currentTarget.getBoundingClientRect();
  const x = ((e.clientX - box.left) / box.width) * W;
  return Math.max(0, Math.min(n - 1, Math.round(((x - PAD.l) / (W - PAD.l - PAD.r)) * (n - 1))));
}

/** A 0–100% axis with a quiet grid, and three labels along the bottom. `tick` names the grid
 *  lines (0, 50 and 100 of the plot) for a chart that isn't in percent. */
export function PercentAxes({ n, label, tick = (p) => `${p}%` }: { n: number; label: (i: number) => string; tick?: (p: number) => string }) {
  const { chart } = useAppTheme().tokens;
  const ticks = n <= 1 ? [0] : [...new Set([0, Math.floor((n - 1) / 2), n - 1])];
  return (
    <g fontSize={11} fill={chart.axis}>
      {[0, 50, 100].map((p) => (
        <g key={p}>
          <line x1={PAD.l} x2={W - PAD.r} y1={py(p)} y2={py(p)} stroke={chart.grid} />
          <text x={PAD.l - 6} y={py(p) + 4} textAnchor="end">{tick(p)}</text>
        </g>
      ))}
      {ticks.map((i) => <text key={i} x={px(i, n)} y={H - 8} textAnchor="middle">{label(i)}</text>)}
    </g>
  );
}

/** The hover crosshair. */
export function Crosshair({ x }: { x: number }) {
  const { chart } = useAppTheme().tokens;
  return <line x1={x} x2={x} y1={PAD.t} y2={py(0)} stroke={chart.axis} strokeDasharray="3 3" />;
}
