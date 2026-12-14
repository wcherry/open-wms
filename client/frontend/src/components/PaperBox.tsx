import React from 'react';
import { Box, type BoxProps } from '@mui/material';
import { PaperLook } from '../theme';

/** A box that stands for paper (a label sheet, a manifest): white and in the light look, whatever the colour mode. */
export default function PaperBox({ sx, ...props }: BoxProps) {
  return (
    <PaperLook>
      <Box sx={[{ bgcolor: '#FFFFFF', color: '#0F172A' }, ...(Array.isArray(sx) ? sx : [sx])]} {...props} />
    </PaperLook>
  );
}
