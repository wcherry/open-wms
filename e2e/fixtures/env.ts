/** Where the stack and the run's evidence are. Shared by the config, setup, teardown and fixtures. */
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

export const E2E_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const COMPOSE_FILE = path.join(E2E_DIR, 'docker-compose-e2e.yml');

/** The app. Point it at a stack that is already running with BASE_URL (then nothing is started). */
export const BASE_URL = process.env.BASE_URL ?? 'http://localhost:9080';
/** Mailpit's API and the webhook catcher, from the host. */
export const MAILPIT_URL = process.env.MAILPIT_URL ?? 'http://localhost:9025';
export const WEBHOOKS_URL = process.env.WEBHOOKS_URL ?? 'http://localhost:9091';
/** The webhook catcher as the app reaches it, inside the compose network. */
export const WEBHOOKS_INTERNAL_URL = 'http://webhooks:8080';

/** True when global setup starts (and teardown stops) the stack; false against an existing one. */
export const OWN_STACK = !process.env.BASE_URL;

export function runDir(): string {
  return process.env.RUN_DIR ?? path.join(process.env.E2E_BASE_DIR ?? '/tmp/open-wms-e2e', 'manual');
}

/** The password the demo users (and the beta tenant's admin) were given at startup. */
export function password(): string {
  const value = process.env.E2E_PASSWORD;
  if (!value) throw new Error('E2E_PASSWORD is not set: run through scripts/run-tests.sh or set it');
  return value;
}
