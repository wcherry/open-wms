/**
 * K5 accessibility: axe on every page in the menu, plus the login page. Serious and critical
 * violations fail the test (decision D6); moderate and minor ones are attached to the report.
 */
import AxeBuilder from '@axe-core/playwright';
import type { Page, TestInfo } from '@playwright/test';
import { test, expect } from '../../fixtures/base';
import { navEntries } from '../../fixtures/nav';

const BLOCKING = new Set(['serious', 'critical']);

async function audit(page: Page, info: TestInfo, name: string): Promise<void> {
  await page.waitForLoadState('networkidle');
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  await info.attach(`axe-${name}.json`, { body: JSON.stringify(results.violations, null, 2), contentType: 'application/json' });
  const blocking = results.violations
    .filter((v) => BLOCKING.has(v.impact ?? ''))
    .map((v) => `${v.impact} ${v.id}: ${v.help} (${v.nodes.length}×: ${v.nodes.slice(0, 3).map((n) => `${n.target.join(' ')} ${n.html.slice(0, 160)}`).join(', ')})`);
  expect(blocking, `serious or critical axe violations on ${name}`).toEqual([]);
}

// Several entries can open the same page (a report tab); audit each address once.
const pages = [...new Map(navEntries().map((e) => [e.to, e])).values()];

for (const entry of pages) {
  test(`${entry.section} › ${entry.label} (${entry.to})`, async ({ page }, info) => {
    await page.goto(entry.to);
    await audit(page, info, entry.to);
  });
}

test.describe('signed out', () => {
  test.use({ role: null });
  test('login page', async ({ page }, info) => {
    await page.goto('/login');
    await audit(page, info, '/login');
  });
});
