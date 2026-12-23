import React, { useState } from 'react';
import { QueryClientProvider, useQuery } from '@tanstack/react-query';
import { AuthProvider, RequireAuth, RequirePermission, isLoginPath, useAuth } from './auth';
import type { Permission } from './api-types';
import { makeQueryClient } from './queryClient';
import { loadLocale } from './locale';
import GatePage from './GatePage';
import IntegrationsPage from './IntegrationsPage';
import { BrowserRouter as Router, Routes, Route, Link, useLocation } from 'react-router';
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
import OrdersPage from './OrdersPage';
import PackingPage from './PackingPage';
import SettingsPage from './SettingsPage';
import AccountSettingsPage from './AccountSettingsPage';
import LayoutPage from './layout/LayoutPage';
import AdjustmentsPage from './Adjustments';
import QualityPage from './Quality';
import TasksPage from './TasksPage';
import LaborPage from './LaborPage';
import MovesPage from './Moves';
import TransfersPage from './Transfers';
import ReplenishmentPage from './Replenishment';
import SlottingPage from './Slotting';
import ContainersPage from './Containers';
import SerialsPage from './Serials';
import KittingPage from './Kitting';
import NavBar from './NavBar';
import { Box, LinearProgress, Typography } from '@mui/material';
import { AppThemeProvider } from './theme';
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
import DockSchedulePage from './DockSchedulePage';
import YardPage from './YardPage';
import CarrierPortal from './CarrierPortal';
import InvitePage from './InvitePage';

