/**
 * The standard KPIs (agent_docs/design.md §22.1): a tile per KPI for the range, its trend by day,
 * week or month against its target, its definition, the records behind a day, and the targets.
 */
import React, { useState } from 'react';
import { useNavigate } from 'react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Box, Button, Grid, Stack, ToggleButton, ToggleButtonGroup, Typography } from '@mui/material';
import TuneIcon from '@mui/icons-material/Tune';
import Page from './components/Page';
import { useAuth } from './auth';
import { api } from './service';
import type { KpiDefinition, KpiDrill, KpiRecord, KpiReport, KpiSeries, KpiTarget } from './api-types';
import {
  DataTable, DetailDialog, ErrorAlert, FormDialog, KeyValueList, Loading, NumberField, PageHeader, Section, StatTile, StatusChip, TrendChart,
  WarehouseSelect, formatDateTime, formatNumber, type Column,
} from './ui';
import { localeSettings } from './locale';
import { addDays, localToday } from './zonedTime';

const RANGES = [7, 30, 90] as const;
const GRAINS = ['day', 'week', 'month'] as const;
type Grain = typeof GRAINS[number];

/** The value with its unit: "96.4%", "3.2 h", "41 an hour". */
export function kpiValue(value: number | null | undefined, unit: string): string {
  if (value == null) return '—';
  const n = formatNumber(value, { maximumFractionDigits: 1 });
  if (unit === 'percent') return `${n}%`;
  if (unit === 'hours') return `${n} h`;
  return `${n} an hour`;
}

const unitSuffix = (unit: string) => (unit === 'percent' ? '%' : unit === 'hours' ? ' h' : '/h');

/** good → GOOD, so the chip takes the shared status tone. */
const statusTone = (status?: string | null) => (status === 'good' ? 'success' : status === 'warning' ? 'warning' : status === 'bad' ? 'danger' : undefined);

function targetHint(k: KpiSeries) {
  if (k.target == null) return `${k.total.count} records · no target`;
  return `${k.total.count} records · target ${kpiValue(k.target, k.unit)}`;
}

/** A row of KPI tiles: the dashboard's, and the page's. */
export function KpiTiles({ report, onOpen, only }: { report: KpiReport; onOpen: (kpi: string) => void; only?: string[] }) {
  const kpis = only ? report.kpis.filter((k) => only.includes(k.kpi)) : report.kpis;
  return (
    <Grid container spacing={2}>
      {kpis.map((k) => (
        <Grid key={k.kpi} size={{ xs: 12, sm: 6, md: only ? 3 : 4, lg: only ? 3 : 3 }}>
          <StatTile label={k.name} value={kpiValue(k.total.value, k.unit)} hint={targetHint(k)} tone={statusTone(k.status)}
            delta={k.status ? { text: k.status === 'good' ? 'On target' : k.status === 'warning' ? 'Below target' : 'Past the warning level', good: k.status === 'good' } : undefined}
            onClick={() => onOpen(k.kpi)} />
        </Grid>
      ))}
    </Grid>
  );
}

function rangeFor(days: number) {
  const to = localToday(localeSettings().timeZone);
  return { from: addDays(to, -(days - 1)), to };
}

const RECORD_COLUMNS: Column<KpiRecord>[] = [
  { id: 'label', header: 'Record', cell: (r) => r.label ?? `${r.refType} ${r.refId}` },
  { id: 'refType', header: 'Type', cell: (r) => r.refType.replace('_', ' ').toLowerCase() },
  { id: 'at', header: 'When', cell: (r) => (r.at.length > 10 ? formatDateTime(r.at.replace(' ', 'T') + 'Z') : r.at) },
  { id: 'numerator', header: 'Numerator', numeric: true, cell: (r) => formatNumber(r.numerator, { maximumFractionDigits: 2 }) },
  { id: 'denominator', header: 'Denominator', numeric: true, cell: (r) => formatNumber(r.denominator, { maximumFractionDigits: 2 }) },
  { id: 'due', header: 'Due', cell: (r) => r.due ?? '' },
];

