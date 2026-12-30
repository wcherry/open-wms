/**
 * Starts the stack (unless BASE_URL points at one already running), waits until it is healthy,
 * creates a user per role and signs each in once, saving browser state for the specs.
 * Nothing here writes to the stack's database except through the API (roadmap, principle 3).
 */
import { execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { chromium, request, type APIRequestContext } from '@playwright/test';
import { BASE_URL, COMPOSE_FILE, OWN_STACK, runDir } from './fixtures/env';
import { ROLES, storageStatePath, tokenPath, username, type Role } from './fixtures/roles';

const READY_TIMEOUT_MS = 180_000;

async function waitForHealthy(): Promise<void> {
  const deadline = Date.now() + READY_TIMEOUT_MS;
  let last = '';
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`${BASE_URL}/healthcheck`);
      if (res.ok) return;
      last = `HTTP ${res.status}`;
    } catch (err) {
      last = String(err);
    }
    await new Promise((r) => setTimeout(r, 1000));
  }
  throw new Error(`The stack wasn't healthy within ${READY_TIMEOUT_MS / 1000}s (last: ${last}). See ${runDir()}/service-logs/`);
}

/** A run folder with the layout run-tests.sh makes, for `yarn playwright test` run directly. */
function prepareRunDir(): string {
  if (!process.env.RUN_DIR) {
    process.env.RUN_DIR = path.join(process.env.E2E_BASE_DIR ?? '/tmp/open-wms-e2e', `manual_${Date.now()}`);
  }
  const dir = runDir();
  for (const sub of ['data', 'service-logs', 'browser-logs', 'databases', 'auth', 'playwright-artifacts']) {
    fs.mkdirSync(path.join(dir, sub), { recursive: true });
  }
  fs.chmodSync(path.join(dir, 'data'), 0o777);
  process.env.E2E_PASSWORD ??= `e2e-${randomBytes(12).toString('hex')}`;
  process.env.E2E_JWT_SECRET ??= randomBytes(32).toString('hex');
  return dir;
}

async function login(api: APIRequestContext, user: string, tenant: string) {
  const res = await api.post('/api/login', {
    data: { username: user, password: process.env.E2E_PASSWORD },
    headers: { 'X-Tenant': tenant },
  });
  if (!res.ok()) throw new Error(`Signing in as ${user} (${tenant}) failed: ${res.status()} ${await res.text()}`);
  return res.json();
}

/**
 * Access tokens last 5 minutes by default (design.md §24.1); the saved states and bearer tokens
 * must last the whole run, and a refresh from one spec's saved state would spend the token the
 * next spec starts from. So the run's tenants keep access tokens for 4 hours; the refresh itself
 * is checked by tests/auth/login.spec.ts.
 */
async function lengthenAccessTokens(tenant: string): Promise<void> {
  const api = await request.newContext({ baseURL: BASE_URL });
  const admin = await login(api, 'admin', tenant);
  const res = await api.put('/api/settings', {
    data: { warehouseId: 0, name: 'access_token_minutes', value: '240' },
    headers: { Authorization: `Bearer ${admin.token}`, 'X-Tenant': tenant },
  });
  if (!res.ok()) throw new Error(`Setting access_token_minutes in ${tenant} failed: ${res.status()} ${await res.text()}`);
  await api.dispose();
}

/** Users for the roles the demo data doesn't have. Already there (a reused stack) is fine. */
async function createRoleUsers(adminToken: string): Promise<void> {
  const api = await request.newContext({ baseURL: BASE_URL, extraHTTPHeaders: { Authorization: `Bearer ${adminToken}` } });
  const existing: { username: string }[] = await (await api.get('/api/users')).json();
  for (const role of ROLES) {
    const name = username(role);
    if (existing.some((u) => u.username === name)) continue;
    const res = await api.post('/api/users', {
      data: { username: name, firstName: 'E2E', lastName: role, emailAddress: `${name}@e2e.test`, role, password: process.env.E2E_PASSWORD },
    });
    if (!res.ok()) throw new Error(`Creating ${name} failed: ${res.status()} ${await res.text()}`);
  }
  await api.dispose();
}

/** Signs a role in through the API and saves the browser state a spec starts from. */
async function saveRoleState(role: Role, tenant: string): Promise<void> {
  const browser = await chromium.launch();
  const context = await browser.newContext({ baseURL: BASE_URL });
  const login_ = await login(context.request, username(role), tenant);
  const session = { user: login_.user, permissions: login_.permissions, tenant: login_.tenant };
  const page = await context.newPage();
  await page.goto('/login');
  await page.evaluate((s) => {
    localStorage.setItem('session', JSON.stringify(s));
    localStorage.setItem('user', JSON.stringify(s.user));
    if (s.tenant !== 'default') localStorage.setItem('tenant', s.tenant);
  }, session);
  await context.storageState({ path: storageStatePath(role, tenant) });
  fs.writeFileSync(tokenPath(role, tenant), JSON.stringify({ token: login_.token, session }, null, 2));
  await browser.close();
}

export default async function globalSetup(): Promise<void> {
  const dir = prepareRunDir();
  fs.writeFileSync(path.join(dir, '.run_meta.json'), JSON.stringify({ runId: path.basename(dir), startedAt: new Date().toISOString(), baseUrl: BASE_URL }, null, 2));

  if (OWN_STACK) {
    console.log(`Starting the stack (${process.env.E2E_IMAGE ?? 'open-wms:e2e'})...`);
    execFileSync('docker', ['compose', '-f', COMPOSE_FILE, 'up', '-d', '--wait', '--wait-timeout', '180'], { stdio: 'inherit', env: process.env });
  }
  await waitForHealthy();

  await lengthenAccessTokens('default');
  await lengthenAccessTokens('beta');
  const api = await request.newContext({ baseURL: BASE_URL });
  const admin = await login(api, 'admin', 'default');
  await api.dispose();
  await createRoleUsers(admin.token);
  for (const role of ROLES) await saveRoleState(role, 'default');
  // The beta tenant has only its first admin (INITIAL_ADMIN_PASSWORD).
  await saveRoleState('admin', 'beta');
  console.log(`Signed in ${ROLES.length} roles; run folder ${dir}`);
}
