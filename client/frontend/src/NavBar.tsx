import React from 'react';
import { Link as NavLink } from 'react-router-dom';
import { Link } from "@material-ui/core"; 
import { Stack } from "@mui/system"; 

function NavBar() {
  return (
    <div style={{ float: 'left', width: '180px', margin: "20px", padding: "8px", height: '90vh', backgroundColor: 'lightyellow' }}>
      <Stack spacing={1} direction="column" justifyContent="center">
        <h1>OpenWMS</h1>
        <Link to="/exceptions" component={NavLink}>Exceptions</Link>
        <Link to="/inventory" component={NavLink}>Inventory</Link>
        <Link to="/ship-receive" component={NavLink}>Shipping & Receiving</Link>
        <Link to="/reports" component={NavLink}>Reports & Printables</Link>
        <Link to="/maintenance" component={NavLink}>Maintenance Issues</Link>
        <Link to="/settings" component={NavLink}>Warehouse Settings</Link>
        <Link to="/logout" component={NavLink}>Logout</Link>        
      </Stack>
    </div>
  );
}

export default NavBar;


/*
*/