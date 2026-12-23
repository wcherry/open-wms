import React, { useCallback, useEffect, useState } from 'react';
import { Button, Chip, Typography, FormControl, InputLabel, Menu, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow} from '@mui/material';
import { BaseProps, WorkerSummary, Warehouse, Schedule } from './schema';
import {useLocation} from 'react-router';
import { api, errorMessage, fetchAll } from './service';
import { calcThisWeekEndDate, calcThisWeekStartDate } from './helper';
import { DatePicker } from '@mui/x-date-pickers';
import dayjs from 'dayjs';
import Page from './components/Page';
import { useAuth } from './auth';
import type { LaborPlan, ShiftPlan } from './api-types';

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
export default function SchedulePage(props : BaseProps) {
  const [loading, setLoading] = useState<boolean>(true);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [workers, setWorkers] = useState<WorkerSummary[]>([]);
  const [selectedWorker, setSelectedWorker] = useState<WorkerSummary | null>(null);
  const [warehouses, setWarehouses] = useState<Warehouse[]>([]);
  const [startDate, setStartDate] = useState<Date>(calcThisWeekStartDate());
  const [endDate, setEndDate] = useState<Date>(calcThisWeekEndDate());
  const [date, setDate] = useState<number>(1);
  const [schedules, setSchedules] = useState<Schedule[]>([]);
  const [menu, setMenu] = useState<{ anchor: HTMLElement, cell: Cell } | null>(null);
  const [dragged, setDragged] = useState<Cell | null>(null);

  const location = useLocation();
  const { can } = useAuth();
  const [plan, setPlan] = useState<ShiftPlan[]>([]);

  const getSchedules = async () => {
    console.log("Getting schedules, ", startDate, endDate, selectedWarehouse);
    const schedules = await fetchAll(`/api/schedules`,{warehouseId: selectedWarehouse, startDate: isoDate(startDate), endDate: isoDate(endDate)});
    setSchedules(schedules);
    // People needed against scheduled, per shift (MANAGE_WORKFORCE)
    if (can('MANAGE_WORKFORCE')) {
      try {
        const p = await api<LaborPlan>('GET', `/api/labor/plan?warehouseId=${selectedWarehouse}&from=${isoDate(startDate)}&to=${isoDate(endDate)}`);
        setPlan(p.shifts);
      } catch {
        setPlan([]);
      }
    }
  }

  const getWorkers = async () => {
    const workers = await fetchAll(`/api/warehouses/${selectedWarehouse}/workers`);
    setWorkers(workers);
  };

  const getWarehouses = async () => {
    const warehouses = await fetchAll('/api/warehouses');
    setWarehouses(warehouses);
  };

  useEffect(()=>{getWorkers()},
  [selectedWarehouse])

  useEffect(()=>{
    getSchedules();
  }, [startDate, endDate, selectedWarehouse])

  useEffect(() => {
    console.log('Loading...');
    setEndDate(calcThisWeekEndDate());
    setStartDate(calcThisWeekStartDate());
    handleRefreshData();
  }, []);

  const handleRefreshData = async () => {
    console.log('Refreshing...');

    setLoading(true);
    let p1 = getWarehouses();
    let p2 = getWorkers();
    let p3 = getSchedules();
    Promise.all([p1, p2, p3]).then(() => setLoading(false));
  }

  const handleWarehouseChange = (event: any) => {
    setSelectedWarehouse(() => event.target.value);
  }

  const handleWorkerChange = (event: any) => {
    setSelectedWorker(() => event.target.value);
  }

  /** The worker's shift that day, if any. */
  const shiftOn = (workerId: number, date: string) =>
    schedules.find((s) => s.workerId === workerId && s.shiftId.substring(0, 10) === date);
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
      props.setNotification(message);
    } catch (e) {
      props.setNotification(errorMessage(e));
    }
    await getSchedules();
  };

  const handlePick = (shift: number | null) => {
    if (!menu) return;
    const cell = menu.cell;
    setMenu(null);
    change(() => assign(cell, shift), shift ? `${cell.worker.firstName} works shift ${shift} on ${cell.date}` : `${cell.worker.firstName} is off on ${cell.date}`);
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
    }, `Moved shift ${shift} to ${target.worker.firstName} on ${target.date}`);
  };

  const handleCopyPreviousWeek = () => {
    const from = isoDate(dayjs(startDate).subtract(7, 'day').toDate());
    const to = isoDate(startDate);
    const targets = selectedWarehouse ? [selectedWarehouse] : warehouses.map((w) => w.id);
    change(async () => {
      let copied = 0;
      for (const warehouseId of targets) {
        copied += (await api<{ copied: number }>('POST', '/api/schedules/copy', { warehouseId, fromDate: from, toDate: to })).copied;
      }
      return copied;
    }, `Copied the week of ${from} to ${to}`);
  };

  function handleDateChange(value: number): void {
    setDate(value);
    if(value === 0){
      setStartDate(calcThisWeekStartDate(-7));
      setEndDate(calcThisWeekEndDate(-7));
    } else if(value === 1){
      setStartDate(calcThisWeekStartDate());
      setEndDate(calcThisWeekEndDate());
    } else if(value === 2){
      setStartDate(calcThisWeekStartDate(7));
      setEndDate(calcThisWeekEndDate(7));
    }
  }

  let lastWeekStart = calcThisWeekStartDate(-7).toLocaleDateString();
  let lastWeekEnd = calcThisWeekEndDate(-7).toLocaleDateString();
  let thisWeekStart = calcThisWeekStartDate().toLocaleDateString();
  let thisWeekEnd = calcThisWeekEndDate().toLocaleDateString();
  let nextWeekStart = calcThisWeekStartDate(7).toLocaleDateString();
  let nextWeekEnd = calcThisWeekEndDate(7).toLocaleDateString();

  let currentDate = new Date(startDate);
  let dateHeaders : string[] = []
  while(currentDate <= endDate) {
    dateHeaders.push(isoDate(currentDate));
    currentDate.setDate(currentDate.getDate() + 1);
  }

  return (
    <Page>
      <div style={{display: "flex", padding:"8px", marginBottom: "8px"}}>
      <div style={{width: "30%"}}>
      <FormControl style={{width: "100%"}}>
          <InputLabel id="demo-simple-select-label">Date</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={date}
            // label="All"
            onChange={(e) => handleDateChange(Number(e.target.value))}
          >
            <MenuItem key={0} value={0}>Last Week ({lastWeekStart} - {lastWeekEnd})</MenuItem>
            <MenuItem key={1} value={1}>This Week ({thisWeekStart} - {thisWeekEnd})</MenuItem>
            <MenuItem key={2} value={2}>Next Week ({nextWeekStart} - {nextWeekEnd})</MenuItem>
            <MenuItem key={3} value={3}>Custom Dates...</MenuItem>
          </Select>
        </FormControl>
        {date == 3 &&
         (<div style={{display: "flex", flexDirection: "row", marginTop: "12px"}}>
          <DatePicker
              label="Start Date"
              slotProps={{ textField: { size: 'small' } }}
              value={dayjs(startDate)}
              onChange={(d) => {if(d) setStartDate(dayjs(d).toDate())}}
          />
          <DatePicker
            label="End Date"
            slotProps={{ textField: { size: 'small' } }}
            value={dayjs(endDate)}
            onChange={(d) => {if(d) setEndDate(dayjs(d).toDate())}}
          />
        </div>  
        )}
        </div>
        <FormControl style={{width: "30%", marginLeft: "60px"}}>
          <InputLabel id="demo-simple-select-label">Warehouse</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={selectedWarehouse}
            label="All"
            onChange={handleWarehouseChange}
          >
            <MenuItem key={0} value={0}>All</MenuItem>
            {warehouses.map(it => <MenuItem key={it.id} value={it.id}>{it.name}</MenuItem>)}
          </Select>
        </FormControl>
        <FormControl style={{width: "30%", marginLeft: "60px"}}>
          <InputLabel id="demo-simple-select-label">Skills</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={0}
            label="All"
            onChange={handleWorkerChange}
          >
            <MenuItem key={0} value={0}>All</MenuItem>
            <MenuItem key={1} value={1}>Forklift</MenuItem>
            <MenuItem key={2} value={2}>Pallet Jack</MenuItem>
            <MenuItem key={3} value={3}>Maintaince</MenuItem>
          </Select>
        </FormControl>
        <Button variant="outlined" style={{marginLeft: "24px"}} onClick={handleCopyPreviousWeek}>Copy previous week</Button>
        </div>
      <Menu open={menu != null} anchorEl={menu?.anchor} onClose={() => setMenu(null)}>
        {[1, 2, 3].map((n) => <MenuItem key={n} onClick={() => handlePick(n)}>Shift {n}</MenuItem>)}
        <MenuItem onClick={() => handlePick(null)}>Off</MenuItem>
      </Menu>
      <TableContainer component={Paper} style={{height: "82%", maxHeight: "100vh" }}>
        <Table style={{ minWidth: "80%" }} stickyHeader>
          <TableHead>
            <TableRow>
              <TableCell style={{minWidth: "160px"}}>Name</TableCell>
              <TableCell style={{minWidth: "110px"}}>Warehouse</TableCell>
              {dateHeaders.map((it) => (
                <TableCell key={it} style={{minWidth: "80px"}}>{dayjs(it).format('ddd M/D')}</TableCell>
              ))}
            </TableRow>
          </TableHead>
          <TableBody>
          {workers.length === 0 && loading === false ?
          (<TableRow key={-1} onClick={handleRefreshData} style={{ cursor: 'pointer' }}>
                <TableCell colSpan={dateHeaders.length + 2} component="th" scope="row" align='center'>No Data Found, Click to Refresh</TableCell>
                </TableRow>) :

            workers.map((w) => (
              <TableRow tabIndex={-1} key={w.id}>
                <TableCell component="th" scope="row">{w.lastName}, {w.firstName}</TableCell>
                <TableCell>{w.warehouse}</TableCell>
                {dateHeaders.map((it)  => {
                  const cell = { worker: w, date: it };
                  const shift = shiftNumber(shiftOn(w.id || 0, it));
                  return (
                    <TableCell key={it} width={"120px"} style={{ cursor: 'pointer' }}
                      onClick={(e) => setMenu({ anchor: e.currentTarget, cell })}
                      onDragOver={(e) => e.preventDefault()}
                      onDrop={(e) => { e.preventDefault(); handleDrop(cell); }}>
                      {shift ? (
                        <Chip size="small" label={`Shift ${shift}`} color={SHIFT_COLORS[shift] ?? 'default'} draggable
                          onDragStart={() => setDragged(cell)} />
                      ) : <span style={{ color: '#bbb' }}>–</span>}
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
                      <div key={s.id} style={{ fontSize: 12, whiteSpace: 'nowrap', color: s.gapPeople < 0 ? '#d32f2f' : undefined }}
                        title={`${s.neededHours} h needed, ${s.scheduledHours} h scheduled`}>
                        {selectedWarehouse === 0 ? `W${s.warehouseId} ` : ''}S{s.number}: {s.workers}/{s.peopleNeeded}
                      </div>
                    ))}
                  </TableCell>
                ))}
              </TableRow>
            )}
          </TableBody>
        </Table>
      </TableContainer>
    </Page>
  );
}