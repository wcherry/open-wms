/**
 * `test` and `expect` for every spec. Import these, not @playwright/test's.
 *
 * - `role` (default admin) picks the signed-in browser state global setup saved; `null` starts
 *   signed out. `tenant` picks the organization.
 * - `api` is an API client for the same role; `apiAs(role)` for another.
 * - Every test records its console and network log to RUN_DIR/browser-logs/<test>.json, and
 *   fails on a console error or a 5xx response, unless the test lists it in `allowedErrors`.
 *   A 4xx is an answer, not a failure: Chrome's "Failed to load resource" line for one is ignored.
 */
import { test as base, expect } from '@playwright/test';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { Api } from './api';
import { runDir } from './env';
import { storageStatePath, type Role } from './roles';

type Options = {
  role: Role | null;
  tenant: string;
  allowedErrors: RegExp[];
};

type Fixtures = {
  api: Api;
  apiAs: (role: Role, tenant?: string) => Promise<Api>;
};

export const test = base.extend<Options & Fixtures>({
  role: ['admin', { option: true }],
  tenant: ['default', { option: true }],
  allowedErrors: [[], { option: true }],

  storageState: async ({ role, tenant }, use) => {
    await use(role ? storageStatePath(role, tenant) : { cookies: [], origins: [] });
  },

  page: async ({ page, allowedErrors }, use, testInfo) => {
    const consoleLogs: { type: string; text: string; location: string }[] = [];
    const network: { method?: string; url: string; status?: number; at: string }[] = [];
    const problems: string[] = [];
    const allowed = (text: string) => allowedErrors.some((re) => re.test(text));

    page.on('console', (msg) => {
      const text = msg.text();
      consoleLogs.push({ type: msg.type(), text, location: msg.location().url ?? '' });
      if (msg.type() === 'error' && !/Failed to load resource: the server responded with a status of 4\d\d/.test(text) && !allowed(text)) {
        problems.push(`console error: ${text}`);
      }
    });
    page.on('pageerror', (err) => {
      if (!allowed(err.message)) problems.push(`uncaught error: ${err.message}`);
    });
    page.on('request', (req) => network.push({ method: req.method(), url: req.url(), at: new Date().toISOString() }));
    page.on('response', (res) => {
      network.push({ url: res.url(), status: res.status(), at: new Date().toISOString() });
      const line = `${res.status()} ${res.request().method()} ${res.url()}`;
      if (res.status() >= 500 && !allowed(line)) problems.push(`server error: ${line}`);
    });

    await use(page);

    const logs = path.join(runDir(), 'browser-logs');
    fs.mkdirSync(logs, { recursive: true });
    const name = testInfo.titlePath.join('__').replace(/[^a-z0-9_-]/gi, '_').slice(0, 200);
    fs.writeFileSync(path.join(logs, `${name}.json`), JSON.stringify({ consoleLogs, network }, null, 2));
    if (problems.length && testInfo.status === testInfo.expectedStatus) {
      throw new Error(`The page reported problems:\n  ${problems.join('\n  ')}`);
    }
  },

  api: async ({ role, tenant }, use) => {
    const api = await Api.as(role ?? 'admin', tenant);
    await use(api);
    await api.dispose();
  },

  apiAs: async ({}, use) => {
    const made: Api[] = [];
    await use(async (role, tenant = 'default') => {
      const api = await Api.as(role, tenant);
      made.push(api);
      return api;
    });
    for (const api of made) await api.dispose();
  },
});

export { expect };

/** A suffix that makes test data unique within and across runs: E2E-<time>-<n>. */
let counter = 0;
export function unique(prefix = 'E2E'): string {
  counter += 1;
  return `${prefix}-${Date.now().toString(36).toUpperCase()}-${counter}`;
}
