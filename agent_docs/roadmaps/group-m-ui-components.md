# Roadmap: Group M — Storybook and a common set of UI components

This roadmap adds **Storybook** to the web client and builds a **common set of UI components** (`client/frontend/src/ui/`) that every page uses, so that a table, a dialog, a status chip or an empty list looks and behaves the same everywhere. It is a platform group like [Group J](group-j-platform.md) and [Group K](group-k-e2e-testing.md), with no warehouse feature of its own.

It is modelled on Neutrino's `@neutrino/ui` package: Storybook 10 with `@storybook/react-vite`, the a11y and themes addons, a toolbar to switch themes, and about 35 stories grouped as Primitives, Inputs, Feedback, Containers, Navigation and Display. The parts worth copying and the parts that don't fit are in section 2. The rules the components carry are in **[ui-ux-standards.md](../ui-ux-standards.md)**, which this group writes and its components follow.

**Status (2026-12-23):** M1–M7 built on `feat/ui-components`, not yet merged. Storybook 11.1 with 11 story files run as tests in light and dark mode with axe; 25 components in `src/ui/`; every page moved onto them, the old shared components deleted and `setNotification` gone; guard tests keep it that way. What differs from the plan is in section 8. **Decisions (2026-12-23):** every recommendation in section 6 is accepted:
- **D1:** components live in **`client/frontend/src/ui/`**, a folder in the app, not a package.
- **D2:** `ui/` **wraps MUI**; no primitives of our own.
- **D3:** stories run as tests through **`composeStories` in the jsdom Vitest setup**, with an axe check; `@storybook/addon-vitest` later if jsdom limits it.
- **D4:** stories take data as **props**, with a small `mockApi` for the components that fetch; no MSW for now.
- **D5:** Storybook is published as a **CI artifact per PR**, GitHub Pages from main later; no visual comparison.
- **D6:** M1 + M2 in one PR, M3–M5 one PR each with their pilot pages, M6 one PR per page group, M7 last.
- **D7:** the handheld app stays out of Storybook; the standards apply to it.
- **D8:** no stories for whole pages, only components and a few composite layouts.

## 1. Where we start

The web client (`client/frontend/src`) has 96 `.tsx` files and about 14,600 lines. The shared pieces are few:

- **Theme system:** `theme/` builds one MUI theme from a theme definition (fonts, radius, colour tokens per mode), a colour mode and a density (compact, normal, spacious). One theme, Floor Ready, is registered. Components are meant to read tokens through `useAppTheme()`, never hex values.
- **Shared components** (`components/`): `Page`, `PanelBar` (a title plus filters and actions), `Title`, `BasicTable`, `PaperBox`, `Spacer`, `SearchBar`, `WarehouseDropdown`, `TimeFrameDropdown`, `BarCode`, `QRCode`. That's about 330 lines in all.
- **Helpers:** `locale.ts` formats dates and numbers in the warehouse's time zone and locale. `service.ts` has `api()` and `errorMessage()`. `auth.tsx` has `useAuth().can(...)` and `RequirePermission`.

The same patterns are written again and again, by hand, in each page:

