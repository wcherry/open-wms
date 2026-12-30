import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import { renderWithQuery } from './testing';
import userEvent from '@testing-library/user-event';
import { vi } from 'vitest';
import ExceptionsDetailsModal from './ExceptionDetailsModal';
import type { Exception } from './api-types';

const exception: Exception = {
  id: 7, status: 'NEW', message: 'Lot 9 needs 32..40° but Frozen Veggies is at 10°', warehouseId: 1, level: 0, code: 6, refId: 9,
  timestamp: '2026-12-01T10:00:00Z',
};

function respond(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } }));
}

describe('ExceptionsDetailsModal', () => {
  afterEach(() => vi.restoreAllMocks());

  it('offers the code-specific actions and sends the chosen one with the note', async () => {
    const fetch = vi.spyOn(window, 'fetch').mockImplementation((url, init) => {
      if (String(url).endsWith('/actions')) {
        return respond([
          { actionId: 60, refId: 1, text: 'Move lot 9 to Fresh Veggies, 36°' },
          { actionId: 0, refId: 0, text: 'Resolved manually, no further action required' },
        ]);
      }
      expect(init?.method).toBe('PUT');
      expect(JSON.parse(String(init?.body))).toEqual({ actionId: 60, refId: 1, note: 'moved by Sam' });
      return respond({ id: 7, message: 'Moved lot 9 to Fresh Veggies' });
    });
    const onSubmit = vi.fn();
    renderWithQuery(<ExceptionsDetailsModal show value={exception} onSubmit={onSubmit}
      codes={[{ code: 6, name: 'TEMPERATURE_MISMATCH', description: 'A lot is stored at the wrong temperature', refKind: 'LOT' }]} />);

    expect(screen.getByText(/TEMPERATURE_MISMATCH/)).toBeInTheDocument();
    const resolve = screen.getByRole('button', { name: 'Resolve' });
    expect(resolve).toBeDisabled();
    await userEvent.click(await screen.findByText('Move lot 9 to Fresh Veggies, 36°'));
    await userEvent.type(screen.getByLabelText('Note (optional)'), 'moved by Sam');
    await userEvent.click(resolve);
    await waitFor(() => expect(onSubmit).toHaveBeenCalledWith('Moved lot 9 to Fresh Veggies'));
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it('shows the server message when resolving fails', async () => {
    vi.spyOn(window, 'fetch').mockImplementation((url) => String(url).endsWith('/actions')
      ? respond([{ actionId: 0, refId: 0, text: 'Resolved manually, no further action required' }])
      : respond({ status: 'fail', code: 'CONFLICT', message: 'Exception 7 is already RESOLVED' }, 409));
    const onSubmit = vi.fn();
    renderWithQuery(<ExceptionsDetailsModal show value={exception} onSubmit={onSubmit} />);
    await userEvent.click(await screen.findByText(/Resolved manually/));
    await userEvent.click(screen.getByRole('button', { name: 'Resolve' }));
    expect(await screen.findByText('Exception 7 is already RESOLVED')).toBeInTheDocument();
    expect(onSubmit).not.toHaveBeenCalled();
  });
});
