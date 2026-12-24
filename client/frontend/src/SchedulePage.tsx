import React, { useState } from 'react';
import {
  Button, ButtonBase, Chip, Menu, MenuItem, Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, Typography,
} from '@mui/material';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import dayjs from 'dayjs';
import { WorkerSummary, Warehouse, Schedule } from './schema';
import { api, errorMessage } from './service';
import { calcThisWeekEndDate, calcThisWeekStartDate } from './helper';
import Page from './components/Page';
import { useAuth } from './auth';
import type { LaborPlan, ShiftPlan } from './api-types';
import { DateField, EmptyState, ErrorAlert, Loading, PageHeader, SelectField, WarehouseSelect, formatDay, useNotify } from './ui';

const SHIFT_COLORS = ['default', 'primary', 'secondary', 'warning'] as const;

/** A local date as YYYY-MM-DD (toISOString would shift it to UTC). */
const isoDate = (d: Date) => dayjs(d).format('YYYY-MM-DD');

type Cell = { worker: WorkerSummary, date: string };

/** The plan's shifts on a day (design.md §21.3), first shift first. */
export const plannedOn = (shifts: ShiftPlan[], date: string) =>
  shifts.filter((s) => s.date === date).sort((a, b) => a.number - b.number || a.warehouseId - b.warehouseId);

/**
 * The weekly worker grid. Click a cell to choose a shift or a day off; drag a shift onto another
 * day (or another worker) to move it; "Copy previous week" repeats last week's shifts.
 */
