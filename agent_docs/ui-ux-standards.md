# UI/UX standards

The rules every screen of OpenWMS follows: the web client (`client/frontend`) and, where it says so, the handheld app (`client/mobile`). They were derived on 2026-12-23 from what the app already does well, from the patterns it repeats inconsistently (counted in [Group M](roadmaps/group-m-ui-components.md#1-where-we-start)), from Neutrino's UI package and roadmaps, and from how a warehouse uses software.

The shared components of [Group M](roadmaps/group-m-ui-components.md) (`src/ui/`) are where these rules live in code: **use a component and you get the rule.** Until a component exists, follow the rule by hand.

The words **must** and **never** are rules, and a reviewer sends a change back for breaking one. **Prefer** and **avoid** are defaults, which can be broken with a reason in the PR.

## 1. Principles

1. **Floor-ready.** People use this on shared terminals, in gloves, under bright lights or in a freezer, between other work. Big enough targets, high contrast, short screens, nothing that needs a steady hand. The default theme is named for this.
2. **The task first.** A screen exists for a job: release a wave, receive a truck, resolve an exception. Put the job's main action where the eye lands, and the data needed to decide it next to it. Settings and history go a click away.
3. **Show the state, always.** Every list, record and job shows what state it is in, as a word and not just a colour. Every wait shows that something is happening.
4. **Explain refusals.** When the server says no (409, 400, 403), show its reason in plain words, beside what was refused, and leave the screen usable. Never a silent failure, never a blank page.
5. **Unknown is not zero.** A missing size, weight, cost or count is shown as "not set" or "—", and counted separately, never as 0 (design.md §20, principle 4).
6. **No surprises.** Destructive or hard-to-undo actions name what they affect and ask first. Nothing moves stock, sends a message or changes a setting without the user choosing it.
7. **One way to do one thing.** The same thing looks and works the same everywhere: a status, a date, a quantity, a dialog, a table. That's what `src/ui/` is for.
8. **Scan first, type second** (handheld, and web screens used on the floor). A scan is faster and has fewer errors than a tap or typing, so a field that takes a code takes a scan.

## 2. Writing

- **Sentence case** everywhere: titles, buttons, menu items, column headers ("Ship by", not "Ship By").
- **Plain words, the warehouse's words.** "Put away", "pick face", "short pick", "check in". No internal names (`storage_space`, `SLOTTING_MOVE`) or codes on screen, except where staff use the code itself (exception codes, scan codes).
- **Enum values are humanized** with one helper (`humanize`: `IN_PROGRESS` → "in progress"), never with `.toLowerCase()` by hand, and never shown raw.
- **Buttons say what they do,** with a verb: "Release wave", "Delete location", "Save". Not "OK", "Yes", "Submit" or "Confirm". The danger button in a confirm says the verb again.
- **Empty states say what's missing, why, and what to do next:** "No runs yet. Slotting goes by velocity: run the ABC analysis (Reports → ABC analysis) first." One or two sentences.
- **Errors say what happened and what to do,** in the user's terms: "Location A-01-03 has stock: move it first." Show the server's message (it is written for people, design.md §3), not "Something went wrong" or a status code. Add a retry when retrying could help.
- **Numbers carry their unit:** "12 ea", "4 pallets", "350 lb", "48 in". In a table the unit goes in the column header once ("Weight (lb)").
- **Confirmations name the thing:** "Delete location A-01-03?" and, on the next line, what can't be undone.
- **Success messages are short and specific:** "Wave W-12 released: 34 tasks". Don't add a message when the screen already shows the change.
- **No exclamation marks, no "please", no blame** ("Invalid input" → "Enter a whole number").

## 3. Layout

- **Every page:** `Page` (max width 1600, padded by the density) → `PageHeader` (one `h1` title, filters, one primary action on the right) → content in `Section`s.
- **One primary action per screen.** It is a contained button in the accent colour. Other actions are outlined or text buttons, or go in a row's menu.
- **Filters sit in the header row,** above the content they filter, in a consistent order: warehouse, then date range, then status and type, then search. A filter change updates the content in place, and the filter state is kept in the URL where a user would share or come back to it.
- **Use `Stack` and `Grid`** for layout, with spacing from the theme (`spacing={2}`), never pixel margins. No fixed heights like `70vh`; let tables grow and the page scroll, with sticky table headers.
- **Responsive:** the web app must work from 1024 px wide (a floor terminal or a laptop) up, and must stay usable on a tablet (768 px): headers wrap, grids stack, tables scroll sideways rather than squash.
- **Detail opens in a dialog** for a record that's read or edited quickly (an order, a location, a worker), and on its own page for a record with its own work (a layout, a wave being planned). Be consistent within a page group.
- **Destructive actions are separated** from the safe ones: at the left of a dialog's actions, or the bottom of a menu, in the error colour.

## 4. Colour, type and theme

- **Tokens only.** Colours come from the theme (`theme.palette.*` or `useAppTheme().tokens`), never hex values in components. Sizes and spacing come from the theme and density, never pixel literals for what density should scale.
- **Every screen works in light and dark mode and at all three densities.** Check them in Storybook's toolbars before a PR.
- **Status tones** have fixed meanings, through `StatusChip` and the status mapping:

  | Tone | Means | Examples |
  |---|---|---|
  | neutral | not started, inactive, cancelled | planned, draft, cancelled, rejected |
  | info | ready or waiting on someone | released, accepted, booked |
  | progress | being worked now | picking, in progress, tasked, checked in |
  | success | finished as intended | done, shipped, received, applied |
  | warning | needs attention, not yet wrong | short, skipped, expiring, nearly full |
  | danger | failed, blocked or wrong | failed, held, overdue, discrepancy |

  One status has one tone on every page. Colour is never the only signal: the chip has the word, and a map or chart has a label or a pattern.
- **Contrast:** text at least 4.5:1 against its background (3:1 for large text and for icons and borders that carry meaning), in every theme and mode. New tokens are checked by test.
- **Type:** one `h1` per page (the page title), `h2`/`h6` for sections in order, `body1` for content, `caption` for secondary facts. Numbers in tables use tabular figures. Scan codes and SKUs may use the theme's mono font.
- **Icons** are MUI icons, with one meaning each across the app (listed on Storybook's Icons page). An icon on its own needs a tooltip and an `aria-label`.

## 5. Components

- **Use `src/ui/` first.** If a page needs a table, dialog, status chip, select, date field, empty state, confirmation or notification, it uses the shared component. MUI primitives (`Button`, `TextField`, `Stack`, `Typography`) are fine directly.
- **Add to `src/ui/` when the same thing is needed on a second page,** not before. A one-off stays in its page file.
- **A `ui/` component must:**
  - have stories for every state it has (default, loading, empty, error, disabled, long text), checked in light and dark mode and at compact and spacious density;
  - pass the a11y check in its stories;
  - have Vitest tests for its behaviour;
  - carry a doc comment saying what it is for and when not to use it;
  - read colours and sizes only from the theme;
  - take data as props where it can, and fetch only when its whole point is lookup (pickers).
- **Props:** name them for what they mean in the domain (`status`, `kind`, `qty`, `uom`), keep them few, and give defaults that follow these standards. Prefer composition (`children`, a `cell` render prop) to a growing list of flags.

## 6. Tables and lists

- Use **`DataTable`**. It gives every state below by default.
- **Columns:** text left-aligned, numbers right-aligned with tabular figures, units in the header, dates as dates in the warehouse zone. The most identifying column (order number, SKU, location) comes first.
- **Every table has a loading state** (skeleton rows on first load), **an empty state** (an `EmptyState` sentence, not "No data found"), and **an error state** (`ErrorAlert` with retry).
- **A row that opens something** opens it on click and on Enter, with a visible hover and focus. Row actions are icon buttons at the end of the row, with a tooltip and an `aria-label`, or a menu when there are more than two.
- **Sorting** on columns where order helps (dates, quantities, status). The default sort is the one the job needs (oldest first for work queues, newest first for history).
- **Big lists** (more than ~200 rows) page on the server or load more; don't render thousands of rows.
- **Reports and long lists offer "Download CSV"** where the route takes `format=csv`, with the same filters as on screen.
- **Live lists** (work queues, a wave's progress, the dock schedule) refresh on their own every 15 to 60 seconds, without losing scroll, selection or an open dialog. Other lists refresh when the user changes something.

## 7. Forms and dialogs

- Use **`FormDialog`** for a form in a dialog, and **`ConfirmDialog`/`useConfirm()`** for a confirmation. **Never** `window.confirm`, `alert` or `prompt`.
- **Every field has a visible label.** A placeholder is an example, not a label. Required fields are marked; optional ones say "(optional)" when most fields are required.
- **Fields hold the right type:** an empty number is `null`, not `0` or `NaN` (`NumberField`). Selects show a "none" choice in words ("Any warehouse", "No template: use the rules"). Dates use `DateField` in the warehouse's time zone.
- **Validation:** check on submit and show each problem under its field. Problems the server finds are shown at the top of the form, from its message. Don't block typing; don't validate on every keystroke unless it helps (a scan code that isn't found).
- **Submitting:** the submit button names the action, shows progress and is disabled while pending, so nothing is sent twice. Enter submits a single-line form; Escape and Cancel close it without saving; the first field gets focus when it opens.
- **Unsaved changes:** closing a dialog with changes asks first, if the form took more than a few seconds to fill.
- **After saving:** close the dialog, show the change in the list (react-query invalidation), and show a toast only if the change isn't visible.
- **Destructive confirmations** name the thing, say what can't be undone, and put the danger button on the right, labelled with the verb. Bulk actions say how many ("Delete 12 locations?").

## 8. Feedback

- **Loading:** a skeleton for a first load; a thin progress bar for a refetch or a background save. A wait over ~10 seconds (a slotting run, a big import) shows progress or a "this takes a minute" note.
- **Errors:** `ErrorAlert` beside what failed: a failed page load at the top of the page, a failed save in the form, a failed row action as a toast with the reason. Never only in the console.
- **Notifications:** `useNotify()` for toasts. Success toasts close on their own after a few seconds; errors stay until dismissed. Offer Undo where the API can undo it.
- **Background work** (rules runs, daily jobs, imports) shows when it last ran and what it did, where it matters to the screen (the ABC report shows when it was computed).

## 9. Permissions

- **Hide what a role can never use:** nav entries, pages and actions that the user's role doesn't grant (`RequirePermission`, `useAuth().can(...)`).
- **Disable, with a reason, what the state forbids right now:** "Release" disabled with the tooltip "Add orders to the wave first". Don't hide it, or the user can't learn it exists.
- **A direct link to a forbidden page** shows "You don't have access to this page" and a way back, not a blank page or a redirect loop.
- **The server decides.** Hiding a button is for clarity; the API still checks, and its refusal is shown like any other error.

## 10. Accessibility

- **Target: WCAG 2.2 AA** in every theme, mode and density.
- **Keyboard:** everything works without a mouse, in a sensible tab order, with a visible focus ring (the theme's). Dialogs trap focus and return it to what opened them.
- **Names:** every control has an accessible name: a label for fields, text or `aria-label` for buttons, including icon buttons. These names are also what Vitest and the E2E suite (Group K) find elements by, so tests break when a label is missing.
- **Structure:** one `h1`, headings in order, landmarks (`header`, `nav`, `main`), and tables with header cells.
- **Targets:** at least 44×44 px on touch screens (48 px on the handheld). Compact density is for desktop use with a mouse.
- **Motion:** honour `prefers-reduced-motion`. No flashing, and no animation needed to understand a change.
- **Charts and maps** have a text or table alternative (section 12).
- **Checked automatically** by the a11y addon on every story and by axe in E2E (Group K, K5). Neither replaces trying a new screen with the keyboard.

## 11. Dates, numbers and units

- **Dates and times are shown in the warehouse's time zone and locale** (`time_zone` and `country_code` settings), through `locale.ts`/`ui/format.ts` or `DateTime`. **Never** `toLocaleString`/`toLocaleDateString` directly, which use the browser's zone (KI-43).
- Formats: date "Dec 23, 2026" (or the locale's short date in tables), time "08:00", date and time together in tables, a relative time ("in 2 h", "3 days ago") only beside the absolute one in a tooltip, or for work queues.
- **Quantities** in the item's unit of measure, with the unit; converted quantities say both ("2 cs (24 ea)").
- **Money** with the currency, only to users with `ViewFinancials`.
- **Percentages** rounded to whole numbers unless a decimal changes a decision.

## 12. Charts and maps

- **Pick the form for the data's job,** and sometimes it's a number, not a chart (a `StatTile`).
- **Use the chart tokens:** series colours in fixed order (never cycled), checked in light and dark mode. Status colours are kept for status, never for "series 3".
- **One y-axis per chart, never two.** Two measures of different scale become two charts.
- **Thin marks, a quiet grid and axes, a legend for two or more series, and direct labels only where they help.** The title says what the chart shows, not a conclusion; a caveat goes on the chart.
- **Every chart has a hover readout and a table view** with the same numbers.
- **Floor maps** use tokens for fills, show a legend, label locations at a readable zoom, and never rely on colour alone (pattern or label for held, full, empty).

## 13. The handheld app

These apply to `client/mobile` (Flutter), in addition to the sections above where they make sense:

- **One task per screen,** with the next step obvious: what to scan, where to go, how many.
- **Scan to confirm:** a step is confirmed by scanning the location, pallet or item, not by tapping "Done". Typing the code is the fallback, in the same field (`scan_field.dart`).
- **Scan fields** keep focus, accept Enter from a hardware scanner, clear after a good scan, and say why a bad scan was refused ("A-01-04 isn't the pick location: go to A-01-03").
- **Feedback you can sense without looking:** a distinct sound or vibration for a good scan and for an error.
- **Big targets** (48 px or more), large type for the key numbers (quantity, location), high contrast. Usable with gloves.
- **Works through a weak signal:** the offline queue keeps work, the screen shows when it's offline and what's waiting to send, and nothing is lost when the connection returns.
- **Short sessions:** badge and PIN login, and leaving a task mid-way returns to it.

## 14. Performance

- **No page fetches the same thing twice:** react-query keys per resource, shared across components.
- **Heavy pieces load when needed** (the 3D view is lazy-loaded; do the same for anything over ~100 KB).
- **Interactions answer within 100 ms** (a click shows its pressed or pending state at once), and pages show their frame and skeletons while loading.
- **Polling only on live screens** (section 6), never faster than every 15 seconds.

## 15. Checklist for a UI change

Before opening a PR that changes a screen:

- [ ] Uses `src/ui/` components for tables, dialogs, chips, selects, dates, empty states, confirmations and notifications.
- [ ] Sentence case; verbs on buttons; humanized enums; units on numbers; empty, error and loading states written.
- [ ] Works in light and dark mode and at compact and spacious density.
- [ ] No hex colours or `toLocaleString` outside `theme/` and `locale.ts`.
- [ ] Everything reachable and usable by keyboard; every control has a name; the a11y check passes.
- [ ] Permissions: hidden when never allowed, disabled with a reason when not now; server refusals shown.
- [ ] Stories added or updated for any `ui/` component changed; Vitest tests pass.
- [ ] Looked at in the browser, not only in tests.
