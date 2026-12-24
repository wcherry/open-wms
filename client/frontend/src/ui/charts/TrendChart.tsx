import React from 'react';
import { useAppTheme } from '../../theme';
import { EmptyState } from '../EmptyState';
import { ChartFrame } from './ChartFrame';
import { Crosshair, H, PercentAxes, W, pointAt, px, py } from './axes';

export interface TrendSeries {
  label: string;
  /** One value per date, in %; null where there's none (the line skips it). */
  values: (number | null | undefined)[];
}

export interface TrendChartProps {
  title: string;
  /** The x axis: YYYY-MM-DD dates. */
  dates: string[];
  /** Up to the theme's series count, in fixed order (never cycled). */
  series: TrendSeries[];
  empty: string;
  note?: string;
}

/** Percentages over time: one line per series, a legend, a crosshair readout and a table view. */
export function TrendChart({ title, dates, series, empty, note }: TrendChartProps) {
  const { chart } = useAppTheme().tokens;
  const [hover, setHover] = React.useState<number | null>(null);
  if (dates.length === 0) return <EmptyState compact title={empty} />;
  const colors = series.map((_, i) => chart.series[Math.min(i, chart.series.length - 1)]);
  const line = (values: TrendSeries['values']) =>
    values.map((v, i) => ({ i, v })).filter((p) => p.v != null).map((p, k) => `${k ? 'L' : 'M'}${px(p.i, dates.length)},${py(p.v as number)}`).join(' ');
  const pct = (v: number | null | undefined) => (v == null ? '–' : `${v}%`);
  return (
    <ChartFrame
      title={title}
      note={note}
      legend={series.map((s, i) => ({ label: s.label, color: colors[i] }))}
      readout={hover != null ? `${dates[hover]}: ${series.map((s) => `${s.label.toLowerCase()} ${pct(s.values[hover])}`).join(', ')}` : `${dates.length} days`}
      table={{ columns: ['Date', ...series.map((s) => `${s.label} (%)`)], rows: dates.map((d, i) => [d, ...series.map((s) => s.values[i] ?? null)]) }}
    >
      <svg viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label={title} onMouseLeave={() => setHover(null)}
        onMouseMove={(e) => setHover(pointAt(e, dates.length))}>
        <PercentAxes n={dates.length} label={(i) => dates[i].slice(5)} />
        {series.map((s, i) => <path key={s.label} d={line(s.values)} fill="none" stroke={colors[i]} strokeWidth={2} strokeLinejoin="round" />)}
        {hover != null && <Crosshair x={px(hover, dates.length)} />}
      </svg>
    </ChartFrame>
  );
}

export default TrendChart;
