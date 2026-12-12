import React, { useState } from 'react';
import { BrowserRouter as Router, Routes, Route, Link } from 'react-router';
import ExceptionsPage from './ExceptionsPage';
import InventoryPage from './InventoryPage';
import { AuthUser } from './schema';
import ShipRecvPage from './ShipRecvPage';
import LoginPage from './LoginPage';
import Notification from './Notification';
import LandingPage from './LandingPage';
import ReportsPage from './ReportsPage';
import NotificationsPage from './NotificationsPage';
import CycleCountsPage from './CycleCountsPage';
import SettingsPage from './SettingsPage';
import NavBar from './NavBar';
import { Fab } from '@mui/material';
import WorkersPage from './WorkersPage';
import SchedulePage from './SchedulePage';
import { LocalizationProvider } from '@mui/x-date-pickers';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs'
import WarehousePage from './WarehousePage';
import WarehousesPage from './WarehousesPage';
import UsersPage from './UsersPage';
import CompaniesPage from './CompaniesPage';
import TimesheetPage from './TimesheetPage';
import WarehouseStoragePage from './WarehouseStoragePage';
import MaintenancePage from './MaintenancePage';
import LoadSchedulePage from './LoadSchedulePage';

/** The logged-in user saved by the login page, if any. */
function storedUser(): AuthUser | null {
  const localUser = localStorage.getItem('user');
  if (!localUser) return null;
  try {
    const stored = JSON.parse(localUser);
    // Older versions stored the whole login response, token included.
    const authUser: AuthUser = stored.user ?? stored;
    if (stored.token || stored.user) {
      localStorage.setItem('user', JSON.stringify(authUser));
    }
    return authUser;
  } catch {
    return null;
  }
}

function App() {
  // Read at the first render, so pages that redirect to /login when logged out (the landing
  // page) see the saved user.
  const [user, setUser] = useState<AuthUser|null>(storedUser)
  const [notification, setNotification] = useState('');
  const [popNotification, setPopNotification] = useState(0);

  const applyNotification = (s : string) =>{
    setNotification(s);
    setPopNotification((n) => n + 1);
  }

  const setAuthUser = (authUser : AuthUser|null) => {
    setUser(authUser);
  }

  const handleHelp = () => {
    console.log("Help clicked")
  }

  return (
    <LocalizationProvider dateAdapter={AdapterDayjs}>
    <Router>
      <div style={{ display: 'flex', flexDirection: 'row', overflow: 'hidden',  }}>
        {user ? (
          <NavBar />
        ) : ''}
        <Notification message={notification} showNotification={popNotification} />
        <div className="no-print" style={{position: "fixed", right: "24px", top: "24px"}}>
          <Fab color="primary" aria-label="help" onClick={handleHelp}>
            <h1>?</h1>
          </Fab>
        </div>
        <Routes>
          <Route path="/" element={<LandingPage user={user} />} />
          <Route path="/login" element={<LoginPage setUser={setAuthUser} setNotification={applyNotification} />} />
          <Route path="/logout" element={<LoginPage setUser={setAuthUser} logout={true} setNotification={applyNotification}/>} />
          <Route path="/reports" element={<ReportsPage setNotification={applyNotification} />} />
          <Route path="/notifications" element={<NotificationsPage setNotification={applyNotification} />} />
          <Route path="/cycle-counts" element={<CycleCountsPage setNotification={applyNotification} />} />
          <Route path="/maintenance" element={<MaintenancePage setNotification={applyNotification} />} />
          <Route path="/settings" element={<SettingsPage setNotification={applyNotification} />} />
          <Route path="/warehouses" element={<WarehousesPage setNotification={applyNotification} />} />          
          <Route path="/warehouse/:warehouseId/storage" element={<WarehouseStoragePage setNotification={applyNotification} />} />          
          <Route path="/warehouse/:warehouseId" element={<WarehousePage setNotification={applyNotification} />} />          
          <Route path="/exceptions" element={<ExceptionsPage setNotification={applyNotification} />} />
          <Route path="/inventory" element={<InventoryPage setNotification={applyNotification} />} />
          <Route path="/schedule" element={<SchedulePage setNotification={applyNotification} />} />
          <Route path="/schedule/loads" element={<LoadSchedulePage setNotification={applyNotification} />} />
          <Route path="/ship-receive" element={<ShipRecvPage setNotification={applyNotification} />} />
          <Route path="/workers" element={<WorkersPage setNotification={applyNotification} />} />
          <Route path="/users" element={<UsersPage setNotification={applyNotification} />} />
          <Route path="/companies" element={<CompaniesPage setNotification={applyNotification}/>} />
          <Route path="/timesheets" element={<TimesheetPage setNotification={applyNotification}/>} />
        </Routes>
      </div>
    </Router>
    </LocalizationProvider>
      );
}

export default App;
