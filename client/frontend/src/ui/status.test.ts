/**
 * Every status the server or the app uses has a tone. The statuses come from the migrations'
 * CHECK constraints, the load status enum, and the values the web app compares statuses to, so
 * a new status fails here until ui/status.ts gives it a tone.
 */
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { knownStatuses, toneOf } from './status';

const root = path.resolve(__dirname, '../../../..');

function fromMigrations(): string[] {
  const dir = path.join(root, 'migrations');
  return readdirSync(dir).filter((f) => f.endsWith('.sql')).flatMap((f) => {
    const sql = readFileSync(path.join(dir, f), 'utf8');
    return [...sql.matchAll(/CHECK\s*\(\s*\w*(?:status|state)\w*\s+IN\s*\(([^)]*)\)/gi)].flatMap((m) => [...m[1].matchAll(/'([A-Z_]+)'/g)].map((v) => v[1]));
  });
}

function fromLoadStatus(): string[] {
  const rust = readFileSync(path.join(root, 'src/loads/status.rs'), 'utf8');
  const body = /pub enum LoadStatus \{([^}]*)\}/.exec(rust)![1];
  return [...body.matchAll(/(\w+),/g)].map((m) => m[1].replace(/([a-z])([A-Z])/g, '$1_$2').toUpperCase());
}

const sources = import.meta.glob<string>(['../**/*.{ts,tsx}', '!../**/*.test.*', '!../**/*.stories.*', '!../api-types.ts'], { query: '?raw', import: 'default', eager: true });
function fromWebApp(): string[] {
  return Object.values(sources).flatMap((text) => [
    ...[...text.matchAll(/\b(?:[sS]tatus|[sS]tate)\b ?[!=]== ?'([A-Z_]+)'/g)].map((m) => m[1]),
    ...[...text.matchAll(/_STATUSES = \[([^\]]*)\]/g)].flatMap((m) => [...m[1].matchAll(/'([A-Z_]+)'/g)].map((v) => v[1])),
  ]);
}

const NOT_STATUSES = new Set(['ALL']); // a filter's "every status" choice

it('gives every status a tone', () => {
  const used = new Set([...fromMigrations(), ...fromLoadStatus(), ...fromWebApp()].filter((s) => !NOT_STATUSES.has(s)));
  const known = new Set(knownStatuses());
  expect([...used].filter((s) => !known.has(s)).sort()).toEqual([]);
  expect(used.size).toBeGreaterThan(40);
});

it('keeps the standards table', () => {
  expect(toneOf('PLANNED')).toBe('neutral');
  expect(toneOf('RELEASED')).toBe('info');
  expect(toneOf('PICKING')).toBe('progress');
  expect(toneOf('SHIPPED')).toBe('success');
  expect(toneOf('SHORT')).toBe('warning');
  expect(toneOf('FAILED')).toBe('danger');
  expect(toneOf('OPEN', 'exception')).toBe('warning');
  expect(toneOf('OPEN', 'task')).toBe('info');
  expect(toneOf('SOMETHING_NEW')).toBe('neutral');
  expect(toneOf(null)).toBe('neutral');
});
