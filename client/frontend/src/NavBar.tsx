import React from 'react';
import { Link as NavLink } from 'react-router-dom';
import { Collapse, Link, List, ListItem, ListItemText, Menu } from "@material-ui/core"; 
import { Stack } from "@mui/system"; 

function NavBar() {
  const [open, setOpen] = React.useState(true);

  const handleClick = () => {
    setOpen(!open);
  };
  return (
    <div style={{ float: 'left', width: '280px', margin: "20px", padding: "8px", height: '90vh', backgroundColor: 'lightyellow' }}>
      <Stack spacing={1} direction="column" justifyContent="center">
        <h1>OpenWMS</h1>
        <List>
          <ListItem to="/exceptions" component={NavLink}>Exceptions</ListItem>
          <ListItem to="/inventory" component={NavLink}>Inventory</ListItem>
          <ListItem to="/ship-receive" component={NavLink}>Shipping & Receiving</ListItem>
      
          <ListItemText primary="Schedule"  onClick={handleClick} />
          <Collapse in={open} timeout="auto" unmountOnExit>
            <ListItem to="/schedule" component={NavLink}>By Load</ListItem>
            <ListItem to="/schedule" component={NavLink}>By Worker</ListItem>
          </Collapse>
  
          <ListItem to="/reports" component={NavLink}>Reports & Printables</ListItem>
          <ListItem to="/maintenance" component={NavLink}>Maintenance Issues</ListItem>
          <ListItem to="/warehouse" component={NavLink}>Warehouse Layout</ListItem>
          <ListItem to="/settings" component={NavLink}>Advanced Settings</ListItem>
          <ListItem to="/logout" component={NavLink}>Logout</ListItem>
        </List>
      </Stack>
    </div>
  );
}

export default NavBar;


/*
*/