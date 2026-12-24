/**
 * What a story or a component test needs around it: the providers a page has, and a fake API.
 * Shared by Storybook (`.storybook/preview.tsx`) and Vitest, so a story and its test show the
 * same thing (design.md §9).
 */
import React from 'react';
import { MemoryRouter } from 'react-router';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { ALL_PERMISSIONS, AuthProvider, type Session } from '../auth';
import type { Permission } from '../api-types';
import { LocalizationProvider } from '@mui/x-date-pickers';
import { AdapterDayjs } from '@mui/x-date-pickers/AdapterDayjs';
import { ConfirmProvider } from './confirm';
import { NotificationProvider } from './notify';

export const STORY_USER = {
  id: 1, username: 'jlee', emailAddress: 'jlee@example.com', role: 'admin', firstName: 'Jordan', lastName: 'Lee',
} as Session['user'];

/** A session with these permissions (all of them by default). */
export function storySession(permissions: Permission[] = ALL_PERMISSIONS): Session {
  return { user: STORY_USER, permissions, tenant: 'default' };
}

/** A query client for one story or test: no retries, nothing cached between them. */
export function testQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity }, mutations: { retry: false } } });
}

/** The providers a page runs inside: data cache, a session, a router, date pickers, toasts and confirmations. */
export function Providers({ children, permissions, path = '/' }: { children: React.ReactNode; permissions?: Permission[]; path?: string }) {
  const [client] = React.useState(testQueryClient);
  return (
    <QueryClientProvider client={client}>
      <AuthProvider initial={storySession(permissions)}>
        <MemoryRouter initialEntries={[path]}>
          <LocalizationProvider dateAdapter={AdapterDayjs}>
            <NotificationProvider>
              <ConfirmProvider>{children}</ConfirmProvider>
            </NotificationProvider>
          </LocalizationProvider>
        </MemoryRouter>
      </AuthProvider>
    </QueryClientProvider>
  );
}

/** An answer from the fake API: a body (200), or a status with the server's error shape. */
export type MockAnswer = unknown | { status: number; body?: unknown } | ((req: { url: string; method: string; body?: unknown }) => unknown);
export type MockRoutes = Record<string, MockAnswer>;

export interface MockedApi {
  calls: { method: string; url: string; body?: unknown }[];
  restore: () => void;
}

const isStatus = (a: unknown): a is { status: number; body?: unknown } =>
  typeof a === 'object' && a !== null && 'status' in a && typeof (a as { status: unknown }).status === 'number' && Object.keys(a).every((k) => k === 'status' || k === 'body');

/**
 * Replaces `fetch` with a fake API. Routes are `"METHOD /path"` (the query string is ignored
 * unless the key has one), and an unknown route answers 404, so a missing mock is visible.
 */
export function mockApi(routes: MockRoutes): MockedApi {
  const real = globalThis.fetch;
  const calls: MockedApi['calls'] = [];
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input instanceof Request ? input.url : input);
    const method = (init?.method ?? 'GET').toUpperCase();
    const body = typeof init?.body === 'string' ? JSON.parse(init.body) : undefined;
    calls.push({ method, url, body });
    const path = url.split('?')[0];
    const key = [`${method} ${url}`, `${method} ${path}`].find((k) => k in routes);
    let answer: unknown = key ? routes[key] : { status: 404, body: { status: 'NOT_FOUND', message: `No mock for ${method} ${url}` } };
    if (typeof answer === 'function') answer = await (answer as (r: { url: string; method: string; body?: unknown }) => unknown)({ url, method, body });
    const { status, payload } = isStatus(answer) ? { status: answer.status, payload: answer.body } : { status: 200, payload: answer };
    return new Response(payload === undefined ? '' : JSON.stringify(payload), { status, headers: { 'Content-Type': 'application/json' } });
  }) as typeof fetch;
  return { calls, restore: () => { globalThis.fetch = real; } };
}

/** The fake API for as long as its children are on screen (Storybook's `parameters.api`). */
export function MockApi({ routes, children }: { routes: MockRoutes; children: React.ReactNode }) {
  // Installed while rendering, before any child's first fetch; removed when the story goes.
  const [mocked] = React.useState(() => (Object.keys(routes).length ? mockApi(routes) : null));
  React.useEffect(() => () => mocked?.restore(), [mocked]);
  return <>{children}</>;
}
