# UI components

Pages are built from the shared components in `client/frontend/src/ui/`, imported from `./ui`. The rules they carry are in `agent_docs/ui-ux-standards.md`; how the client fits together is design.md §9.

## Use a component, don't rebuild it

| Need | Use | Not |
|---|---|---|
| A list of records | `DataTable` (`label`, `columns`, `rows`, `rowKey`, `empty`; `loading`, `error`, `onRetry`) | `Table` from `@mui/material` |
| A form in a dialog | `FormDialog`: `onSubmit` is async; throw and the dialog shows the error | `Dialog` with its own Save button |
| One record and its actions | `DetailDialog` | `Dialog` |
| "Are you sure?" | `const confirm = useConfirm(); if (await confirm({ title, confirmLabel })) …` | `window.confirm` |
| A message after an action | `const notify = useNotify(); notify('Saved'); notify.error(errorMessage(e))` | a `setNotification` prop |
| A status | `StatusChip status={...} kind="load"` (one tone per status) | a `Chip` with a colour map |
| A choice | `SelectField`, `WarehouseSelect`, `ItemPicker`, `LocationPicker` | `TextField select` + `MenuItem` |
| A number, a day, a moment | `NumberField` (null when empty), `DateField`, `DateTimeField` | `type="number"`, `type="date"` |
| A page's top | `PageHeader` (title, subtitle, filters as children, `actions`) inside `Page` | a hand-styled `Typography` |
| A block of the page | `Section` (title, subtitle, actions) | a `Paper` with a heading |
| Nothing to show / failed / waiting | `EmptyState`, `ErrorAlert`, `Loading` | ad hoc text and spinners |

Pages take no app-level props: use `useNotify()`, `useConfirm()` and `useAuth()`.

## When a plain MUI table is right

An **editable grid** (a field in every cell) or a **printable** (every row must reach the paper; `DataTable` sorts and pages) may build a `Table` by hand. Give it an `aria-label`, add a comment saying which of the two it is, and add the file to `HAND_TABLES` in `ui/hygiene.test.ts`.

## Adding to `ui/`

- A component wraps MUI; it reads colours from the theme (`useAppTheme()`), never literals.
- Export it from `ui/index.ts` and give it a story with each state: default, loading, empty, error, disabled, long text. `ui/hygiene.test.ts` fails without one, and `ui/stories.test.tsx` renders every story in light and dark mode with an axe check.
- Labels are real `<label>`s or `aria-label`s, so tests and E2E specs find things by role and label.