/** One KPI: its trend against the target, its definition, and the records behind a day. */
function KpiDetail({ series, warehouseId, grain, onClose }: { series: KpiSeries; warehouseId: number; grain: Grain; onClose: () => void }) {
  const [day, setDay] = useState<string | null>(null);
  const definition = useQuery({ queryKey: ['kpi-definition', series.kpi], queryFn: () => api<KpiDefinition>('GET', `/api/kpis/${series.kpi}/definition`) });
  const drill = useQuery({
    queryKey: ['kpi-records', series.kpi, warehouseId, day], enabled: day != null,
    queryFn: () => api<KpiDrill>('GET', `/api/kpis/${series.kpi}/records?warehouseId=${warehouseId}&day=${day}`),
  });
  const values = series.points.map((p) => p.value ?? null);
  const top = Math.max(...values.map((v) => v ?? 0), series.target ?? 0);
  const max = series.unit === 'percent' ? 100 : Math.max(1, Math.ceil(top * 1.2));
  const days = series.points.filter((p) => p.count > 0).map((p) => p.bucket);
  return (
    <DetailDialog open title={series.name} onClose={onClose} maxWidth="md"
      status={series.status ? <StatusChip status={series.status.toUpperCase()} label={series.status === 'good' ? 'On target' : series.status === 'warning' ? 'Below target' : 'Past the warning level'} /> : undefined}>
      <Stack spacing={2}>
        <TrendChart title={`${series.name} by ${grain}`} dates={series.points.map((p) => p.bucket)} series={[{ label: series.name, values }]}
          unit={unitSuffix(series.unit)} max={max} target={series.target} empty="No records in this range."
          note={series.target != null ? `The dashed line is the target, ${kpiValue(series.target, series.unit)}.` : undefined} />
        {definition.data && (
          <KeyValueList items={[
            { label: 'Formula', value: definition.data.formula },
            { label: 'Better when', value: definition.data.higherIsBetter ? 'Higher' : 'Lower' },
            { label: 'Computed from', value: definition.data.source },
            { label: 'Total for the range', value: `${kpiValue(series.total.value, series.unit)} from ${series.total.count} records` },
          ]} />
        )}
        <Section title="Records behind a day" subtitle={grain === 'day' ? 'Pick a day with records.' : 'Records are listed by day.'}>
          <Stack direction="row" spacing={1} sx={{ flexWrap: 'wrap', rowGap: 1, mb: 1 }}>
            {days.length === 0 && <Typography variant="body2" color="text.secondary">No day in this range has records.</Typography>}
            {grain === 'day' && days.map((d) => (
              <Button key={d} size="small" variant={d === day ? 'contained' : 'outlined'} onClick={() => setDay(d)}>{d}</Button>
            ))}
            {grain !== 'day' && days.length > 0 && <Typography variant="body2" color="text.secondary">Switch to days to list the records behind one.</Typography>}
          </Stack>
          {day && (
            <DataTable label={`${series.name} records on ${day}`} columns={RECORD_COLUMNS} rows={drill.data?.records} loading={drill.isLoading}
              error={drill.error} onRetry={() => drill.refetch()} rowKey={(r) => `${r.refType}-${r.refId}-${r.at}`} empty="No records that day." pageSize={25} />
          )}
        </Section>
      </Stack>
    </DetailDialog>
  );
}

/** Each KPI's target and warning level, for the default (all warehouses) or one warehouse. */
function TargetsDialog({ warehouseId, onClose }: { warehouseId: number; onClose: () => void }) {
  const client = useQueryClient();
  const targets = useQuery({ queryKey: ['kpi-targets', warehouseId], queryFn: () => api<KpiTarget[]>('GET', `/api/kpis/targets?warehouseId=${warehouseId}`) });
  const [edits, setEdits] = useState<Record<string, { target: number | null; warning: number | null }>>({});
  const value = (t: KpiTarget) => edits[t.kpi] ?? { target: t.setFor === warehouseId ? t.target ?? null : null, warning: t.setFor === warehouseId ? t.warning ?? null : null };
  const save = async () => {
    for (const [kpi, v] of Object.entries(edits)) {
      await api('PUT', '/api/kpis/targets', { warehouseId, kpi, target: v.target, warning: v.warning });
    }
    await client.invalidateQueries({ queryKey: ['kpis'] });
    await client.invalidateQueries({ queryKey: ['kpi-targets'] });
  };
  return (
    <FormDialog open title={warehouseId ? 'KPI targets for this warehouse' : 'Default KPI targets'} submitLabel="Save targets" onSubmit={save} onClose={onClose}
      submitDisabled={Object.keys(edits).length === 0} maxWidth="md">
      {!targets.data ? <Loading label="Loading targets" /> : (
        <Stack spacing={1.5}>
          <Typography variant="body2" color="text.secondary">
            A day worse than the warning level (else the target) raises exception 34, KPI below target. {warehouseId ? 'Leave both empty to use the default.' : ''}
          </Typography>
          {targets.data.map((t) => (
            <Stack key={t.kpi} direction={{ xs: 'column', sm: 'row' }} spacing={1} sx={{ alignItems: { sm: 'center' } }}>
              <Box sx={{ flex: 1 }}>
                <Typography variant="body2">{t.name}</Typography>
                <Typography variant="caption" color="text.secondary">
                  {t.higherIsBetter ? 'Higher is better' : 'Lower is better'}
                  {t.setFor != null && t.setFor !== warehouseId ? ` · default ${kpiValue(t.target, t.unit)}` : ''}
                </Typography>
              </Box>
              <NumberField label={`${t.name} target`} size="small" min={0} value={value(t).target} unit={unitSuffix(t.unit).trim()}
                onChange={(v) => setEdits({ ...edits, [t.kpi]: { ...value(t), target: v } })} />
              <NumberField label={`${t.name} warning`} size="small" min={0} value={value(t).warning} unit={unitSuffix(t.unit).trim()}
                onChange={(v) => setEdits({ ...edits, [t.kpi]: { ...value(t), warning: v } })} />
            </Stack>
          ))}
        </Stack>
      )}
    </FormDialog>
  );
}

