import React from 'react';
import { Link as NavLink } from 'react-router-dom';
import { Collapse, Link, List, ListItem, ListItemText, ListSubheader, Menu } from "@material-ui/core"; 
import { Stack } from "@mui/system"; 
import { makeStyles } from '@material-ui/core/styles'; 
import ListItemButton from '@mui/material/ListItemButton';
import ListItemIcon from '@mui/material/ListItemIcon';
import { ExpandLess, ExpandMore } from '@mui/icons-material';
import NavItem from './components/NavItem';

const useStyles = makeStyles((theme) => ({ 
  root: { 
    textAlign: "center", 
    marginTop: "50px"
  }, 
  btns:{ 
      '& > *': { 
      margin: theme.spacing(1), 
    }, 
      marginTop: "40px"
  }, 
  menu: {
  '& > *': { 
      paddingLeft: "18px",
      fontWeight: 600,
      fontSize: "20px",
      color: theme.palette.text.secondary,
      textDecoration: "none",
    }
  },
  subMenu: {
    '& > *': { 
        fontWeight: 600,
        fontSize: "20px",
        color: theme.palette.text.secondary,
        textDecoration: "none",
      }
    },
  selected: {
    fontWeight: 600,
    fontSize: "20px",
    color: theme.palette.text.primary,
    textDecoration: "none",
  }
  
})); 


function NavBar() {
  const [open, setOpen] = React.useState([false, false]);
  const classes = useStyles(); 

  const handleClick = (i: number) => {
    let opens = [...open];
    opens[i] = !opens[i];
    setOpen(opens);
  };
  return (
    <div style={{ float: 'left', width: '280px', margin: "20px", padding: "8px", height: '90vh', backgroundColor: 'lightyellow' }}>
      <Stack spacing={1} direction="column" justifyContent="center">
        <h1>OpenWMS</h1>
        <List className={classes.menu}>
          <ListItem to="/exceptions" activeClassName={classes.selected} component={NavItem}>Exceptions</ListItem>
          <ListItem to="/inventory" activeClassName={classes.selected} component={NavItem}>Inventory</ListItem>
          <ListItem to="/ship-receive" activeClassName={classes.selected} component={NavItem}>Shipping & Receiving</ListItem>
          <ListItemButton onClick={() => handleClick(0)}>
            <ListItemText primary="Schedule"  className={classes.subMenu} />
            {open[0] ? <ExpandLess /> : <ExpandMore />}
          </ListItemButton>
          <Collapse in={open[0]} timeout="auto" unmountOnExit>
            <List component="div" disablePadding  className={classes.subMenu}>
              <ListItem to="/schedule" activeClassName={classes.selected} component={NavItem}>Workers</ListItem>
              <ListItem to="/schedule" activeClassName={classes.selected} component={NavItem}>Loads</ListItem>
            </List>
          </Collapse>
          <ListItem to="/reports" activeClassName={classes.selected} component={NavItem}>Reports & Printables</ListItem>
          <ListItem to="/maintenance" activeClassName={classes.selected} component={NavItem}>Maintenance Issues</ListItem>
          <ListItem to="/warehouses" activeClassName={classes.selected} component={NavItem}>Warehouses</ListItem>
          <ListItemButton onClick={() => handleClick(1)}>
            <ListItemText primary="Settings"  className={classes.subMenu} />
            {open[1] ? <ExpandLess /> : <ExpandMore />}
          </ListItemButton>
          <Collapse in={open[1]} timeout="auto" unmountOnExit>
            <List component="div" disablePadding  className={classes.subMenu}>
              <ListItem to="/settings" activeClassName={classes.selected} component={NavItem}>Settings</ListItem>
              <ListItem to="/companies" activeClassName={classes.selected} component={NavItem}>Companies</ListItem>
            </List>
          </Collapse>
          <ListItem to="/workers" activeClassName={classes.selected} component={NavItem}>HR</ListItem>
          <ListItem to="/users" activeClassName={classes.selected} component={NavItem}>Users</ListItem>
          <ListItem to="/logout" activeClassName={classes.selected} component={NavItem}>Logout</ListItem>
        </List>
      </Stack>
    </div>
  );
}

export default NavBar;