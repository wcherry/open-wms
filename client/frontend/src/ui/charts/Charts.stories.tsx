import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ParetoChart } from './ParetoChart';
import { TrendChart } from './TrendChart';

const meta: Meta = { title: 'Display/Charts' };
export default meta;

const ranks = Array.from({ length: 40 }, (_, i) => i + 1);
const cumulative = ranks.map((r) => Math.round(100 * (1 - Math.exp(-r / 8)) / (1 - Math.exp(-40 / 8))));
const classOf = (pct: number) => (pct <= 80 ? 'A' : pct <= 95 ? 'B' : 'C');

export const Pareto: StoryObj = {
  render: () => (
    <ParetoChart basis="pick lines" bands={[{ label: 'A', upToPct: 80 }, { label: 'B', upToPct: 95 }]}
      points={ranks.map((r, i) => ({ rank: r, label: `SKU-${1000 + r}`, cumulativePct: cumulative[i], group: classOf(cumulative[i]) }))} />
  ),
};

export const ParetoEmpty: StoryObj = { render: () => <ParetoChart basis="pick lines" bands={[]} points={[]} /> };

const dates = Array.from({ length: 30 }, (_, i) => new Date(Date.UTC(2026, 10, 24 + i)).toISOString().slice(0, 10));

export const Trend: StoryObj = {
  render: () => (
    <TrendChart title="Space used over time" empty="No snapshots yet."
      note="Cube counts only locations and items with a size."
      dates={dates}
      series={[
        { label: 'Positions used', values: dates.map((_, i) => 60 + Math.round(10 * Math.sin(i / 4))) },
        { label: 'Cube used', values: dates.map((_, i) => (i % 9 === 4 ? null : 40 + Math.round(8 * Math.cos(i / 5)))) },
      ]} />
  ),
};

export const TrendEmpty: StoryObj = { render: () => <TrendChart title="Space used over time" empty="No snapshots yet: one is taken each day." dates={[]} series={[]} /> };
