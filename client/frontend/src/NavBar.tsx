import React from 'react';
import {
  Avatar, Badge, Box, Divider, Drawer, IconButton, List, ListItemButton, ListItemText, ListSubheader, Menu, MenuItem,
  Tooltip, Typography, useMediaQuery,
} from '@mui/material';
import { useTheme } from '@mui/material/styles';
import { Link, useLocation } from 'react-router';
import { ContentCopy, Inventory2, Logout, ManageAccounts, Menu as MenuIcon, Notifications, ReportProblem } from '@mui/icons-material';
import { useQuery } from '@tanstack/react-query';
import { api } from './service';
import { NOTIFICATIONS_CHANGED } from './NotificationsPage';
import { useAuth } from './auth';
import type { Permission } from './api-types';
import { FULL_VERSION_LABEL, VERSION_LABEL } from './version';
import AppearanceMenu from './AppearanceMenu';
import { useAppTheme } from './theme';

const POLL_MS = 60_000;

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

/** A page in the menu. `match` lists other path prefixes that belong to it (a warehouse's own page). */
type Entry = { to: string; label: string; end?: boolean; needs?: Permission; match?: string[] };
/** A top-bar item. One with several pages shows them as tabs under the bar. */
type Section = { label: string; children: Entry[] };

export const SECTIONS: Section[] = [
  { label: 'Dashboard', children: [{ to: '/', label: 'Dashboard', end: true }] },
  { label: 'Orders', children: [{ to: '/orders', label: 'Orders' }, { to: '/returns', label: 'Returns' }, { to: '/packing', label: 'Packing', needs: 'FLOOR_WORK' }] },
  { label: 'Operations', children: [{ to: '/tasks', label: 'Tasks' }] },
  {
    label: 'Inventory', children: [
      { to: '/inventory', label: 'Stock' }, { to: '/adjustments', label: 'Adjustments' }, { to: '/quality', label: 'Holds & QC' }, { to: '/recalls', label: 'Recalls' }, { to: '/vendor-returns', label: 'Vendor returns' },
      { to: '/moves', label: 'Moves' }, { to: '/transfers', label: 'Transfers' }, { to: '/replenishment', label: 'Replenishment' }, { to: '/slotting', label: 'Slotting' },
      { to: '/containers', label: 'Containers' }, { to: '/serials', label: 'Serials' }, { to: '/kitting', label: 'Kitting' },
      { to: '/cycle-counts', label: 'Cycle counts' },
    ],
  },
  {
    label: 'Ship & Receive', children: [
      { to: '/ship-receive', label: 'Shipping & receiving' }, { to: '/schedule/loads', label: 'Load schedule' },
      { to: '/docks/schedule', label: 'Dock schedule' }, { to: '/yard', label: 'Yard' },
      { to: '/gate', label: 'Gate', needs: 'FLOOR_WORK' },
    ],
  },
  {
    label: 'People', children: [
      { to: '/schedule', end: true, label: 'Shift schedule' },
      { to: '/workers', label: 'Workers', needs: 'MANAGE_WORKFORCE' },
      { to: '/labor', label: 'Labor' },
      { to: '/timesheets', label: 'Timesheets', needs: 'MANAGE_WORKFORCE' },
      { to: '/reports?tab=timesheets', label: 'Timesheet export', needs: 'MANAGE_WORKFORCE' },
    ],
  },
  { label: 'Reports', children: [
    { to: '/kpis', label: 'KPIs' }, { to: '/reports', label: 'Reports & printables' }, { to: '/reports?tab=schedules', label: 'My report schedules' }, { to: '/reports?tab=abc', label: 'ABC analysis' }, { to: '/reports?tab=space', label: 'Space utilization' },
  ] },
  {
    label: 'Admin', children: [
      { to: '/warehouses', label: 'Warehouses', match: ['/warehouse/'] }, { to: '/maintenance', label: 'Maintenance' },
      { to: '/companies', label: 'Companies' }, { to: '/users', label: 'Users', needs: 'MANAGE_USERS' },
      { to: '/settings', label: 'Settings', needs: 'MANAGE_SETTINGS' },
      { to: '/integrations', label: 'Integrations', needs: 'MANAGE_INTEGRATIONS' },
    ],
  },
];

