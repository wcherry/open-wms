import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Alert, Button, Checkbox, FormControlLabel, Stack, Switch, TextField, Typography } from '@mui/material';

/** Type and the MUI controls in the theme in use: switch theme, mode and density in the toolbar to compare. */
const meta: Meta = { title: 'Foundations/Type and controls' };
export default meta;



export const Type: StoryObj = {
  render: () => (
    <Stack spacing={1}>
      <Typography variant="h1">Page title (h1)</Typography>
      <Typography variant="h2">Section (h2)</Typography>
      <Typography variant="h6">Panel title (h6)</Typography>
      <Typography>Body text: the content of a page, a table cell or a dialog.</Typography>
      <Typography variant="body2">Smaller body text, for dense lists.</Typography>
      <Typography variant="caption" color="text.secondary">Caption: secondary facts, hints.</Typography>
    </Stack>
  ),
};

export const Controls: StoryObj = {
  render: () => (
    <Stack spacing={2} sx={{ maxWidth: 560 }}>
      <Stack direction="row" spacing={1} sx={{ flexWrap: "wrap" }}>
        <Button variant="contained">Release wave</Button>
        <Button variant="outlined">Preview</Button>
        <Button>Cancel</Button>
        <Button variant="contained" color="error">Delete location</Button>
        <Button variant="contained" disabled>Disabled</Button>
      </Stack>
      <TextField label="Order number" defaultValue="SO-1042" />
      <TextField label="Quantity" error helperText="Enter a whole number" defaultValue="1.5" />
      <Stack direction="row">
        <FormControlLabel control={<Checkbox defaultChecked />} label="Hazmat" />
        <FormControlLabel control={<Switch defaultChecked />} label="Active" />
      </Stack>
      <Alert severity="success">Wave W-12 released: 34 tasks</Alert>
      <Alert severity="warning">3 lines are short</Alert>
      <Alert severity="error">Location A-01-03 has stock: move it first.</Alert>
      <Alert severity="info">Slotting goes by velocity: run the ABC analysis first.</Alert>
    </Stack>
  ),
};
