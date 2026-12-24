import React from 'react';
import { Box, Typography } from '@mui/material';

export interface PageHeaderProps {
  /** The page's one h1, in sentence case. */
  title: string;
  /** A line under the title: what the page is for, or the record it shows. */
  subtitle?: React.ReactNode;
  /** Filters, in the standard order: warehouse, date range, status and type, search. */
  children?: React.ReactNode;
  /** The page's actions; at most one primary (contained) button. */
  actions?: React.ReactNode;
}

/**
 * The top of every page (ui-ux-standards.md §3): the title on the left, its filters and actions
 * on the right, wrapping under the title on a narrow screen.
 */
export function PageHeader({ title, subtitle, children, actions }: PageHeaderProps) {
  return (
    <Box
      component="header"
      sx={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', columnGap: 3, rowGap: 1.5, mb: 2.5 }}
    >
      <Box sx={{ minWidth: 0 }}>
        <Typography variant="h1">{title}</Typography>
        {subtitle && <Typography variant="body2" color="text.secondary" component="div" sx={{ mt: 0.5 }}>{subtitle}</Typography>}
      </Box>
      {(children || actions) && (
        <Box sx={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'flex-end', gap: 1.5, flex: '1 1 auto' }}>
          {children}
          {actions}
        </Box>
      )}
    </Box>
  );
}

export default PageHeader;
