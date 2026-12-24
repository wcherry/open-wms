/**
 * Rules the code keeps (ui-ux-standards.md §4, §5, §7 and §11), checked over the source: they
 * stand in for the ESLint rules group M planned (agent_docs/roadmaps/group-m-ui-components.md,
 * M7), and run in the web job with the other tests.
 */
const sources = import.meta.glob<string>(['../**/*.{ts,tsx}', '!../**/*.test.*', '!../**/*.stories.*', '!../api-types.ts'], {
  query: '?raw', import: 'default', eager: true,
});
const stories = import.meta.glob<string>('./**/*.stories.tsx', { query: '?raw', import: 'default', eager: true });
const uiIndex = import.meta.glob<string>('./index.ts', { query: '?raw', import: 'default', eager: true })['./index.ts'];

/** Vite keys files beside this test as ./x and the rest as ../x: as src/ paths. */
const name = (file: string) => file.replace(/^\.\.\//, 'src/').replace(/^\.\//, 'src/ui/');
const files: [string, string][] = Object.entries(sources).map(([file, text]) => [name(file), text]);
const outside = (...folders: string[]) => files.filter(([file]) => !folders.some((f) => file.startsWith(`src/${f}`)));

function offending(files: [string, string][], pattern: RegExp) {
  return files.flatMap(([file, text]) =>
    text.split('\n').flatMap((line, i) => (pattern.test(line.replace(/\/\/.*$/, '')) ? [`${file}:${i + 1}: ${line.trim()}`] : [])));
}

/** The MUI names a file imports from '@mui/material' (named or by path). */
function muiImports(text: string): string[] {
  const named = [...text.matchAll(/import\s*(?:type\s*)?\{([^}]*)\}\s*from\s*'@mui\/material'/g)]
    .flatMap((m) => m[1].split(',').map((n) => n.trim().split(/\s+as\s+/)[0].replace(/^type\s+/, '')).filter(Boolean));
  const byPath = [...text.matchAll(/from\s*'@mui\/material\/(\w+)'/g)].map((m) => m[1]);
  return [...named, ...byPath];
}

/**
 * The files that may build a table by hand: editable grids, with a field in every cell, and
 * printables, whose rows must all reach the paper (DataTable sorts and pages). Each says why in a
 * comment by its table. Anything else uses DataTable.
 */
const HAND_TABLES = [
  'src/CreateLoadModal.tsx', // the load's lines and pallets, edited in place
  'src/DockSchedulePage.tsx', // each dock's direction and opening hours
  'src/FreightDocs.tsx', // bills of lading and packing lists, printed
  'src/ItemUnits.tsx', // an item's units of measure, edited in place
  'src/LaborPage.tsx', // the labor standards, edited in place
  'src/OrdersPage.tsx', // an order's lines, edited in place
  'src/ReceiptParts.tsx', // the receiving count, typed in place
  'src/ReportsPage.tsx', // the valuation report and manifest, printed
  'src/SchedulePage.tsx', // the shift grid: every cell picks a shift
  'src/SettingsPage.tsx', // every setting's value, edited in place
];

it('has no colour literals outside the theme', () => {
  expect(offending(outside('theme/'), /['"`]#[0-9a-fA-F]{3,8}\b|\brgba?\(/)).toEqual([]);
});

it('formats dates and numbers only through locale.ts', () => {
  // toLocaleString and friends use the browser's zone and locale, not the warehouse's (KI-43).
  expect(offending(outside('locale.ts'), /\.toLocale(Date|Time)?String\(/)).toEqual([]);
});

it('builds dialogs only in ui/', () => {
  const found = outside('ui/').flatMap(([file, text]) => muiImports(text).filter((n) => /^Dialog/.test(n)).map((n) => `${file}: ${n}`));
  expect(found).toEqual([]);
});

it('builds tables only in ui/, except editable grids and printables', () => {
  const found = outside('ui/')
    .filter(([file]) => !HAND_TABLES.includes(file))
    .flatMap(([file, text]) => muiImports(text).filter((n) => /^Table/.test(n)).map((n) => `${file}: ${n}`));
  expect(found).toEqual([]);
});

it('keeps the list of hand-built tables true', () => {
  const text = new Map(files);
  const unused = HAND_TABLES.filter((file) => !muiImports(text.get(file) ?? '').some((n) => /^Table/.test(n)));
  expect(unused).toEqual([]);
});

it('has a story for every ui component', () => {
  // The providers are in every story's decorators.
  const components = [...uiIndex.matchAll(/^export \{([^}]*)\} from/gm)]
    .flatMap((m) => m[1].split(',').map((n) => n.trim()))
    .filter((n) => /^[A-Z]/.test(n) && !n.endsWith('Provider'));
  const all = Object.values(stories).join('\n');
  expect(components.filter((c) => !new RegExp(`<${c}\\b|component:\\s*${c}\\b`).test(all))).toEqual([]);
});
