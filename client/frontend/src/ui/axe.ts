import axe from 'axe-core';

/**
 * Accessibility problems on the page, as axe finds them against WCAG 2.2 A and AA.
 * jsdom has no layout, so colour contrast is checked on the tokens instead (theme.test.tsx),
 * and the page-level rules (a document title, a lang attribute) are left to the app.
 */
export async function axeViolations(root: Element = document.body) {
  const result = await axe.run(root, {
    runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] },
    rules: { 'color-contrast': { enabled: false }, 'document-title': { enabled: false }, 'html-has-lang': { enabled: false } },
  });
  return result.violations.map((v) => `${v.id} (${v.impact}): ${v.help}\n  ${v.nodes.map((n) => n.html.slice(0, 160)).join('\n  ')}`);
}
