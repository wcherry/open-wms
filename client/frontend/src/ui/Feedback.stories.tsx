import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button, Paper, Stack } from '@mui/material';
import { ApiError } from '../service';
import { EmptyState } from './EmptyState';
import { ErrorAlert } from './ErrorAlert';
import { Loading } from './Loading';
import { useNotify } from './notify';

const meta: Meta = { title: 'Feedback/States' };
export default meta;

export const Empty: StoryObj = {
  render: () => (
    <EmptyState title="No slotting runs yet." action={<Button variant="outlined">Open ABC analysis</Button>}>
      Slotting goes by velocity: run the ABC analysis (Reports → ABC analysis) first.
    </EmptyState>
  ),
};

export const EmptyCompact: StoryObj = {
  render: () => <Paper variant="outlined"><EmptyState compact title="No waves match these filters." /></Paper>,
};

export const EmptyLongText: StoryObj = {
  render: () => (
    <EmptyState title="Nothing to count in Fresno today: every location's cycle count is up to date, and no exception has asked for a recount.">
      Counts are planned each night from the cycle count settings (Settings → cycle_count_days). A recount from an exception shows here at once.
    </EmptyState>
  ),
};

export const Error: StoryObj = {
  render: () => <ErrorAlert error={new ApiError('Location A-01-03 has stock: move it first.', 409)} />,
};

export const ErrorWithRetry: StoryObj = {
  render: () => <ErrorAlert title="Couldn't load the waves" error={new ApiError('The server is busy. Try again in a minute.', 503)} onRetry={() => undefined} />,
};

export const LoadingRows: StoryObj = { render: () => <Loading label="Loading waves" /> };
export const LoadingBlock: StoryObj = { render: () => <Loading variant="block" height={160} label="Loading the chart" /> };
export const LoadingBar: StoryObj = { render: () => <Loading variant="bar" label="Refreshing" /> };

function Toasts() {
  const notify = useNotify();
  return (
    <Stack direction="row" spacing={1}>
      <Button variant="outlined" onClick={() => notify.success('Wave W-12 released: 34 picks')}>Success</Button>
      <Button variant="outlined" onClick={() => notify.info('The ABC analysis is from yesterday.')}>Info</Button>
      <Button variant="outlined" onClick={() => notify.error('Location A-01-03 has stock: move it first.')}>Error</Button>
      <Button variant="outlined" onClick={() => notify.success('Retired template PM LTL', { label: 'Undo', onClick: () => undefined })}>With undo</Button>
    </Stack>
  );
}

/** useNotify(): successes close on their own after a few seconds; errors stay until dismissed. */
export const Notifications: StoryObj = { render: () => <Toasts /> };
