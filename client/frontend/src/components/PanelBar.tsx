import React from 'react';
import { makeStyles } from '@material-ui/core/styles';
import { Paper, Typography } from '@material-ui/core';

const useStyles = makeStyles((theme) => ({
    root: {
        padding: theme.spacing(2),
        paddingTop: theme.spacing(1),
        marginBottom: theme.spacing(2),
        marginTop: theme.spacing(2),
        display: 'flex',
        flexDirection: 'column',
    },
    title: {
        marginBottom: theme.spacing(1),
        fontSize: "40px", 
        fontWeight: 900,
        textAlign: "center",
        backgroundColor: "#EEEEFF",
    },
    body: {
        display: 'flex',
        justifyContent: 'end',
        allignItems: 'center',
        height: 'min-content',
        flex: 1,
    },
}));

interface PanelBarProps {
    title: string;
    children: React.ReactNode;
    style?: React.CSSProperties;
}

const PanelBar: React.FC<PanelBarProps> = ({ title, children, style }) => {
    const classes = useStyles();

    return (
        <Paper className={classes.root} style={{...style}}>
            <Typography className={classes.title}>
                {title}
            </Typography>
            <div className={classes.body}>
                {children}
            </div>
        </Paper>
    );
};

export default PanelBar;
