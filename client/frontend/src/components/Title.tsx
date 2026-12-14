import React, { ReactNode } from 'react';
import { Typography } from '@mui/material';

type TitleProps = {
    children: ReactNode;
};

/** A page's title, for a page with no filters or actions beside it (otherwise PanelBar). */
const Title: React.FC<TitleProps> = ({ children }) => {
    return <Typography variant="h1" sx={{ px: 2, pt: 2, pb: 1 }}>{children}</Typography>;
};

export default Title;
