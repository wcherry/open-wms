import React from 'react';
import { Badge, Box, Collapse, Divider, IconButton, List, ListItemButton, ListItemIcon, ListItemText, Tooltip, Typography } from '@mui/material';
import { NavLink } from 'react-router';
import {
  Assessment, Build, ChevronLeft, ChevronRight, Dashboard, ExpandLess, ExpandMore, Error as ErrorIcon, Event, Inventory2,
  Logout, Notifications, People, Settings, Factory, LocalShipping, FactCheck, Warehouse, ReceiptLong, Inventory, ContentCopy,
} from '@mui/icons-material';
import { useQuery } from '@tanstack/react-query';
import { api } from './service';
import { NOTIFICATIONS_CHANGED } from './NotificationsPage';
import { useAuth } from './auth';
import type { Permission } from './api-types';
import { FULL_VERSION_LABEL, VERSION_LABEL } from './version';

const POLL_MS = 60_000;
const COLLAPSED_KEY = 'nav-collapsed';
const WIDTH = 264;
const MINI = 64;

/** The number of unread notifications, polled and refreshed when the feed changes. */
function useUnreadCount() {
  const query = useQuery({
    queryKey: ['notifications', 'unread'],
    queryFn: () => api<{ unread: number }>('GET', '/api/notifications?unreadOnly=true'),
    refetchInterval: POLL_MS,
  });
  const { refetch } = query;
  React.useEffect(() => {
    const load = () => { refetch(); };
    window.addEventListener(NOTIFICATIONS_CHANGED, load);
    return () => window.removeEventListener(NOTIFICATIONS_CHANGED, load);
  }, [refetch]);
  return query.data?.unread ?? 0;
}

type Entry = { to: string; label: string; end?: boolean; needs?: Permission };
type Section = { label: string; icon: React.ReactNode; to?: string; end?: boolean; needs?: Permission; badge?: number; children?: Entry[] };

function NavRow({ to, end, icon, label, collapsed, badge, nested }: { to: string; end?: boolean; icon?: React.ReactNode; label: string; collapsed: boolean; badge?: number; nested?: boolean }) {
  const row = (
    <ListItemButton
      component={NavLink}
      to={to}
      end={end}
      sx={{
        borderRadius: 2, mx: 1, my: 0.25, pl: nested && !collapsed ? 7 : 1.5, minHeight: 44,
        color: 'text.secondary',
        '&.active': { color: 'primary.main', bgcolor: 'action.selected', fontWeight: 700 },
        '&.active .MuiListItemIcon-root': { color: 'primary.main' },
      }}
    >
      {icon && (
        <ListItemIcon sx={{ minWidth: collapsed ? 0 : 40 }}>
          <Badge color="error" badgeContent={badge} max={99} invisible={!badge}>{icon}</Badge>
        </ListItemIcon>
      )}
      {!collapsed && <ListItemText primary={label} slotProps={{ primary: { sx: { fontWeight: 600, fontSize: 16 } } }} />}
    </ListItemButton>
  );
  return collapsed ? <Tooltip title={label} placement="right">{row}</Tooltip> : row;
}

function NavSection({ section, collapsed, onExpand }: { section: Section; collapsed: boolean; onExpand: () => void }) {
  const [open, setOpen] = React.useState(false);
  const header = (
    <ListItemButton
      onClick={() => (collapsed ? onExpand() : setOpen(!open))}
      sx={{ borderRadius: 2, mx: 1, my: 0.25, pl: 1.5, minHeight: 44, color: open ? 'text.primary' : 'text.secondary' }}
    >
      <ListItemIcon sx={{ minWidth: collapsed ? 0 : 40 }}>{section.icon}</ListItemIcon>
      {!collapsed && <ListItemText primary={section.label} slotProps={{ primary: { sx: { fontWeight: 600, fontSize: 16 } } }} />}
      {!collapsed && (open ? <ExpandLess /> : <ExpandMore />)}
    </ListItemButton>
  );
  return (
    <>
      {collapsed ? <Tooltip title={section.label} placement="right">{header}</Tooltip> : header}
      <Collapse in={open && !collapsed} timeout="auto" unmountOnExit>
        <List disablePadding>
          {section.children!.map((c) => <NavRow key={c.to} to={c.to} end={c.end} label={c.label} collapsed={false} nested />)}
        </List>
      </Collapse>
    </>
  );
}

/** The build's version at the foot of the menu, with a button that copies it for a bug report. */
export function VersionFooter({ label, full }: { label: string; full: string }) {
  const [copied, setCopied] = React.useState(false);
  if (!label) return null;
  const copy = () => {
    navigator.clipboard?.writeText(`OpenWMS ${full}`).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    }, () => undefined);
  };
  return (
    <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, px: 2, pt: 0.5 }}>
      <Tooltip title={`OpenWMS ${full}`}>
        <Typography variant="caption" color="text.secondary">{label}</Typography>
      </Tooltip>
      <Tooltip title={copied ? 'Copied' : 'Copy the version'}>
        <IconButton aria-label="Copy the version" size="small" onClick={copy}>
          <ContentCopy sx={{ fontSize: 14 }} />
        </IconButton>
      </Tooltip>
    </Box>
  );
}