function Shell() {
  const { session, setSession } = useAuth();
  const { pathname } = useLocation();
  const onLoginPage = isLoginPath(pathname);
  const [notification, setNotification] = useState('');
  const [popNotification, setPopNotification] = useState(0);

  // Dates show in the warehouse's time zone once the settings are read (KI-43).
  // A carrier user sees only the carrier portal (design.md §19.1), which reads no settings.
  const carrier = session?.user.role === 'carrier';
  const locale = useQuery({ queryKey: ['locale'], queryFn: loadLocale, enabled: session !== null && !onLoginPage && !carrier, staleTime: Infinity });

  const applyNotification = (s : string) =>{
    setNotification(s);
    setPopNotification((n) => n + 1);
  }

  const setAuthUser = (authUser : AuthUser|null) => {
    if (authUser === null) setSession(null);
  }

  const n = applyNotification;
  const page = (element: React.ReactNode) => <RequireAuth>{element}</RequireAuth>;
  const only = (anyOf: Permission[], element: React.ReactNode) => <RequirePermission anyOf={anyOf}>{element}</RequirePermission>;

  if (carrier && !onLoginPage) {
    return (
      <Box sx={{ minHeight: '100vh' }}>
        <Notification message={notification} showNotification={popNotification} />
        <Routes>
          <Route path="/account" element={page(<><CarrierPortalBack /><AccountSettingsPage setNotification={n} /></>)} />
          <Route path="*" element={page(<CarrierPortal />)} />
        </Routes>
      </Box>
    );
  }

  return (
      <Box key={locale.dataUpdatedAt} sx={{ minHeight: '100vh', display: 'flex', flexDirection: 'column' }}>
        {session && !onLoginPage ? <NavBar /> : null}
        <Notification message={notification} showNotification={popNotification} />
        <Box component="main" sx={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
        {/* Pages mount once the locale is in: the key above remounts everything when it arrives,
            which would drop a dialog opened or text typed in the meantime. */}
        {locale.isLoading ? <LinearProgress aria-label="Loading" /> : <Routes>
          <Route path="/" element={page(<LandingPage user={session?.user as unknown as AuthUser ?? null} />)} />
          <Route path="/invite/:token" element={<InvitePage />} />
          <Route path="/login" element={<LoginPage setUser={setAuthUser} setNotification={n} />} />
          <Route path="/logout" element={<LoginPage setUser={setAuthUser} logout={true} setNotification={n}/>} />
          <Route path="/reports" element={page(<ReportsPage setNotification={n} />)} />
          <Route path="/notifications" element={page(<NotificationsPage setNotification={n} />)} />
          <Route path="/cycle-counts" element={page(<CycleCountsPage setNotification={n} />)} />
          <Route path="/maintenance" element={page(<MaintenancePage setNotification={n} />)} />
          <Route path="/account" element={page(<AccountSettingsPage setNotification={n} />)} />
          <Route path="/settings" element={only(['MANAGE_SETTINGS'], <SettingsPage setNotification={n} />)} />
          <Route path="/warehouses" element={page(<WarehousesPage setNotification={n} />)} />
          <Route path="/warehouse/:warehouseId/layout" element={page(<LayoutPage setNotification={n} />)} />
          <Route path="/warehouse/:warehouseId/storage" element={page(<WarehouseStoragePage setNotification={n} />)} />
          <Route path="/warehouse/:warehouseId" element={page(<WarehousePage setNotification={n} />)} />
          <Route path="/exceptions" element={page(<ExceptionsPage setNotification={n} />)} />
          <Route path="/orders" element={page(<OrdersPage setNotification={n} />)} />
          <Route path="/packing" element={only(['FLOOR_WORK'], <PackingPage setNotification={n} />)} />
          <Route path="/inventory" element={page(<InventoryPage setNotification={n} />)} />
          <Route path="/adjustments" element={page(<AdjustmentsPage setNotification={n} />)} />
          <Route path="/quality" element={page(<QualityPage setNotification={n} />)} />
          <Route path="/tasks" element={page(<TasksPage setNotification={n} />)} />
          <Route path="/labor" element={page(<LaborPage setNotification={n} />)} />
          <Route path="/moves" element={page(<MovesPage setNotification={n} />)} />
          <Route path="/transfers" element={page(<TransfersPage setNotification={n} />)} />
          <Route path="/replenishment" element={page(<ReplenishmentPage setNotification={n} />)} />
          <Route path="/slotting" element={page(<SlottingPage setNotification={n} />)} />
          <Route path="/containers" element={page(<ContainersPage setNotification={n} />)} />
          <Route path="/serials" element={page(<SerialsPage setNotification={n} />)} />
          <Route path="/kitting" element={page(<KittingPage setNotification={n} />)} />
          <Route path="/schedule" element={page(<SchedulePage setNotification={n} />)} />
          <Route path="/schedule/loads" element={page(<LoadSchedulePage setNotification={n} />)} />
          <Route path="/ship-receive" element={page(<ShipRecvPage setNotification={n} />)} />
          <Route path="/docks/schedule" element={page(<DockSchedulePage setNotification={n} />)} />
          <Route path="/yard" element={page(<YardPage setNotification={n} />)} />
          <Route path="/carrier" element={only(['BOOK_APPOINTMENTS'], <CarrierPortal />)} />
          <Route path="/gate" element={only(['FLOOR_WORK'], <GatePage setNotification={n} />)} />
          <Route path="/workers" element={only(['MANAGE_WORKFORCE'], <WorkersPage setNotification={n} />)} />
          <Route path="/users" element={only(['MANAGE_USERS'], <UsersPage setNotification={n} />)} />
          <Route path="/integrations" element={only(['MANAGE_INTEGRATIONS'], <IntegrationsPage setNotification={n} />)} />
          <Route path="/companies" element={page(<CompaniesPage setNotification={n}/>)} />
          <Route path="/timesheets" element={only(['MANAGE_WORKFORCE'], <TimesheetPage setNotification={n}/>)} />
          <Route path="*" element={page(<Typography sx={{ p: 4 }} variant="h5">Page not found</Typography>)} />
        </Routes>}
        </Box>
      </Box>
  );
}

function CarrierPortalBack() {
  return <Box sx={{ p: 2 }}><Link to="/">← Back to dock appointments</Link></Box>;
}

const queryClient = makeQueryClient();

function App() {
  return (
    <QueryClientProvider client={queryClient}>
    <AppThemeProvider>
    <LocalizationProvider dateAdapter={AdapterDayjs}>
    <Router>
      <AuthProvider>
        <Shell />
      </AuthProvider>
    </Router>
    </LocalizationProvider>
    </AppThemeProvider>
    </QueryClientProvider>
  );
}

export default App;
