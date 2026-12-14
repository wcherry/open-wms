import React from 'react';
import { Box, Typography } from '@mui/material';

interface PanelBarProps {
    title: string;
    children: React.ReactNode;
    style?: React.CSSProperties;
}

/** A page's header: its title, and its filters and actions to the right (wrapping under it when narrow). */
const PanelBar: React.FC<PanelBarProps> = ({ title, children, style }) => {
    return (
        <Box
            component="header"
            sx={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', columnGap: 3, rowGap: 1.5, mb: 2.5 }}
            style={style}
        >
            <Typography variant="h1">{title}</Typography>
            <Box sx={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'flex-end', gap: 1.5, flex: '1 1 auto' }}>
                {children}
            </Box>
        </Box>
    );
};

export default PanelBar;