| Pattern | How often | What varies that shouldn't |
|---|---|---|
| Tables (`<Table>` built by hand) | 89 in 42 files | Empty, loading and error rows; number alignment; units in headers; row click. `BasicTable` is used in 9 files, has a fixed `70vh` height, and marks the second row as the header cell. |
| Dialogs with an error alert and Cancel/Save | 46 in 31 files | Where the error shows, whether Save is disabled while saving, whether Enter submits |
| `Alert` for errors and notes | 130 in 50 files | Wording, retry, placement |
| Status chips with a local colour map | 43 coloured chips in 28 files | The same status gets different colours on different pages (`statusColor`, `STATUS_COLOR` defined per file) |
| Selects (`TextField select` + `MenuItem`) | 58 in 23 files | Empty option wording, how enums are shown (`s.toLowerCase()` in 68 places) |
| Date and time display | `locale.ts` used in 8 files; local `when`/`fmt` helpers in many more; `toLocaleString` direct | Time zone: some pages show the browser's zone, not the warehouse's (KI-43's rule) |
| Date inputs | `type="date"`/`datetime-local` 24 times, MUI date pickers 10 times | Two kinds of control for one job |
| Empty states | 13 different "No … yet" sentences | Some explain the next step, most don't |
| Loading | `LinearProgress` in 5 files, `CircularProgress` in 3; most pages show nothing | — |
| Page notifications | `setNotification` passed as a prop to 33 pages | Prop drilling for a global concern |
| Hex colour literals | 49 in 8 files (floor map, schedules, charts, nav, layout canvas) | They don't follow the theme or dark mode |

Other facts:
- **No Storybook, no ESLint.** Vitest + Testing Library cover components (143 tests).
- **design.md §9 (Frontend design) is out of date.** It still describes `fetchAll` and `BasicTable` everywhere and "no API types generated", and needs rewriting.
- **agent-os/standards/frontend/** has generic best-practice notes plus two that are out of date (`service-layer.md` names `fetchAll`/`create`, and `base-props.md` describes the `setNotification` prop this group replaces).
- **The handheld app** (`client/mobile`, Flutter) has its own small set of widgets (`scan_field.dart`, `scanner.dart`, `notifications_card.dart`). It is out of scope for Storybook (D7), but the standards cover it.

## 2. Design principles

What carries over from Neutrino, and what changes:

1. **One place for common UI, and pages compose it.** Components live in `src/ui/`, exported from `src/ui/index.ts`. A page imports `{ DataTable, StatusChip, FormDialog } from './ui'` and writes no table, dialog or chip boilerplate of its own. *(As Neutrino's `@neutrino/ui`.)*
2. **Every component has stories, and every state has a story.** Default, loading, empty, error, disabled, long text, and dense and spacious. A component without stories isn't done. *(As in Neutrino, which tags stories `autodocs`.)*
3. **Stories render in every theme, mode and density.** Toolbars switch the theme, light or dark, and the density, through the real `AppThemeProvider`, so a component that breaks in dark mode or at compact density shows it. *(Neutrino has the themes addon and a Look toolbar.)*
4. **Accessibility is checked where the component is built.** `@storybook/addon-a11y` runs axe on every story, and stories also run as Vitest tests (D3), so a missing label fails CI, not just a panel. *(Neutrino has the a11y addon.)*
5. **Wrap MUI; don't replace it.** Neutrino writes its own primitives with CSS modules. OpenWMS is built on MUI v9 with a token theme, and that stays: `src/ui/` wraps MUI with the app's decisions (states, wording, formatting, permissions), not new styling. `Button`, `TextField`, `Chip` and friends are still used directly, and a wrapper exists only where it adds a rule.
6. **Tokens only.** No hex colours, no pixel sizes that density should set, outside `theme/`. Status tones and chart colours become tokens (M2).
7. **Domain-aware where it pays.** The common pieces of a WMS (a status, a quantity with its unit, a scan code, a SKU or location picker, a time in the warehouse's zone) are components, so each is formatted one way.
8. **One app, one folder.** OpenWMS has no workspace, so `src/ui/` is a folder in the app, not a package (D1). Storybook's config sits in `client/frontend/.storybook/`.
9. **Migrate page by page, delete as you go.** Each migrated page drops its local helpers; `BasicTable`, `Title` and `PanelBar` are removed once nothing uses them. No big-bang rewrite.

## 3. Dependency order

```
M1 Storybook ──► M2 Foundations ──┬─► M3 Feedback and dialogs ──┐
                                  ├─► M4 Data display ──────────┼─► M6 Page migration ──► M7 Guard rails
                                  └─► M5 Inputs ────────────────┘
```

| Step | What | Depends on | Size* |
|---|---|---|---|
| M1 | Storybook: config, theme/mode/density toolbars, a11y addon, stories for today's shared components, stories run in Vitest, CI build | – | S |
| M2 | Foundations: status and chart tokens, hex literals moved to tokens, the standards doc's Foundations pages in Storybook (MDX) | M1 | M |
| M3 | Feedback and dialogs: `EmptyState`, `ErrorAlert`, `Loading`, `ConfirmDialog`, `FormDialog`, `NotificationProvider` | M2 | M |
| M4 | Data display: `DataTable`, `PageHeader`, `Section`, `StatusChip`, `KeyValueList`, `StatTile`, `Quantity`, `DateTime`, `Progress`, charts | M2 | L |
| M5 | Inputs: `SelectField`, `NumberField`, `DateField`, `ScanField`, `SearchField`, `ItemPicker`, `LocationPicker`, `CsvImportDialog` | M2 | M |
| M6 | Migrate the pages, group by group, and delete what they replace | M3–M5 | L |
| M7 | Guard rails: ESLint with a few rules, rewritten design.md §9 and frontend standards | M6 | S |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

M3, M4 and M5 can be built in parallel after M2. The suggested order is **M1 → M2 → M3 → M4 → M5 → M6 → M7**: dialogs and feedback are the smallest and are used inside the table and inputs.

## 4. Milestones

### M1. Storybook

- **Packages** (dev): `storybook`, `@storybook/react-vite`, `@storybook/addon-a11y`, `@storybook/addon-themes`, `@storybook/addon-vitest` (D3), at the version that supports the client's Vite 8 and React 19 (check at M1; Neutrino is on 10.4 with Vite 5).
- **Scripts:** `yarn storybook` (dev server on port 6006) and `yarn build-storybook` (static build to `storybook-static/`, gitignored).
- **`.storybook/main.ts`:** stories at `src/**/*.stories.tsx`, the addons, and the client's own `vite.config.ts` merged so aliases and the version define work.
- **`.storybook/preview.tsx`:**
  - Three toolbars: **Theme** (from `THEMES`), **Mode** (light, dark) and **Density** (compact, normal, spacious). They feed `AppThemeProvider`, which gets an optional `settings` prop so a story can set them instead of `localStorage`.
  - A decorator with the providers a page has: a `QueryClientProvider` with retries off, `AuthProvider` with a story-chosen session and permissions, and a `MemoryRouter`.
  - `parameters.a11y.test = 'error'`.
- **API data in stories:** components get their data as props wherever possible. For the few that fetch (pickers), stories mock `fetch` with a small `mockApi({ 'GET /api/items': [...] })` helper, shared with the Vitest tests. (D4)
- **Stories for what exists today:** `Page`, `PanelBar`, `BarCode`, `QRCode`, `WarehouseDropdown`, `TimeFrameDropdown`, `SearchBar`, and the theme itself (a "Theme" story showing tokens, type and buttons in each mode).
- **CI:** the `web` job adds `yarn build-storybook`, and the Vitest run includes the stories.

**Done when:** `yarn storybook` opens with the toolbars working, every story passes axe, a broken story fails `yarn vitest run`, and CI builds Storybook.

### M2. Foundations

- **Status tones:** one mapping from a status to a tone (`neutral`, `info`, `progress`, `success`, `warning`, `danger`), in `ui/status.ts`, with a table per domain enum (load, order, wave, task, receipt, count, run…). The tone colours come from theme tokens (`ThemeTokens.status`), each checked for contrast in light and dark. This replaces the per-file `statusColor` maps.
- **Chart tokens:** the dataviz palette (`ThemeTokens.chart`: series 1–2, grid, axis), taken from `SpaceParts.tsx`'s literals.
- **Hex literals:** the 49 in `FloorMap`, `DockSchedulePage`, `SchedulePage`, `SpaceParts`, `NavBar` and the layout canvas move to tokens (floor-map fills become `ThemeTokens.map`).
- **Foundations in Storybook:** MDX pages for Colour (every token in both modes, with contrast ratios), Type, Spacing and density, Status tones, Icons (the MUI icons in use and what each means), and Writing (the wording rules from the standards).
- **Formatting:** `ui/format.ts` re-exports `locale.ts` and adds `humanize(enum)` ("IN_PROGRESS" → "in progress"), `formatQty(qty, uom)` and `formatWeight`/`formatLength` with units. These replace the `.toLowerCase()` calls and local `when` helpers as pages migrate.

**Done when:** no hex literal outside `theme/` (checked by a test until M7's lint), the status mapping covers every status enum in `api-types.ts` (a test fails on a new one), and the Foundations pages are in Storybook.

### M3. Feedback and dialogs

| Component | What it does |
|---|---|
| `EmptyState` | Icon, a sentence saying what's missing and why, and an optional next step (a button or link). Compact form for inside a table. |
| `ErrorAlert` | Takes the error itself (`errorMessage` inside), with an optional Retry. One way to show a failed query or mutation. |
| `Loading` | A skeleton for a first load (table rows, a card) and a thin progress bar for a refetch, so a page never shows a blank area. |
| `ConfirmDialog` + `useConfirm()` | "Delete location A-01-03?" with the thing named, what can't be undone, and a danger button labelled with the verb. Promise-based: `if (await confirm({...})) ...`. Replaces `window.confirm`. |
| `FormDialog` | A dialog that is a form: title, fields, error at the top, Cancel and a submit button labelled with the verb, disabled and spinning while pending, Enter submits, Escape and Cancel close, focus on the first field. Takes a `mutation` (react-query) or an `onSubmit` promise. |
| `NotificationProvider` + `useNotify()` | Toasts for success and info ("Wave W-12 released"), errors that need no action, and an undo action where the API allows. Replaces the `setNotification` prop and `Notification.tsx`. |

**Done when:** each has stories for every state and Vitest tests for its behaviour (focus, Enter, Escape, pending), and two pages (Waves, Slotting) use them as the pilot.

### M4. Data display

- **`DataTable`**, the biggest piece, replacing `BasicTable` and the hand-built tables:
  - **Columns:** `{ id, header, cell?, align?, unit?, sortable?, width?, hide? }`. Number columns are right-aligned with tabular figures, and the unit goes in the header ("Qty (ea)").
  - **States:** loading (skeleton rows), empty (`EmptyState`), error (`ErrorAlert` with retry), all built in.
  - **Rows:** click opens the detail, with a keyboard-reachable row action. Trailing row actions are icon buttons with tooltips and labels, and there's optional selection with a bulk-action bar.
  - **Pages:** client-side sort; paging by "load more" or page controls for lists the server pages (where a route takes `page` and `pageSize`); a sticky header; density from the theme.
  - **CSV:** a "Download CSV" button where the route takes `format=csv`.
- **`PageHeader`:** the page's title, an optional subtitle, filters and one primary action, wrapping under the title when narrow. Replaces `PanelBar` and `Title`.
- **`Section`:** a titled surface on a page (title, optional actions, content), replacing ad-hoc `Paper` + `Typography variant="h6"`.
- **`StatusChip`:** `status` + `kind` → the tone and the humanized label. Never colour alone.
- **`KeyValueList`:** the fact list of a detail dialog (label, value, optional copy button for scan codes).
- **`StatTile`:** a number, its label, an optional delta and a link. For dashboards and report headers.
- **`Quantity`, `DateTime`, `Duration`:** display components using `ui/format.ts`, and `DateTime` shows the warehouse zone in a tooltip.
- **`Progress`:** done/total with a short count, from the Waves page's `Progress`.
- **Charts:** `ParetoChart` and `TrendChart` move from `SpaceParts.tsx` into `ui/charts/`, with a shared `ChartFrame` (title, legend, hover readout, "show as table") following the dataviz rules in the standards.

**Done when:** `DataTable` has stories for every state and density, the pilot pages use it, and its Vitest tests cover sort, empty, error, row click by keyboard and CSV.

### M5. Inputs

| Component | What it does |
|---|---|
| `SelectField` | `options` as `{ value, label }[]` or an enum list (humanized), an optional "none" choice with its own wording, `null` for empty. Replaces `TextField select` + `MenuItem` boilerplate. |
| `NumberField` | Empty → `null`, not `0` or `NaN`; min, max, step; an optional unit adornment. |
| `DateField`, `DateTimeField` | One date control (MUI X pickers, already a dependency) that reads and writes in the warehouse time zone. Replaces `type="date"` and `datetime-local`. |
| `ScanField` | The scan-code input: autofocus, Enter submits and clears, keeps focus after a scan, shows the last scan and an error for an unknown code. Matches the handheld's `scan_field.dart` behaviour. |
| `SearchField` | Debounced search with a clear button. Replaces `SearchBar`. |
| `ItemPicker`, `LocationPicker` | Autocomplete by SKU or name, by location name or scan code, through the API, showing the key facts (description, region, on hand). |
| `WarehouseSelect` | The current `WarehouseDropdown`, on `SelectField`. |
| `CsvImportDialog` | Pick a file, preview rows, import, then per-row results (accepted, refused with the reason). From the slotting attributes and load CSV imports. |

**Done when:** every input has stories (empty, filled, error, disabled) and tests, and works with a label for screen readers and E2E (`getByLabel`).

### M6. Page migration

Pages move group by group, one PR each (D6), in this order: Operations (Waves, Picking, Packing, Loads, Tasks), Inventory (Stock, Moves, Counts, Adjustments, Replenishment, Slotting), Inbound (Receipts, Dock schedule, Yard, Gate), Workforce (Workers, Labor, Schedules, Timesheets), Admin (Users, Settings, Integrations, Companies), Reports. In each:
- Replace tables, dialogs, chips, selects, dates and empty states with `ui/` components.
- Replace `setNotification` with `useNotify()`.
- Delete the local helpers the page no longer needs.
- Keep the page's Vitest tests passing. Where a test queried by structure, it moves to roles and labels, which Group K's E2E specs need too.

Once nothing uses them, delete `BasicTable`, `Title`, `PanelBar` (replaced by `PageHeader`), `PaperBox`, `Spacer`, `SearchBar` and `Notification.tsx`.

**Done when:** every page is migrated, the old components are gone, and `setNotification` no longer appears.

### M7. Guard rails

- **ESLint** (flat config), with few rules, so it isn't noise:
  - `no-restricted-imports` for `@mui/material`'s `Table*` and `Dialog*` outside `src/ui/`.
  - `no-restricted-syntax` for hex colour literals outside `theme/`, and for `toLocaleString`/`toLocaleDateString` outside `locale.ts`.
  - `jsx-a11y` recommended.
  - A rule that a `ui/` component has a sibling `.stories.tsx`.
- **Docs:** rewrite design.md §9 for how the web client is built now; replace `agent-os/standards/frontend/base-props.md` and `service-layer.md`, and point the frontend standards index at [ui-ux-standards.md](../ui-ux-standards.md); and add `ui/` to architecture.md.
- **Storybook as documentation:** the CI build is uploaded as an artifact on each PR, so a reviewer can open the components a PR changed. (D5)

## 5. Cross-cutting work

- **Group K (E2E):** components with real labels and roles make Group K's `getByRole`/`getByLabel` selectors work. Build M before or alongside K3/K4, so specs don't target markup that is about to change.
- **Copy:** M3 and M4 bring the wording rules into code: one sentence pattern for empty states, error text from the server, buttons named with verbs. The standards doc holds the rules; the components make the default right.
- **Tests:** stories double as test fixtures (`composeStories`), so a component's Vitest test and its Storybook story show the same states.
- **`.gitignore`:** `storybook-static/` (standing rule: check `.gitignore` in every task that touches configuration).

## 6. Decisions

Each was proposed with a recommendation; all were accepted on 2026-12-23:

- **D1: Where components live.** (a) `client/frontend/src/ui/`, a folder in the app; (b) a separate package in a new Yarn workspace, like `@neutrino/ui`. *Accepted: (a).* There is one app; a package adds a build step and a workspace for no second user. If a second web app appears, `ui/` moves out unchanged.
- **D2: Wrap MUI or write our own primitives.** *Accepted: wrap MUI* (principle 5). Neutrino writes its own because it has several looks built on CSS tokens; OpenWMS has a working MUI theme with tokens and density.
- **D3: Stories as tests.** (a) `@storybook/addon-vitest`, running every story in Vitest's browser mode; (b) `composeStories` in the existing jsdom Vitest setup, with an axe check (`vitest-axe`); (c) stories only, not run in CI. *Accepted: (b)* first, as it needs no browser in the `web` job; move to (a) if jsdom limits what can be checked.
- **D4: API data in stories.** (a) Props only, with a small `mockApi` for the few components that fetch; (b) MSW (Mock Service Worker) for everything. *Accepted: (a).* Most components take data as props; MSW can come later if pages get stories.
- **D5: Publishing Storybook.** (a) A CI artifact per PR; (b) GitHub Pages from main; (c) Chromatic (hosted, with visual review). *Accepted: (a) now, (b) later.* Visual comparison stays out of scope, as in Group K's D7.
- **D6: Delivery.** *Accepted:* M1 + M2 in one PR, M3–M5 one PR each (with their pilot pages), M6 one PR per page group, and M7 last.
- **D7: The handheld app.** (a) Out of scope for Storybook, with the standards applied to it; (b) Widgetbook (Flutter's Storybook) for its widgets. *Accepted: (a).* It has three shared widgets; revisit when it has more.
- **D8: Page stories.** Stories for whole pages, with mocked data? *Accepted: no*, only components and a few composite layouts (a page header with filters, a detail dialog). Pages are covered by Vitest and Group K's E2E.

## 7. Risks

- **Version fit.** Storybook has to support Vite 8, React 19 and MUI v9. Mitigation: check at the start of M1, and pin the version.
- **Migration churn.** M6 touches every page and overlaps feature work. Mitigation: one page group per PR, behind passing tests, with no behaviour changes mixed in.
- **A too-clever `DataTable`.** One component for 89 tables can grow every option. Mitigation: build it from the pilot pages' needs, keep a `cell` render prop for the unusual, and leave very special tables (the floor map's legend, the dock schedule grid) as they are.
- **Stories going stale.** Mitigation: stories run as tests (D3), and M7's lint rule requires one per `ui/` component.
- **Token gaps in themes.** New token groups (status, chart, map) must be filled for every registered theme and mode. Mitigation: the `ThemeTokens` type makes them required, and a test checks contrast for each.

## 8. As built (2026-12-23)

Where the build differs from the plan above:

- **Storybook 11.1**, not 10: it is the version that supports Vite 8 and React 19. Its Docs tables need TypeScript 7.1, so the client moved from 7.0.2 to 7.1.2.
- **No `@storybook/addon-themes`.** The Theme, Mode and Density toolbars are Storybook globals that feed the real `AppThemeProvider` (`.storybook/preview.tsx`), which the addon would only have wrapped.
- **Guard rails are tests, not ESLint** (M7). `ui/hygiene.test.ts` checks, over the source: no colour literals outside `theme/`; no `toLocaleString` or `toLocaleDateString` outside `locale.ts`; no MUI `Dialog*` import outside `ui/`; no MUI `Table*` import outside `ui/` except a named list of editable grids and printables, each with a comment saying why; and a story for every component `ui/index.ts` exports. They run in the existing `web` job with no new dependencies. ESLint with `jsx-a11y` is still open (known-issues.md); the stories' axe check and Group K's axe smoke cover accessibility meanwhile.
- **Components the plan didn't list:**
  - `DetailDialog`, for a dialog that shows one thing (a load, an order, an exception) with its actions; `FormDialog` stays for dialogs that are forms.
  - `PaperSheet` (was `components/PaperBox`), the light sheet a printable sits on in dark mode.
  - `WarehouseSelect`, beside `ItemPicker` and `LocationPicker`.
  - `DataTable` gained `isCurrent` (the open row of a master–detail page) and `rowTone`.
- **`GET /api/items`** was added for `ItemPicker` (search by SKU or name, with what's on hand), with two backend tests.
- **Toasts:** `useNotify()` replaces `setNotification`. A new toast replaces the one on screen instead of queueing behind it.
- **Editable grids stay plain tables:** an item's units, the receiving count, an order's and a load's lines, dock hours, labor standards, settings and the shift schedule. Printables stay too: bills of lading, packing lists, the manifest and the valuation report. `DataTable` sorts and pages, which neither wants.
- **Behaviour changes** that came with the components:
  - These now ask first: cancelling a load, a pick, an order, a move task, a count, a transfer, a work order or an appointment; releasing a hold; retiring a carton type or a pick face; disabling a user; deactivating a carrier user; revoking an API key; removing a webhook, a dock, a yard spot or a dock closure; and discarding a layout draft.
  - Empty values show an em dash (—), not an en dash.
  - Every report's CSV control is named **Download CSV**; dock schedule appointments are named by what they show ("DEMO-PO-1 · Demo Freight Lines, appointment 10", WCAG 2.5.3) and take the keyboard; and the dashboard's exception list is a proper list.
  - E2E specs changed to match: the em dash (inventory), the order status option "Shipped" (outbound), the slotting checkboxes "Select move of …", the CSV names (admin), and the confirmations before revoking a key and removing a webhook (integrations). The axe spec now prints each offending node's HTML.
  - Calendar days come from the user's time zone (`localToday`), not UTC (`toISOString().slice(0, 10)`).
  - The Workers page's **Add worker** dialog picks a user account and no longer pretends to edit an existing worker: the server has no worker update yet, so an existing worker opens read-only (known-issues.md). Its Last name field had been writing the first name.
  - The Schedule page's Skill filter works; before, it was fixed at "All".
  - `FormDialog` focuses the first field when it opens, unless the user has already clicked into one.
  - The unused time-frame filter (`TimeFrameDropdown`) was deleted with the other old components; the Exceptions page keeps its time-frame filter as a `SelectField`, as the server supports it there.
