import React from 'react'
import Box from '@mui/material/Box';

const styles = {
    column: { display: 'flex', flexDirection: 'column', width: "65%" },
    row: { display: 'flex', flexDirection: 'row', marginTop: "20px", width: "70%" },
} as const;

/** A page's content area. `width` overrides the default width (65% for a column, 70% for a row). */
export default function Page({display, width, children}: {display?: "row"|"column", width?: string, children: React.ReactNode}) {
    const style = display === "row" ? styles.row : styles.column;
    return (
        <Box sx={width ? { ...style, width } : style}>{children}</Box>
    )
}
