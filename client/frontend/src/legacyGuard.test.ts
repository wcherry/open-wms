// Guards for design.md §24.4 (Group J, J4): pages use the generated API types and load data
// through React Query. These fail when the old patterns come back.
import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = path.dirname(new URL(import.meta.url).pathname);

function sources(dir = SRC): string[] {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) return sources(p);
    return /\.tsx?$/.test(e.name) ? [p] : [];
  });
}

const rel = (p: string) => path.relative(SRC, p);
const app = () => sources().filter((p) => !/\.(test|stories)\.tsx?$/.test(p));

/** The text of each `useEffect(...)` call in a file, with its line. */
function effects(text: string): { line: number, body: string }[] {
  const found: { line: number, body: string }[] = [];
  let i = 0;
  while ((i = text.indexOf('useEffect(', i)) >= 0) {
    let depth = 0;
    let j = i + 'useEffect'.length;
    for (; j < text.length; j++) {
      if (text[j] === '(') depth++;
      else if (text[j] === ')' && --depth === 0) break;
    }
    found.push({ line: text.slice(0, i).split('\n').length, body: text.slice(i, j) });
    i = j;
  }
  return found;
}

/** Effects that GET on purpose: finishing a sign-in isn't data a page shows. */
const EFFECT_GETS_ALLOWED = new Set(['LoginPage.tsx']);

/** Files that call fetch themselves: the API client, the token refresh, sign-in and file downloads. */
const FETCH_ALLOWED = new Set(['service.ts', 'session.ts', 'LoginPage.tsx', 'ReportsPage.tsx', 'SpaceParts.tsx']);

describe('legacy API code stays gone', () => {
  it('schema.ts is gone and nothing imports it', () => {
    expect(fs.existsSync(path.join(SRC, 'schema.ts'))).toBe(false);
    const importers = sources().filter((p) => /from\s+['"](\.\.?\/)+schema['"]/.test(fs.readFileSync(p, 'utf8')));
    expect(importers.map(rel)).toEqual([]);
  });

  it('the old fetch helpers are gone from service.ts', () => {
    const service = fs.readFileSync(path.join(SRC, 'service.ts'), 'utf8');
    for (const name of ['fetchAll', 'fetchOne', 'create', 'update', 'patch', 'remove']) {
      expect(service).not.toMatch(new RegExp(`export async function ${name}\\(`));
    }
  });

  it('pages load data through React Query, not in effects', () => {
    const offenders = app()
      .filter((p) => !EFFECT_GETS_ALLOWED.has(rel(p)))
      .flatMap((p) => effects(fs.readFileSync(p, 'utf8'))
        .filter((e) => /\bapi(<[^(]*>)?\(\s*['"`]GET/.test(e.body))
        .map((e) => `${rel(p)}:${e.line}`));
    expect(offenders).toEqual([]);
  });

  it('only the API client calls fetch directly', () => {
    const offenders = app()
      .filter((p) => !FETCH_ALLOWED.has(rel(p)))
      .filter((p) => /(^|[^.\w])fetch\(|window\.fetch\(/.test(fs.readFileSync(p, 'utf8')))
      .map(rel);
    expect(offenders).toEqual([]);
  });
});
