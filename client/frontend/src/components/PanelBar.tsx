import React from 'react';
import { Box, Paper, Typography } from '@mui/material';

interface PanelBarProps {
    title: string;
    children: React.ReactNode;
    style?: React.CSSProperties;
}

const PanelBar: React.FC<PanelBarProps> = ({ title, children, style }) => {
    return (
        <Paper
            sx={{
                p: 2,
                pt: 1,
                mb: 2,
                mt: 2,
                display: 'flex',
                flexDirection: 'column',
            }}
            style={{...style}}
        >
            <Typography
                sx={{
                    mb: 1,
                    fontSize: "40px",
                    fontWeight: 900,
                    textAlign: "center",
                    backgroundColor: "#EEEEFF",
                }}
            >
                {title}
            </Typography>
            <Box
                sx={{
                    display: 'flex',
                    justifyContent: 'end',
                    alignItems: 'center',
                    height: 'min-content',
                    flex: 1,
                }}
            >
                {children}
            </Box>
        </Paper>
    );
};

export default PanelBar;
