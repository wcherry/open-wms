import React from 'react'
import Box from '@mui/material/Box';

const styles = {
    column: { display: 'flex', flexDirection: 'column', width: "65%" },
    row: { display: 'flex', flexDirection: 'row', marginTop: "20px", width: "70%" },
} as const;

export default function Page({display, children}: {display?: "row"|"column", children: React.ReactNode}) {
    return (
        <Box sx={display === "row" ? styles.row : styles.column}>{children}</Box>
    )
}
