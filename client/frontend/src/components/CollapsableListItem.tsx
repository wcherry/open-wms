import React from 'react'

import { ExpandLess, ExpandMore } from '@mui/icons-material'
import { Collapse, List, ListItemButton, ListItemText } from '@mui/material'
import { useTheme } from '@mui/material/styles';

import NavItem from './NavItem';


const subMenuSx = {
    '& > *': {
        fontWeight: 600,
        fontSize: "20px",
        color: 'text.secondary',
        textDecoration: "none",
    },
} as const;

function CollapsableListItem({children,title}: {children: React.ReactNode[], title: string}) {
    const [open, setOpen] = React.useState(false);
    const theme = useTheme();
    return (
        <>
            <ListItemButton onClick={() => setOpen(!open)}>
            <ListItemText primary={title} style={{background: open ? "linear-gradient(90deg, rgb(216,216,216,0.64), lightyellow)" : "lightyellow",}} slotProps={{primary: {sx: {fontSize: "20px", fontWeight: 600, color: open ? theme.palette.text.primary : theme.palette.text.secondary}}}}/>
                {open ? <ExpandLess /> : <ExpandMore />}
            </ListItemButton>
            <Collapse in={open} timeout="auto" unmountOnExit>
                <List component="div" disablePadding sx={subMenuSx}>
                    {children}
                </List>
            </Collapse>
        </>
    )
}

export default CollapsableListItem