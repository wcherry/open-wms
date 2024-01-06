import React, { useCallback, useEffect, useState } from 'react';
import { FormControl, InputLabel, MenuItem, Paper, Select, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import { BaseProps, WorkerSummary, Warehouse, Schedule } from './schema';
import {useLocation} from 'react-router-dom';
import { fetchAll } from './service';
import { calcThisWeekEndDate, calcThisWeekStartDate, dateIterator, getShiftForWorker } from './helper';
import { DatePicker } from '@mui/x-date-pickers';
import dayjs from 'dayjs';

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

  const location = useLocation();

  const getSchedules = async () => {
    console.log("Getting schedules, ", startDate, endDate, selectedWarehouse);
    const schedules = await fetchAll(`/api/schedules`,{warehouseId: selectedWarehouse, startDate: startDate.toISOString().slice(0, 10), endDate: endDate.toISOString().slice(0, 10)});
    setSchedules(schedules);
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

  const handleHelp = () => {
    console.log("Help clicked")
  }

  const handleWorkerDetails = (worker : WorkerSummary) => {
    console.log("Worker details clicked", worker);
  }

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
    dateHeaders.push(currentDate.toISOString().slice(0, 10));
    currentDate.setDate(currentDate.getDate() + 1);
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
      <div style={{display: "flex", backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px"}}>
      <div style={{width: "30%"}}>
      <FormControl style={{width: "100%"}}>
          <InputLabel id="demo-simple-select-label">Date</InputLabel>
          <Select
            labelId="demo-simple-select-label"
            id="demo-simple-select"
            value={date}
            // label="All"
            onChange={(e) => handleDateChange(parseInt(e.target.value as string))}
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
        </div>
      <TableContainer component={Paper} style={{height: "82%", maxHeight: "100vh" }}>
        <Table style={{ minWidth: "80%" }} stickyHeader>
          <TableHead>
            <TableRow>
              <TableCell style={{minWidth: "160px"}}>Name</TableCell>
              <TableCell style={{minWidth: "110px"}}>Warehouse</TableCell>
              {dateHeaders.map((it) => (
                <TableCell style={{minWidth: "80px"}}>{it}</TableCell>
              ))}
            </TableRow>
          </TableHead>
          <TableBody>
          {workers.length === 0 && loading === false ?
          (<TableRow key={-1} onClick={handleRefreshData} style={{ cursor: 'pointer' }}>
                <TableCell colSpan={5} component="th" scope="row" align='center'>No Data Found, Click to Refresh</TableCell>
                </TableRow>) :

            workers.map((w) => (
              <TableRow role="checkbox" tabIndex={-1} key={w.id} onClick={() => handleWorkerDetails(w)} style={{ cursor: 'pointer' }}>
                <TableCell component="th" scope="row">{w.lastName}, {w.firstName}</TableCell>
                <TableCell>{w.warehouse}</TableCell>
                {dateHeaders.map((it)  => (
                  <TableCell width={"120px"}>{getShiftForWorker(w.id||0, it, schedules)}</TableCell>
              ))}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>
    </div>
  );
}