export default function SchedulePage() {
  const notify = useNotify();
  const queryClient = useQueryClient();
  const { can } = useAuth();
  const [warehouseId, setWarehouseId] = useState<number | null>(null);
  const [skill, setSkill] = useState<string | null>(null);
  const [period, setPeriod] = useState<number>(1);
  const [startDate, setStartDate] = useState(isoDate(calcThisWeekStartDate()));
  const [endDate, setEndDate] = useState(isoDate(calcThisWeekEndDate()));
  const [menu, setMenu] = useState<{ anchor: HTMLElement, cell: Cell } | null>(null);
  const [dragged, setDragged] = useState<Cell | null>(null);
  const selectedWarehouse = warehouseId ?? 0;

  const warehouses = useQuery({ queryKey: ['warehouses'], queryFn: () => api<Warehouse[]>('GET', '/api/warehouses') });
  const workers = useQuery({
    queryKey: ['workers', selectedWarehouse],
    queryFn: () => api<WorkerSummary[]>('GET', `/api/warehouses/${selectedWarehouse}/workers`),
  });
  const range = `warehouseId=${selectedWarehouse}&startDate=${startDate}&endDate=${endDate}`;
  const schedules = useQuery({ queryKey: ['schedules', range], queryFn: () => api<Schedule[]>('GET', `/api/schedules?${range}`) });
  // People needed against scheduled, per shift (MANAGE_WORKFORCE)
  const planQuery = useQuery({
    queryKey: ['labor', 'plan', 'schedule', selectedWarehouse, startDate, endDate],
    enabled: can('MANAGE_WORKFORCE'),
    queryFn: () => api<LaborPlan>('GET', `/api/labor/plan?warehouseId=${selectedWarehouse}&from=${startDate}&to=${endDate}`).catch(() => null),
  });
  const plan = planQuery.data?.shifts ?? [];

  const shown = (workers.data ?? []).filter((w) => !skill || (w.skills ?? '').toLowerCase().split(',').map((x) => x.trim()).includes(skill.toLowerCase()));
  const skills = Array.from(new Set((workers.data ?? []).flatMap((w) => (w.skills ?? '').split(',').map((x) => x.trim()).filter(Boolean)))).sort();

  /** The worker's shift that day, if any. */
  const shiftOn = (workerId: number, date: string) =>
    schedules.data?.find((s) => s.workerId === workerId && s.shiftId.substring(0, 10) === date);
  const shiftNumber = (schedule?: Schedule) => (schedule ? Number(schedule.shiftId.substring(11)) : null);

  /** The warehouse a change is made in: the selected one, else the worker's own. */
  const warehouseFor = (worker: WorkerSummary) => selectedWarehouse || worker.defaultWarehouseId;

  const assign = async (cell: Cell, shift: number | null) => {
    await api('PUT', '/api/schedules/assignments', {
      warehouseId: warehouseFor(cell.worker), workerId: cell.worker.id, date: cell.date, shiftNumber: shift,
    });
  };

  const change = async (work: () => Promise<unknown>, message: string) => {
    try {
      await work();
      notify(message);
    } catch (e) {
      notify.error(errorMessage(e));
    }
    queryClient.invalidateQueries({ queryKey: ['schedules'] });
    queryClient.invalidateQueries({ queryKey: ['labor'] });
  };

  const handlePick = (shift: number | null) => {
    if (!menu) return;
    const cell = menu.cell;
    setMenu(null);
    change(() => assign(cell, shift), shift ? `${cell.worker.firstName} works shift ${shift} on ${formatDay(cell.date)}` : `${cell.worker.firstName} is off on ${formatDay(cell.date)}`);
  };

  const handleDrop = (target: Cell) => {
    const source = dragged;
    setDragged(null);
    if (!source || (source.worker.id === target.worker.id && source.date === target.date)) return;
    const shift = shiftNumber(shiftOn(source.worker.id || 0, source.date));
    if (!shift) return;
    change(async () => {
      await assign(target, shift);
      await assign(source, null);
    }, `Moved shift ${shift} to ${target.worker.firstName} on ${formatDay(target.date)}`);
  };

  const handleCopyPreviousWeek = () => {
    const from = isoDate(dayjs(startDate).subtract(7, 'day').toDate());
    const to = startDate;
    const targets = selectedWarehouse ? [selectedWarehouse] : (warehouses.data ?? []).map((w) => w.id);
    change(async () => {
      let copied = 0;
      for (const id of targets) {
        copied += (await api<{ copied: number }>('POST', '/api/schedules/copy', { warehouseId: id, fromDate: from, toDate: to })).copied;
      }
      return copied;
    }, `Copied the week of ${formatDay(from)} to ${formatDay(to)}`);
  };

  const week = (offset: number) => [isoDate(calcThisWeekStartDate(offset)), isoDate(calcThisWeekEndDate(offset))] as const;
  const choosePeriod = (value: number) => {
    setPeriod(value);
    if (value < 3) {
      const [from, to] = week((value - 1) * 7);
      setStartDate(from);
      setEndDate(to);
    }
  };
  const periodLabel = (name: string, offset: number) => { const [from, to] = week(offset); return `${name} (${formatDay(from)} – ${formatDay(to)})`; };

  const dateHeaders: string[] = [];
  for (let d = dayjs(startDate); !d.isAfter(dayjs(endDate)) && dateHeaders.length < 62; d = d.add(1, 'day')) dateHeaders.push(d.format('YYYY-MM-DD'));

  const error = workers.error ?? schedules.error;
  return (
    <Page>
      <PageHeader title="Schedule" subtitle="Choose a cell to set a shift or a day off; drag a shift to move it."
        actions={<Button variant="outlined" onClick={handleCopyPreviousWeek}>Copy previous week</Button>}>
        <SelectField label="Dates" value={period} onChange={(v) => v != null && choosePeriod(v)} minWidth={260}
          options={[
            { value: 0, label: periodLabel('Last week', -7) },
            { value: 1, label: periodLabel('This week', 0) },
            { value: 2, label: periodLabel('Next week', 7) },
            { value: 3, label: 'Custom dates…' },
          ]} />
        {period === 3 && (
          <>
            <DateField label="Start date" value={startDate} onChange={(d) => d && setStartDate(d)} max={endDate} />
            <DateField label="End date" value={endDate} onChange={(d) => d && setEndDate(d)} min={startDate} />
          </>
        )}
        <WarehouseSelect value={warehouseId} onChange={setWarehouseId} all="All warehouses" />
        <SelectField label="Skill" value={skill} onChange={setSkill} none="All skills" options={skills.map((k) => ({ value: k, label: k }))} />
      </PageHeader>
      <Menu open={menu != null} anchorEl={menu?.anchor} onClose={() => setMenu(null)}>
        {[1, 2, 3].map((n) => <MenuItem key={n} onClick={() => handlePick(n)}>Shift {n}</MenuItem>)}
        <MenuItem onClick={() => handlePick(null)}>Off</MenuItem>
      </Menu>
      <ErrorAlert error={error} onRetry={() => { workers.refetch(); schedules.refetch(); }} sx={{ mb: 2 }} />
      {workers.isPending ? <Loading label="Loading the schedule" /> : shown.length === 0 ? (
        <EmptyState title={skill ? `No workers with the ${skill} skill.` : 'No workers yet.'}>Add workers on Workforce → Workers.</EmptyState>
      ) : (
        // An editable grid (every cell picks a shift, and shifts drag between cells), so a plain
        // table rather than DataTable.
        <TableContainer component={Paper} sx={{ maxHeight: '75vh' }}>
          <Table size="small" stickyHeader aria-label="Shifts by worker and day">
            <TableHead>
              <TableRow>
                <TableCell sx={{ minWidth: 160 }}>Name</TableCell>
                <TableCell sx={{ minWidth: 110 }}>Warehouse</TableCell>
                {dateHeaders.map((it) => <TableCell key={it} sx={{ minWidth: 80 }}>{formatDay(it, { weekday: 'short', month: 'numeric', day: 'numeric' })}</TableCell>)}
              </TableRow>
            </TableHead>
            <TableBody>
              {shown.map((w) => (
                <TableRow key={w.id}>
                  <TableCell component="th" scope="row">{[w.lastName, w.firstName].filter(Boolean).join(', ')}</TableCell>
                  <TableCell>{w.warehouse}</TableCell>
                  {dateHeaders.map((it) => {
                    const cell = { worker: w, date: it };
                    const shift = shiftNumber(shiftOn(w.id || 0, it));
                    return (
                      <TableCell key={it} onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); handleDrop(cell); }} sx={{ p: 0.5 }}>
                        <ButtonBase onClick={(e) => setMenu({ anchor: e.currentTarget, cell })} sx={{ width: '100%', minHeight: 32, justifyContent: 'flex-start', px: 0.5, borderRadius: 1 }}
                          aria-label={`${w.firstName ?? w.username} on ${formatDay(it)}: ${shift ? `shift ${shift}` : 'no shift'}`}>
                          {shift ? (
                            <Chip size="small" label={`Shift ${shift}`} color={SHIFT_COLORS[shift] ?? 'default'} draggable onDragStart={() => setDragged(cell)} />
                          ) : <Typography component="span" color="text.secondary">—</Typography>}
                        </ButtonBase>
                      </TableCell>
                    );
                  })}
                </TableRow>
              ))}
              {plan.length > 0 && (
                <TableRow data-testid="needed-row">
                  <TableCell component="th" scope="row" colSpan={2}>
                    <b>Scheduled / needed</b>
                    <Typography component="div" variant="caption" color="text.secondary">people per shift (People → Labor → Plan)</Typography>
                  </TableCell>
                  {dateHeaders.map((it) => (
                    <TableCell key={it}>
                      {plannedOn(plan, it).map((s) => (
                        <Typography component="div" variant="caption" key={s.id} sx={{ whiteSpace: 'nowrap', color: s.gapPeople < 0 ? 'error.main' : undefined }}
                          title={`${s.neededHours} h needed, ${s.scheduledHours} h scheduled`}>
                          {selectedWarehouse === 0 ? `W${s.warehouseId} ` : ''}S{s.number}: {s.workers}/{s.peopleNeeded}
                        </Typography>
                      ))}
                    </TableCell>
                  ))}
                </TableRow>
              )}
            </TableBody>
          </Table>
        </TableContainer>
      )}
    </Page>
  );
}
