/**
 * The web app's menu, read from client/frontend/src/NavBar.tsx's SECTIONS, so a page added to the
 * menu is covered by the smoke suite without editing it.
 */
import * as fs from 'node:fs';
import * as path from 'node:path';
import { E2E_DIR } from './env';

export type NavEntry = { section: string; to: string; label: string; needs?: string };

export function navEntries(): NavEntry[] {
  const source = fs.readFileSync(path.join(E2E_DIR, '..', 'client', 'frontend', 'src', 'NavBar.tsx'), 'utf8');
  const start = source.indexOf('export const SECTIONS');
  const end = source.indexOf('];', start);
  const block = source.slice(start, end);
  const entries: NavEntry[] = [];
  let section = '';
  // Sections are `{ label: 'X', children: [`; entries are `{ to: '/x', label: 'Y'[, end: true][, needs: 'P'] }`.
  const token = /\{\s*label:\s*'([^']+)',\s*children|\{\s*to:\s*'([^']+)',[^}]*?label:\s*'([^']+)'[^}]*?\}/g;
  for (const m of block.matchAll(token)) {
    if (m[1]) {
      section = m[1];
      continue;
    }
    const needs = /needs:\s*'([A-Z_]+)'/.exec(m[0])?.[1];
    entries.push({ section, to: m[2], label: m[3], needs });
  }
  if (entries.length < 20) throw new Error(`Read only ${entries.length} menu entries from NavBar.tsx: has its format changed?`);
  return entries;
}