export default function KpisPage() {
  const { can } = useAuth();
  const nav = useNavigate();
  const [warehouseId, setWarehouseId] = useState(0);
  const [days, setDays] = useState<number>(30);
  const [grain, setGrain] = useState<Grain>('day');
  const [open, setOpen] = useState<string | null>(null);
  const [targets, setTargets] = useState(false);
  const { from, to } = rangeFor(days);
  const report = useQuery({
    queryKey: ['kpis', warehouseId, from, to, grain],
    queryFn: () => api<KpiReport>('GET', `/api/kpis?warehouseId=${warehouseId}&from=${from}&to=${to}&grain=${grain}`),
  });
  const series = report.data?.kpis.find((k) => k.kpi === open);
  return (
    <Page>
      <PageHeader title="KPIs" subtitle={report.data ? `${from} to ${to}, ${report.data.timeZone}; computed from the records` : undefined}
        actions={<>
          <Button onClick={() => nav(`/reports?tab=library&report=kpis`)}>Export</Button>
          {can('MANAGE_SETTINGS') && <Button startIcon={<TuneIcon />} onClick={() => setTargets(true)}>Targets</Button>}
        </>}>
        <Stack direction="row" spacing={2} sx={{ flexWrap: 'wrap', rowGap: 1, alignItems: 'center' }}>
          <WarehouseSelect value={warehouseId || null} onChange={(id) => setWarehouseId(id ?? 0)} all="All warehouses" size="small" />
          <ToggleButtonGroup size="small" exclusive value={days} onChange={(_, v) => v && setDays(v)} aria-label="Range">
            {RANGES.map((r) => <ToggleButton key={r} value={r}>{r} days</ToggleButton>)}
          </ToggleButtonGroup>
          <ToggleButtonGroup size="small" exclusive value={grain} onChange={(_, v) => v && setGrain(v)} aria-label="By">
            {GRAINS.map((g) => <ToggleButton key={g} value={g}>By {g}</ToggleButton>)}
          </ToggleButtonGroup>
        </Stack>
      </PageHeader>
      <ErrorAlert error={report.error} onRetry={() => report.refetch()} sx={{ mb: 2 }} />
      {!report.data ? (!report.error && <Loading variant="block" label="Computing the KPIs" />) : <KpiTiles report={report.data} onOpen={setOpen} />}
      {series && <KpiDetail series={series} warehouseId={warehouseId} grain={grain} onClose={() => setOpen(null)} />}
      {targets && <TargetsDialog warehouseId={warehouseId} onClose={() => setTargets(false)} />}
    </Page>
  );
}

/** The dashboard's KPI row: four headline KPIs over the last 7 days. */
export function DashboardKpis({ warehouseId }: { warehouseId: number }) {
  const nav = useNavigate();
  const { from, to } = rangeFor(7);
  const report = useQuery({
    queryKey: ['kpis', warehouseId, from, to, 'day'],
    queryFn: () => api<KpiReport>('GET', `/api/kpis?warehouseId=${warehouseId}&from=${from}&to=${to}&grain=day`),
  });
  if (!report.data) return null;
  return (
    <Section title="KPIs, last 7 days" actions={<Button size="small" onClick={() => nav('/kpis')}>All KPIs</Button>}>
      <KpiTiles report={report.data} only={['on_time_shipment', 'order_accuracy', 'dock_to_stock', 'inventory_accuracy_locations']} onOpen={() => nav('/kpis')} />
    </Section>
  );
}
