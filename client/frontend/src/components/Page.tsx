import React from 'react'
import { makeStyles } from '@material-ui/core/styles'; 


const useStyles = makeStyles((theme) => ({ 
    column: { 
        display: 'flex', flexDirection: 'column', width: "65%" 
    },
    row: {
        display: 'flex', flexDirection: 'row', marginTop: "20px", width: "70%"
    }

  })); 
  

export default function Page({display, children}: {display?: "row"|"column", children: React.ReactNode}) {
    const classes = useStyles()
    return (
        <div className={display=="row" ? classes.row : classes.column} >{children}</div>
    )
}
