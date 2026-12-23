import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider, Session, useAuth } from './auth';
import { AppThemeProvider } from './theme';
import AccountSettingsPage from './AccountSettingsPage';
import NavBar from './NavBar';

function respond(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } }));
}

const user = { id: 2, username: 'jblack', emailAddress: 'j@example.com', role: 'user', firstName: 'Jack', lastName: 'Black' };
const session: Session = { user, permissions: ['FLOOR_WORK'], tenant: 'default' };

function SessionName() {
  const { session: s } = useAuth();
  return <div data-testid="session-name">{s?.user.firstName}</div>;
}

function wrap(ui: React.ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <AppThemeProvider>
        <MemoryRouter>
          <AuthProvider initial={session}>{ui}<SessionName /></AuthProvider>
        </MemoryRouter>
      </AppThemeProvider>
    </QueryClientProvider>,
  );
}

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

describe('account settings', () => {
  it('is reached from the avatar menu', async () => {
    vi.spyOn(window, 'fetch').mockImplementation(() => respond({ unread: 0 }));
    wrap(<NavBar />);
    await userEvent.click(screen.getByRole('button', { name: /^Account menu/ }));
    expect(screen.getByRole('menuitem', { name: 'Settings' })).toHaveAttribute('href', '/account');
  });

  it('saves the name and email and updates the session', async () => {
    const saved = { ...user, firstName: 'Jo' };
    const fetch = vi.spyOn(window, 'fetch').mockImplementation(() =>
      respond({ user: saved, permissions: ['FLOOR_WORK'], tenant: 'default', isWorker: true }));
    const setNotification = vi.fn();
    wrap(<AccountSettingsPage setNotification={setNotification} />);

    const save = screen.getByRole('button', { name: 'Save profile' });
    expect(save).toBeDisabled();
    const first = screen.getByLabelText(/First name/);
    await userEvent.clear(first);
    await userEvent.type(first, 'Jo');
    await userEvent.click(save);

    await waitFor(() => expect(setNotification).toHaveBeenCalledWith('Profile saved'));
    const [url, init] = fetch.mock.calls[0];
    expect(url).toBe('/api/me');
    expect(init?.method).toBe('PUT');
    expect(JSON.parse(init?.body as string)).toEqual({ firstName: 'Jo', lastName: 'Black', emailAddress: 'j@example.com' });
    expect(screen.getByTestId('session-name')).toHaveTextContent('Jo');
  });

  it('changes the password only when the new one is long enough and confirmed', async () => {
    const fetch = vi.spyOn(window, 'fetch').mockImplementation(() => respond({ id: 2, message: 'Password changed' }));
    const setNotification = vi.fn();
    wrap(<AccountSettingsPage setNotification={setNotification} />);

    const change = screen.getByRole('button', { name: 'Change password' });
    await userEvent.type(screen.getByLabelText(/Current password/), 'old-password');
    await userEvent.type(screen.getByLabelText(/^New password/), 'new-password');
    await userEvent.type(screen.getByLabelText(/Confirm new password/), 'new-passwor');
    expect(screen.getByText("The passwords don't match")).toBeInTheDocument();
    expect(change).toBeDisabled();

    await userEvent.type(screen.getByLabelText(/Confirm new password/), 'd');
    await userEvent.click(change);
    await waitFor(() => expect(setNotification).toHaveBeenCalledWith('Password changed'));
    expect(JSON.parse(fetch.mock.calls[0][1]?.body as string)).toEqual({ currentPassword: 'old-password', newPassword: 'new-password' });
    expect(screen.getByLabelText(/Current password/)).toHaveValue('');
  });

  it("shows the server's reason when the change is refused", async () => {
    vi.spyOn(window, 'fetch').mockImplementation(() => respond({ message: 'The current password is wrong' }, 400));
    wrap(<AccountSettingsPage setNotification={vi.fn()} />);
    await userEvent.type(screen.getByLabelText(/Current password/), 'wrong');
    await userEvent.type(screen.getByLabelText(/^New password/), 'new-password');
    await userEvent.type(screen.getByLabelText(/Confirm new password/), 'new-password');
    await userEvent.click(screen.getByRole('button', { name: 'Change password' }));
    expect(await screen.findByText('The current password is wrong')).toBeInTheDocument();
  });

  it('includes the appearance choices', () => {
    vi.spyOn(window, 'fetch').mockImplementation(() => respond({}));
    wrap(<AccountSettingsPage setNotification={vi.fn()} />);
    expect(screen.getByRole('button', { name: 'Dark' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Compact' })).toBeInTheDocument();
  });
});
