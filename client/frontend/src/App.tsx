import React from 'react';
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
import type { User as AuthUser } from './api-types';
import ShipRecvPage from './ShipRecvPage';
import LoginPage from './LoginPage';
import LandingPage from './LandingPage';
import ReportsPage from './ReportsPage';
import KpisPage from './KpisPage';
import { ReportDownloadPage } from './ReportLibrary';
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
import ReturnsPage from './Returns';
import VendorReturnsPage from './VendorReturns';
import RecallsPage from './Recalls';
import ReplenishmentPage from './Replenishment';
import SlottingPage from './Slotting';
import ContainersPage from './Containers';
import SerialsPage from './Serials';
import KittingPage from './Kitting';
import NavBar from './NavBar';
import { Box, LinearProgress, Typography } from '@mui/material';
import { AppThemeProvider } from './theme';
import { ConfirmProvider, NotificationProvider } from './ui';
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
import PlatformPage from './PlatformPage';
import InvitePage from './InvitePage';

function Shell() {
  const { session, setSession } = useAuth();
  const { pathname } = useLocation();
  const onLoginPage = isLoginPath(pathname);

  // Dates show in the warehouse's time zone once the settings are read (KI-43).
  // A carrier user sees only the carrier portal (design.md §19.1), which reads no settings.
  const carrier = session?.user.role === 'carrier';
  const locale = useQuery({ queryKey: ['locale'], queryFn: loadLocale, enabled: session !== null && !onLoginPage && !carrier, staleTime: Infinity });


  const setAuthUser = (authUser : AuthUser|null) => {
    if (authUser === null) setSession(null);
  }
  const page = (element: React.ReactNode) => <RequireAuth>{element}</RequireAuth>;
  const only = (anyOf: Permission[], element: React.ReactNode) => <RequirePermission anyOf={anyOf}>{element}</RequirePermission>;

  if (pathname === '/platform' || pathname.startsWith('/platform/')) return <PlatformPage />;

  if (carrier && !onLoginPage) {
    return (
      <Box sx={{ minHeight: '100vh' }}>
        <Routes>
          <Route path="/account" element={page(<><CarrierPortalBack /><AccountSettingsPage /></>)} />
          <Route path="*" element={page(<CarrierPortal />)} />
        </Routes>
      </Box>
    );
  }

  return (
      <Box key={locale.dataUpdatedAt} sx={{ minHeight: '100vh', display: 'flex', flexDirection: 'column' }}>
        {session && !onLoginPage ? <NavBar /> : null}
        <Box component="main" sx={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
        {/* Pages mount once the locale is in: the key above remounts everything when it arrives,
            which would drop a dialog opened or text typed in the meantime. */}
        {locale.isLoading ? <LinearProgress aria-label="Loading" /> : <Routes>
          <Route path="/" element={page(<LandingPage user={session?.user as unknown as AuthUser ?? null} />)} />
          <Route path="/invite/:token" element={<InvitePage />} />
          <Route path="/login" element={<LoginPage setUser={setAuthUser} />} />
          <Route path="/logout" element={<LoginPage setUser={setAuthUser} logout={true} />} />
          <Route path="/reports" element={page(<ReportsPage />)} />
          <Route path="/reports/downloads/:token" element={page(<ReportDownloadPage />)} />
          <Route path="/kpis" element={page(<KpisPage />)} />
          <Route path="/notifications" element={page(<NotificationsPage />)} />
          <Route path="/cycle-counts" element={page(<CycleCountsPage />)} />
          <Route path="/maintenance" element={page(<MaintenancePage />)} />
          <Route path="/account" element={page(<AccountSettingsPage />)} />
          <Route path="/settings" element={only(['MANAGE_SETTINGS'], <SettingsPage />)} />
          <Route path="/warehouses" element={page(<WarehousesPage />)} />
          <Route path="/warehouse/:warehouseId/layout" element={page(<LayoutPage />)} />
          <Route path="/warehouse/:warehouseId/storage" element={page(<WarehouseStoragePage />)} />
          <Route path="/warehouse/:warehouseId" element={page(<WarehousePage />)} />
          <Route path="/exceptions" element={page(<ExceptionsPage />)} />
          <Route path="/orders" element={page(<OrdersPage />)} />
          <Route path="/packing" element={only(['FLOOR_WORK'], <PackingPage />)} />
          <Route path="/inventory" element={page(<InventoryPage />)} />
          <Route path="/adjustments" element={page(<AdjustmentsPage />)} />
          <Route path="/quality" element={page(<QualityPage />)} />
          <Route path="/tasks" element={page(<TasksPage />)} />
          <Route path="/labor" element={page(<LaborPage />)} />
          <Route path="/moves" element={page(<MovesPage />)} />
          <Route path="/transfers" element={page(<TransfersPage />)} />
          <Route path="/returns" element={page(<ReturnsPage />)} />
          <Route path="/vendor-returns" element={page(<VendorReturnsPage />)} />
          <Route path="/recalls" element={page(<RecallsPage />)} />
          <Route path="/replenishment" element={page(<ReplenishmentPage />)} />
          <Route path="/slotting" element={page(<SlottingPage />)} />
          <Route path="/containers" element={page(<ContainersPage />)} />
          <Route path="/serials" element={page(<SerialsPage />)} />
          <Route path="/kitting" element={page(<KittingPage />)} />
          <Route path="/schedule" element={page(<SchedulePage />)} />
          <Route path="/schedule/loads" element={page(<LoadSchedulePage />)} />
          <Route path="/ship-receive" element={page(<ShipRecvPage />)} />
          <Route path="/docks/schedule" element={page(<DockSchedulePage />)} />
          <Route path="/yard" element={page(<YardPage />)} />
          <Route path="/carrier" element={only(['BOOK_APPOINTMENTS'], <CarrierPortal />)} />
          <Route path="/gate" element={only(['FLOOR_WORK'], <GatePage />)} />
          <Route path="/workers" element={only(['MANAGE_WORKFORCE'], <WorkersPage />)} />
          <Route path="/users" element={only(['MANAGE_USERS'], <UsersPage />)} />
          <Route path="/integrations" element={only(['MANAGE_INTEGRATIONS'], <IntegrationsPage />)} />
          <Route path="/companies" element={page(<CompaniesPage />)} />
          <Route path="/timesheets" element={only(['MANAGE_WORKFORCE'], <TimesheetPage />)} />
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
        <NotificationProvider>
          <ConfirmProvider>
            <Shell />
          </ConfirmProvider>
        </NotificationProvider>
      </AuthProvider>
    </Router>
    </LocalizationProvider>
    </AppThemeProvider>
    </QueryClientProvider>
  );
}

export default App;
