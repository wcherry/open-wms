import React from 'react';
import { Box, type BoxProps } from '@mui/material';
import { PaperLook, useAppTheme } from '../theme';

/**
 * A sheet that stands for paper (a label sheet, a manifest, a bill of lading): the paper colours
 * and the light look, whatever the colour mode, so what's on screen is what prints.
 * Give it `className="print-area"` to be the part of the page that prints.
 */
export function PaperSheet({ sx, ...props }: BoxProps) {
  const { paper } = useAppTheme().tokens;
  return (
    <PaperLook>
      <Box sx={[{ bgcolor: paper.background, color: paper.text }, ...(Array.isArray(sx) ? sx : [sx])]} {...props} />
    </PaperLook>
  );
}

export default PaperSheet;
