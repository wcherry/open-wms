import React, { useEffect, useState } from 'react';
import { FormControl, Paper, Table, TableBody, TableCell, TableContainer, TableHead, TableRow, TextField} from '@material-ui/core';
import InventoryDetailsModal from './InventoryDetailsModal';
import { BaseProps, Inventory, Timesheet, Warehouse } from './schema';
import { formatShortDate, startOfWeek } from './helper';
import { fetchAll } from './service';
import WarehouseDropdown from './components/WarehouseDropdown';
import TimeFrameDropdown from './components/TimeFrameDropdown';
import Title from './components/Title';
import SearchBar from './components/SearchBar';
import PanelBar from './components/PanelBar';
import BasicTable from './components/BasicTable';
import { start } from 'repl';
import { DatePicker } from '@mui/x-date-pickers/DatePicker';
import dayjs, { Dayjs } from 'dayjs';

export default function InventoryPage(props : BaseProps) {
  const [loading, setLoading] = useState<boolean>(true);
  const [startWeek, setStartWeek] = useState(dayjs(startOfWeek(new Date())));
  const [timesheets, setTimesheets] = useState<[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [selectedInventory, setSelectedInventory] = useState<Inventory|null>(null);
  
  const getTimesheets = async () => {
    const timesheets = await fetchAll('/api/workers/timeclocks', {startWeek: formatShortDate(startWeek.toDate())});
    setTimesheets(timesheets.map((timesheet: Timesheet) => {  return  {
        userId: `${timesheet.userId} (${timesheet.username})`,
        fullName: timesheet.fullName,
        normal: timesheet.normalTimeWorked/60,
        overtime: timesheet.overtimeWorked/60,
        monday: timesheet.days[0]?.totalTimeHours,
        tuesday: timesheet.days[1]?.totalTimeHours,
        wednesday: timesheet.days[2]?.totalTimeHours,
        thursday: timesheet.days[3]?.totalTimeHours,
        friday: timesheet.days[4]?.totalTimeHours,
        saturday: timesheet.days[5]?.totalTimeHours,
        sunday: timesheet.days[6]?.totalTimeHours,
      }}
    ));

  };

  useEffect(()=>{getTimesheets()},
  [startWeek])

  useEffect(() => {
    console.log('Loading...');
    const p = getTimesheets();
    p.then(() => setLoading(false));
  }, []);

  const handleRefreshData = async () => {
    console.log('Refreshing...');

    setLoading(true);
    const p = getTimesheets();
    p.then(() => setLoading(false));
  }

  const handleDateChange = (date: any) => {
    setStartWeek(() => dayjs(startOfWeek(date)));
  }

  const handleHelp = () => {
    console.log("Help clicked")
  }

  const headers = [
    { id: 'userId', label: 'User ID'},
    { id: 'fullName', label: 'Full Name'},
    { id: 'normal', label: 'Normal Hours'},
    { id: 'overtime', label: 'Overtime Hours'},
    { id: 'monday',label: 'Monday'},
    { id: 'tuesday' ,label: 'Tuesday'},
    { id: 'wednesday', label: 'Wednesday'},
    { id: 'thursday', label: 'Thursday'},
    { id: 'friday', label: 'Friday'},
    { id: 'saturday', label: 'Saturday'},
    { id: 'sunday', label: 'Sunday'},
  ];

  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
      {/* <InventoryDetailsModal value={selectedInventory} show={showDetailsModal} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/> */}
      <PanelBar title="Timesheet">
        <DatePicker value={startWeek}
          onChange={(newValue) => newValue && handleDateChange(newValue)}/>
        {/* <SearchBar /> */}
      </PanelBar>
      <BasicTable key='userId' loading={loading} refreshData={handleRefreshData} headers={headers} data={timesheets} onRowClick={() => {}}/>
    </div>
  );
}
