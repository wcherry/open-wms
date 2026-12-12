import React from 'react';
import { Link as NavLink } from 'react-router';
import { Collapse, Link, List, ListItem, ListItemText, ListSubheader, Menu } from "@mui/material"; 
import { Stack } from "@mui/system"; 
import ListItemButton from '@mui/material/ListItemButton';
import ListItemIcon from '@mui/material/ListItemIcon';
import { ExpandLess, ExpandMore } from '@mui/icons-material';
import NavItem from './components/NavItem';
import CollapsableListItem from './components/CollapsableListItem';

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

  const handleClick = (i: number) => {
    let opens = [...open];
    opens[i] = !opens[i];
    setOpen(opens);
  };
  return (
    <div style={{ float: 'left', width: '280px', margin: "20px", padding: "8px", height: '90vh', backgroundColor: 'lightyellow', overflowY: 'scroll', scrollBehavior: 'auto' }}>
      <Stack spacing={1} direction="column" sx={{ justifyContent: "center" }}>
        <h1>OpenWMS</h1>
        <List sx={menuSx}>
          <ListItem to="/exceptions" component={NavItem}>Exceptions</ListItem>
          <ListItem to="/inventory" component={NavItem}>Inventory</ListItem>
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
            <ListItem to="/reports" component={NavItem}>Reports</ListItem>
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