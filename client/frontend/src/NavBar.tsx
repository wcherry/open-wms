import React from 'react';
import { Link as NavLink } from 'react-router';
import { Collapse, Link, List, ListItem, ListItemText, ListSubheader, Menu } from "@mui/material"; 
import { Stack } from "@mui/system"; 
import ListItemButton from '@mui/material/ListItemButton';
import ListItemIcon from '@mui/material/ListItemIcon';
import { ExpandLess, ExpandMore } from '@mui/icons-material';
import NavItem from './components/NavItem';
import CollapsableListItem from './components/CollapsableListItem';
import { Badge } from '@mui/material';
import { api } from './service';
import { NOTIFICATIONS_CHANGED } from './NotificationsPage';

const POLL_MS = 60_000;

/** The number of unread notifications, polled and refreshed when the feed changes. */
function useUnreadCount() {
  const [unread, setUnread] = React.useState(0);
  React.useEffect(() => {
    const load = () => api<{ unread: number }>('GET', '/api/notifications?unreadOnly=true').then((f) => setUnread(f.unread)).catch(() => {});
    load();
    const timer = window.setInterval(load, POLL_MS);
    window.addEventListener(NOTIFICATIONS_CHANGED, load);
    return () => { window.clearInterval(timer); window.removeEventListener(NOTIFICATIONS_CHANGED, load); };
  }, []);
  return unread;
}

const menuSx = {
  '& > *': {
    paddingLeft: "18px",
    fontWeight: 600,
    fontSize: "20px",
    color: 'text.secondary',
    textDecoration: "none",
  },
  // NavLink adds the `active` class to the link for the current page.
  '& a.active': {
    color: 'primary.main',
    backgroundColor: 'action.selected',
    borderLeft: '4px solid',
    borderColor: 'primary.main',
    paddingLeft: '14px',
  },
} as const;


function NavBar() {
  const [open, setOpen] = React.useState([false, false]);
  const unread = useUnreadCount();

  const handleClick = (i: number) => {
    let opens = [...open];
    opens[i] = !opens[i];
    setOpen(opens);
  };
  return (
    <div className="no-print" style={{ float: 'left', width: '280px', margin: "20px", padding: "8px", height: '90vh', backgroundColor: 'lightyellow', overflowY: 'scroll', scrollBehavior: 'auto' }}>
      <Stack spacing={1} direction="column" sx={{ justifyContent: "center" }}>
        <h1>OpenWMS</h1>
        <List sx={menuSx}>
          <ListItem to="/" end component={NavItem}>Dashboard</ListItem>
          <ListItem to="/notifications" component={NavItem}>
            <Badge color="error" badgeContent={unread} max={99} sx={{ '& .MuiBadge-badge': { right: -16, top: 12 } }}>Notifications</Badge>
          </ListItem>
          <ListItem to="/exceptions" component={NavItem}>Exceptions</ListItem>
          <ListItem to="/inventory" component={NavItem}>Inventory</ListItem>
          <ListItem to="/cycle-counts" component={NavItem}>Cycle Counts</ListItem>
          <ListItem to="/ship-receive" component={NavItem}>Shipping & Receiving</ListItem>
          <CollapsableListItem title="Schedules">
              <ListItem to="/schedule" end component={NavItem}>Workers</ListItem>
              <ListItem to="/schedule/loads" component={NavItem}>Loads</ListItem>
          </CollapsableListItem>
          <ListItem to="/reports" component={NavItem}>Reports & Printables</ListItem>
          <ListItem to="/maintenance" component={NavItem}>Maintenance Issues</ListItem>
          <ListItem to="/warehouses" component={NavItem}>Warehouses</ListItem>
          <CollapsableListItem title="HR">
            <ListItem to="/workers" component={NavItem}>Workers</ListItem>
            <ListItem to="/users" component={NavItem}>Users</ListItem>
            <ListItem to="/timesheets" component={NavItem}>Timesheets</ListItem>
            <ListItem to="/reports?tab=timesheets" component={NavItem}>Timesheet export</ListItem>
          </CollapsableListItem>
          <CollapsableListItem title="Settings">
            <ListItem to="/settings" component={NavItem}>Settings</ListItem>
            <ListItem to="/companies" component={NavItem}>Companies</ListItem>
          </CollapsableListItem>
          <ListItem to="/logout" component={NavItem}>Logout</ListItem>
        </List>
      </Stack>
    </div>
  );
}

export default NavBar;