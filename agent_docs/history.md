# Project History & Evolution

Sources: `git log --all` (20 commits), `gh issue list --state all` and `gh pr list --state all` on `wcherry/open-wms`, collected on 2026-12-11.

## At a glance

- **Single author.** Every commit is by the repo owner. Most commit messages are `WIP`, so the history below is reconstructed from file diffs.
- **No pull requests**, open or closed. All work was committed directly to `main`, and later to `sql-lite_db`.
- **5 GitHub issues, all open, none closed.** They were filed on 2023-12-31 and 2024-01-10, around the time of the project's first commit.
- **Active periods:** Dec 2023 to Feb 2024 (initial build, 19 commits), then a single large commit on 2026-02-17 (SQLite migration). Nothing has been committed since.

## Branches

| Branch | Tip | Notes |
|---|---|---|
| `main` (local) | `1a9f649` 2024-02-26 | 2 commits ahead of `origin/main` (timesheets, mobile timecard). Not pushed. |
| `origin/main` | `052beaa` 2024-02-03 | The last published state |
| `sql-lite_db` (current) | `277ecf5` 2026-02-17 | Moves the DB from MySQL/MariaDB to SQLite and adds the storage module. Not pushed. |
| `refs/stash` | 2023-12-24 | An old stash (jest config) |

Untracked in the working tree: `ERD.md`, `agent-os/` (standards), `.claude/` (agent-os commands), which point to a recent move toward AI-assisted development.

## Timeline

### Phase 1: Fork from a "permissions" template (2023-12-22 → 12-24)
- **`aa341a1` "Initial copy of permissions project".** The repo starts as a copy of an earlier generic Rust project for users, roles and permissions: Actix + Diesel-style `schema.rs`, a React admin with Companies, Roles and Permission modals, and JWT auth. That explains the leftover names: the `permissions_db` container in `start_db`, the README's "create users, roles, and permissions", and `target/permission`.
- **`69143c0`** turns it into a WMS. The Diesel `schema.rs` is removed and replaced with raw SQL. The **exceptions**, **inventory** and **loads** modules arrive, along with the first **rules engine** (`rules/inventory_rules.rs`, best-by date). The UI gains the Exceptions, Inventory and Ship/Receive pages.
- **`488cfae`** removes the permissions-era UI (Roles, Companies, the user/role/company modals).
- `bb6466c`, `819c6d7`, `c8aeaf5`: linting and formatting.

### Phase 2: Core WMS features (2023-12-30 → 2024-01-08)
- **`3f801d4`**: the loads service grows substantially (+324 lines). **Settings** (`settings.rs`, per-warehouse key/values) and shared `dtos.rs` are added. The schema grows by about 140 lines. First Dockerfile. The frontend gets `service.ts` and a Settings page.
- **`58ba17c`**: **workers**. Workers page and details modal, a model for workers, warehouse endpoints for workers.
- **`4ac2c3f`**: **schedules**. A weekly `SchedulePage`, schedule endpoints, date helpers.
- **`bc10e72`**: **warehouses & storage**. Warehouses list/detail/create, the storage details modal, reusable `BasicTable`, `SearchBar`, `TimeFrameDropdown` and `WarehouseDropdown`.

### Phase 3: Mobile app & modular refactor (2024-01-12 → 01-26)
- **`324d692`**: a **Flutter mobile app** is scaffolded (all platforms), with a QR scanner. The web side gets badge QR codes and a user/device register modal.
- **`8c5930c`**: mobile service calls, badge (`user_devices`) schema, `/pin/login`, `PanelBar`.
- **`4b603f8`, `e827fc3`**: **a refactor into the module structure in use today.** Each of `auth`, `exceptions`, `inventory`, `loads` and `warehouses` becomes `mod.rs` + `service.rs` + `domain.rs` + `dto.rs`. `model.rs` shrinks from about 330 lines to shared types only. The README documents the naming conventions.
- **`0d71f4d`**: "Switch to macro version query" (`query!`). New `mobile` backend module (worker info, shifts). The mobile app is restructured into screens (login, landing, settings) with a model and service layer.
- **`735607f`**: "refactor mod/service methods". The **loading rules** (overdue loads) are added, plus mobile clock in/out.