/** How well a menu entry matches the address: the longest matching path wins, a matching query more so; -1 for none. */
export function matchScore(entry: Entry, pathname: string, search: string): number {
  const [path, query] = entry.to.split('?');
  let best = -1;
  if (entry.end || path === '/') {
    if (pathname === path) best = path.length;
  } else if (pathname === path || pathname.startsWith(`${path}/`)) {
    best = path.length;
  }
  for (const prefix of entry.match ?? []) if (pathname.startsWith(prefix)) best = Math.max(best, prefix.length);
  if (best < 0 || !query) return best;
  const want = new URLSearchParams(query);
  const have = new URLSearchParams(search);
  return [...want].every(([k, v]) => have.get(k) === v) ? best + 1000 : -1;
}

/** The build's version, with a button that copies it for a bug report. */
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

function AccountMenu({ color }: { color: string }) {
  const { session } = useAuth();
  const [anchor, setAnchor] = React.useState<HTMLElement | null>(null);
  if (!session) return null;
  const { firstName, lastName, role } = session.user;
  const initials = `${firstName?.[0] ?? ''}${lastName?.[0] ?? ''}`.toUpperCase() || '?';
  const { nav } = useAppTheme().tokens;
  return (
    <>
      <Tooltip title="Account">
        {/* The initials are part of the name: what's read out matches what's shown. */}
        <IconButton aria-label={`Account menu, ${initials}`} onClick={(e) => setAnchor(e.currentTarget)} sx={{ color, p: 0.5 }}>
          <Avatar sx={{ width: 36, height: 36, fontSize: 14, fontWeight: 700, bgcolor: nav.avatarBackground, color: nav.avatarText }}>{initials}</Avatar>
        </IconButton>
      </Tooltip>
      <Menu anchorEl={anchor} open={anchor !== null} onClose={() => setAnchor(null)}
        anchorOrigin={{ vertical: 'bottom', horizontal: 'right' }} transformOrigin={{ vertical: 'top', horizontal: 'right' }}>
        <Box sx={{ px: 2, py: 1 }}>
          <Typography sx={{ fontWeight: 700 }}>{firstName} {lastName}</Typography>
          <Typography variant="body2" color="text.secondary">{role}{session.tenant !== 'default' ? ` · ${session.tenant}` : ''}</Typography>
        </Box>
        <VersionFooter label={VERSION_LABEL} full={FULL_VERSION_LABEL} />
        <Divider sx={{ my: 1 }} />
        <MenuItem component={Link} to="/account" onClick={() => setAnchor(null)} sx={{ gap: 1.5 }}>
          <ManageAccounts fontSize="small" />Settings
        </MenuItem>
        <MenuItem component={Link} to="/logout" onClick={() => setAnchor(null)} sx={{ gap: 1.5 }}>
          <Logout fontSize="small" />Log out
        </MenuItem>
      </Menu>
    </>
  );
}

