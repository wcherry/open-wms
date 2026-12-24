/**
 * Every theme's tokens are readable (ui-ux-standards.md §4): text 4.5:1 against what it sits
 * on, marks and outlines that carry meaning 3:1, in both colour modes.
 */
import { THEMES, STATUS_TONES } from '.';
import { contrast } from './contrast';

const TEXT = 4.5;
const MARK = 3;

for (const theme of THEMES) {
  for (const mode of ['light', 'dark'] as const) {
    const t = theme.palettes[mode];
    describe(`${theme.label}, ${mode}`, () => {
      const pairs: [string, string, string, number][] = [
        ['text on surface', t.text, t.surface, TEXT],
        ['muted text on surface', t.textMuted, t.surface, TEXT],
        ['muted text on the page', t.textMuted, t.background, TEXT],
        ['nav text', t.nav.text, t.nav.background, TEXT],
        ['nav hover', t.nav.hoverText, t.nav.hover, TEXT],
        ['nav brand', t.nav.brand, t.nav.background, TEXT],
        ['nav initials', t.nav.avatarText, t.nav.avatarBackground, TEXT],
        ['chart axis on surface', t.chart.axis, t.surface, TEXT],
        ['map label', t.map.label, t.map.background, TEXT],
        ['map outline', t.map.outline, t.map.background, MARK],
        ['yard label', t.map.yard.label, t.map.yard.fill, TEXT],
        ['busy door text', t.map.door.onDoor, t.map.door.busy, TEXT],
        ['idle door text', t.map.door.onDoor, t.map.door.idle, TEXT],
        ['paper text', t.paper.text, t.paper.background, TEXT],
        ...t.map.regions.map((r, i) => [`map label on region ${i + 1}`, t.map.label, r, TEXT] as [string, string, string, number]),
        ...t.chart.series.map((c, i) => [`chart series ${i + 1} on surface`, c, t.surface, MARK] as [string, string, string, number]),
        ...STATUS_TONES.flatMap((tone) => [
          [`${tone} text on its fill`, t.status[tone].onFill, t.status[tone].fill, TEXT],
          [`${tone} text on its chip`, t.status[tone].onSoft, t.status[tone].soft, TEXT],
          [`${tone} fill on surface`, t.status[tone].fill, t.surface, MARK],
        ] as [string, string, string, number][]),
      ];
      it.each(pairs)('%s', (_name, fg, bg, min) => {
        expect(contrast(fg, bg)).toBeGreaterThanOrEqual(min);
      });
      it('writes every colour as #RRGGBB', () => {
        const all = JSON.stringify(t).match(/"#[^"]*"/g) ?? [];
        expect(all.filter((c) => !/^"#[0-9A-F]{6}"$/i.test(c))).toEqual([]);
      });
    });
  }
}
