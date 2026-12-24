import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Button, MenuItem, TextField } from '@mui/material';
import { expect, userEvent, within, waitFor } from 'storybook/test';
import { ApiError } from '../service';
import { ConfirmDialog, useConfirm } from './confirm';
import { FormDialog } from './FormDialog';
import { DetailDialog } from './DetailDialog';
import { KeyValueList } from './KeyValueList';
import { StatusChip } from './StatusChip';

const meta: Meta = { title: 'Feedback/Dialogs', parameters: { layout: 'centered' } };
export default meta;

const noop = () => undefined;

function TemplateFields() {
  return (
    <>
      <TextField label="Name" defaultValue="PM LTL" />
      <TextField select label="Strategy" defaultValue="ZONE">
        <MenuItem value="ZONE">zone</MenuItem>
        <MenuItem value="BATCH">batch</MenuItem>
      </TextField>
    </>
  );
}

export const Form: StoryObj = {
  render: () => (
    <FormDialog open title="New wave template" submitLabel="Save template" onClose={noop} onSubmit={noop}>
      <TemplateFields />
    </FormDialog>
  ),
};

/** The server refused the save: its message shows at the top and the dialog stays open. */
export const FormRefused: StoryObj = {
  render: () => (
    <FormDialog open title="New wave template" submitLabel="Save template" onClose={noop}
      onSubmit={() => Promise.reject(new ApiError('A template named PM LTL already exists in Fresno.', 409))}>
      <TemplateFields />
    </FormDialog>
  ),
  play: async () => {
    const body = within(document.body);
    await userEvent.click(body.getByRole('button', { name: 'Save template' }));
    await waitFor(() => expect(body.getByText('A template named PM LTL already exists in Fresno.')).toBeTruthy());
  },
};

/** Saving: the button is disabled and spinning, so nothing is sent twice. */
export const FormPending: StoryObj = {
  render: () => (
    <FormDialog open title="Book appointment" submitLabel="Book appointment" onClose={noop} onSubmit={() => new Promise(noop)}>
      <TextField label="Reference" defaultValue="PO-4471" />
    </FormDialog>
  ),
  play: async () => {
    const body = within(document.body);
    await userEvent.click(body.getByRole('button', { name: 'Book appointment' }));
    await waitFor(() => expect((body.getByRole('button', { name: 'Book appointment' }) as HTMLButtonElement).disabled).toBe(true));
  },
};

export const FormNotReady: StoryObj = {
  render: () => (
    <FormDialog open title="New location" submitLabel="Add location" submitDisabled onClose={noop} onSubmit={noop}>
      <TextField label="Name" required />
    </FormDialog>
  ),
};

export const FormWithDelete: StoryObj = {
  render: () => (
    <FormDialog open title="Edit wave template" submitLabel="Save template" onClose={noop} onSubmit={noop}
      destructive={<Button color="error">Retire template</Button>}>
      <TemplateFields />
    </FormDialog>
  ),
};

export const Confirm: StoryObj = {
  render: () => (
    <ConfirmDialog open title="Cancel wave W-12?" confirmLabel="Cancel wave" cancelLabel="Keep wave" onConfirm={noop} onCancel={noop}
      body="Its 34 open picks are cancelled and the orders go back to allocated. This can't be undone." />
  ),
};

export const ConfirmNotDangerous: StoryObj = {
  render: () => (
    <ConfirmDialog open danger={false} title="Release wave W-12?" confirmLabel="Release wave" onConfirm={noop} onCancel={noop}
      body="34 picks go to the floor now." />
  ),
};

function AskButton() {
  const confirm = useConfirm();
  const [answer, setAnswer] = React.useState('');
  return (
    <>
      <Button variant="outlined" onClick={async () => setAnswer((await confirm({ title: 'Delete location A-01-03?', body: "It can't be undone.", confirmLabel: 'Delete location' })) ? 'deleted' : 'kept')}>
        Delete location
      </Button>
      {answer && <p>Location {answer}</p>}
    </>
  );
}

/** useConfirm(): a promise that resolves when the user answers. */
export const UseConfirm: StoryObj = {
  render: () => <AskButton />,
  play: async ({ canvasElement }) => {
    const body = within(document.body);
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'Delete location' }));
    await userEvent.click(await body.findByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(within(canvasElement).getByText('Location kept')).toBeTruthy());
  },
};

/** DetailDialog: one thing, its status, its facts, its actions; Close is always last. */
export const Detail: StoryObj = {
  render: () => (
    <DetailDialog open onClose={noop} maxWidth="sm" title="Load 000123 · Receiving" status={<StatusChip status="IN_PROGRESS" kind="load" />}
      actions={<Button>Manifest</Button>} destructive={<Button color="error">Cancel load</Button>}>
      <KeyValueList columns={2} items={[
        { label: 'Reference', value: 'PO-4471' },
        { label: 'Dock', value: 'Door 3' },
        { label: 'Vendor', value: 'Acme Foods' },
        { label: 'Pallets', value: '12' },
      ]} />
    </DetailDialog>
  ),
  play: async () => {
    const body = within(document.body);
    await expect(await body.findByRole('dialog', { name: /Load 000123/ })).toBeTruthy();
    await expect(body.getByRole('heading', { name: 'Load 000123 · Receiving' })).toBeTruthy();
  },
};
