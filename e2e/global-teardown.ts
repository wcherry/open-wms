/**
 * Keeps the run's evidence and stops the stack: the server and mail logs, then (with the server
 * stopped, so the files are consistent) a copy of every database. E2E_KEEP_STACK=1 leaves it up.
 */
import { execFileSync, execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { COMPOSE_FILE, OWN_STACK, runDir } from './fixtures/env';

function compose(...args: string[]): void {
  execFileSync('docker', ['compose', '-f', COMPOSE_FILE, ...args], { stdio: 'inherit', env: process.env });
}

export default async function globalTeardown(): Promise<void> {
  if (!OWN_STACK) return;
  const dir = runDir();
  for (const svc of ['open-wms', 'mailpit', 'webhooks']) {
    try {
      execSync(`docker compose -f "${COMPOSE_FILE}" logs --no-color ${svc} > "${path.join(dir, 'service-logs', `${svc}.log`)}" 2>&1`, { env: process.env, shell: '/bin/bash' });
    } catch {
      fs.writeFileSync(path.join(dir, 'service-logs', `${svc}.log`), `(no logs for ${svc})\n`);
    }
  }
  if (process.env.E2E_KEEP_STACK === '1') {
    console.log('E2E_KEEP_STACK=1: the stack is still running on port 9080');
    return;
  }
  try {
    compose('stop');
    const data = path.join(dir, 'data');
    for (const file of fs.existsSync(data) ? fs.readdirSync(data) : []) {
      if (/\.db(-wal|-shm)?$/.test(file)) fs.copyFileSync(path.join(data, file), path.join(dir, 'databases', file));
    }
  } finally {
    compose('down', '-v');
  }
  console.log(`Run artifacts: ${dir}`);
}
