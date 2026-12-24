import React from 'react';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Button, TextField } from '@mui/material';
import { ApiError } from '../service';
import { FormDialog } from './FormDialog';
import { useConfirm } from './confirm';
import { useNotify } from './notify';
import { ErrorAlert } from './ErrorAlert';
import { Providers } from './testing';

describe('FormDialog', () => {
  function show(onSubmit: () => unknown, onClose = vi.fn()) {
    render(
      <FormDialog open title="New template" submitLabel="Save template" onSubmit={onSubmit} onClose={onClose}>
        <TextField label="Name" />
        <TextField label="Notes" multiline />
      </FormDialog>,
    );
    return onClose;
  }

  it('focuses the first field, submits on Enter, and closes after saving', async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onClose = show(onSubmit);
    await waitFor(() => expect(screen.getByLabelText('Name')).toHaveFocus());
    await userEvent.type(screen.getByLabelText('Name'), 'PM LTL{Enter}');
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
  });

  it("doesn't submit on Enter in a multi-line field", async () => {
    const onSubmit = vi.fn();
    show(onSubmit);
    await userEvent.type(screen.getByLabelText('Notes'), 'line one{Enter}line two');
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("shows the server's refusal at the top and stays open", async () => {
    const onClose = show(() => Promise.reject(new ApiError('A template named PM LTL already exists.', 409)));
    await userEvent.click(screen.getByRole('button', { name: 'Save template' }));
    expect(await screen.findByText('A template named PM LTL already exists.')).toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
  });

  it('disables the button while saving, so nothing is sent twice', async () => {
    let finish!: () => void;
    const onSubmit = vi.fn(() => new Promise<void>((r) => { finish = r; }));
    show(onSubmit);
    const save = screen.getByRole('button', { name: 'Save template' });
    await userEvent.click(save);
    expect(save).toBeDisabled();
    fireEvent.click(save);
    expect(onSubmit).toHaveBeenCalledTimes(1);
    await act(async () => finish());
  });

  it('closes on Escape and Cancel without saving', async () => {
    const onSubmit = vi.fn();
    const onClose = show(onSubmit);
    await userEvent.keyboard('{Escape}');
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(onSubmit).not.toHaveBeenCalled();
  });
});

describe('useConfirm', () => {
  function Ask({ onAnswer }: { onAnswer: (yes: boolean) => void }) {
    const confirm = useConfirm();
    return <Button onClick={async () => onAnswer(await confirm({ title: 'Cancel wave W-12?', confirmLabel: 'Cancel wave' }))}>Ask</Button>;
  }

  it('resolves true for the confirm button and false for Cancel', async () => {
    const onAnswer = vi.fn();
    render(<Providers><Ask onAnswer={onAnswer} /></Providers>);
    await userEvent.click(screen.getByRole('button', { name: 'Ask' }));
    expect(screen.getByRole('dialog', { name: 'Cancel wave W-12?' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cancel wave' }));
    await waitFor(() => expect(onAnswer).toHaveBeenLastCalledWith(true));
    await userEvent.click(screen.getByRole('button', { name: 'Ask' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(onAnswer).toHaveBeenLastCalledWith(false));
  });
});

describe('useNotify', () => {
  function Send() {
    const notify = useNotify();
    return (
      <>
        <Button onClick={() => notify.success('Released W-12')}>Success</Button>
        <Button onClick={() => notify.error('Location A-01-03 has stock')}>Error</Button>
        <Button onClick={() => notify.success('Retired PM LTL', { label: 'Undo', onClick: undo })}>With undo</Button>
      </>
    );
  }
  const undo = vi.fn();

  it('shows a toast, replaces it with the next, and runs its action', async () => {
    render(<Providers><Send /></Providers>);
    await userEvent.click(screen.getByRole('button', { name: 'Success' }));
    expect(await screen.findByText('Released W-12')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'With undo' }));
    expect(await screen.findByText('Retired PM LTL')).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByText('Released W-12')).not.toBeInTheDocument());
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }));
    expect(undo).toHaveBeenCalled();
  });

  it('keeps an error on screen, with the next message waiting behind it', async () => {
    render(<Providers><Send /></Providers>);
    await userEvent.click(screen.getByRole('button', { name: 'Error' }));
    await userEvent.click(screen.getByRole('button', { name: 'Success' }));
    expect(screen.getByText('Location A-01-03 has stock')).toBeInTheDocument();
    expect(screen.queryByText('Released W-12')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(await screen.findByText('Released W-12')).toBeInTheDocument();
  });

  it('keeps an error until it is dismissed', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      render(<Providers><Send /></Providers>);
      await userEvent.click(screen.getByRole('button', { name: 'Error' }));
      expect(await screen.findByText('Location A-01-03 has stock')).toBeInTheDocument();
      await act(async () => { vi.advanceTimersByTime(20_000); });
      expect(screen.getByText('Location A-01-03 has stock')).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('ErrorAlert', () => {
  it("shows the error's message and a retry", async () => {
    const retry = vi.fn();
    const { rerender } = render(<ErrorAlert error={new ApiError('The server is busy', 503)} onRetry={retry} />);
    await userEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(retry).toHaveBeenCalled();
    rerender(<ErrorAlert error={null} />);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
