import React from 'react'

import { ExpandLess, ExpandMore } from '@mui/icons-material'
import { Collapse, List, ListItem, ListItemButton, ListItemText, Theme } from '@mui/material'
import { makeStyles, useTheme } from '@material-ui/core/styles'; 

import NavItem from './NavItem';

const useStyles = makeStyles((theme: Theme) => ({ 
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
        },
      },
    selected: {
      fontWeight: 600,
      fontSize: "20px",
      color: theme.palette.text.primary,
      textDecoration: "none",
    }
    
  })); 
  


function CollapsableListItem({children,title}: {children: React.ReactNode[], title: string}) {
    const [open, setOpen] = React.useState(false);
    const classes = useStyles();
    const theme = useTheme();
    return (
        <>
            <ListItemButton onClick={() => setOpen(!open)}>
            <ListItemText primary={title} style={{background: open ? "linear-gradient(90deg, rgb(216,216,216,0.64), lightyellow)" : "lightyellow",}} primaryTypographyProps={{fontSize: "20px", fontWeight: 600, color: open ? theme.palette.text.primary : theme.palette.text.secondary}}/>
                {open ? <ExpandLess /> : <ExpandMore />}
            </ListItemButton>
            <Collapse in={open} timeout="auto" unmountOnExit>
                <List component="div" disablePadding className={classes.subMenu}>
                    {children}
                </List>
            </Collapse>
        </>
    )
}

export default CollapsableListItem