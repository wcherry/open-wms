import React from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { vi } from 'vitest';
import { AuthProvider, Session, ALL_PERMISSIONS } from './auth';
import UsersPage from './UsersPage';
import { SECTIONS } from './NavBar';
import type { UserAccount } from './api-types';
import { ConfirmProvider, NotificationProvider } from './ui';

function respond(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } }));
}

const admin: Session = {
  user: { id: 1, username: 'admin', emailAddress: 'a@example.com', role: 'admin', firstName: 'Ada', lastName: 'Min' },
  permissions: ALL_PERMISSIONS, tenant: 'default',
};
const account = (over: Partial<UserAccount>): UserAccount => ({
  id: 1, username: 'admin', emailAddress: 'a@example.com', firstName: 'Ada', lastName: 'Min', role: 'admin',
  active: true, locked: false, lastLoginAt: null, ...over,
});
const USERS: UserAccount[] = [
  account({}),
  account({ id: 2, username: 'jblack', emailAddress: 'j@example.com', firstName: 'Jack', lastName: 'Black', role: 'user', locked: true }),
  account({ id: 3, username: 'gone', emailAddress: 'g@example.com', firstName: 'Old', lastName: 'Timer', role: 'picker', active: false }),
];
const ROLES = [
  { role: 'admin', description: 'Everything', permissions: [] },
  { role: 'user', description: 'Floor work', permissions: [] },
  { role: 'picker', description: 'Picks', permissions: [] },
];

let calls: { method: string; url: string; body: unknown }[] = [];

function mockApi() {
  calls = [];
  vi.spyOn(window, 'fetch').mockImplementation((input, init) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    if (method === 'GET' && url === '/api/users') return respond(USERS);
    if (method === 'GET' && url === '/api/roles') return respond(ROLES);
    calls.push({ method, url, body: init?.body ? JSON.parse(init.body as string) : undefined });
    return respond({ id: 9, message: 'Done' });
  });
}

function wrap() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter><AuthProvider initial={admin}><NotificationProvider><ConfirmProvider><UsersPage /></ConfirmProvider></NotificationProvider></AuthProvider></MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(mockApi);
afterEach(() => vi.restoreAllMocks());

describe('users page', () => {
  it('is in the Admin menu', () => {
    const adminSection = SECTIONS.find((s) => s.label === 'Admin')!;
    expect(adminSection.children.some((c) => c.to === '/users' && c.needs === 'MANAGE_USERS')).toBe(true);
  });

  it('lists active users with their status and hides disabled ones until asked', async () => {
    wrap();
    const row = (await screen.findByText('jblack')).closest('tr')!;
    expect(within(row).getByText('Locked')).toBeInTheDocument();
    expect(screen.queryByText('gone')).not.toBeInTheDocument();
    await userEvent.click(screen.getByLabelText(/Show disabled/));
    expect(within(screen.getByText('gone').closest('tr')!).getByText('Disabled')).toBeInTheDocument();
  });

  it("doesn't let an admin disable themselves", async () => {
    wrap();
    expect(await screen.findByRole('button', { name: 'Disable admin' })).toBeDisabled();
  });

  it('disables a user after confirming', async () => {
    wrap();
    await userEvent.click(await screen.findByRole('button', { name: 'Disable jblack' }));
    await userEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Disable' }));
    await waitFor(() => expect(calls).toContainEqual({ method: 'PUT', url: '/api/users/2/active', body: { active: false } }));
  });

  it('enables a disabled user and unlocks a locked one', async () => {
    wrap();
    await userEvent.click(await screen.findByRole('button', { name: 'Unlock jblack' }));
    await userEvent.click(screen.getByLabelText(/Show disabled/));
    await userEvent.click(screen.getByRole('button', { name: 'Enable gone' }));
    await waitFor(() => expect(calls).toEqual([
      { method: 'POST', url: '/api/users/2/unlock', body: undefined },
      { method: 'PUT', url: '/api/users/3/active', body: { active: true } },
    ]));
  });

  it('adds a user', async () => {
    wrap();
    await userEvent.click(await screen.findByRole('button', { name: 'Add user' }));
    const dialog = screen.getByRole('dialog');
    const submit = within(dialog).getByRole('button', { name: 'Add user' });
    await userEvent.type(within(dialog).getByLabelText(/Username/), 'plee');
    await userEvent.type(within(dialog).getByLabelText(/First name/), 'Pat');
    await userEvent.type(within(dialog).getByLabelText(/Last name/), 'Lee');
    await userEvent.type(within(dialog).getByLabelText(/Email/), 'pat@example.com');
    await userEvent.type(within(dialog).getByLabelText(/Password/), 'short');
    expect(submit).toBeDisabled();
    await userEvent.type(within(dialog).getByLabelText(/Password/), '-enough');
    await userEvent.click(submit);
    expect(await screen.findByText('Done')).toBeInTheDocument();
    expect(calls[0]).toEqual({
      method: 'POST', url: '/api/users',
      body: { username: 'plee', firstName: 'Pat', lastName: 'Lee', emailAddress: 'pat@example.com', role: 'user', password: 'short-enough' },
    });
  });

  it('edits a user and sets a new password', async () => {
    wrap();
    await userEvent.click(await screen.findByRole('button', { name: 'Edit jblack' }));
    let dialog = screen.getByRole('dialog');
    expect(within(dialog).getByLabelText(/Username/)).toBeDisabled();
    const last = within(dialog).getByLabelText(/Last name/);
    await userEvent.clear(last);
    await userEvent.type(last, 'Blacker');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

    await userEvent.click(screen.getByRole('button', { name: 'Set a new password for jblack' }));
    dialog = screen.getByRole('dialog');
    await userEvent.type(within(dialog).getByLabelText(/New password/), 'reset-password');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Set password' }));
    await waitFor(() => expect(calls).toEqual([
      { method: 'PUT', url: '/api/users/2', body: { firstName: 'Jack', lastName: 'Blacker', emailAddress: 'j@example.com' } },
      { method: 'PUT', url: '/api/users/2/password', body: { password: 'reset-password' } },
    ]));
  });

  it("shows the server's reason when adding fails", async () => {
    wrap();
    await userEvent.click(await screen.findByRole('button', { name: 'Add user' }));
    vi.mocked(window.fetch).mockImplementationOnce(() => respond({ message: 'The username plee is taken' }, 409));
    const dialog = screen.getByRole('dialog');
    await userEvent.type(within(dialog).getByLabelText(/Username/), 'plee');
    await userEvent.type(within(dialog).getByLabelText(/First name/), 'Pat');
    await userEvent.type(within(dialog).getByLabelText(/Last name/), 'Lee');
    await userEvent.type(within(dialog).getByLabelText(/Email/), 'pat@example.com');
    await userEvent.type(within(dialog).getByLabelText(/Password/), 'long-enough');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Add user' }));
    expect(await within(dialog).findByText('The username plee is taken')).toBeInTheDocument();
  });
});