function NavBar() {
  const unread = useUnreadCount();
  const { can } = useAuth();
  const { tokens, density, fonts } = useAppTheme();
  const theme = useTheme();
  const narrow = useMediaQuery(theme.breakpoints.down('md'));
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const { pathname, search } = useLocation();
  const { nav, subnav } = tokens;

  const allowed = (needs?: Permission) => !needs || can(needs);
  const sections = SECTIONS
    .map((s) => ({ ...s, children: s.children.filter((c) => allowed(c.needs)) }))
    .filter((s) => s.children.length > 0);

  let active: { section: Section; entry: Entry } | null = null;
  let bestScore = -1;
  for (const section of sections) {
    for (const entry of section.children) {
      const score = matchScore(entry, pathname, search);
      if (score > bestScore) { bestScore = score; active = { section, entry }; }
    }
  }

  const topLink = (isActive: boolean) => ({
    display: 'flex', alignItems: 'center', minHeight: density.navItemHeight, px: 2, borderRadius: `${theme.shape.borderRadius}px`,
    color: isActive ? nav.activeText : nav.text, bgcolor: isActive ? nav.activeBackground : 'transparent',
    textDecoration: 'none', fontWeight: 600, fontSize: '0.95rem', whiteSpace: 'nowrap',
    '&:hover': { bgcolor: isActive ? nav.activeBackground : nav.hover, color: isActive ? nav.activeText : nav.hoverText },
    '&:focus-visible': { outline: `2px solid ${nav.activeBackground}`, outlineOffset: 2 },
  });
  const iconLink = { color: nav.text, width: 44, height: 44, '&:hover': { bgcolor: nav.hover } };

  return (
    <Box component="header" className="no-print" sx={{ position: 'sticky', top: 0, zIndex: theme.zIndex.appBar }}>
      <Box sx={{ bgcolor: nav.background, px: { xs: 1.5, md: 3 }, py: 1, display: 'flex', flexWrap: 'wrap', alignItems: 'center', columnGap: 3, rowGap: 1 }}>
        {narrow && (
          <IconButton aria-label="Open menu" onClick={() => setDrawerOpen(true)} sx={iconLink}><MenuIcon /></IconButton>
        )}
        <Box component={Link} to="/" sx={{ display: 'flex', alignItems: 'center', gap: 1.25, textDecoration: 'none' }}>
          <Box sx={{ width: 36, height: 36, borderRadius: '8px', bgcolor: tokens.accent, color: tokens.accentContrast, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
            <Inventory2 sx={{ fontSize: 20 }} />
          </Box>
          <Typography component="span" sx={{ fontFamily: fonts.heading, fontWeight: 700, fontSize: 20, color: nav.brand }}>OpenWMS</Typography>
        </Box>

        {!narrow && (
          <Box component="nav" aria-label="Main menu" sx={{ display: 'flex', flexWrap: 'wrap', gap: 0.25, flex: '1 1 480px' }}>
            {sections.map((s) => {
              const isActive = active?.section.label === s.label;
              return (
                <Box key={s.label} component={Link} to={s.children[0].to} aria-current={isActive ? 'page' : undefined} sx={topLink(isActive)}>
                  {s.label}
                </Box>
              );
            })}
          </Box>
        )}

        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, ml: 'auto' }}>
          <Tooltip title="Exceptions">
            <IconButton component={Link} to="/exceptions" aria-label="Exceptions" sx={iconLink}><ReportProblem /></IconButton>
          </Tooltip>
          <Tooltip title="Notifications">
            <IconButton component={Link} to="/notifications" aria-label={unread ? `Notifications, ${unread} unread` : 'Notifications'} sx={iconLink}>
              <Badge badgeContent={unread} max={99} invisible={!unread}
                sx={{ '& .MuiBadge-badge': { bgcolor: tokens.accent, color: tokens.accentContrast, fontWeight: 700 } }}>
                <Notifications />
              </Badge>
            </IconButton>
          </Tooltip>
          <AppearanceMenu color={nav.text} />
          <AccountMenu color={nav.text} />
        </Box>
      </Box>

      {active && active.section.children.length > 1 && (
        <Box component="nav" aria-label={`${active.section.label} pages`}
          sx={{ bgcolor: subnav.background, borderBottom: `1px solid ${subnav.border}`, px: { xs: 1, md: 3 }, display: 'flex', overflowX: 'auto' }}>
          {active.section.children.map((c) => {
            const isActive = c === active!.entry;
            return (
              <Box key={c.to} component={Link} to={c.to} aria-current={isActive ? 'page' : undefined}
                sx={{
                  display: 'flex', alignItems: 'center', minHeight: density.navItemHeight, px: 2, whiteSpace: 'nowrap',
                  textDecoration: 'none', fontWeight: 600, fontSize: '0.95rem',
                  color: isActive ? subnav.activeText : subnav.text,
                  borderBottom: `3px solid ${isActive ? subnav.indicator : 'transparent'}`,
                  '&:hover': { color: subnav.activeText },
                }}>
                {c.label}
              </Box>
            );
          })}
        </Box>
      )}

      <Drawer open={narrow && drawerOpen} onClose={() => setDrawerOpen(false)}>
        <Box component="nav" aria-label="Main menu" sx={{ width: 280 }}>
          {sections.map((s) => (
            <List key={s.label} dense={density.id === 'compact'}
              subheader={<ListSubheader sx={{ fontWeight: 700, lineHeight: 2.5 }}>{s.label}</ListSubheader>}>
              {s.children.map((c) => (
                <ListItemButton key={c.to} component={Link} to={c.to} selected={c === active?.entry}
                  onClick={() => setDrawerOpen(false)} sx={{ minHeight: density.navItemHeight }}>
                  <ListItemText primary={c.label} />
                </ListItemButton>
              ))}
            </List>
          ))}
        </Box>
      </Drawer>
    </Box>
  );
}

export default NavBar;