### Phase 4: Companies, maintenance, timesheets (2024-02-03 → 02-26)
- **`052beaa`** (the last pushed commit): **companies** module and page, **maintenance** module (backend only), auto-assigning loads to docks, the receive-pallet flow, the `ReceiveDetailsModal`, a mobile **Quick Scan** screen, `BarCode`, and a collapsible NavBar.
- **`8708f38`**: **timesheets** (the `workers` module: `/workers/timeclocks`, normal/overtime calculation), `TimesheetPage`, and the `bucket`/`bucket_map` helpers in `common.rs`.
- **`1a9f649`**: mobile timecard DTOs and endpoints.

### Phase 5: SQLite migration (2026-02-17, after a 2-year gap)
- **`277ecf5`** on branch `sql-lite_db`, one commit with 67 files changed (+2358/−1276):
  - Moved from `sqlx` MySQL to **SQLite** (`SqlitePool`, `last_insert_rowid`, `IFNULL`, `DATETIME(?, ?)`), added `sql/sqlite/0001_schema.sql` and committed `temp.db`.
  - Rust edition bumped to **2024**, dependencies refreshed, Dockerfile on Rust 1.90.
  - New **`storage` module** (duplicated from warehouses) and `WarehouseStoragePage`.
  - Inventory `ItemDto` and bulk `PATCH /items/` sync.
  - Added `samples/CreateLoad.json`.
  - Also committed `client.tar` (a 12 MB archive of the client).
  - Several MySQL-specific queries weren't converted (see known-issues KI-5 to KI-8). The port is incomplete.

## GitHub issues

All 5 are **open**. None have been closed, so there's no record of finished work in the tracker.

| # | Title | Labels | Opened | State in the code |
|---|---|---|---|---|
| 1 | Refactor NavBar to Follow Standard: support fixed and expanded/collapsed, links styled to the colour scheme, section headers aligned and remembering their state | enhancement, FrontEnd | 2023-12-31 | **Partly done.** `CollapsableListItem` sections were added in `052beaa`/`8708f38`, but there's no fixed/collapsed mode toggle, the collapse state isn't persisted, and the styling is still ad hoc (light-yellow background). |
| 2 | Implement the Schedule By Load Page: schedule of loads and the workers loading/unloading them | – | 2023-12-31 | **Not done.** The NavBar "Schedules → Loads" link points at the worker `SchedulePage`. The backend `build_schedule_for_loads` is a stub that doesn't save anything. |
| 3 | Support SSO | – | 2023-12-31 | **Not started.** Only local password and badge/PIN login exist. |
| 4 | Develop Docker and Deployment Scripts | enhancement, Infrastructure | 2023-12-31 | **Partly done.** There's a multi-stage `Dockerfile`, but no compose file (the README refers to one), the frontend isn't in the image, there's no CI, and `SQLX_OFFLINE` has no committed data. |
| 5 | Add Metadata attributes to save and update: populate `createdBy` and `updatedBy` on save | – | 2024-01-10 | **Mostly done.** Inserts and updates in most services now bind `user.user_id` to `created_by`/`updated_by`. Remaining gaps: `insert_exception` (hard-coded `0`), and `updated_at` is never refreshed on UPDATE (SQLite has no `ON UPDATE CURRENT_TIMESTAMP`, so it needs triggers or explicit setting). |

## Pull requests

None, open or closed. A first step toward a review workflow would be to push `sql-lite_db` and the two unpushed `main` commits and open PRs for them.

## Themes in how the app evolved

1. **From template to domain.** It started as a generic auth/permissions starter and was quickly reshaped into a WMS. The permissions/RBAC heritage was dropped in favour of a single `admin` role.
2. **Breadth before depth.** Each phase added new domains (workers, schedules, mobile, companies, maintenance, timesheets) faster than it finished the earlier ones. As a result many features are scaffolded: schema, endpoint and page exist, but the flow doesn't work end to end.
3. **Architecture converged early and held.** The `mod/service/domain/dto` refactor in Jan 2024 set the structure every later module follows, and the agent-os standards (2026) write it down.
4. **The exception-driven design is the distinctive idea.** Background rules raise exceptions and people resolve them. It appeared in the second commit and every phase extended it.
5. **The DB engine changed late, and the change is unfinished.** The 2026 SQLite move was done in one large commit without tests, which left several queries broken at runtime.
6. **Recent direction: AI-assisted development.** The untracked `agent-os/standards`, `.claude/commands/agent-os` and `ERD.md` suggest the project is being prepared for agent-driven work, and these docs are part of that.
