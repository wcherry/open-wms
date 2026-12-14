import React from 'react'
import Box from '@mui/material/Box';
import { useAppTheme } from '../theme';

/**
 * A page's content area: the full width up to a comfortable maximum, padded by the density.
 * `display="row"` lays the children side by side (wrapping on a narrow screen).
 */
export default function Page({display, children}: {display?: "row"|"column", children: React.ReactNode}) {
    const { density } = useAppTheme();
    return (
        <Box sx={{
            width: '100%', maxWidth: 1600, mx: 'auto', boxSizing: 'border-box', minWidth: 0,
            px: `${density.pagePaddingX}px`, py: `${density.pagePaddingY}px`,
            display: 'flex', flexDirection: display === 'row' ? 'row' : 'column',
            flexWrap: display === 'row' ? 'wrap' : 'nowrap', gap: display === 'row' ? 2 : 0,
        }}>
            {children}
        </Box>
    )
}