function NavBar() {
  const unread = useUnreadCount();
  const { can, session } = useAuth();
  const [collapsed, setCollapsed] = React.useState(() => localStorage.getItem(COLLAPSED_KEY) === 'true');
  const toggle = (value: boolean) => {
    localStorage.setItem(COLLAPSED_KEY, String(value));
    setCollapsed(value);
  };

  const allowed = (needs?: Permission) => !needs || can(needs);
  const sections: Section[] = ([
    { label: 'Dashboard', icon: <Dashboard />, to: '/', end: true },
    { label: 'Notifications', icon: <Notifications />, to: '/notifications', badge: unread },
    { label: 'Exceptions', icon: <ErrorIcon />, to: '/exceptions' },
    { label: 'Orders', icon: <ReceiptLong />, to: '/orders' },
    { label: 'Packing', icon: <Inventory />, to: '/packing', needs: 'FLOOR_WORK' },
    { label: 'Inventory', icon: <Inventory2 />, children: [{ to: '/inventory', end: true, label: 'Stock' }, { to: '/adjustments', label: 'Adjustments' }, { to: '/quality', label: 'Holds & QC' }, { to: '/moves', label: 'Moves' }, { to: '/transfers', label: 'Transfers' }, { to: '/replenishment', label: 'Replenishment' }, { to: '/containers', label: 'Containers' }, { to: '/serials', label: 'Serials' }, { to: '/kitting', label: 'Kitting' }] },
    { label: 'Cycle Counts', icon: <FactCheck />, to: '/cycle-counts' },
    { label: 'Shipping & Receiving', icon: <LocalShipping />, to: '/ship-receive' },
    { label: 'Gate', icon: <Factory />, to: '/gate', needs: 'FLOOR_WORK' },
    { label: 'Schedules', icon: <Event />, children: [{ to: '/schedule', end: true, label: 'Workers' }, { to: '/schedule/loads', label: 'Loads' }] },
    { label: 'Reports & Printables', icon: <Assessment />, to: '/reports' },
    { label: 'Maintenance', icon: <Build />, to: '/maintenance' },
    { label: 'Warehouses', icon: <Warehouse />, to: '/warehouses' },
    {
      label: 'People', icon: <People />, children: [
        { to: '/workers', label: 'Workers', needs: 'MANAGE_WORKFORCE' },
        { to: '/users', label: 'Users & roles', needs: 'MANAGE_USERS' },
        { to: '/timesheets', label: 'Timesheets', needs: 'MANAGE_WORKFORCE' },
        { to: '/reports?tab=timesheets', label: 'Timesheet export', needs: 'MANAGE_WORKFORCE' },
      ],
    },
    {
      label: 'Settings', icon: <Settings />, children: [
        { to: '/settings', label: 'Settings', needs: 'MANAGE_SETTINGS' },
        { to: '/companies', label: 'Companies' },
        { to: '/integrations', label: 'Integrations', needs: 'MANAGE_INTEGRATIONS' },
      ],
    },
  ] as Section[])
    .filter((s) => allowed(s.needs))
    .map((s) => (s.children ? { ...s, children: s.children.filter((c) => allowed(c.needs)) } : s))
    .filter((s) => !s.children || s.children.length > 0);

  return (
    <Box
      component="nav"
      className="no-print"
      aria-label="Main menu"
      sx={{
        width: collapsed ? MINI : WIDTH, flexShrink: 0, m: 2, py: 1, height: 'calc(100vh - 32px)', overflowY: 'auto', overflowX: 'hidden',
        bgcolor: 'lightyellow', borderRadius: 3, boxShadow: 1, transition: 'width 150ms ease', display: 'flex', flexDirection: 'column',
      }}
    >
      <Box sx={{ display: 'flex', alignItems: 'center', justifyContent: collapsed ? 'center' : 'space-between', px: collapsed ? 0 : 2, py: 1 }}>
        {!collapsed && <Typography variant="h5" sx={{ fontWeight: 800 }}>OpenWMS</Typography>}
        <IconButton aria-label={collapsed ? 'Expand menu' : 'Collapse menu'} onClick={() => toggle(!collapsed)} size="small">
          {collapsed ? <ChevronRight /> : <ChevronLeft />}
        </IconButton>
      </Box>
      {!collapsed && session && (
        <Typography variant="caption" color="text.secondary" sx={{ px: 2, pb: 1 }}>
          {session.user.firstName} {session.user.lastName} · {session.user.role}{session.tenant !== 'default' ? ` · ${session.tenant}` : ''}
        </Typography>
      )}
      <Divider />
      <List sx={{ flexGrow: 1 }}>
        {sections.map((s) =>
          s.children
            ? <NavSection key={s.label} section={s} collapsed={collapsed} onExpand={() => toggle(false)} />
            : <NavRow key={s.to} to={s.to!} end={s.end} icon={s.icon} label={s.label} collapsed={collapsed} badge={s.badge} />,
        )}
      </List>
      <Divider />
      <List>
        <NavRow to="/logout" icon={<Logout />} label="Logout" collapsed={collapsed} />
      </List>
      {!collapsed && <VersionFooter label={VERSION_LABEL} full={FULL_VERSION_LABEL} />}
    </Box>
  );
}

export default NavBar;
