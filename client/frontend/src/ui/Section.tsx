import React from 'react';
import { Box, Paper, Stack, Typography } from '@mui/material';

export interface SectionProps {
  /** The section's heading (an h2). */
  title?: React.ReactNode;
  /** A line under the title. */
  subtitle?: React.ReactNode;
  /** Actions for this section only, on the right of its title. */
  actions?: React.ReactNode;
  children: React.ReactNode;
  /** Without the surface: for a section inside a card or a dialog. */
  plain?: boolean;
}

/**
 * A titled part of a page (ui-ux-standards.md §3): a surface with an h2, optional actions, and its
 * content. Use it instead of a Paper with a hand-styled heading.
 */
export function Section({ title, subtitle, actions, children, plain }: SectionProps) {
  // A titled section is a region named by its heading.
  const id = React.useId();
  const labelled = title ? { 'aria-labelledby': id } : {};
  const head = (title || subtitle || actions) && (
    <Stack direction="row" spacing={1} sx={{ alignItems: 'center', mb: 1.5, flexWrap: 'wrap', rowGap: 1 }}>
      <Box sx={{ flex: 1, minWidth: 0 }}>
        {title && <Typography variant="h6" component="h2" id={id}>{title}</Typography>}
        {subtitle && <Typography variant="body2" color="text.secondary" component="div">{subtitle}</Typography>}
      </Box>
      {actions}
    </Stack>
  );
  if (plain) return <Box component="section" {...labelled}>{head}{children}</Box>;
  return <Paper component="section" sx={{ p: 2 }} {...labelled}>{head}{children}</Paper>;
}

export default Section;
