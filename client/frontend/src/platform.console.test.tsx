import React from 'react';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { vi } from 'vitest';
import PlatformPage from './PlatformPage';
import { ConfirmProvider, NotificationProvider } from './ui';
import { renderWithQuery } from './testing';

type Call = { url: string, method: string, body?: any };

function mockApi(signedIn: { value: boolean }) {
  const calls: Call[] = [];
  const tenants = [
    { code: 'default', name: 'Default', status: 'ACTIVE', databaseUrl: 'sqlite://data/open_wms.db', databaseBytes: 2 * 1024 * 1024, users: 12, lastActivity: null },
    { code: 'acme', name: 'Acme Foods', status: 'ACTIVE', databaseUrl: 'sqlite://data/acme.db', databaseBytes: 400 * 1024, users: 3, lastActivity: '2026-12-20T10:00:00' },
  ];
  vi.spyOn(globalThis, 'fetch').mockImplementation((input: any, init?: any) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    const body = init?.body ? JSON.parse(init.body) : undefined;
    calls.push({ url, method, body });
    const reply = (status: number, data: unknown) => Promise.resolve(new Response(JSON.stringify(data), { status, headers: { 'Content-Type': 'application/json' } }));
    if (url === '/api/platform/login') {
      if (body.code !== '123456') return reply(401, { message: 'Wrong username, password or code' });
      signedIn.value = true;
      return reply(200, { token: 't', expiresIn: 3600, username: 'ops' });
    }
    if (!signedIn.value) return reply(401, { message: 'Sign in as a platform admin' });
    if (url === '/api/platform/tenants' && method === 'GET') return reply(200, tenants);
    if (url === '/api/platform/tenants' && method === 'POST') {
      return reply(201, { tenant: { ...tenants[1], code: body.code, name: body.name, users: 1 }, invitePath: `/invite/abc?tenant=${body.code}`, emailed: false });
    }
    if (url.endsWith('/suspend')) {
      tenants[1].status = 'SUSPENDED';
      return reply(200, tenants[1]);
    }
    return reply(200, {});
  });
  return calls;
}

const page = () => renderWithQuery(<NotificationProvider><ConfirmProvider><PlatformPage /></ConfirmProvider></NotificationProvider>);

afterEach(() => vi.restoreAllMocks());

describe('platform console', () => {
  it('asks for a password and authenticator code, then lists organizations', async () => {
    const signedIn = { value: false };
    const calls = mockApi(signedIn);
    // A tenant session isn't touched by the platform's 401.
    localStorage.setItem('session', JSON.stringify({ user: { id: 1 } }));
    page();
    const form = await screen.findByRole('form', { name: 'Platform sign-in' });
    await userEvent.type(within(form).getByLabelText(/Username/), 'ops');
    await userEvent.type(within(form).getByLabelText(/Password/), 'secret-pass');
    const code = within(form).getByLabelText(/Authenticator code/);
    await userEvent.type(code, '12ab34567');
    expect(code).toHaveValue('123456');
    await userEvent.click(within(form).getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByText('Acme Foods')).toBeInTheDocument();
    expect(screen.getByText('2.0 MB')).toBeInTheDocument();
    expect(calls.find((c) => c.url === '/api/platform/login')?.body).toEqual({ username: 'ops', password: 'secret-pass', code: '123456' });
    expect(localStorage.getItem('session')).not.toBeNull();
    localStorage.removeItem('session');
  });

  it('creates an organization and shows its invitation link, and suspends one after asking', async () => {
    const calls = mockApi({ value: true });
    page();
    expect(await screen.findByText('Acme Foods')).toBeInTheDocument();
    // The default organization can't be suspended.
    expect(screen.getAllByRole('button', { name: 'Suspend' })).toHaveLength(1);

    await userEvent.click(screen.getByRole('button', { name: 'New organization' }));
    const dialog = await screen.findByRole('dialog');
    await userEvent.type(within(dialog).getByLabelText(/Code/), 'Beta');
    await userEvent.type(within(dialog).getByLabelText(/^Name/), 'Beta Bakery');
    await userEvent.type(within(dialog).getByLabelText(/First admin/), 'owner@beta.example');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Create' }));
    expect(await screen.findByText(/Beta Bakery is ready/)).toBeInTheDocument();
    expect(screen.getByText(/\/invite\/abc\?tenant=beta/)).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'POST' && c.url === '/api/platform/tenants')?.body).toEqual({ code: 'beta', name: 'Beta Bakery', adminEmail: 'owner@beta.example', databaseUrl: null });

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await userEvent.click(screen.getByRole('button', { name: 'Suspend' }));
    const ask = await screen.findByRole('dialog', { name: /Suspend Acme Foods/ });
    await userEvent.click(within(ask).getByRole('button', { name: 'Suspend' }));
    await waitFor(() => expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/platform/tenants/acme/suspend')).toBe(true));
    expect(await screen.findByRole('button', { name: 'Resume' })).toBeInTheDocument();
  });
});
