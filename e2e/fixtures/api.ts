/**
 * A small API client for setting up and checking data, signed in as a role. Every call that
 * answers outside 2xx throws with the server's message, unless the caller says what to expect.
 */
import * as fs from 'node:fs';
import { request, type APIRequestContext, type APIResponse } from '@playwright/test';
import { BASE_URL } from './env';
import { tokenPath, type Role } from './roles';

const NO_STATE = { cookies: [], origins: [] };

export class ApiError extends Error {
  constructor(public readonly status: number, public readonly body: string, method: string, url: string) {
    super(`${method} ${url} answered ${status}: ${body}`);
  }
}

export class Api {
  constructor(private readonly ctx: APIRequestContext, readonly session: Session) {}

  static async as(role: Role, tenant = 'default'): Promise<Api> {
    const { token, session } = JSON.parse(fs.readFileSync(tokenPath(role, tenant), 'utf8'));
    // No cookies: a test's saved browser state would otherwise be inherited, and the server takes
    // a login cookie before the bearer token.
    const ctx = await request.newContext({ baseURL: BASE_URL, storageState: NO_STATE, extraHTTPHeaders: { Authorization: `Bearer ${token}` } });
    return new Api(ctx, session);
  }

  /** A client with no login, for routes that need none (or to check they refuse). */
  static async anonymous(headers: Record<string, string> = {}): Promise<Api> {
    const ctx = await request.newContext({ baseURL: BASE_URL, storageState: NO_STATE, extraHTTPHeaders: headers });
    return new Api(ctx, { user: { id: 0, username: '' }, permissions: [], tenant: headers['X-Tenant'] ?? 'default' });
  }

  async send(method: string, url: string, body?: unknown): Promise<APIResponse> {
    return this.ctx.fetch(url, { method, data: body === undefined ? undefined : body });
  }

  /** Calls the route and returns its JSON; throws unless the status is `expect` (default: any 2xx). */
  async call<T = any>(method: string, url: string, body?: unknown, expect?: number): Promise<T> {
    const res = await this.send(method, url, body);
    const text = await res.text();
    const ok = expect === undefined ? res.ok() : res.status() === expect;
    if (!ok) throw new ApiError(res.status(), text, method, url);
    return (text ? JSON.parse(text) : undefined) as T;
  }

  get<T = any>(url: string, expect?: number) { return this.call<T>('GET', url, undefined, expect); }
  post<T = any>(url: string, body?: unknown, expect?: number) { return this.call<T>('POST', url, body ?? {}, expect); }
  put<T = any>(url: string, body?: unknown, expect?: number) { return this.call<T>('PUT', url, body ?? {}, expect); }
  patch<T = any>(url: string, body?: unknown, expect?: number) { return this.call<T>('PATCH', url, body ?? {}, expect); }
  delete<T = any>(url: string, expect?: number) { return this.call<T>('DELETE', url, undefined, expect); }

  /** The status a call answers, for checks that a route refuses. */
  async status(method: string, url: string, body?: unknown): Promise<number> {
    return (await this.send(method, url, body)).status();
  }

  /** Runs the rules engine now instead of waiting for its timer (POST /api/rules/run). */
  runRules() { return this.post<{ settings: number; openExceptions: number; durationMs: number }>('/api/rules/run'); }

  async dispose() { await this.ctx.dispose(); }
}

export type Session = { user: { id: number; username: string; [k: string]: unknown }; permissions: string[]; tenant: string };
