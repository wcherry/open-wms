# Design

This document covers the design decisions, conventions and patterns used in the codebase: the ones it follows on purpose and the ones it only follows in places. The rules themselves are in `agent-os/standards/`. This document explains how the code applies them today.

## 1. Domain concepts

| Concept | Meaning in Open-WMS |
|---|---|
| **Company / tenant** | Single tenant today. `TokenClaims.tenant_id` is always `"0"`. `companies` holds external partners (carrier/vendor/customer flags), not tenants. |
| **Warehouse** | A physical site. It has docks, storage spaces, workers, shifts and settings. `warehouse_id = 0` means "all/global" in queries and settings. |
| **Dock** | A loading bay. Loads are assigned to docks automatically. |
| **Storage space** | A shelf/bin/location with dimensions, temperature, a `storage_region` and a `scan_code`. |
| **Load** | A truck movement: `RECEIVING`, `SHIPPING` or `TRANSFER`. Statuses are loosely defined: `TRANSIT`/`INCOMING`, `DOCK`, `LOADING`, `UNLOADING`. |
| **Pallet** | A scannable unit on a load. |
| **Lot** | A quantity of one SKU with a best-by date, on a pallet, optionally in a storage space. Status: `INCOMING`, then `RECEIVED`, `OUTGOING` or `EXPIRED`. |
| **Item** | Catalog master data keyed by `sku`, with UOM dimensions, temperature range, safety stock and preferred warehouse/vendor/region. |
| **Worker** | A `user` with HR attributes: default warehouse, default shift (1 = morning 08–16, 2 = swing 16–24, 3 = overnight 00–08) and skills. |
| **Badge / device** | `user_devices` pairs a user with a badge QR code, a 4-digit PIN and a device id for mobile login. |
| **Shift / schedule** | A `shift` is a concrete time window in one warehouse, identified by `shift_id` = `YYYY-MM-DD-N`. `shift_workers` assigns workers to shifts. This is the only schedule model (see §12). |
| **Punch** | One clock-in/clock-out pair in `timeclock`, linked to the shift assignment it was made against. This is the only punch store (see §12). |
| **Exception** | A system-generated alert with level (0 = error, 1 = warning), code, `ref_id` and status (`NEW`, `RESOLVED`). People resolve it with an action and a note. |
| **Maintenance issue** | A facility problem ticket: open, then assigned, then resolved. |

## 2. Backend layering

The layering is handler → service → SQL. There is no repository abstraction and no ORM.

- **Handlers (`mod.rs`)** parse input, run auth and role checks, call one or more service functions, convert errors to `ServiceError` and return JSON. Every handler is annotated with `#[utoipa::path]`, but `swagger.rs` doesn't list all of them.
- **Services (`service.rs`)** are free async functions that take `&SqlitePool`, `&mut SqliteConnection` (inside a transaction) or `&AppState` (when they need settings). Naming, per the README and `agent-os/standards/backend/service-naming.md`:
  - `find_xxx` / `find_all_xxx` read data.
  - `save_xxx` inserts a row and returns the id.
  - `update_xxx` updates a row and returns the number of rows affected. Several implementations return `last_insert_rowid()` here instead.
  - `insert_xxx` is a lower-level insert used inside transactions.
- **Domain (`domain.rs`)** holds `#[derive(FromRow)]` structs that mirror table columns, with `serde(rename_all = "camelCase")`.
- **DTO (`dto.rs`)** holds API shapes. Conversions go through `From`/`Into` impls, for example `LoadDto → Load`, `&Lot → LotDto` and `PalletDto::add_lots`.

### SQL style
- Most queries are runtime strings through `sqlx::query`/`query_as` with `?` binds. One uses the compile-checked `query!` macro: `maintenance::update_mantainance_issue`.
- "Optional filter" idiom: `WHERE (? = 0 OR warehouse_id = ?)` with the same value bound twice. `'ALL'` plays the same role for status filters.
- `IN (...)` lists are built with `format!` from `i64` ids. That is safe for numbers, but it doesn't scale and is inconsistent with the rest of the code.
- Multi-step writes use `pool.begin()` transactions (`save_load`, `save_item`, `sync_items`, `resolve_exception`).

## 3. Error handling

Every API error, including auth failures, role checks and unknown `/api` paths, is a `common::ServiceError`, sent as:

```json
{"status": "fail", "message": "pageSize must be a whole number: x", "code": "BAD_REQUEST"}
```

`status` is `"fail"` for 4xx and `"error"` for 5xx. `message` is for people; `code` is stable, for programs:

| Variant | Status | `code` |
|---|---|---|
| `BadRequest(String)` | 400 | `BAD_REQUEST` |
| `Unauthorized(String)` | 401 | `UNAUTHORIZED` |
| `Forbidden(String)` | 403 | `FORBIDDEN` |
| `NotFound(String)` | 404 | `NOT_FOUND` |
| `Conflict(String)` | 409 | `CONFLICT` |
| `TooManyRequests(String)` | 429 | `TOO_MANY_REQUESTS` |
| `InternalServerError(String)` | 500 | `INTERNAL_ERROR` |

Services return `Result<T, DbError>` where `DbError = sqlx::error::BoxDynError`. Business-rule failures are usually raised as `DbError::from("message")`, which handlers turn into a 400 or 500. `mobile::update_worker_timecard` returns `ServiceError::BadRequest` directly, so rule violations are always 400.

`ServiceError` bodies are built with `serde_json`, so messages that quote request input stay valid JSON. Bad request input is a 400, never a panic: query numbers and dates go through `common::query_i64` / `query_date`, and malformed path segments, query strings and JSON bodies are turned into `ServiceError::BadRequest` by the `PathConfig`, `QueryConfig` and `JsonConfig` error handlers in `configure_app`.

## 4. Authentication & authorization

- **Password login** (`POST /api/login`): Argon2id verify, then an HS256 JWT `{sub: user_id, role, tenant_id: "0", iat, exp}`. `exp` comes from `JWT_EXPIRED_IN` (default 12h). The response sets the `token` cookie (`HttpOnly`, `SameSite=Lax`, `Secure` unless `COOKIE_SECURE=false`, max-age `JWT_MAXAGE`) and also returns the token in the body for the mobile app and API clients. The web client keeps only the user profile, never the token.
- **Badge login** (`POST /api/pin/login`): finds the badge in `user_devices` by `(badge_code, device_id)` and checks the PIN against its Argon2 hash. PINs are hashed at rest; any plain-text PIN is hashed at startup.
- **Login errors:** an unknown user and a wrong password get the same 400 and take about as long (a dummy hash is checked). A missing or malformed stored hash is a failed login, never a crash.
- **Lockout and rate limit** (`src/auth/events.rs`): every login writes `auth_events` (`LOGIN`, `FAILED`, `ACCOUNT_LOCKED`, with `mobile_sign_in` and `device_id`). `max_failed_login_attempts` failures within `failed_login_window_min` lock the user out of both logins for `login_lockout_min` (429). A device with `max_failed_pin_attempts_per_device` failed badge logins in the window gets 429.
- **Token transport:** cookie `token` or `Authorization: Bearer <jwt>` (scheme case-insensitive). A missing, malformed or invalid token is a 401.
- **Roles:** `users.role` is `admin` or `user`; a user with a `workers` row is a worker. `has_admin_role` guards admin endpoints (including `/register` and `/users`). `has_admin_or_worker_role` guards floor work: pallet receive and scan, and reporting a maintenance issue. Both return 403. Every other authenticated user can read everything.
- **CORS:** the app's own origin and those in `ALLOWED_ORIGINS` may call the API from a browser, with credentials; requests from other origins are rejected (400).

## 5. Settings model

`settings(warehouse_id, name, value)` is a key/value store with warehouse-level overrides. `AppState::get_setting_as_{string,i64}_or_default(warehouse_id, key, default)` resolves warehouse first, then global (`0`), then the default. The frontend mirrors this in `helper.ts::getDict`. Settings are cached in memory (`Arc<RwLock<…>>`) and reloaded before each rules run, or at once with `POST /api/settings/reload` (admin). The API doesn't edit them.

## 6. Rules engine (exception-driven operations)

This is the core design idea of the system. Rules **never mutate business data**. They only raise exceptions, and people resolve them.

```
loop every POLLING_INTERVAL_MIN minutes:
  reload settings
  try_join!(inventory_rules, loading_rules, operations_rules)
    → compute candidate ExceptionDto{message, warehouse_id, level, code, ref_id}
    → add_unique_exception(): one INSERT … WHERE NOT EXISTS, skipped if a NEW exception already
      matches (warehouse, level, code, ref_id, active)
```

| Code | Rule | Level |
|---|---|---|
| 1 | Lot best-by date has passed (level 0) or falls within `best_by_date_warning_days` (level 1) | 0/1 |
| 2 | RECEIVING load still `TRANSIT`, or SHIPPING load still `DOCK`, past `expected_delivery` | 0 |
| 3 | Load creation found no free dock (raised by `loads::save_load` after its transaction commits, not by the engine; `created_by` is the user who created the load) | 0 |
| 4–12 | See §14.1 (codes 5–11 come from `rules/operations_rules.rs`; 4 from putaway, 12 from cycle counts) | |

Codes and levels are the `ExceptionCode` and `ExceptionLevel` enums in `exceptions/domain.rs`. Rules raise exceptions with `created_by = 0` (the system). Migration 0005 moved old "no dock" exceptions from code 1 to 3.

Resolution: `GET /exceptions/{id}/actions` returns the actions for the exception's code, and `PUT /exceptions/{id}` takes one, makes its change and sets the exception `RESOLVED` (§14.2). The rules still never change data themselves: a person chooses the action. `operations_rules` also schedules due cycle counts (§14.6), the one thing the engine writes besides exceptions. Every newly raised exception is passed to the notifier (§14.3).

## 7. Load scheduling & dock assignment design

`loads::save_load`:
1. Insert the load, then each pallet, then each lot, in one transaction. A load's pallet count is always `COUNT(pallets WHERE load_id)`.
2. In the same transaction, `compute_dock_for_load` picks the first dock (by id) with no overlapping load. A load occupies its dock for `[expected_delivery, expected_delivery + dock time)`, where dock time is `pallets × pallet_unload_time_min`, capped at `max_load_unload_time_min` (also used when there are no pallets). Two loads overlap when each starts before the other ends, so a load may arrive exactly when the previous one is done.
3. If no dock is free, the load is saved without one and, after the commit, a "no dock available" exception (code 3) is raised.

Dock time uses `pallet_load_time_min`/`max_load_load_time_min` for shipping loads and the unload settings for receiving loads. Only active docks are considered, and a completed or cancelled load no longer holds its dock. Scheduling the work and putaway are in §13.

## 8. API conventions

- Prefix `/api`. JSON bodies and responses use **camelCase**.
- Creation returns `CreateResponseDto { id, message }`.
- Embedding: `GET /warehouses/{id}?embed=address`.
- Paging: `pageNumber` and `pageSize` on `/exceptions` (LIMIT offset,size), with an `x-total_count` header holding the number of exceptions matching the filter. `timeframeId`: 0 all, 1 last 24 hours, 2 current shift, 3 prior shift (from the `shift_N_*_time` settings)..
- Date filters: `startDate`/`endDate` (default: the current ISO week), `startWeek`.
- Resource routes are plural (`agent-os/standards/backend/api-urls.md`): `POST /loads`, `POST /warehouses`, `POST /workers`, `PUT /exceptions/{id}`, `POST /items`. The old singular paths are deprecated aliases: `legacy_routes.rs` rewrites them before routing and adds `Deprecation: true` and `Link: <plural>; rel="successor-version"` to the response. Remove the aliases once no client sends them.
- Every handler has a utoipa annotation and is listed in `swagger.rs`; `tests/cleanup.rs` checks the OpenAPI document against the full route list, so a new route must be added to both.

## 9. Frontend design

The web client is `client/frontend`: React 19, MUI 9, TanStack Query 5, React Router and Vite. The rules every screen follows are in [ui-ux-standards.md](ui-ux-standards.md); this section is how the code is put together.

- **Shell:** `App.tsx` nests `QueryClientProvider` → `AppThemeProvider` → `LocalizationProvider` (the date pickers) → router → `AuthProvider` (the session, its permissions and tenant, from `/api/me`) → `NotificationProvider` → `ConfirmProvider` → the routes, each in `RequireAuth`/`RequirePermission`. `NavBar` is a top bar of sections with the current section's pages as tabs (a drawer on narrow screens). A carrier user gets `CarrierPortal` instead, with no staff navigation.
- **Look:** `src/theme/` builds one MUI theme from the user's theme, colour mode and density (the Appearance menu, kept per browser). Colours come from its tokens (`useAppTheme()`), including the status tones and the chart and map colours; no colour literal appears outside `theme/`.
- **Shared components:** `src/ui/`, exported from `src/ui/index.ts` and shown in Storybook (`yarn storybook`). A page composes them and builds no table, dialog, chip, select or date field of its own:
  - Page structure: `Page` (`components/`), `PageHeader` (title, subtitle, filters, actions), `Section`.
  - Data: `DataTable` (sorting, paging, selection with bulk actions, row actions, loading, error and empty states, CSV link), `KeyValueList`, `StatTile`, `StatusChip` (one tone per status, from `ui/status.ts`), `Quantity`, `DateTime`, `Duration`, `Progress`, `ParetoChart`, `TrendChart`.
  - Feedback: `EmptyState`, `ErrorAlert` (the server's message, with Retry), `Loading`; `useNotify()` for toasts and `useConfirm()` for "are you sure" questions.
  - Dialogs: `FormDialog` for a form (first field focused, Enter submits, a thrown error shown in the dialog) and `DetailDialog` for showing one thing with its actions; `CsvImportDialog`.
  - Inputs: `SelectField`, `NumberField` (null when empty), `DateField` and `DateTimeField` (days and moments in the warehouse's zone), `SearchField`, `ScanField`, `WarehouseSelect`, `ItemPicker`, `LocationPicker`.
  - Printables sit on a `PaperSheet`, which stays light in dark mode; `index.css` prints only the `.print-area`.
- **Data:** pages read with `useQuery` and write with `api()` (`service.ts`) or `useMutation`, then invalidate the queries they changed. `api()` throws an `ApiError` with the server's message, which `ErrorAlert` and `notify.error` show. Types come from `api-types.ts`, generated from the OpenAPI document; `schema.ts` holds the older hand-written ones.
- **Dates and numbers:** `locale.ts` formats in the warehouse's time zone and locale; `zonedTime.ts` does calendar-day maths (`localToday`, `addDays`, `zonedToUtc`). Nothing calls `toLocaleString` or slices `toISOString()` for a day.
- **Guard rails:** `ui/hygiene.test.ts` fails the build on a colour literal outside the theme, a `toLocale*String` call outside `locale.ts`, an MUI `Dialog*` or `Table*` import outside `ui/` (editable grids and printables are listed by name), or a `ui/` component without a story. Every story renders in light and dark mode with an axe check (`ui/stories.test.tsx`).
- **Tests:** Vitest with Testing Library (`npx vitest run`), querying by role and label; Playwright end-to-end tests in `e2e/` against the Docker image.

## 10. Mobile design

- Badge-first login: scan the QR badge with the camera, then enter a 4-digit PIN. The Submit button enables only when `qrCode.length > 12` and `pin.length == 4`.
- The landing screen shows a welcome message, the current or next shift, and a Clock In/Out toggle that calls `PUT /mobile/worker/timecard/{IN|OUT}`.
- The Settings screen sets the server hostname and theme. Quick Scan is a standalone barcode reader with no backend action yet.
- Planned but not built: "Get Next Task" (a TODO in `service.dart`).

## 11. Cross-cutting conventions (from README and agent-os standards)

- Handler parameter order: Path → Query → Body → Headers → AuthenticatedUser → AppState. The code mostly follows this, with exceptions such as `get_all_loads` and `get_storage`.
- Every table has the metadata columns. GitHub issue #5 asks for `created_by`/`updated_by` to be filled on every save. Most inserts do this now. `insert_exception` hard-codes `0`.
- Documentation goes through utoipa annotations on every handler, aggregated in `swagger.rs`.
- Spelling quirks are part of the schema and API (`temperture`, `saftey_stock_reorder_qty`, `prefered_*`, `Mantainance`, `run_perodic_rules`, `wenesday`). Renaming them is a breaking change.

## 12. Decision: one punch model and one schedule model (T6, KI-20)

Decided 2026-12-11. The schema had two models for punches and two for schedules. This section picks one of each. T8 to T10 implement it.

### Decisions

1. **Punches live in `timeclock`.** It is an append-only log with one row per clock-in/clock-out pair; `clock_out` is `NULL` while the worker is clocked in. `shift_workers` stops storing clock times.
2. **Schedules use `shifts` + `shift_workers`.** A shift is one record with one time window, shared by everyone assigned to it. `shift_workers` says who is assigned. The `schedules` table is dropped.
3. **Each punch records its shift assignment** in a nullable `timeclock.shift_worker_id`. New punches always set it (see rule 4). It is `NULL` only for punches created before this change, such as the seeded ones.
4. **Clock-in requires a shift.** A worker can clock in only if they are assigned to a shift whose clock-in window contains the current time. Otherwise the request is refused with "No shift found".

### Why

- **`timeclock` for punches:** it already holds the seeded punches and feeds both the web Timesheets page and the mobile timecard. It also allows several punches per shift (breaks, split shifts). Keeping punches apart from assignments separates what was planned from what happened, so "assigned but not clocked in" is simply an assignment with no punch. The old `NOT NULL` clock columns on `shift_workers` couldn't represent that.
- **`shifts` + `shift_workers` for schedules:** a shift is a real entity that dock windows, load scheduling and "who is on shift" all need. `schedules` repeated each shift's times on every worker's row. The mobile code already uses `shifts` + `shift_workers`, and the web schedule page can keep its JSON shape through a join.
- **Linking punches to assignments:** late and no-show rules, and per-shift reports, become exact lookups instead of guessing the shift from punch times. This matters most around adjacent shifts, such as 16:00 being both the end of shift 1 and the start of shift 2.
- **Requiring a shift:** it keeps every punch tied to planned work and matches the mobile app's current behaviour. Call-ins are handled by adding the worker to a shift first.

Nothing has to be migrated: `shifts`, `shift_workers`, `schedules` and `schedule_pallets` are empty in both the seed data and `temp.db`.

### Target schema (migration `0003`, delivered with T8)

```sql
-- Punches: link each punch to the shift assignment it was made against.
ALTER TABLE timeclock ADD COLUMN shift_worker_id BIGINT REFERENCES shift_workers(id);
CREATE INDEX IF NOT EXISTS timeclock_user_clock_in_indx ON timeclock(user_id, clock_in);

-- Assignments only: clock times now live in timeclock.
ALTER TABLE shift_workers DROP COLUMN clock_in;
ALTER TABLE shift_workers DROP COLUMN clock_out;
CREATE UNIQUE INDEX IF NOT EXISTS shift_workers_shift_worker_uniq ON shift_workers(shift_id, worker_id);

-- One record per shift per warehouse, e.g. ('2026-12-14-1', 08:00-16:00).
CREATE UNIQUE INDEX IF NOT EXISTS shifts_warehouse_shift_uniq ON shifts(warehouse_id, shift_id);

-- Retire the parallel schedule model. schedule_pallets is empty and referenced schedules(id),
-- so recreate it against shift_workers.
DROP TABLE schedule_pallets;
DROP TABLE schedules;
CREATE TABLE schedule_pallets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    shift_worker_id BIGINT NOT NULL,
    pallet_id BIGINT NOT NULL,
    load_id BIGINT NOT NULL,
    storage_id BIGINT NOT NULL,
    dock_id BIGINT NOT NULL,
    -- metadata
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NULL DEFAULT 0,
    updated_by BIGINT NULL DEFAULT 0,
    active BOOL NOT NULL DEFAULT true,
    FOREIGN KEY (shift_worker_id) REFERENCES shift_workers(id),
    FOREIGN KEY (pallet_id) REFERENCES pallets(id),
    FOREIGN KEY (load_id) REFERENCES loads(id),
    FOREIGN KEY (storage_id) REFERENCES storage_space(id),
    FOREIGN KEY (dock_id) REFERENCES docks(id)
);
```

This is a new migration file. `0001` and `0002` are never edited.

### Rules (implemented by T9)

- **Which shift:** the worker's assignment where `now` is between `shift.start_time - max_early_clock_in_min` and `shift.end_time`. If more than one matches, use the earliest start.
- **Clock in:** refused if there is no such assignment ("No shift found") or if the worker already has an open punch (`clock_out IS NULL`). Otherwise insert `timeclock(user_id, clock_in = now, shift_worker_id)`. A late clock-in is accepted, because the worker is still on shift. Flagging lateness beyond `max_late_clock_in_min` is a later rules-engine exception, not a refusal.
- **Clock out:** closes the worker's open punch. Refused if there is no open punch, or if `now` is before `shift.end_time - max_early_clock_out_min` ("Clock-out time is too early").
- **Breaks:** clocking in again during the same shift creates another punch linked to the same assignment.
- **Settings:** the minute values above come from the warehouse's settings, falling back to the global ones (§5). When a shift is created, its default window comes from `shift_N_start_time` / `shift_N_end_time`.

### API impact

- **`GET /api/schedules`:** keeps its JSON shape, so the web Schedule page is unchanged. Each row is one `shift_workers` row joined to its shift: `id` = `shift_workers.id`, `shiftId` = `shifts.shift_id`, `startDate`/`endDate` = the shift's window.
- **`GET /api/mobile/worker`:** keeps its JSON shape. The current or next shift comes from `shift_workers` + `shifts`, and `clockIn`/`clockOut` come from the worker's latest `timeclock` row for that assignment.
- **Timesheets and the mobile timecard** keep reading `timeclock`.
- **`ScheduleLoad.schedule_id`** and `build_schedule_for_loads` refer to a shift assignment (`shift_worker_id`); see T28.

## 13. Core WMS workflows (Phase 1)

Code: `src/loads/status.rs`, `src/receiving/`, `src/picking/`, `src/docks/`, `src/schedules/`, `src/settings.rs`. Schema: `migrations/0006_core_workflows.sql`. Tests: `src/tests/workflows.rs`.

### 13.1 Load lifecycle
- Statuses: `SCHEDULED`, `IN_TRANSIT`, `PICKING`, `AT_DOCK`, `UNLOADING`, `LOADING`, `COMPLETED`, `CANCELLED`.
- Receiving path: SCHEDULED → IN_TRANSIT → AT_DOCK → UNLOADING → COMPLETED. Shipping path: SCHEDULED → PICKING → AT_DOCK → LOADING → COMPLETED.
- A load moves forward only, and may skip steps. Any open load can be cancelled; COMPLETED and CANCELLED are final. `GET /loads/{id}` returns `nextStatuses`, the moves the UI offers.
- `PUT /loads/{id}/status` (admin or worker) sets `actual_delivery` the first time a load reaches AT_DOCK, UNLOADING or LOADING, and `completed_at` on COMPLETED.
- Completion guards: a receiving load needs every lot received (none `INCOMING`); a shipping load needs no pending picks, and completing it marks its lots `SHIPPED` with no storage location, which takes them out of inventory. Cancelling cancels pending picks.
- New loads always start SCHEDULED. A receiving load lists pallets and lots (lots start `INCOMING`); a shipping load lists lines (`load_lines`: SKU and quantity) and gets its pallets from picking. Unknown SKUs, duplicate or in-use pallet codes, and quantities below 1 are refused.
- Overdue rule (exception code 2): a receiving load that hasn't arrived (SCHEDULED or IN_TRANSIT, no `actual_delivery`) past its expected time, or a shipping load not completed or cancelled past its departure time.
- Migration 0006 maps the old free-text statuses (TRANSIT, DOCK); seed 9002 does the same for the demo loads, which 9000 inserts after the migrations run.

### 13.2 Receiving and putaway
- Lot statuses: `INCOMING` → `RECEIVED` → `STORED` → `PICKED` → `SHIPPED` (`loads::lot_status`).
- `GET /pallets/scan/{code}` finds an active pallet and returns `nextStep`: RECEIVE (lots incoming on a receiving load), PUTAWAY (received, not stored) or NONE.
- Receiving a pallet sets only its `INCOMING` lots to `RECEIVED`, sets `actual_delivery` if unset, and moves a SCHEDULED, IN_TRANSIT or AT_DOCK load to UNLOADING. Receiving twice changes nothing.
- A location fits a pallet when it has room (`occupied < capacity`, where occupied counts distinct pallets with lots stored there), its temperature is inside every item's range (only when the item has one; a location without a temperature can't hold temperature-controlled items), and each item's size fits the shelf when both are known.
- Suggestion order: locations in the preferred region first (the item's preferred region, else the region the SKU was last stored in, else the `default_storage_region` setting), then by id.
- If nothing fits, a "no storage available" exception (code 4, `ref_id` = the pallet) is raised and the API returns 404 listing why each location was refused.
- `PUT /pallets/{id}/putaway {storageScanCode}` re-checks the fit for the scanned location (400 with the reason) and sets the lots `STORED` with `storage_id`. The worker may choose a location other than the suggestion.

### 13.3 Shipping and FEFO picking
- `POST /loads/{id}/picks` allocates each line's unallocated quantity from `STORED` or `RECEIVED` lots in the load's warehouse that haven't expired, earliest best-by date first (lots without a date last; stored before received). Available quantity is the lot quantity minus its pending picks, so two loads can't allocate the same stock. It returns the new picks and any shortages, and moves a SCHEDULED load to PICKING.
- `PUT /loads/{id}/picks/{pickId} {palletScanCode}` confirms a pick onto an outbound pallet, created on the load if the code is new (409 if the code belongs to another load). A pick for the whole lot moves the lot onto the pallet; otherwise the lot is split and the picked part becomes a new `PICKED` lot.
- `DELETE /loads/{id}/picks/{pickId}` (admin) cancels a pending pick and releases its stock.
- `PUT /loads/{id}/picks/{pickId}/unpick {toStorageScanCode}` (MANAGE_OPERATIONS, KI-67) puts a picked pick back: its lot comes off the outbound pallet onto a new pallet (`UP-{id}`) in the location, STORED again, its serials IN_STOCK (event UNPICKED), and the pick is CANCELLED, so the order no longer counts it as picked. One UNPICK ledger row (ref PICK). Refused once the load has shipped, while the pick is packed in a carton (take it out first), when the lot no longer holds just the pick, or where it can't go (room, temperature, size; held stock only to quarantine). Works on a cancelled load, whose picked stock otherwise had nowhere to go. Velocity doesn't count a pick that was put back. The web app has it as **Put back** on a load's pick list; the handheld as **Put back picked** (scan the outbound pallet, choose its picked pick, scan the location; a worker without MANAGE_OPERATIONS is told it needs a supervisor).

### 13.4 Docks and the floor map
- Docks: names of 1–12 characters, unique among a warehouse's active docks. Removing a dock is a soft delete (`active = false`) and is refused (409) while it has open loads, so history keeps its dock.
- `storage_space.capacity` (pallets, at least 1) and map positions on storage spaces and docks (`map_x`, `map_y`, `map_width`, `map_height`: all four or none). Storage spaces now need a shelf width, height and depth above 0.
- `warehouse_layouts` holds one floor size per warehouse (`PUT /warehouses/{id}/layout`, admin). `GET /warehouses/{id}/layout` returns the size, the storage spaces with occupancy, and the docks with open-load counts; the web page draws it as SVG.

### 13.5 Load schedule and shift editing
- `build_schedule_for_loads(warehouse, shift code)` takes the shift's open loads, splits each into units (one per pallet; a shipping load without pallets uses one unit per line; at least one), and gives each unit to the worker who is free first, never before the load's expected time. A unit takes `pallet_minutes` (load or unload time by load type). The result replaces the shift's rows in `schedule_pallets`.
- `PUT /schedules/assignments {warehouseId, workerId, date, shiftNumber}` (admin) puts a worker on shift 1–3 that day, creating the shift from the `shift_N_start_time`/`shift_N_end_time` settings if needed (a shift ending at or before its start ends the next day); `shiftNumber: null` is a day off. A worker has at most one shift a day: other assignments that day are deactivated, never deleted, because `timeclock` points at them.
- `POST /schedules/copy {warehouseId, fromDate, toDate}` copies the 7 days from `fromDate` to the 7 days from `toDate`, skipping worker-days that already have a shift.

### 13.6 Settings editor
- `PUT /settings {warehouseId, name, value}` (admin) inserts or updates one row (unique on `(warehouse_id, name)`) and reloads the settings cache at once. `warehouseId` 0 is global; another id overrides the global value for that warehouse.
- Validation: names are lower_snake_case; `*_min`, `*_days` and the listed count settings are whole numbers ≥ 0; `shift_*_time` is HH:MM (24:00 allowed). Values are trimmed.
- `DELETE /settings/{warehouseId}/{name}` removes a warehouse override (global settings can't be deleted).

### 13.7 Maintenance photos
- `PUT /maintenance/{id}/photo` takes the raw image (JPEG, PNG or WebP, up to 5 MB) and replaces any earlier photo; `GET` returns it with its content type. The issue list reports `hasPhoto`.

### 13.8 Exception codes
Codes 1–4 date from Phase 1; the full list, with codes 5–12, is in §14.1.

## 14. Operational intelligence (Phase 2)

Code: `src/rules/operations_rules.rs`, `src/exceptions/actions.rs`, `src/notifications/`, `src/dashboard/`, `src/reports/`, `src/cycle_counts/`, `src/history/`. Schema: `migrations/0007_operational_intelligence.sql`; demo data `migrations/seed/9003_demo_operational.sql`. Tests: `src/tests/operations.rs`.

### 14.1 Exception codes
`ExceptionCode` (`exceptions/domain.rs`) is the one list; `GET /exceptions/codes` returns it with names, descriptions and what `ref_id` points at. Code 0 (or any unknown code) is "other" and can only be resolved manually. Rules use `created_by = 0`.

| Code | Name | Raised when | Level | `ref_id` |
|---|---|---|---|---|
| 1 | `LOT_EXPIRY` | A lot's best-by date is within `best_by_date_warning_days` (warning) or has passed (error) | 1/0 | lot |
| 2 | `LOAD_OVERDUE` | §13.1 | 0 | load |
| 3 | `NO_DOCK_AVAILABLE` | Load creation found no free dock | 0 | load |
| 4 | `NO_STORAGE_AVAILABLE` | No location fits a received pallet (§13.2) | 0 | pallet |
| 5 | `LOW_STOCK` | An item's received + stored quantity in a warehouse (its preferred one, or any holding it) is below `safety_stock_qty`; the message suggests `saftey_stock_reorder_qty` | 1, or 0 at zero | item |
| 6 | `TEMPERATURE_MISMATCH` | A stored lot's location is outside its item's temperature range, or has no temperature | 0 | lot |
| 7 | `MISSED_CLOCK_IN` | A shift started more than `max_late_clock_in_min` ago (within the last day) and the assigned worker has no punch for it | 1 | shift assignment (`shift_workers.id`) |
| 8 | `DOCK_OVER_CAPACITY` | More than one load is at a dock (AT_DOCK, UNLOADING or LOADING) | 0 | dock |
| 9 | `DOCK_IDLE` | A load has waited AT_DOCK longer than `dock_idle_min` since it arrived | 1 | load |
| 10 | `NOT_PUT_AWAY` | A pallet's lots have been RECEIVED for more than `putaway_overdue_min` (by `lots.updated_at`) | 1 | pallet |
| 11 | `EMPTY_LOAD` | An open load due within `empty_load_warning_hours` (or overdue) has no pallets, and for a shipping load no lines | 1 | load |
| 12 | `CYCLE_COUNT_VARIANCE` | A submitted count differs from the recorded quantities | 1 | cycle count |
| 13 | `ORDER_LATE` | §17.1 | 1 | order |
| 14 | `SHORT_PICK` | A picker found less than a pick task asked for (§17.3); actions 140 (count the location today), 141 (allocate the load again), 142 (ship without the missing quantity) | 1 | work task |
| 15 | `WAVE_AT_RISK` | A released wave has picks left near or past its cutoff (§17.6); action 150 (make its remaining tasks priority 1) | 1 | wave |
| 16 | `CROSS_DOCK_STALE` | Stock has waited in a cross-dock lane longer than `cross_dock_stale_hours` (§17.8); manual resolution | 1 | lot |

New settings (migration 0007, global, overridable per warehouse): `putaway_overdue_min` 120, `dock_idle_min` 60, `empty_load_warning_hours` 24, `cycle_count_interval_days` 30. All are whole numbers in the settings editor. Seed 9003 gives seed 9000's old exceptions (all code 9) the codes their messages describe.

### 14.2 Resolve actions
`GET /exceptions/{id}/actions` (`exceptions/actions.rs::compute_resolve_actions`) offers actions only for a NEW exception, and only those that can still be done; "Resolved manually" (action 0) is always last. `PUT /exceptions/{id} {actionId, refId, note}` (admin) checks the action is among those offered now (400 otherwise; 409 if the exception isn't NEW), makes the change, then sets the exception RESOLVED with `resolve_action_id`, `resolve_ref_id` and `resolve_note` (the note, or what was done), adds a row to `exception_resolve_actions`, and answers `{id, message}` with what was done.

| Action | Id | For codes | `refId` | Change |
|---|---|---|---|---|
| Dispose of the lot | 10 | 1 | lot | Lot EXPIRED, off its location (out of inventory) |
| Reschedule 1 hour / 1 day | 20 / 21 | 2 | load | `expected_delivery` moved later |
| Cancel the load | 22 | 2, 11 | load | Load CANCELLED through the lifecycle (pending picks cancelled) |
| Use dock N | 30 | 3 | dock | `loads.dock_id` set; each other active dock is offered with its open-load count |
| Put the pallet away in N | 40 | 4, 10 | location | Up to three fitting locations (§13.2 order); same as a putaway scan |
| Move the lot to N | 60 | 6 | location | Up to three locations that fit the item, most room first |
| Mark the worker absent | 70 | 7 | assignment | `shift_workers.active = false` (the shift stays in history) |
| Start unloading / loading | 90 | 9 | load | AT_DOCK → UNLOADING or LOADING |
| Accept the counted quantities | 120 | 12 | count | §14.6 |
| Schedule a recount | 121 | 12 | count | A new PENDING count of the location, today |

Codes 5 (reorder outside the WMS) and 8 (a person must move a truck) offer only the manual action.

### 14.3 Notifications
- `notification_subscriptions`: a user's subscription to one warehouse (0 = all) at `max_level` 0 (errors) or 1 (errors and warnings), by channel: `IN_APP`, `EMAIL` (target: an address) or `WEBHOOK` (target: an http(s) URL; admins only, because it sends warehouse data to another server). Duplicates are refused (409). Users manage only their own.
- `add_unique_exception` calls `notifications::exception_raised` after each insert. In-app entries are written at once (one per user however many subscriptions match) to `notifications`. Email (lettre, `SMTP_URL`/`SMTP_FROM`) and webhook (reqwest POST, 5 s timeout, no redirects) are sent in background tasks; each attempt is recorded in `notification_deliveries` (SENT or FAILED with the reason), and the subscription list shows the last one. A failure never fails the rule or request.
- Webhook body: `{"event": "exception.raised", "exception": {id, warehouseId, level, levelName, code, codeName, refId, message}}`.
- `POST /notifications/subscriptions/{id}/test` sends a test through an email or webhook subscription and answers 400 with the reason if it fails.
- "Push" on mobile is the in-app feed: the landing screen polls `GET /notifications` every minute. True push (FCM/APNs) needs device tokens and a provider account and is left for later (known-issues KI-45).

### 14.4 Dashboard
`GET /dashboard?warehouseId` (any user; 0 = all) returns open exceptions by level and code; today's inbound and outbound loads (total, completed, cancelled, open, late); docks with a load at them out of all active docks; units and lots in stock, lots near expiry (`best_by_date_warning_days`) and past it, items with an open low-stock exception, pallets awaiting putaway; workers on a shift running now and users clocked in; pending and due cycle counts; the next 8 open loads; and the latest 6 open exceptions (errors first). "Today" is the UTC date (KI-43). The web landing page shows it and refreshes every minute.

### 14.5 Reports and printables
- `GET /reports/inventory-valuation?warehouseId&format` (admin): per warehouse and SKU, the received, stored and picked quantity × `items.unit_cost` (a new column, set through `POST`/`PATCH /items` as `unitCost`). Items without a cost are listed with no value and counted in `itemsWithoutCost`. JSON, or CSV with `format=csv`.
- `GET /reports/timesheets?startDate&endDate` (admin, at most a year): every punch, one CSV row each (date, username, name, clock in, clock out, minutes worked); `format=json` returns the rows.
- `GET /loads/{id}/manifest` (any user): the load, the warehouse's and customer's addresses, every lot on its pallets with weight (unit weight × quantity), and totals. The web prints it as a bill of lading for a shipping load (warehouse = shipper) or a receiving manifest, with signature lines.
- CSV fields are quoted when needed, and a field starting with `=`, `+`, `-` or `@` that isn't a number gets a leading `'` so spreadsheets don't run it as a formula.
- Labels and badges are drawn by the web app from existing endpoints: pallet labels (Code 128 bar codes) for a load, location labels for a warehouse, and worker badges (QR code of the badge code, the same code the mobile login scans). The page prints only the `.print-area`.

### 14.6 Cycle counts
- `cycle_counts` (one location, a day, status PENDING → COUNTED, or CANCELLED) and `cycle_count_lines` (lot, SKU, expected and counted quantity, written when the count is submitted).
- `POST /cycle-counts {warehouseId, storageIds, scheduledFor}` (admin) schedules counts, skipping locations that already have a pending one. The rules engine also schedules a count for every location holding stock that has no pending count and none within `cycle_count_interval_days` (per warehouse; 0 turns it off).
- `GET /cycle-counts/{id}` lists the lots STORED there now while the count is pending (the web hides the expected quantities until it is submitted, a blind count), and the saved lines after.
- `PUT /cycle-counts/{id} {lines: [{lotId, countedQty}], notes}` (admin or worker): a line of a FULL serial-tracked item also takes `serials`, those found, needed when the count is off (§16.8). Every lot must be counted exactly once and nothing else, quantities ≥ 0 (400 otherwise; 409 if not pending). The count becomes COUNTED, and if any line differs a code 12 exception is raised with the submitter as `created_by`.
- Accepting the variance (action 120) sets each differing lot's quantity to the count, but only if the lot is still in that location with the same status and quantity as when counted (a lot that moved since is left alone, and the message says how many were corrected). A count of 0 marks the lot REMOVED and takes it off the location. A recount (121) schedules a new count.

### 14.7 Audit history
- Migration 0007 rebuilds `pallets_history` (the old MySQL-style trigger never worked) and adds `lots_history` and `loads_history`: each row is a full copy of the record with `version_id`, `version_op` (1 insert, 2 update, 3 delete) and `version_at`, written by AFTER INSERT/UPDATE/DELETE triggers. The old row is copied on delete.
- Who: every write to loads, lots and pallets sets `updated_by` (and `updated_at`), so each version names the user; 0 is the system (rules, migrations).
- `GET /history/{pallets|lots|loads}/{id}` returns the versions oldest first with the operation, time, user name, status, warehouse and a one-line summary. The load dialog on the web shows it under History.
- History tables are archived after `history_retention_days` (§24.3).


## 15. Platform and integration (Phase 3)

Phase 3 of `features-suggested.md`. Migration `0008_platform_integration.sql`; demo seed `9004_demo_platform.sql`; backend tests in `src/tests/platform.rs`, web tests in `client/frontend/src/platform.test.tsx`, mobile tests in `client/mobile/test/platform_test.dart`.

### 15.1 Docker and CI
- The `Dockerfile` builds the web app (node stage), the server (cargo-chef), and a slim runtime that runs as a non-root user, keeps the SQLite databases on the `/data` volume (`DATABASE_URL=sqlite:///data/open_wms.db`), and has a `HEALTHCHECK` on `GET /healthcheck` (200 when the database answers).
- `docker-compose.yaml` runs the image with a named volume and reads secrets from `.env` (not committed). `JWT_SECRET` has no default in the image.
- `.github/workflows/ghcr-publish.yml` publishes the image to GitHub Packages (`ghcr.io/<owner>/open-wms`) on every push to `main`, the same way as Neutrino:
  - **Version:** `BASE_VERSION.(run number − BASE_NUMBER)`, e.g. `0.3.42`. Nothing is committed back. Bump `BASE_VERSION` by hand for a new minor and set `BASE_NUMBER` to the last run number of the previous one.
  - **Tags:** `main`, `sha-<commit>`, the version and `latest`. A cleanup job keeps the 5 newest images (`dataaxiom/ghcr-cleanup-action`, which treats an image and its child manifests as one).
  - **Stamping:** the workflow passes `APP_VERSION` and `BUILD_COMMIT` as build args. The Dockerfile's frontend stage writes `client/frontend/version.txt` (`scripts/write-version.mjs`; generated, never committed), and `vite.config.ts` inlines it into the bundle (`src/version.ts`). The image also gets an `org.opencontainers.image.version` label.
  - **In the web app:** the foot of the side menu shows `v0.3.42` with a button that copies `OpenWMS v0.3.42 (<commit>)` for bug reports. A local build has no version and shows its commit; a build with neither shows nothing.
- `.github/workflows/ci.yml` runs `cargo test` (which includes the generated-client check, §15.8) and `cargo clippy -D clippy::correctness`; the web build and vitest; `flutter analyze` and `flutter test`; and builds the image.

### 15.2 Roles and permissions
- `src/auth/rbac.rs`. A user has one role (`users.role`); each role grants permissions; admin has all of them:

| Role | Permissions |
|---|---|
| admin | everything |
| supervisor | MANAGE_OPERATIONS, RESOLVE_EXCEPTIONS, MANAGE_COUNTS, MANAGE_MAINTENANCE, MANAGE_WORKFORCE, VIEW_FINANCIALS, FLOOR_WORK, APPROVE_ADJUSTMENTS, MANAGE_QUALITY |
| receiver, picker | FLOOR_WORK |
| maintenance | MANAGE_MAINTENANCE |
| hr | MANAGE_WORKFORCE |
| user | none; an active worker record adds FLOOR_WORK |

- Each route that was admin-only now checks one permission with `rbac::require` (users → MANAGE_USERS; settings, warehouses, storage, docks, floor map → MANAGE_SETTINGS; loads, item sync, pick cancel, load schedule, ASN, carriers → MANAGE_OPERATIONS; exception resolve → RESOLVE_EXCEPTIONS; cycle-count scheduling → MANAGE_COUNTS; maintenance assign/resolve → MANAGE_MAINTENANCE; workers, badges, shift editing, timesheet export → MANAGE_WORKFORCE; valuation → VIEW_FINANCIALS; API keys and webhooks → MANAGE_INTEGRATIONS). Floor work (receive, put away, pick, count, move loads, gate, next task) uses `rbac::require_floor`: FLOOR_WORK or an active worker record, as before. Reporting a maintenance issue also accepts MANAGE_MAINTENANCE.
- A 403 names the role and what it may not do. `GET /me` returns the user, their effective permissions, the tenant and whether they are a worker; logins return `permissions` and `tenant` too. `GET /roles` lists the roles; `PUT /users/{id}/role` (MANAGE_USERS) changes one, never the caller's own, and applies from that user's next login (the role is in the token).
- The web app hides menu entries and guards routes by permission (§15.10); the server is the authority.

### 15.3 Single sign-on (OpenID Connect)
- `src/sso.rs`. On when `OIDC_ISSUER` is set (with `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET`, `OIDC_REDIRECT_URL`; optional `OIDC_LABEL`, `OIDC_AUTO_CREATE`). For office users; the floor keeps badge + PIN.
- Authorization code flow with PKCE (S256): `GET /sso/login?tenant=` puts a random state, nonce and verifier in a 10-minute, HttpOnly, signed (`JWT_SECRET`) cookie scoped to `/api/sso`, and redirects to the provider's authorization endpoint (from its discovery document). `GET /sso/callback` checks the state against the cookie, exchanges the code (client secret + verifier), and checks the ID token's issuer, audience, expiry and nonce. The ID token comes straight from the token endpoint over TLS, so its signature isn't verified (OpenID Connect Core §3.1.3.7).
- The account: the one linked to the provider subject (`users.sso_subject` = issuer|sub), else the active account with the same verified email (then linked), else, with `OIDC_AUTO_CREATE=true`, a new `user`-role account with an unusable random password. Otherwise the login page shows "No OpenWMS account uses …".
- Success sets the usual login cookie and redirects to `/login?sso=1`, where the web app reads `/api/me`. Failures redirect to `/login?sso_error=…`. `GET /sso/config` tells the login page whether to show the button.

### 15.4 Multi-tenancy: one database per tenant
- `src/tenancy.rs`. `DATABASE_URL` is the `default` tenant; `TENANTS=code=url,...` adds more (codes: lowercase letters, digits, dashes). At startup each tenant's database is opened (created if missing), migrated and its settings loaded; each has its own rules engine. Demo data goes only into the default tenant.
- A middleware on `/api` picks the request's tenant: from the login token's `tenant_id` when there is a valid one, else the `X-Tenant` header (before login, and API keys), else `default`. It puts that tenant's `AppState` in front of the default one, so every handler and query runs against the tenant's database unchanged. An unknown tenant is a 400.
- A token is valid only in the tenant that issued it: `AuthenticatedUser` compares its `tenant_id` with the state's tenant (old tokens with "0" mean `default`). So a header can't move a logged-in user to another tenant, and one tenant's data can't be reached from another.
- The web login page has an optional Organization field; the mobile app has an Organization setting (sent as `X-Tenant` on badge login). SSO takes `?tenant=`.

### 15.5 API keys
- `src/auth/api_keys.rs`, table `api_keys`. For integrations (an ERP). `POST /api-keys {name, role}` (MANAGE_INTEGRATIONS) returns `owms_` + 64 hex characters once; only its SHA-256 is stored, with an 8-character prefix to tell keys apart. A key can't have the admin role and can't create keys.
- A request sends `X-Api-Key` (and `X-Tenant` for another tenant); it acts with the key's role, recorded as the admin who created it. `last_used_at` is updated. `DELETE /api-keys/{id}` revokes.

### 15.6 Integrations: webhooks, ASN import, item sync, carriers
- `src/integrations/mod.rs`. Webhooks (`integration_webhooks`, MANAGE_INTEGRATIONS) subscribe to `load.created`, `load.status_changed`, `load.completed`, `pallet.received`, `gate.checked_in`, `gate.checked_out` (or all). Each event is POSTed as `{event, tenant, occurredAt, data}` with `X-OpenWMS-Event` and `X-OpenWMS-Signature: sha256=<hex HMAC-SHA256 of the body keyed by the webhook's secret>`. The secret (`whsec_…`) is shown once. Delivery is in the background, 5 s timeout, no redirects. Failed deliveries are retried (§17.5); each attempt is in `integration_deliveries`, and `POST …/{id}/test` sends a `test` event and reports the result.
- `POST /loads/asn` imports an advance ship notice `{asnNumber, warehouseId, expectedDelivery, carrierCompanyId?, pallets: [{sscc, lines: [{sku, qty, bestBy?, lot?}]}]}` as a receiving load (SSCCs become pallet scan codes, lots their lot codes) through the same validation as `POST /loads`. The same ASN number for the warehouse again is a 409, so an ERP can resend safely.
- `PATCH /items` (bulk sync by SKU) now updates only the fields sent: a missing or null field keeps its stored value (`COALESCE`), so an ERP sending names and costs doesn't wipe dimensions.
- Carriers are `companies.is_carrier`. `loads.carrier_company_id` is set on create, by ASN, by `PUT /loads/{id}/carrier`, or at the gate; `GET /carriers` lists them; loads and the manifest/BOL show the carrier's name.

### 15.7 Gate check-in
- `src/gate/mod.rs`. A visit is a `container_details` row (now with warehouse, trailer and seal numbers, status `CHECKED_IN`/`CHECKED_OUT`, check-in/out times and audit columns), linked to loads by `container_loads`. Floor work.
- `POST /gate/check-in` takes the plate and driver (required), trailer, seal, driver phone, license and state, a carrier (company or free text), loads by id or by reference number (PO/BOL/ASN, the driver's paperwork), and notes. A plate already on site is a 409. A carrier given at the gate fills in loads that have none. The answer names each load's dock, to send the driver there.
- `GET /gate/visits?warehouseId[&all=true]` lists trucks on site (or the last 7 days); `PUT /gate/visits/{id}/check-out` checks one out. Both events go to webhooks.
- The web page `/gate` is the kiosk form plus the on-site list.

### 15.8 Generated clients and mobile hardening
- `src/codegen.rs` turns the OpenAPI document's schemas into `client/frontend/src/api-types.ts` (interfaces; string enums as unions) and `client/mobile/lib/api_models.dart` (classes with `fromJson`/`toJson`; string enums as constant classes). `cargo run -- --generate-clients` rewrites them; the test `generated_clients_are_current` fails when a DTO changed without regenerating. New web and mobile code uses the generated types; the hand-written `schema.ts`/`model.dart` types are replaced as pages are touched.
- Mobile: the login token is kept in secure storage (`flutter_secure_storage`: Keychain / Android Keystore) and a saved login is restored at launch if `/api/me` accepts it (offline, it is kept). Log out clears it. The device id is the per-install random UUID (T38), sent as `X-Device-Id` on every request.
- Offline: receive and putaway go through `Service.sendOrQueue`. With no network the change is saved in a queue on the device (`shared_preferences`) and sent later, in order, from the landing screen (automatically and with "Sync now"). Each change carries `X-Client-Request-Id`; the server (`src/mobile/work.rs` middleware) saves the first answer per (device, request id) for 7 days and returns it for a resend with `X-Replayed: true`, so a change is applied once even if the first answer was lost. A change the server refuses is dropped from the queue and shown with its reason.
- `GET /mobile/tasks/next?warehouseId[&kinds][&skip]` (floor work) hands out the next task: a pending pick (earliest load first), a pallet to receive at a docked inbound load, a received pallet to put away (oldest first), or a due count. Receivers get receive/putaway first, pickers picks first, others picks first. The mobile "Get next task" screen shows it with Start, Skip and Done.

### 15.9 Time zones and locale
- `time_zone` is an IANA name (migration 0008 maps the old `PST`/`EST`/... values; default `UTC`) and `country_code` a locale such as `en-US`; both are validated when set, globally or per warehouse.
- The server interprets shift times (`shift_N_start_time`/`_end_time`) as wall-clock times in the warehouse's zone, DST included (`common::default_shift_windows`), so the exceptions page's current/prior-shift timeframe follows local shifts. The dashboard's "today" is the warehouse's local day.
- The web app formats every date and time in the global `time_zone` and `country_code` (`locale.ts`), not the browser's zone (KI-43).
- A warehouse's own `time_zone` applies to its records (KI-52): `locale.ts` reads every warehouse's override, and `<DateTime warehouseId>` and `formatDateTime(value, warehouseId)` use it; a time with no warehouse (users, API keys, tenants) shows in the global zone. Times typed for a warehouse (a load's expected time, a wave's cutoff) are read on its clock. The API sends every time as UTC with its `Z` marker. The handheld shows times in the device's zone, which on the floor is the warehouse's.

### 15.10 Web app and database groundwork
- React Query (`@tanstack/react-query`) caches server data (30 s fresh, refetch on focus, no retries on 4xx); the new pages, the nav badge and `/me` use it. Existing pages move over as they are touched.
- Route guards (`auth.tsx`): `RequireAuth` sends a logged-out visitor to `/login?next=…` (back afterwards, same-site paths only); `RequirePermission` shows "Not available" for a page the role lacks. The session (user, permissions, tenant) is in `localStorage`, refreshed from `/me` at each app load; the token stays in its HttpOnly cookie.
- The NavBar collapses to an icon rail (remembered), shows the user's name, role and tenant, and lists only what the role may use. New pages: Gate, Users & roles, Integrations (API keys and webhooks).
- Database portability (groundwork; SQLite stays the only engine): `src/sql.rs` holds the fragments that differ on Postgres (`ago`, `minutes_between`, `hours_between`, `list_agg`, `insert_ignore`, `NOW`, `TODAY`), and new code uses them. The plan for a Postgres port:
  1. Move the remaining inline `julianday`/`datetime('now', …)` (rules, timesheets, dashboard) to `sql.rs`.
  2. Replace `last_insert_rowid()` with `INSERT … RETURNING id` (SQLite 3.35+ supports it too, so this can land first).
  3. Write Postgres migrations (types: `BIGSERIAL`, `TIMESTAMPTZ`, `BOOLEAN`; the history triggers as PL/pgSQL).
  4. Switch `DbPool` to `sqlx::Any` or a cargo feature per engine, with `$n` placeholders on Postgres.
  5. Run the test suite against both engines in CI.

## 16. Inventory control (Group B)

Group B of `features-proposed.md`, built in the order of `roadmaps/group-b-inventory-control.md`. Units of measure (B5) come next, before the outbound work in `roadmaps/group-a-outbound.md` (that roadmap's design section is §17).

### 16.1 Inventory ledger (B1)
- Migration `0009_inventory_ledger.sql`; code `src/inventory/ledger.rs`; tests `src/tests/ledger.rs` and `client/frontend/src/inventory.test.tsx`.
- `inventory_transactions` has one row per change to a lot's quantity, location or status: `txn_type`, warehouse, SKU, lot, `qty`, `qty_delta`, from/to location, from/to status, `reason_code`, `ref_type`/`ref_id` (what caused it), note, time and user. It is append-only: triggers refuse UPDATE and DELETE.
- `qty_delta` is the change in stock **on hand**. A lot is on hand while it is RECEIVED, STORED or PICKED (`ledger::ON_HAND_STATUSES`), not while INCOMING, SHIPPED, EXPIRED or REMOVED. So per lot, `SUM(qty_delta)` equals its quantity while on hand and 0 otherwise. `qty` is how much the row is about: the size of the change, or the lot's quantity for a move.
- Each write path snapshots the lots it changes (`ledger::snapshot`, `snapshot_pallet`, `snapshot_load`), makes the change, snapshots again and calls `ledger::record` in the same transaction. `record` writes one row per lot that changed and works out `qty_delta` from the two snapshots, so the ledger balances by construction:

| Type | Written by | `ref_type` | On hand |
|---|---|---|---|
| RECEIVE | receiving a pallet | PALLET | + the lot |
| PUTAWAY | putting a pallet away | PALLET | 0 (location and status change) |
| MOVE | the "move the lot" exception action (60) | EXCEPTION | 0 |
| PICK | confirming a pick | PICK | 0 for a whole lot; a split writes − on the source lot and + on the picked lot |
| SHIP | completing a shipping load | LOAD | − each lot |
| COUNT | accepting a cycle-count variance (120) | CYCLE_COUNT | the difference; a lot counted at 0 goes REMOVED |
| DISPOSE | disposing of an expired lot (10) | EXCEPTION | − the lot |

- Creating a load writes nothing: its lots are INCOMING, not on hand.
- Opening balances: at startup (`db::run_migrations`, after the demo data), `ledger::backfill` gives every on-hand lot with no ledger rows one RECEIVE row with reason `OPENING_BALANCE`. It is idempotent. This covers stock from before the ledger and demo data, which is loaded after the schema migrations.
- Check: `ledger::mismatches` lists lots whose ledger doesn't add up to their quantity on hand. The rules engine raises exception code 17, `LEDGER_MISMATCH` (level 0, `ref_id` = the lot, manual resolution only) for each one. This only happens when stock is changed outside the application. Codes 13 to 16 are ORDER_LATE, SHORT_PICK, WAVE_AT_RISK and CROSS_DOCK_STALE (§17).
- API (any login):
  - `GET /inventory/transactions?warehouseId&sku&lotId&type&from&to&page&pageSize` returns rows newest first, with location and user names; the `x-total_count` header holds the number matching.
  - `GET /inventory/{sku}/ledger?warehouseId&limit` returns the balance per warehouse by the ledger and by the lots, and the latest rows, each with `balanceAfter` (its warehouse's balance after that row).
- Web: the inventory dialog has a Movements tab (`InventoryMovements.tsx`) with the balances (red when the ledger and the lots disagree) and the movements.

### 16.2 Units of measure (B5)
- Migration `0010_units_of_measure.sql`; code `src/inventory/uom.rs`; tests `src/tests/units.rs`, `client/frontend/src/inventory.test.tsx`, `loadCsv.test.ts`.
- **Quantities are always stored in the item's base unit.** `item_uoms` lists an item's units:
  - `uom_code` (1–16 of A–Z, 0–9, `-`, `_`, upper case) and an optional name;
  - `qty_in_base`: exactly one unit is the base unit (`is_base`, holding 1), and the others hold 2 or more base units;
  - an optional GTIN (8, 12, 13 or 14 digits with a valid GS1 check digit, unique among active units);
  - optional weight and size (the base unit uses the item's own `default_uom_*`);
  - one receiving default and one picking default (the base unit when none is chosen).
  - Units are retired (`active = false`), never deleted.
- **Base units come from `default_uom`.** Every item gets a base unit from its free-text `default_uom` (`ensure_base_units`): Case → CS, Each, Unit or empty → EA, Inner → IN, Box → BX, Pallet → PL, anything else in upper case. This runs at startup (after the demo data) and whenever items are created. The demo items are stocked in cases, so their base unit is CS.
- **Conversion happens at the API edge** (`uom::to_base`). Quantities sent with a `uom` are multiplied by that unit's `qty_in_base`:
  - Where: lots and lines of `POST /loads` (and the web form and CSV import, which gain a unit column), ASN lines (`POST /loads/asn`), and cycle-count lines (`PUT /cycle-counts/{id}`, `uom` per lot).
  - No unit means the base unit, so existing clients behave as before.
  - **GTINs:** a `gtin` gives the item and the unit; a SKU or unit sent with it must agree (400 otherwise). A SKU field holding a GTIN (digits of a GTIN length, not a known SKU) is read as the GTIN, so a scanned case barcode works in any SKU field.
  - Unknown units are a 400 listing the item's units, and so is a GTIN no item has.
- **Display:** `GET /inventory` and `GET /inventory/{sku}/lots` add `qtyDisplay`, the quantity in the largest units ("3 PL + 6 CS"; `uom::display`).
- **Changing units:**
  - `PUT /items/{sku}/uoms` (MANAGE_OPERATIONS) replaces the full set; units left out are retired.
  - The base unit can't change once the item has lots (409), because stock is stored in it.
  - A GTIN used by another item is a 409.
  - `PATCH /items` takes `uoms` per item and merges them: units sent are added or updated, the others are kept. One bad unit refuses the whole sync.
- **Lookups:** `GET /items/{sku}/uoms` lists the units (largest first); `GET /gtin/{code}` resolves a barcode.
- **Web:** the inventory dialog has a Units tab (`ItemUnits.tsx`, editable with MANAGE_OPERATIONS). Quantities show in units on the inventory page and in the lots list. The count dialog has a unit picker per lot (`UnitSelect`), and the create-load form a Unit column (its SKU column takes a GTIN).
- **Not yet:**
  - The mobile app has no quantity entry yet (receive and putaway take whole pallets), so it has no unit picker.
  - Putaway size checks still use the item's base dimensions.
  - A per-location storage unit (`storage_uom`) is left to replenishment (B6).

### 16.3 Adjustments with reason codes (B3)
- Migration `0018_adjustments.sql`; code `src/adjustments/`; tests `src/tests/adjustments.rs`, `client/frontend/src/adjustments.test.tsx`, the adjust test in `client/mobile/test/platform_test.dart`.
- **Reasons** (`adjustment_reasons`): a code, a description, a direction (IN, OUT or BOTH), `requires_approval` and `active`.
  - Seeded: DAMAGED, LOST, FOUND, EXPIRED, QUALITY_REJECT, SAMPLE, CORRECTION, COUNT_VARIANCE.
  - `PUT /adjustment-reasons/{code}` (MANAGE_SETTINGS) adds or updates one. Reasons are retired, never deleted. COUNT_VARIANCE and EXPIRED are used by the system: they can't be retired or change direction.
- **Adjustments** (`adjustments`): the lot, SKU, location, quantity before, the delta (never 0), the quantity after, the unit cost, the reason, a note, the status (PENDING_APPROVAL, POSTED or REJECTED), who asked, who decided and when, a decision note, the source (`ref_type`/`ref_id` for counts and disposals) and an optional photo.
- **Requesting** (`POST /inventory/adjustments`, FLOOR_WORK): `{lotId, qtyDelta, reasonCode, note?, serials?}` (serials: §16.8).
  - The reason must be active and its direction must fit the sign of the delta (400 otherwise).
  - Only RECEIVED and STORED lots can be adjusted (400).
  - It **waits for approval** when the reason requires it, when |delta| is over `adjustment_approval_units` (default 100), or when |delta| × unit cost is over `adjustment_approval_value` (default 1000). The settings are warehouse-overridable numbers. It then raises exception code 18, `ADJUSTMENT_APPROVAL` (entity ADJUSTMENT).
  - Otherwise it **posts at once**.
- **Posting** changes the lot and writes an ADJUST ledger row with the reason code (§16.1), in one transaction.
  - A negative adjustment can't take the lot below its pending-pick allocation (409).
  - The update is conditional on the quantity read, so a concurrent change gives a 409 rather than a wrong total.
  - A lot brought to 0 becomes REMOVED.
- **Deciding** (`PUT /inventory/adjustments/{id}/approve|reject`, APPROVE_ADJUSTMENTS, optional `{note}`):
  - The approver must be a different person from the requester (409).
  - Approval re-checks the stock at that time, then posts; rejection leaves stock unchanged.
  - The row is claimed conditionally, so two approvers can't both decide it. The exception is closed.
  - Exception 18's actions 180 APPROVE_ADJUSTMENT and 181 REJECT_ADJUSTMENT do the same. A role without APPROVE_ADJUSTMENTS gets a 400 there.
- **Counts and disposals are adjustments too:** accepting a count (action 120) records a POSTED adjustment with reason COUNT_VARIANCE for each changed lot, and disposing of an expired lot (action 10) one with reason EXPIRED. Their ledger rows keep their COUNT and DISPOSE types, now with the reason code. Neither needs approval: accepting the exception is the decision.
- **Photo:** `PUT /inventory/adjustments/{id}/photo` (JPEG, PNG or WebP, up to 5 MB; the requester or an approver), `GET` to view it.
- **Report** (`GET /reports/adjustments?warehouseId&startDate&endDate&format=csv`, VIEW_FINANCIALS): posted adjustments grouped by reason, SKU and person, with the count, units in and out, net units and net value.
- **Events:** `inventory.adjusted` for every posted adjustment, counts and disposals included (for ERP stock sync).
- **Permission:** APPROVE_ADJUSTMENTS is given to admin and supervisor.
- **Web:**
  - The inventory dialog's lots have an Adjust button (`AdjustLotDialog`): remove or add, a quantity, a reason that fits, a note.
  - Inventory → Adjustments (`/adjustments`) lists those waiting (Approve and Reject with the permission) and the latest.
  - Settings has a reasons editor; Reports has an Adjustments tab with CSV.
- **Mobile:** Adjust stock (`/adjust`): scan the pallet, choose the lot, remove or add, a quantity and a reason. It is queued when offline.
- **Not yet:** the mobile screen has no photo yet (the web and API take one); see KI-79.

### 16.4 Holds, quarantine and QC (B4)
- Migration `0019_holds_qc.sql`; code `src/quality/`; tests `src/tests/quality.rs`, `client/frontend/src/quality.test.tsx`, the QC test in `client/mobile/test/platform_test.dart`.
- **Holds** (`inventory_holds`) cover stock by scope:
  - `LOT`, `PALLET` or `LOCATION` (by `scope_id`);
  - `SKU` (every lot of the item);
  - `SKU_LOT_CODE` (every lot of the item with that lot code, i.e. `lots.scan_code`; for recalls).
  - SKU scopes can cover one warehouse or all of them (`warehouse_id` 0).
  - Reasons: QC_PENDING, QC_FAILED, DAMAGE, RECALL, CUSTOMER, INVESTIGATION, TEMPERATURE.
  - A hold is ACTIVE until released; the same scope and reason can't be held twice (409).
- **"On hold" is computed, never stored on the lot:** the view `lot_holds_v` joins active holds to the lots they cover, and every check reads it. A lot can be STORED and held at once.
- **Held stock can't:**
  - be allocated: FEFO skips it, and the shortage's reason says how much is on hold;
  - be picked: confirming a pick on it is a 409;
  - be cross-docked: the plan leaves it out;
  - be shipped: completing a shipping load with held stock on it is a 409;
  - be put away or moved anywhere but a `QUARANTINE` location, when the warehouse has one. Stock that isn't held is never suggested a quarantine location.
  - Adjustments (§16.3) and counts still work on held stock.
- **A hold stays with the stock** (KI-80): a LOCATION or PALLET hold covers whatever is there now, including stock that arrives later. Stock that leaves (moved, put away again, split, unnested, picked for a vendor return or put back) gets a LOT hold of its own with the same reason, and a note naming the hold it came from (`quality::service::place_holds` before the change, `keep_holds` after). Releasing the location or pallet doesn't release those: each is released on its own. Any new code that changes a lot's location or pallet must do the same.
- **A held location takes no new stock** (KI-80): putaway and cross-dock don't suggest it, and putaways, moves, put-backs and returns into it are a 400 with the reason (`unfit_reason`). Slotting passes it over, its pick face isn't refilled, and the queue keeps move and refill tasks to it back until it is released. Putaway tasks on their way there get another suggestion. A QUARANTINE location on hold still takes held stock, but is suggested only when no other fits.
- **Placing** (`POST /inventory/holds`, MANAGE_QUALITY) writes a HOLD ledger row per covered lot (quantity 0, the reason code), so the audit trail shows it.
  - Pending picks on newly held stock raise exception 19, `PICK_ON_HELD_STOCK` (entity PICK).
  - Its actions: 190 cancels the pick and allocates the load again from free stock; 191 releases the lot's holds (MANAGE_QUALITY, else 400).
- **Releasing** (`PUT /inventory/holds/{id}/release`, MANAGE_QUALITY, optional `{note}`) writes RELEASE rows. It closes the hold's QC_OVERDUE exception and any PICK_ON_HELD_STOCK exception whose lot is free again.
- **QC rules** (`qc_rules`, MANAGE_QUALITY to edit):
  - Scope: a SKU, a vendor (the item's preferred vendor) or ALL, for one warehouse or all.
  - A sample: a quantity, or a percentage rounded up (at least 1, at most the lot).
  - A checklist of 1–30 items, and `on_fail` HOLD or REJECT.
  - The most specific active rule wins: SKU, then VENDOR, then ALL; a warehouse's own rule before an all-warehouse one.
- **QC on receipt:**
  - Receiving a pallet puts each received lot that a rule covers on a QC_PENDING hold, in the same transaction.
  - The pallet scan then says "QC hold: take it to quarantine", and putaway suggests (and requires) a quarantine location.
  - `GET /qc/pending` is the queue: oldest first, with the sample size, checklist and whether it is overdue.
- **Inspection** (`POST /qc/inspections`, FLOOR_WORK): every checklist item answered once.
  - All passed: the hold is released.
  - Any failed: the hold becomes QC_FAILED (it leaves the queue and stays until someone releases it).
  - Under a REJECT rule, a failure also removes `rejectQty` (default the whole lot) with a QUALITY_REJECT adjustment, which may wait for approval like any other (§16.3).
  - A photo can be added (`PUT /qc/inspections/{id}/photo`, the inspector or MANAGE_QUALITY).
- **Overdue:** a QC_PENDING hold older than `qc_overdue_hours` (default 24) raises exception 20, `QC_OVERDUE` (entity HOLD); inspecting the lot closes it.
- **Temperature mismatch** (code 6) gets action 61, "Place lot on hold (TEMPERATURE)" (MANAGE_QUALITY).
- **Events:** `inventory.hold_placed` and `inventory.hold_released`.
- **Permission:** MANAGE_QUALITY, given to admin and supervisor.
- **Web:**
  - Inventory → Holds & QC (`/quality`), with tabs for holds (place, release), the QC queue (inspect), inspections and QC rules.
  - Lots in the inventory dialog show hold chips and a Hold button; the inventory list has an On hold column.
  - Storage locations can be of type QUARANTINE.
- **Mobile:**
  - QC inspect (`/inspect`): scan the pallet, choose the lot, pass or fail each item, a photo, record.
  - The receive screen shows the hold note and each lot's holds.

### 16.5 Moves and transfers (B2)
- Migration `0020_moves_transfers.sql`; code `src/moves/`, `src/transfers/`; tests `src/tests/moves.rs`, `client/frontend/src/moves.test.tsx`, the move tests in `client/mobile/test/platform_test.dart`.
- **Moves within a warehouse** (`POST /inventory/moves`, floor work), done at once:
  - The source is one of `lotId` (with an optional `qty`), `palletId` (everything on it) or `storageId` (everything in the location). Only STORED lots move.
  - The destination is scanned (`toStorageScanCode`) and checked like putaway: room, temperature and size, in the same warehouse, never a CROSS_DOCK lane, and not where the stock already is. A refusal is a 400 with the reason.
  - Holds (§16.4): held stock goes only to a QUARANTINE location when the warehouse has one (409), and stock that isn't held can't go there (400).
  - A whole lot that is alone on its pallet keeps its pallet. Otherwise it goes onto `toPalletScanCode` (a pallet already in the destination) or a new pallet `MV-{id}`.
  - Part of a lot splits it: the moved part becomes a new lot with the same SKU, lot code and best-by date. Only the free quantity can be split off: pending picks and live move tasks reserve the rest (409 "Only N of lot … is free").
  - Each lot moved writes a MOVE ledger row (from and to location, the note); a split writes the pair of rows.
  - Live PICK tasks on a lot moved whole follow it to its new location.
  - Event `inventory.moved`.
- **Move tasks** (`work_tasks` kind MOVE or REPLENISH, with `to_storage_id`, `qty`, `pallet_id`, `ref_type`, `ref_id`, `note`):
  - `POST /inventory/move-tasks` (MANAGE_OPERATIONS): a lot (all or `qty`) or a whole pallet, an optional destination, a priority 1–5.
  - A lot's task quantity is reserved: allocation and other moves don't take it.
  - `GET /mobile/move-tasks/next?warehouseId` claims the next one (priority, then oldest); 204 when none. Move tasks have their own queue, apart from "Get next task".
  - `PUT /inventory/move-tasks/{id}/confirm {toStorageScanCode, qty?, toPalletScanCode?}`: a task with a destination must be confirmed there ("Take it to …", 400); it runs the move and marks the task DONE. A REPLENISH task (B6) skips the room check and goes onto the pallet already in the face.
  - `PUT /inventory/move-tasks/{id}/cancel` (MANAGE_OPERATIONS); `GET /inventory/move-tasks?warehouseId&status&kind&refType&refId`.
- **Transfers between warehouses** (`transfers`, `transfer_lines`; MANAGE_OPERATIONS to change):
  - `POST /transfers {fromWarehouseId, toWarehouseId, shipDate?, expectedDate?, carrier?, note?, lines:[{sku, qty, uom?}]}` makes a DRAFT; lines are converted to base units (§16.2). Lines carry no lot code.
  - `PUT /transfers/{id}/status`:
    - **PICKING** makes a SHIPPING load `TRANSFER-{id}` in the sending warehouse (`loads.transfer_id`) and allocates it by FEFO; the answer lists shortages. Pick tasks are made as for any load.
    - **IN_TRANSIT** needs every pick made (400) and no held stock (409). The picked lots get status IN_TRANSIT and TRANSFER_OUT rows in the sending warehouse; the shipping load is COMPLETED. A RECEIVING load is made in the other warehouse (status IN_TRANSIT, `transfer_id`); the pallets move to it and their lots become INCOMING there, so the stock counts in neither warehouse while it travels.
    - **CANCELLED** from DRAFT, or from PICKING before anything is picked (409); the shipping load is cancelled and its picks released.
    - RECEIVED can't be set by hand.
  - The receiving load is received like any other: each pallet writes TRANSFER_IN rows (not RECEIVE) and QC rules apply. When no INCOMING lot is left, the transfer becomes RECEIVED.
  - `GET /transfers?warehouseId&status` (to or from the warehouse) and `GET /transfers/{id}`, with lines (asked, allocated, picked) and an `overdue` flag.
  - Exception 21, `TRANSFER_OVERDUE` (entity TRANSFER, in the receiving warehouse): in transit past `expected_date` plus `transfer_overdue_grace_hours` (default 24). Receipt closes it.
  - Events `transfer.shipped` and `transfer.received`.
- **Web:** a Move button on stored lots in the inventory dialog; Inventory → Moves (`/moves`, the task queue, Ask for a move) and Inventory → Transfers (`/transfers`: create, start picking, ship, cancel).
- **Mobile:** Move stock (`/move`: scan the pallet, choose the lot, quantity, scan the destination; queued offline) and Move tasks (`/moveTasks`: claim, scan the destination, Done; queued offline).

### 16.6 Replenishment (B6)
- Migration `0021_replenishment.sql`; code `src/replenishment/`; tests `src/tests/replenishment.rs` (and a unit test of the rounding), `client/frontend/src/replenishment.test.tsx`.
- **Location roles (decision D1, as built):** roles are derived, with no `zone_type` column. A location is a **pick face** when it has an active `pick_faces` row; QUARANTINE and CROSS_DOCK stay space types; every other location is **reserve**.
- **Pick faces** (`pick_faces`, MANAGE_OPERATIONS to edit): one SKU per location (a SKU may have several faces), `min_qty` and `max_qty` in base units (entered in any unit with `uom`), and `replenish_uom` to refill in whole units (e.g. CASE). A quarantine or cross-dock location can't be a face; a second face in one location is a 409. Retiring a face (`DELETE`) cancels its open task.
- A face's **available** quantity is its STORED stock of the SKU less pending picks on it.
- **Min/max:** below min, with no live REPLENISH task for the face, a REPLENISH task (§16.5, `ref_type` PICK_FACE, priority 2) moves stock toward max from the first reserve lot by FEFO that has free stock (STORED, unheld, unexpired, not reserved by picks or tasks).
  - The quantity is what reaches max, rounded down to whole `replenish_uom`, at most the lot's free stock. An empty face takes one whole unit even if that passes max.
  - One task per face; it moves one lot (the next check makes another if the face is still low).
  - Checked by the rules engine for every face, by `POST /replenishment/run {warehouseId}` (MANAGE_OPERATIONS), and after each pick confirmed from a face.
- **Urgent:** a short pick at a face replenishes it at once at priority 1, even above min (up to max); a live task for the face becomes priority 1.
- **No reserve:** a face below min with nothing to refill it raises LOW_STOCK (code 5) for the item, naming the face (Error when the face is empty).
- **Allocation prefers faces:** among the lots allocation may use, face stock comes first, then reserve by FEFO. An order line of at least `pick_from_reserve_threshold` base units (setting, default 0 = off) takes reserve first.
- A done REPLENISH task writes MOVE rows with reason `REPLENISH`, skips the room check and goes onto the pallet already in the face.
- **API:** `GET /pick-faces?warehouseId&sku&storageId&all` (with on hand, available and the live task), `POST /pick-faces`, `PUT /pick-faces/{id}`, `DELETE /pick-faces/{id}`, `POST /replenishment/run`. The tasks are `GET /inventory/move-tasks?kind=REPLENISH`.
- **Web:** Inventory → Replenishment (`/replenishment`): faces with fill bars (min marked), the editor, Retire, Replenish now. REPLENISH tasks are on the Moves page.
- **Mobile:** REPLENISH tasks come through Move tasks (§16.5), most urgent first.

### 16.7 License plates and nested containers (B7)
- Migration `0022_containers.sql`; code `src/containers/`; tests `src/tests/containers.rs` (and an SSCC unit test), `client/frontend/src/containers.test.tsx`, the Build pallet test in `client/mobile/test/platform_test.dart`.
- **`pallets` is the container table** (as built: no separate `containers` table, so every pallet endpoint, the mobile app and the ledger keep working). A container has a `container_type` (PALLET, the default for every existing pallet; CASE; TOTE; CARTON) and an optional `parent_id`. Its LPN is its `scan_code`.
- **Nesting is two levels deep:** cases, totes and cartons go on a PALLET; a pallet can't go in anything, and a container with containers in it can't go in another.
- **"Everything in it":** the view `pallet_tree_v (root_id, pallet_id)` gives a container and the containers in it. Receiving, putaway, the pallet scan, ledger snapshots, QC on receipt, moves of a pallet and PALLET holds (`lot_holds_v`) go through it, so one scan of the pallet's LPN covers its cases.
- **Occupancy** counts outermost containers: `COUNT(DISTINCT COALESCE(parent_id, pallet_id))`. A pallet of cases takes one slot.
- **LPNs:** `POST /containers {warehouseId, containerType, count?, parentLpn?}` (floor work) makes 1–100 empty containers with SSCC-18 LPNs: extension digit 1, the `gs1_company_prefix` setting, the container's id as the serial, the GS1 check digit. (Cartons, §17.4, use extension 0, so the two never clash.)
- **Nest** (`PUT /containers/{id}/nest {parentLpn}`): when both hold stored stock in different locations, the container's lots move to the pallet's location (MOVE rows, ref CONTAINER, no room check); otherwise both must be in the same place (status and location), or one of them empty. An empty pallet takes the load and warehouse of what goes on it.
- **Unnest** (`PUT /containers/{id}/unnest`): it stays where it is and takes a slot of its own. Moving a container out of its pallet (`POST /inventory/moves {palletId}`) unnests it.
- **View** (`GET /containers/{lpn}`): the container, its lots, and the containers in it with theirs; a derived status (EMPTY, the lots' status, or MIXED), location and total quantity.
- **Web:** Inventory → Containers (`/containers`): find an LPN, the tree of containers and lots, New LPNs, Put on, Take off.
- **Mobile:** Build pallet (`/buildPallet`): scan the pallet LPN, then each case, tote or carton; online only.

### 16.8 Serial number tracking (B8)
- Migration `0023_serials.sql`; code `src/serials/`; tests `src/tests/serials.rs`, `client/frontend/src/serials.test.tsx`, the serialized pick test in `client/mobile/test/platform_test.dart`.
- **`items.serial_tracking`:** NONE (default), OUTBOUND (serials captured when picked) or FULL (every unit from receipt). Set with `PUT /items/{sku}/serial-tracking` (MANAGE_OPERATIONS); it applies from then on.
- **`serials`** (one row per unit, unique per SKU): status EXPECTED (registered on a lot not yet received), IN_STOCK, PICKED, SHIPPED, RETURNED and RETURNED_TO_VENDOR (§18), or SCRAPPED (adjusted out of stock, whatever the reason); the lot says where it is; `order_id` and `load_id` once picked. **`serial_events`** keeps each serial's history (REGISTERED, RECEIVED, MOVED, PICKED, UNPICKED, SHIPPED, REMOVED, ADDED, SCRAPPED) with what did it (lot, pallet, pick, load or adjustment).
- **FULL items:**
  - Serials are registered on the lot (`POST /serials {lotId, serials}`, floor work): EXPECTED on an incoming lot, IN_STOCK on stock already on hand; never more than the lot's units; a serial already known is a 409.
  - Receiving a pallet needs one EXPECTED serial per unit of each FULL lot on it (400 "needs N serials"); they become IN_STOCK.
  - Moving part of a lot names the serials moved (`POST /inventory/moves {serials}`), one per unit, in stock in that lot; a whole lot keeps its serials.
  - A pick names one serial per unit, in stock in the lot picked from.
  - **Adjustments** (§16.3; migration `0050_adjustment_serials.sql` keeps the serials on the adjustment):
    - Removing part of a lot names the serials removed (400 otherwise); they become SCRAPPED, with a REMOVED event pointing at the adjustment, which has the reason. Fewer may be named when the lot has units without serials: what stays never has more serials than units. Removing the whole lot takes all its serials unnamed, whatever the item's tracking.
    - Adding units names one serial each: new, adjusted out before, or still in the lot after a count found it short. One in stock elsewhere, picked or shipped is a 409.
    - An adjustment waiting for approval keeps its serials; they are checked when it is asked for and again when it is approved, and change only then.
    - A failed QC inspection that rejects part of a lot takes `rejectSerials`, checked before the inspection is saved.
    - A lot counted at 0, disposed of or scrapped takes its serials with it.
  - **Cycle counts** (migration `0051_count_serials.sql`): a lot whose count is off needs the serials found in it, unless it is empty or what's left has no more serials than units. A line's `serialsOnHand` lets the handheld ask before sending, offline too. Accepting the count takes the serials not found out of stock (SCRAPPED, REMOVED) and brings extra ones in (ADDED), and lists them on its COUNT_VARIANCE adjustment. A serial the system has in another lot is refused (400 when the lot is short, 409 when it is over): set that unit aside. Serials given for a count that matches are ignored: a serial count compares those.
- **OUTBOUND items:** a pick names one serial per unit; each is created then (a serial already known is a 409).
- **Picks** (`PUT /loads/{id}/picks/{pick}`, `PUT /pick-tasks/{id}/confirm`, and a short pick's found units) take `serials`; a batch task's list covers its group. Serials not used by the pick are a 400 ("not part of this pick"), so untracked items take none. Picked serials are PICKED in the picked lot, with the order and load.
- **Ship:** completing a shipping load makes its picked serials SHIPPED.
- **Lookup:** `GET /serials/{sku}/{serial}`: status, lot, location, pallet, or the order and customer (the customer company, else the ship-to name), and the history. `GET /serials?sku&status&lotId&serial` lists up to 500.
- **Serial count** (`POST /serials/count {lotId | storageId, serials}`): compares what was scanned with the IN_STOCK serials there; reports missing and unexpected. It changes nothing.
- `PickTask.serialTracking` tells the handheld to ask for serials.
- **Web:** Inventory → Serials (`/serials`): look up a serial or list an item's, register serials on a lot, set an item's tracking. The load dialog's pick confirm has a Serials field.
- **Mobile:** the pick screen asks for one serial per unit when the item is tracked (a repeat is refused), between the item and the pallet scans.

### 16.9 Kitting and light assembly (B9)
- Migration `0024_kitting.sql`; code `src/kitting/`; tests `src/tests/kitting.rs`, `client/frontend/src/kitting.test.tsx`, the kit build test in `client/mobile/test/platform_test.dart`.
- **Bills of materials** (`kit_boms`, `kit_bom_lines`): a kit SKU's components, base units per kit, 1–50 lines, no repeats, never the kit itself. `PUT /kits/{sku}/bom` (MANAGE_OPERATIONS) saves a new version in effect from now; `GET /kits/{sku}/bom` gives the one in effect. A work order keeps the version it was planned with.
- **Kit work orders** (`kit_work_orders`): BUILD or BREAK, a quantity of kits, an assembly location (not quarantine or cross-dock), an optional due date. PLANNED → PICKING → BUILDING → DONE, or CANCELLED before it is done.
  - `POST /kit-work-orders` (MANAGE_OPERATIONS) plans it. A BREAK names the kit lot (`lotId`), stored in the warehouse with enough kits.
  - **Release** (`PUT /kit-work-orders/{id}/status {status: PICKING}`, MANAGE_OPERATIONS): for each component (or the kit lot, for a break) not already at the assembly location, MOVE tasks (§16.5, ref KIT_WORK_ORDER, priority 2) bring it there from free, unheld, unexpired stored stock, first to expire first. A shortage is a 409 naming what is short, and nothing is created. With everything already there, the order goes straight to BUILDING.
  - When its last move task is done, the order is BUILDING.
  - **Reservation** (KI-86): while a work order is PICKING or BUILDING it reserves what it needs from the unheld stored stock at its assembly location (`kit_reserved_v`: per location and SKU, the orders' needs, oldest first, laid against the lots, first to expire first; a BREAK order's named kit lot is its own). Allocation leaves it out, another work order doesn't count it as there, and a move can't take it away (409). Its own completion uses it.
  - **Complete** (`{status: DONE, assemblyScanCode?}`, floor work; the scan, when given, must be the assembly location): consumes what it needs from stored, unheld stock at the assembly location (FEFO), and makes the new lot there on a new pallet (`KIT-{id}` or `BRK-{id}`), lot code `WO{id}`. A built kit's best-by is its earliest component's; broken components take the kit's. KIT_BUILD or KIT_BREAK ledger rows (ref KIT_WORK_ORDER), for the lots consumed and made.
  - **Cancel** (MANAGE_OPERATIONS) cancels its open move tasks; stock already moved stays at the assembly location.
- `GET /kit-work-orders?warehouseId&status` and `GET /kit-work-orders/{id}` give each order's lines (needed, and at the assembly location now) and its moves (open, done).
- **Web:** Inventory → Kitting (`/kitting`): work orders with progress, Plan, Release, Complete, Cancel, and the bill of materials editor.
- **Mobile:** Kit builds (`/kitBuilds`): the BUILDING orders of the worker's warehouse; choose one, scan the assembly location, Complete. Component moves come through Move tasks.

### 16.10 Costing by lot (B10)
- Migration `0025_costing.sql`; code `src/costing/`, `src/reports/mod.rs`; tests `src/tests/costing.rs`, `client/frontend/src/costing.test.tsx`.
- **Method** per warehouse, setting `costing_method` (warehouse row, else the global one; validated):
  - **STANDARD** (default): the item's `unit_cost`, as before.
  - **FIFO:** each lot's own cost (`lots.unit_cost`, else the item's). Since lots are the receipt layers and picking is FEFO, this is *specific identification*: the cost of the lot actually used (decision D3).
  - **AVERAGE:** a running average per SKU and warehouse (`average_costs`), updated on each receipt: (on hand before × the average + received × its cost) ÷ on hand after. With no average yet, stock already there counts at the item's cost.
- The view **`lot_costs_v`** gives every lot's cost under its warehouse's method (`unit_cost`) and what it cost when it came in (`receipt_cost`). The ledger, valuation and adjustments read it.
- **Where cost comes from:**
  - ASN and load lot lines take an optional `unitCost` (per base unit, 0 or more); otherwise the item's cost applies.
  - Splits (moves, picks, cross-dock) copy the lot's cost.
  - A transfer fixes each lot's cost at the sender's cost when it ships, so it arrives at that cost.
  - A built kit costs the sum of what was consumed ÷ kits; broken components fall back to their item cost (KI-87).
  - Adjustments are valued at the lot's cost.
- **Ledger:** each row has `unit_cost` and `extended_cost` (`qty_delta` × cost, rounded to cents). Receipt rows (RECEIVE, TRANSFER_IN, and the lots KIT_BUILD and KIT_BREAK make) use what the stock cost; every other row uses the lot's cost under the method. Rows from before B10 have no cost.
- **Reports** (VIEW_FINANCIALS):
  - `GET /reports/inventory-valuation?warehouseId&byLot&format` adds the method, and one row per lot with `byLot=true`. Value is the sum of quantity × cost; unit cost is value ÷ quantity. A row with any lot lacking a cost has no value.
  - `GET /reports/cost-of-goods-shipped?warehouseId&startDate&endDate&format`: SHIP rows by SKU, the quantity and its cost (rows without a cost are counted apart).
  - `GET /inventory/transactions?…&format=csv` exports every matching ledger row (up to 100,000) with costs, for the ERP.
- **Web:** Reports → Inventory valuation (By lot, Method column) and Cost of goods shipped (with the ledger CSV). The method is set on the Settings page.

## 17. Outbound (Group A)

The steps and their order are in `roadmaps/group-a-outbound.md`. **Loads stay the shipment:** an order is what a customer wants, a load is what leaves the dock, and orders are planned onto loads.

### 17.1 Customer orders (A1)
- Migration `0011_orders.sql`; code `src/orders/`; tests `src/tests/orders.rs`, `client/frontend/src/orders.test.tsx`.
- **`orders`** holds:
  - the order number (unique per warehouse among active orders), the customer (a company with `is_customer`) and the customer PO;
  - the ship-to address, kept on the order;
  - the requested ship and delivery dates, priority 1–5 (default 3), the ship method (LTL, FTL, PARCEL, PICKUP), the carrier (a company with `is_carrier`) and the service level;
  - the status, a hold reason and notes.
- **`order_lines`** holds the SKU and the ordered quantity (base units; lines may be sent with `uom` or `gtin`, §16.2). An optional lot requirement is either a lot scan code or `min_days_to_expiry`.
- `orders_history` is written by triggers, as for loads, and is shown by `GET /history/orders/{id}`.
- **Quantities are computed, not stored** (`orders::service::LINE_SELECT`), so they can't drift:
  - *planned*: the line's load lines on loads that aren't cancelled. A completed load counts only what it picked, so the rest can be planned again.
  - *allocated*: pending and picked picks.
  - *picked*: picked picks.
  - *shipped*: picked picks on completed loads.
  - Picks and lines on cancelled loads don't count.
- **Status follows the lines** (`refresh_orders`, after allocation, picking, unplanning and load status changes). Each line counts up to its own ordered quantity:
  - NEW: not fully allocated.
  - ALLOCATED: fully allocated.
  - PICKING: some picked.
  - PICKED: all picked.
  - PARTIALLY_SHIPPED: some shipped.
  - SHIPPED: all shipped.
  - ON_HOLD and CANCELLED are set by people and aren't recomputed. PACKED comes with packing (A5).
- **API:**
  - `POST /orders` creates an order. A repeated order number in the warehouse is a 409 naming the existing id, so an ERP can resend safely. API keys work with their role.
  - `PUT /orders/{id}` edits an order while it is NEW or ON_HOLD and not on any load.
  - `PUT /orders/{id}/status {action, reason}`:
    - HOLD: a NEW or ALLOCATED order. Its pending picks are released.
    - RELEASE: back to the status its lines give it.
    - CANCEL: releases pending picks and takes the order off loads that haven't left. Refused while something is picked but not shipped: put the picks back first (unpick, above).
  - `POST /orders/import?warehouseId` takes CSV, one row per line. The order details come from the first row; customers and carriers are matched by name or id. Orders already present are skipped, and the file is all-or-nothing.
  - Lists and the detail view need any login; changes need MANAGE_OPERATIONS.
- **Events:** `order.created`, `order.status_changed` and `order.cancelled`.
- **Exception 13, ORDER_LATE** (a warning): not shipped or cancelled by `requested_ship_date`. The actions are 130 (move the ship date to tomorrow) and 131 (make it priority 1).
- **Web:** `/orders` (`OrdersPage`) lists orders with warehouse, status and search filters, and has New order and Import CSV. The order dialog (`OrderDetailsModal`) shows the lines, loads and history, and offers hold, release and cancel.
- **Demo:** seed `9005_demo_outbound.sql` adds customers Fresh Mart and Corner Grocer and orders SO-1001 to SO-1003.

### 17.2 Planning orders onto loads, and allocation (A2)
- `load_lines.order_line_id` and `picks.order_line_id` link shipments to orders. Load lines without an order (the old way) work as before.
- **`POST /loads/{id}/orders {orderIds, lines}`** plans onto a SCHEDULED or PICKING shipping load in the order's warehouse:
  - `orderIds` plans what isn't yet planned of each order;
  - `lines: [{orderLineId, qty}]` plans part of a line (a partial shipment), refused above what's left;
  - orders that are on hold, cancelled or shipped are refused.
- **`DELETE /loads/{id}/orders/{orderId}`** takes the order off the load and releases its pending picks there. It is refused once anything of the order is picked on that load.
- **`POST /orders/plan {warehouseId, date, groupBy, preview, orderIds}`** groups open orders by carrier, customer or ship method:
  - which orders: those due by `date` with something left to plan, or only `orderIds` when given (whatever their date);
  - with `preview`, it only returns the groups;
  - otherwise it creates one SCHEDULED shipping load per group through the normal load creation, so docks, exceptions and `load.created` apply. The load is named "PLAN date group", gets the group's earliest ship date, and gets the carrier when every order shares one.
  - PARCEL orders always form their own group and go on the day's parcel load (§17.9).
- **Allocation** (`POST /loads/{id}/picks`, unchanged for loads without orders):
  - follows the line's lot requirement: a specific lot scan code, or `min_days_to_expiry` (only lots with at least that many days left);
  - skips lines whose order is on hold or cancelled, reporting them as shortages with a `reason`;
  - writes `picks.order_line_id`;
  - reports shortages with the order;
  - with `?backorder=true`, cuts a short order line's load line to what was allocated (deactivated if none), so the rest of the order line can be planned onto another load.
- **Web:**
  - The orders page has a Load planning tab (preview the groups, then create the loads).
  - The order dialog has "Add to load" (open shipping loads in the warehouse), "New load" and "Take off load".
  - The load dialog's lines show their order.

### 17.3 Pick tasks and picking on the handheld (A3)
- **`work_tasks`** stores floor work as tasks, with a `kind` (decision D1). Only PICK tasks exist so far, one per pick:
  - statuses: OPEN → ASSIGNED → IN_PROGRESS → DONE, or SHORT / CANCELLED;
  - also stored: `assigned_to`, `priority` (from the order, default 3), `from_storage_id`, `lot_id`, `started_at`, `finished_at`, `short_qty`, `short_reason`.
- **Tasks follow their picks.** `tasks::service::sync_pick_tasks` runs in the same transaction as every change to picks. It creates a task for each pending pick without one, and closes a live task when its pick is made (DONE) or cancelled (CANCELLED). The change can be an allocation, a confirm, a cancel, a load cancel, an order hold or cancel, or an unplan.
- **Walk order:** priority, then the load's due time, then the location's region, then `storage_space.pick_sequence` (filled when a layout with aisles is published, §25.9; otherwise empty), then the location name.
- **`GET /mobile/tasks/next`** hands out pick tasks:
  - first one already ASSIGNED or IN_PROGRESS for the caller;
  - otherwise the first OPEN task in walk order, claimed with a conditional update (`WHERE status = 'OPEN'`), so two pickers never get the same task;
  - a skipped (`skip=PICK:id`) ASSIGNED task goes back to the queue;
  - the answer carries `taskId`;
  - receive, putaway and count tasks are still worked out when asked for.
- **`PUT /pick-tasks/{id}/start`** makes the task the caller's and IN_PROGRESS.
- **`PUT /pick-tasks/{id}/confirm {locationScan, itemScan, qty, toScanCode}`** checks the scans, then runs the normal pick confirm (lot split, ledger, order refresh) in the same transaction:
  - the location (or the pallet, for stock not yet put away), case ignored;
  - the item: the SKU, a GTIN of the item (B5), or the task's lot code. A different lot of the same item is refused as a wrong lot;
  - `qty`, when given, must be the full quantity;
  - each refusal is a 400 that says what to scan instead;
  - someone else's task, or a finished one, is a 409.
- **`PUT /pick-tasks/{id}/short {qty, reason, locationScan, toScanCode, recount}`**:
  - picks what was found (if any) onto `toScanCode`, or cancels the pick when nothing was found;
  - marks the task SHORT;
  - allocates the rest from other lots, never the short one, creating new tasks;
  - raises exception 14, SHORT_PICK (ref: the task). Its actions are: count the location today; allocate the load again; ship without the missing quantity (cuts the load line to what is allocated);
  - with `recount`, schedules a count of the location today.
- **Short stock is held.** The missing quantity is not taken off the lot: the ledger changes only through a count. Instead, allocation treats it as unavailable until a count of the lot's location is submitted after the short.
- **`PUT /pick-tasks/{id}/assign {userId}`** (null returns the task to the queue) and **`/priority {priority}`** need MANAGE_OPERATIONS.
- **Reading:** `GET /pick-tasks?warehouseId&loadId&status&assignedTo` returns live tasks first, in walk order. `GET /pick-tasks/pickers` lists the floor users with their task counts. A load's picks carry `taskId`, `taskStatus` and `assignedToName`.
- **Mobile:** "Get next task" opens a pick on the PickScreen. The picker scans the location, then the item or lot, then the pallet or tote to confirm, or taps Short (found quantity, reason, count today). Confirms and shorts go through the offline queue (`sendOrQueue`), and the server's replay check applies each one once.
- **Web:**
  - The orders page has a Pick tasks tab: filter by status and picker, reassign, and change priority.
  - The load dialog's pick list shows each task's status and picker.

### 17.4 Packing (A5)
- **Carton types** (`carton_types`): inner length, width and height, maximum weight and the box's own (tare) weight, in the same units as the items' sizes and weights (centimetres and kilograms in the demo data). `warehouse_id` 0 means every warehouse. `GET /carton-types?warehouseId`; adding, changing and retiring them needs MANAGE_OPERATIONS. Seed 9006 adds Small, Medium and Large.
- **Cartons** (`cartons`, `carton_contents`): a carton holds picked stock of one order and one load:
  - statuses: OPEN → CLOSED → LOADED (when the load ships), or CANCELLED;
  - each content row is one pick's stock (so one order line and one picked lot) and a quantity;
  - the carton's `load_id` is set by the first item packed. Stock of the order on another load needs its own carton.
- **SSCC-18:** every carton gets `scan_code` = extension digit 0, the `gs1_company_prefix` setting (7–10 digits; default `0000000`, so set your own), the carton id as the serial, and a GS1 mod-10 check digit. The label's bar code is `(00)` plus these 18 digits.
- **Unit size:** a base unit's volume and weight come from its base unit of measure (§16.2), else from a larger unit divided by its quantity. Items without them are listed as unmeasured: the suggestion treats them as taking no room, and the weight check is skipped for a carton holding one.
- **Cartonization** (a suggestion only): the smallest carton type that holds everything still to pack. "Holds" means the volume is within `carton_fill_pct` (default 80) percent of the box, and the weight plus tare is within its maximum. When no type holds everything, the largest type is filled greedily (biggest units first), then each carton is shrunk to the smallest type that holds it. A unit too big for every type gets a carton with no type.
- **API:**
  - `GET /packing/find?scan=` finds orders by order number, or by the outbound pallet or tote their stock was picked onto.
  - `GET /packing/{orderId}` returns per line the ordered, picked, packed and to-pack quantities, plus the order's cartons and the suggestion. Packed counts open and closed cartons on loads not yet shipped.
  - `POST /cartons {orderId, cartonTypeId?}` opens a carton (floor work). It is refused for an order on hold or cancelled, or with nothing left to pack.
  - `PUT /cartons/{id}/items {scan, qty}` is pack verification. The scan can be a lot code of the order, a GTIN (which counts its units: a pallet GTIN of 48 adds 48) or a SKU. It must match picked, unpacked stock of the carton's order on the carton's load. Otherwise a 400 says "X is not on order N", "packed already", "ships on another load" or "only N left".
  - `DELETE /cartons/{id}/items/{contentId}` takes a row out; `DELETE /cartons/{id}` empties and cancels an open carton.
  - `PUT /cartons/{id}/close {weight, length?, width?, height?, overrideNote?}`:
    - the size defaults to the carton type's, and is required for a carton with no type;
    - the weight must be within `pack_weight_tolerance_pct` (default 10) of the expected weight (the items plus the tare). Outside it is a 409, unless a MANAGE_OPERATIONS user gives `overrideNote`, which is kept on the carton.
  - `GET /cartons/{id}/label` returns the SSCC, ship-from and ship-to, order and PO, carrier and load, "carton n of m" (among the order's cartons on that load), weight and contents. `GET /cartons?orderId|loadId` lists cartons.
- **PACKED:** a new order status between PICKED and shipped. An order is PACKED when everything ordered is picked and in closed (or loaded) cartons; `qty_packed` is on orders and order lines. Packing is optional: a PICKED order ships as before.
- **Web:** the Packing page (floor work), built for a scanner:
  - Station tab: scan an order, pallet or tote; see the lines and the suggestion; open a carton; scan items in (large type, a tone for good and bad scans); weigh and close; print the label;
  - Carton types tab.

### 17.5 Ship confirmation (A6)
- **When a shipping load moves to COMPLETED:**
  - it is refused (409) while one of its cartons is OPEN;
  - its CLOSED cartons become LOADED;
  - the stock leaves inventory and the orders follow (as before: SHIPPED, or PARTIALLY_SHIPPED for a short or backordered line);
  - after the commit, the `shipment.confirmed` event is sent.
- **The shipment notice** (`shipping.rs`) is the event's `data`, also served at `GET /loads/{id}/shipment-notice` (409 unless the load is a completed shipping load), format version 1:

  ```json
  {
    "schemaVersion": 1, "loadId": 10, "referenceNumber": "DEMO-SHIP-1", "warehouseId": 1,
    "carrierCompanyId": 4, "carrierName": "Demo Freight Lines",
    "trailerNumber": "TR-1", "sealNumber": "S-77", "shippedAt": "2026-12-12T15:04:05Z",
    "orders": [{
      "orderId": 7, "orderNumber": "SO-1001", "customerPo": "PO-9", "status": "PARTIALLY_SHIPPED",
      "lines": [{ "orderLineId": 12, "lineNumber": 1, "sku": "1000-1000-01", "qtyOrdered": 30,
                  "qtyShipped": 20, "qtyShippedTotal": 20,
                  "lots": [{ "lotId": 31, "lotScanCode": "LOT-A", "bestBy": "2026-12-20T00:00:00Z", "qty": 20 }] }],
      "cartons": [{ "sscc": "000000000000000094", "weight": 10.5, "length": 40, "width": 30, "height": 30,
                    "trackingNumber": null, "contents": [{ "sku": "1000-1000-01", "lotId": 31, "qty": 20 }] }]
    }],
    "otherLines": []
  }
  ```

  - Quantities are in base units. `qtyShipped` is on this load; `qtyShippedTotal` covers this and earlier loads.
  - Trailer and seal come from the truck's gate visit (§15.7), if it checked in.
  - `otherLines` is what shipped on load lines without an order.
  - `trackingNumber` is filled by parcel shipping (A9).
  - Fields may be added within version 1; any other change raises `schemaVersion`.
- **Webhook retries** (closes KI-56):
  - every event for every subscribed webhook is a row in `integration_outbox` (PENDING → SENT, or DEAD);
  - the first attempt is made at once;
  - a failure is retried after 30 s, 2 min, 8 min, 32 min, then about 2 h (capped at 6 h), by a loop that runs every 30 s per tenant;
  - after `webhook_max_attempts` (default 6) tries the row is DEAD;
  - the same signed body is sent every time;
  - every attempt is logged in `integration_deliveries` as before.
- **Dead deliveries:** `GET /integrations/outbox?status=DEAD|PENDING|SENT` and `PUT /integrations/outbox/{id}/retry` (a fresh set of attempts; 409 once sent), both MANAGE_INTEGRATIONS. The Integrations page lists failed deliveries with "Send again".

### 17.6 Waves; batch, cluster and zone picking (A4)
- **A wave** (`waves`, `wave_orders`, `src/waves/`) is a group of orders released for picking together, with a strategy: DISCRETE, BATCH, CLUSTER or ZONE. Its status goes PLANNED → RELEASED → PICKING → DONE, or CANCELLED.
- **Choosing orders:** a wave takes orders in the warehouse that are planned onto open loads (§17.2), have something left to pick, aren't on hold, cancelled or shipped, and aren't in another open wave.
  - The rules (`WaveRules`) narrow them: carrier, ship method, ship-by day, priority up to, max orders, max lines, or a list of order ids.
  - The most urgent come first (priority, then requested ship date); max orders and max lines stop the list.
  - `POST /waves/preview` shows the orders, lines, units and estimated picks; `POST /waves` saves a PLANNED wave of them (400 when none match).
- **Templates** (`wave_templates`) save rules with a strategy, a cutoff time (HH:MM on the warehouse's clock, its `time_zone`) and a cluster size. "Ships within N days" becomes a ship-by day when the wave is made. A wave from a template takes its name, strategy, cutoff (that day) and cluster size unless the request gives its own.
- **Release** (`PUT /waves/{id}/release`, MANAGE_OPERATIONS; 409 unless PLANNED):
  - allocates each of the wave's loads for the wave's orders only (other orders on the same load are left alone);
  - the orders' pick tasks join the wave: new ones from the task sync, open ones already there by an update;
  - BATCH: tasks for the same lot (so SKU and location) on the same load share a `group_id` (the lowest task id);
  - returns what couldn't be allocated.
- **While picking**, the task sync (§17.3) keeps waves moving: a wave is PICKING once a task is started or finished, and DONE when none is left to do. Tasks made later for a wave's order (after a short pick re-allocates) join the wave.
- **Cancel** (`PUT /waves/{id}/cancel`; 409 once DONE or CANCELLED) cancels the wave's pending picks, so their stock is free again; what was picked stays picked.
- **Strategies on the floor:**
  - **DISCRETE:** tasks are handed out one at a time, as in §17.3.
  - **BATCH:** "Get next task" claims a whole group. The task shows the group total ("Pick 25 x …, batch for 2 orders"); the confirm takes that total and confirms every task in the group onto the scanned pallet or tote. The orders are sorted apart at packing, which finds them by that pallet or tote (§17.4). A short pick breaks the group: the other tasks stay the picker's, one by one.
  - **CLUSTER:** open tasks aren't handed out one at a time. `POST /pick-tasks/cluster {warehouseId, totes}` (floor work) takes up to the wave's cluster size of orders from the most urgent released CLUSTER wave, one per tote, and gives the picker their tasks, each with `toteScanCode`. A tote already holding an order, or with any stock still in it, is a 409 naming what it holds (KI-75); stock packed in a carton has left the tote, though its lot stays on the tote's record until the load ships. An empty tote goes round again: for another load it gets a new `pallets` record with the same scan code (the latest is the one in use), and one registered in Containers and never used joins the load. "Get next task" then walks the picker through them; a confirm, or a short pick's found quantity, into any other tote is a 400 naming the right one.
  - **ZONE:** `GET /mobile/tasks/next?zone=X` claims only open tasks in storage region X. Each zone's tasks are picked separately and the order comes together at packing.
- **Exception 15, WAVE_AT_RISK** (a warning, `ref_id` = the wave): a released wave with tasks left within `wave_risk_margin_min` (default 60) of its cutoff, or past it. Action 150 makes its remaining tasks priority 1.
- **Reading:** `GET /waves?warehouseId&status` (open first, by cutoff) and `GET /waves/{id}` with its orders (and totes), and task progress by zone and by picker. `GET /pick-tasks?waveId=` lists a wave's tasks.
- **Web:** the Orders page has a Waves tab: plan a wave from a template or rules (preview first), Release and Cancel, progress bars, a detail dialog by zone and picker, and the template editor.
- **Mobile:** the next-task screen has a zone button (kept until the app closes) and "Start cluster", which takes the scanned totes. The pick screen shows a batch total and "Put it in tote X", and asks for that tote.

### 17.7 Freight documents (A7)
- **Item freight description** (`GET`/`PUT /items/{sku}/freight`, saving needs MANAGE_OPERATIONS): NMFC freight class (50 to 500), NMFC number, hazmat flag and hazmat shipping description (required when hazmat). Stored on `items` (`freight_class`, `nmfc_code`, `hazmat`, `hazmat_description`); the web item dialog has a Freight tab.
- **Delivery instructions:** orders have `deliveryInstructions` (up to 512 characters), printed on the bill of lading and packing list.
- **Bill of lading** (`GET /loads/{id}/bol`; 409 for a receiving load), VICS-style straight bill, built from what is picked onto the load:
  - the **master bill** `BOL-<reference>` (or `BOL-<load id>`): shipper (the warehouse), carrier, trailer and seal from the gate visit (§15.7), ship date (completed, else due), and totals;
  - an **underlying bill per stop** `BOL-<reference>-<n>`: orders going to the same ship-to (name, address, city, postal code) are one stop; stock without an order is a last stop to the load's customer address;
  - each stop lists its customer orders (PO, cartons, pieces, weight), its carrier lines (one per freight description: hazmat first, then class and NMFC; the item names, or the hazmat description), its instructions, and handling units: cartons, plus outbound pallets holding stock not in a carton;
  - **weights** are gross: a carton's scale weight (else its expected weight), plus item weight × quantity for unpacked stock; null when anything is unknown. With everything packed, a stop's weight is the sum of its cartons' weights.
  - The simple format stays `GET /loads/{id}/manifest` (§14.5).
- **Packing list** (`GET /orders/{id}/packing-list?loadId`): ship from and to, PO, instructions, the lines (ordered, on this list), each carton (SSCC, weight, tracking) with its contents' lots and best-by dates, and picked stock not in a carton. Without `loadId` it covers every load that isn't cancelled.
- **Web:** Reports → Manifest / BOL has a format choice (simple manifest or VICS bill of lading), and a Packing lists tab prints every order's list on a load. The load dialog has "Print BOL" and "Packing lists".

### 17.8 Cross-docking (A8)
- **Lanes:** a cross-dock lane is a storage location with `space_type` CROSS_DOCK (the storage dialog's type list has it). Normal putaway never suggests one; a lane takes stock only by cross-docking (or an explicit scan).
- **Off by default:** the setting `cross_dock_enabled` (`true` or `false`) turns it on per warehouse.
- **Demand:** when a received pallet is scanned (`GET /pallets/scan/{code}`), its RECEIVED lots are matched to load lines of open shipping loads in the warehouse:
  - for orders that aren't on hold, cancelled or shipped;
  - with quantity not yet allocated (planned less pending and picked);
  - shipping within `cross_dock_window_hours` (default 24): the order's requested ship date, else the load's due time;
  - and allowed for the lot (a line's required lot code and minimum days to expiry are honoured);
  - most urgent first (ship time, then priority).
- **The plan:** if some stock is needed and a lane has room and suits it (checked like putaway: temperature and shelf size, KI-77; the roomiest such lane is chosen, and a scanned lane that doesn't suit the stock is a 400 with the reason), `nextStep` is CROSS_DOCK and `crossDock` gives the lane, the moves (lot, quantity, load line, order), the quantity, the remainder for putaway, and a summary for the handheld ("Cross-dock 10 to XD lane 1 for order SO-1 (load OUT-5, Door 4); put the other 30 away").
- **Confirm** (`PUT /pallets/{id}/cross-dock {storageScanCode?}`, floor work; 400 when nothing is needed now):
  - a lot needed whole is STORED in the lane; when the whole pallet is needed it moves as it is;
  - part of a lot is split onto a new pallet `XD-<pallet code>` in the lane; the rest stays RECEIVED on the pallet for normal putaway;
  - the ledger records it as a PUTAWAY with a cross-dock note;
  - a pick is made for each move straight from the lane lot (FEFO is bypassed), marked `crossDocked`, and its task sends the picker to the lane; the orders are refreshed (ALLOCATED);
  - each move is kept in `cross_docks`.
- **Cancelled picks** (KI-77, `cross_dock::clear_lanes`): cross-docked stock left in its lane without a pick gets a MOVE task (priority 2, ref CROSS_DOCK with the cancelled pick) to put it away, whatever cancelled the pick; the worker chooses where it fits. It is reconciled with every change to picks:
  - One task per lot, for what no pick or other move needs; units reported missing by a short pick are left out until the lane is counted.
  - While it is OPEN it yields: the stock can still be allocated (the task shrinks, or closes) or moved by hand. Once claimed, its stock is taken.
  - Cancelling the task leaves the stock in the lane; another is made only when another pick of that lot is cancelled.
- **Exception 16, CROSS_DOCK_STALE** (a warning, `ref_id` = the lot): stock in a cross-dock lane for longer than `cross_dock_stale_hours` (default 4) since it was cross-docked. Manual resolution.
- **Mobile:** the receive screen shows the summary and asks to scan the lane; with a remainder it then shows the putaway suggestion for the rest.

### 17.9 Parcel shipping (A9)
- **Provider:** EasyPost, behind a `ParcelProvider` trait (`src/parcel/provider.rs`: `validate_address`, `rate`, `buy_label`, `void_label`, `end_of_day_manifest`), so several carriers come from one integration and another aggregator can be added later.
  - On when `PARCEL_API_KEY` is set; without it the parcel endpoints answer 400 "Parcel shipping isn't set up". `PARCEL_API_URL`, `PARCEL_WEBHOOK_SECRET` and `PARCEL_TIMEOUT_SECS` (default 20) are optional. The key and secret go in `.env` only.
  - A provider that fails, can't be reached or doesn't answer in time is a **502** (`code` BAD_GATEWAY). A request it refuses (a 4xx: bad address, weight) is a 400 with its message.
- **Units:** carton weights and sizes are in the items' units; the settings `parcel_weight_unit` (LB, OZ, KG or G; default LB) and `parcel_length_unit` (IN or CM; default IN) convert them to the ounces and inches EasyPost takes.
- **Rating** (`POST /cartons/{id}/rates`, floor work), for a CLOSED carton with a weight and size and no live label:
  1. the order's ship-to address is validated. A correction is returned (`address.suggested`) and the corrected address is rated; an address that can't be verified is reported (`verified` false, with the reason) and rated as it is, for the packer to decide;
  2. the provider's rates come back cheapest first, each marked `meetsDate` (arrives by the end of the order's requested delivery date) and `matchesService`;
  3. the **recommended** rate: when the order names a service level (e.g. `Priority` or `USPS Priority`), only that service; then the cheapest that meets the requested delivery date; when none does, the soonest, with a `note`; with no date, the cheapest.
  The quote is kept as a RATED `parcel_shipments` row (a new quote replaces it).
- **Label** (`POST /cartons/{id}/shipping-label {rateId}`): only at a rate of the latest quote. The label (PDF) is downloaded and stored in the row, like maintenance photos, and served at `GET /cartons/{id}/shipping-label`. The carton gets the tracking number, so the ship confirmation (§17.5) carries it, with the new `parcelCarrier` and `parcelService` per carton.
- **Void** (`DELETE /cartons/{id}/shipping-label`): asks the provider to refund the postage, marks the row VOIDED and clears the carton's tracking number. Refused (409) once the label is manifested or delivered.
- **End of day** (`POST /parcel/manifest {warehouseId, carrier}`): every LABELED parcel of that carrier in the warehouse goes on one manifest (an EasyPost scan form, returned as `manifestUrl` for the driver) and becomes MANIFESTED.
- **Tracking** (`POST /parcel/tracking-webhook`, no login): EasyPost's tracker updates, signed with `PARCEL_WEBHOOK_SECRET` (`X-Hmac-Signature: hmac-sha256-hex=<HMAC-SHA256 of the body>`, checked in constant time; anything else is a 401). The latest status is kept; `delivered` makes the parcel DELIVERED and sends the **`parcel.delivered`** event (carton, SSCC, order, carrier, tracking number, time). Unknown tracking numbers are accepted and ignored.
- **Statuses:** RATED → LABELED → MANIFESTED → DELIVERED, or LABELED → VOIDED. One live label per carton (a unique index).
- **Parcel loads (D4):** planning (`POST /orders/plan`) puts every PARCEL order, whatever the grouping, on the warehouse's parcel load for the day, `PARCEL <date>`: the open one (scheduled or picking) if there is one, else a new one due at 23:00. Picking, docks, the gate and load completion work as for any load; the carrier is chosen per carton when it is labeled.
- **Web:** at the packing station a closed carton shows "Rate & label": the address check, the rates (best and late marked), "Buy label" (the label opens to print), then "Print shipping label" and "Void label". The Packing page's **Parcels** tab lists the labels with their tracking status and closes out each carrier's labeled parcels.

## 18. Returns (Group C)

Roadmap [roadmaps/group-c-returns.md](roadmaps/group-c-returns.md). Built: C1–C4 in one PR (decision D6). Code: `src/returns/` (`rma.rs` §18.1, `disposition.rs` §18.2, `vendor.rs` §18.3, `recalls.rs` §18.4, routes in `mod.rs`); migrations 0037–0040; demo data `migrations/seed/9012_demo_returns.sql`. Web: `client/frontend/src/Returns.tsx`, `VendorReturns.tsx`, `Recalls.tsx`; handheld: `return_receive_screen.dart`, `return_disposition_screen.dart`.

**Principles.** A return is stock coming back, so it goes through the same ledger, holds and costing as everything else: a RETURN row (a receipt for costing, `costing::RECEIPTS`), at the cost of the lot it shipped from when that is known. Every returned unit waits on a RETURN_PENDING hold until someone decides what happens to it. Credits are the ERP's (D5): the WMS sends events.

### 18.1 RMAs and returns receiving (C1)
- **RMA** (`rmas`, `rma_lines`; number RMA-%05d): against an order's shipped lines (`GET /orders/{id}/returnable` gives what shipped, by lot, less what other RMAs authorized; an RMA can't exceed it) or free SKU lines. Types CUSTOMER and RECALL (made by a recall, §18.4); one made at the dock without an RMA (D2) is flagged `unauthorized`. Statuses OPEN → PARTIALLY_RECEIVED → RECEIVED → CLOSED, or CANCELLED (nothing received) and EXPIRED (nothing received within `rma_valid_days`, 30, by the rules loop). `returns_auto_close` closes an RMA when everything authorized is received and decided. Reasons are a table (`return_reasons`, editable at `PUT /return-reasons/{code}`).
- **Receiving** (D1): `POST /rmas/{id}/receipts` (floor work) takes each line's count, condition (SEALED, OPENED, DAMAGED), lot code and serials, and optionally a RETURNS or QUARANTINE location. Each line becomes a new lot on a returns pallet, linked to its `rma_receipts` row and to the lot it shipped from (`original_lot_id`; unknown when the lot code doesn't match one that shipped), with a RETURN ledger row and a RETURN_PENDING LOT hold. More than authorized is refused unless `returns_allow_over_receipt`. Serials go from SHIPPED to RETURNED. A bulk return can be attached to a receiving load (`PUT /rmas/{id}/load`); receiving it counts against the RMA.
- **Without an RMA** (D2): `POST /returns/arrivals` records the parcel. REFUSE raises exception **22 UNAUTHORIZED_RETURN** (ref RETURN_ARRIVAL) for a supervisor; CREATE_RMA (ManageReturns) makes an RMA there and receives it at once. Action **220** authorizes it from the exception.
- **Photos:** `PUT /returns/photos/{kind}/{id}` (receipt, arrival, disposition), as for QC.
- **Events:** `return.authorized`, `return.received`.

### 18.2 Inspection and disposition (C2)
- **The queue:** `GET /returns/pending?warehouseId&lotId&pallet` lists returned lots still on RETURN_PENDING, with the return QC checklist (QC rules now have a `context`, RECEIPT or RETURN; the demo has one for every SKU of Fresno), graded SKUs, and `overdue` after `return_disposition_overdue_hours` (48).
- **Deciding** (`POST /returns/dispositions`, floor work): the checklist must be answered; the lot can be split into parts (`moves::split_lot` plus a MOVE row), each with a disposition:
  - **RESTOCK:** the hold is released and serials go IN_STOCK; with a `gradedSku` (an item whose `graded_from_sku` is this one, D3), the units are re-SKU'd by two RETURN_REGRADE rows at the lot's cost. Putaway suggestions come back. Never for recalled stock.
  - **QUARANTINE:** the hold becomes DAMAGE or INVESTIGATION.
  - **REFURBISH:** a REFURBISH hold and a MOVE task to a REFURBISH location; `PUT /returns/refurbish/{lotId}/complete` restocks it later (a follow-up disposition row).
  - **RETURN_TO_VENDOR:** an RTV_PENDING hold with the vendor (the item's preferred vendor, else the lot's), ready for §18.3.
  - **DISPOSE:** a DAMAGE hold and a RETURN_SCRAP adjustment request (approval rules apply); posting it removes the stock, scraps its serials, and releases the holds.
- **Exceptions:** **23 RETURN_NOT_DISPOSITIONED** (LOT) after the overdue hours, with action **230** restock as is (ManageReturns); **24 RTV_PENDING_STALE** (LOT) when stock waits on RTV_PENDING more than `rtv_pending_days` (14), with action **240** start a vendor return.
- **Report:** `GET /reports/returns?from&to&groupBy=reason|customer|sku|disposition` (ViewFinancials; CSV). The cost-of-goods report shows units and cost returned.
- **Event:** `return.dispositioned`.

### 18.3 Return to vendor (C3)
- **Candidates:** `GET /vendor-returns/candidates?warehouseId&vendorId`: held lots (RTV_PENDING, QC_FAILED, RECALL, DAMAGE) with their vendor and value.
- **A vendor return** (`vendor_returns`, `vendor_return_lines`; RTV-%05d; ManageReturns to create): DRAFT → PICKING → SHIPPED → CLOSED, or CANCELLED. A lot can be on one open RTV; a lot that isn't held needs a note.
  - **PICKING** (floor work) makes a SHIPPING load (reference the RTV number, `loads.vendor_return_id`) with a line and a pick per lot. Held stock may be picked only for its own RTV load (`vendor::refuse_held_on`); ordinary allocation never takes it, and the RTV load can't be allocated.
  - **SHIPPED** (floor work) writes RTV ledger rows, releases the lots' holds, sets serials RETURNED_TO_VENDOR, completes the load (appointments and yard hooks as usual) and resolves exception 24. Completing an RTV load directly is refused.
  - **CLOSED** records the vendor's credit (ManageReturns). Cancelling is refused once a pick is made.
- **Packing list:** `GET /vendor-returns/{id}/packing-list` (addresses as on the manifest). **Report:** `GET /reports/vendor-returns` (ViewFinancials): value sent, credited and outstanding by vendor.
- **Event:** `vendor_return.shipped`.

### 18.4 Recalls (C4)
- **A recall** (`recalls`, `recall_scopes`, `recall_customers`; RCL-%05d; ManageQuality): a SKU, one warehouse or all, source, severity, what the stock becomes (QUARANTINE, RETURN_TO_VENDOR or DISPOSE), and scopes: LOT_CODES, BEST_BY or RECEIVED date ranges, SERIALS. DRAFT → ACTIVE or RECOVERING → CLOSED. A draft can be edited; `POST /recalls/preview` shows what it would cover (run in a rolled-back transaction).
- **The trace** (`GET /recalls/{id}/trace`, CSV): every matching lot (direct, and kits built from them through KIT_BUILD rows) on hand, in transit (a transfer's load), in kits, shipped (to which customer, order and load, with serials) and handled (returned, sent to vendor, disposed), with counts.
- **Activation** (PUT status ACTIVE): in one transaction, holds with `recall_id`: SKU_LOT_CODE per lot code, the new **SKU_DATE_RANGE** scope (D4) per date range (`date_field` BEST_BY or RECEIVED), LOT holds for named serials and kits; `recall_customers` rows from the shipped picks; with `recall_auto_rma`, a RECALL RMA per customer. The status is RECOVERING when stock is with customers, else ACTIVE. Exception **33 RECALL_ACTIVATED** (Error, ref RECALL) per warehouse it reaches, so every subscriber hears; event `recall.activated`. Holds are computed (`lot_holds_v`), so a lot that arrives later is held too.
- **Recovery:** a receipt on a RECALL RMA adds to the customer line's `qty_recovered` (RECOVERED when complete); the checklist (`PUT /recalls/{id}/customers/{lineId}`) marks customers notified or written off. Moving recalled stock anywhere but quarantine raises **25 RECALL_STOCK_MOVED** (LOT). The handheld's move screen says "Recalled: take it to quarantine only".
- **Closing:** refused (409) while units are on hand that are neither on an open RTV nor on a pending RETURN_SCRAP; open customer lines need `force` and a note. The holds stay (closing doesn't release recalled stock); exception 33 resolves; event `recall.closed`.

### 18.5 Where it shows
- **Web:** Orders → **Returns** (`/returns`: RMAs with progress and the detail with label, receipts and load; Create RMA; the disposition queue; returns without an RMA); an order's dialog has **Create return** and its returns. Inventory → **Recalls** (`/recalls`: drafts with preview, activation, the trace tabs, the customer checklist, close) and **Vendor returns** (`/vendor-returns`). Holds & QC: the QC rule's **Checks** (receipts or customer returns). Inventory → Stock shows a banner while a recall is in force. Reports → cost of goods shows what came back.
- **Handheld:** Receive a return (`/returnReceive`: scan the RMA label or order number, count each line with its condition, optional returns location; **No RMA** records a refused parcel), Decide a return (`/returnDisposition`: scan the pallet, answer the checklist, split into parts). Receipts and dispositions are queued offline and replayed once.
- **Permissions:** new **MANAGE_RETURNS** (supervisor): authorize RMAs, dock RMAs, close and cancel, create and close vendor returns. Receiving, deciding, picking and shipping an RTV are floor work. Recalls need MANAGE_QUALITY; the reports VIEW_FINANCIALS.

**As built, differently from the roadmap:** migrations are 0037–0040 (the roadmap guessed 0036+); the recall notification is exception 33 (codes 26–32 were taken). Returns locations (space types RETURNS and REFURBISH) are never offered for putaway, and returns receiving into them skips the fit and temperature checks (KI-126). `split_lot` now copies a lot's LOT holds to the new lot, closing a gap where a split escaped its lot's hold.

## 19. Dock, yard and inbound (Group D)

Roadmap [roadmaps/group-d-dock-yard-inbound.md](roadmaps/group-d-dock-yard-inbound.md). Built: D1, D2. Code: `src/appointments/` (`service.rs` the rules, `mod.rs` the staff endpoints, `carrier.rs` the carrier portal, `accounts.rs` carrier users and invitations), `src/receipts/` (D2), `client/frontend/src/DockSchedulePage.tsx`, `CarrierPortal.tsx`, `CarrierUsersDialog.tsx`, `InvitePage.tsx`, `zonedTime.ts`, `ReceiptParts.tsx`, `VendorReportEmailDialog.tsx`.

### 19.1 Dock appointments and carrier accounts (D1)
A dock and a time for one or more loads, booked by staff or by the carrier itself (migration 0030).
- **Docks:** each has a **direction** (`INBOUND`, `OUTBOUND` or `BOTH`, the default) and optional **opening hours** per weekday (`dock_hours`, `HH:MM` in the warehouse's time zone; closing at or before opening means the next morning; no rows = open around the clock, a weekday without a row = closed). **Closures** (`dock_closures`) close one dock, or every dock (`dock_id` 0), for a period with a reason. `PUT /docks/{id}/settings {direction, hours}` and `POST /warehouses/{id}/dock-closures`, `DELETE /dock-closures/{id}` (MANAGE_SETTINGS); `GET /warehouses/{id}/dock-settings` reads them with the time zone. A dock with live appointments can't be deleted (409).
- **Appointments** (`dock_appointments`, loads in `appointment_loads`): a warehouse, dock, direction (from its loads: receiving is INBOUND, anything else OUTBOUND), start and end, carrier (from the loads), reference (the first load's, unless given), contact email, note. Status: `BOOKED` → `ARRIVED` (gate) → `AT_DOCK` (a load goes AT_DOCK, UNLOADING or LOADING, or receiving starts) → `DONE` (all its loads completed or cancelled; `CANCELLED` if none completed); or `NO_SHOW`, or `CANCELLED`. BOOKED, ARRIVED and AT_DOCK are **live**. Customer is a column for later (KI-101); the vendor comes from the loads (§19.2).
- **Length:** the loads' dock minutes (pallets × `pallet_unload_time_min` or `pallet_load_time_min`, at most 4 hours; a load without pallets counts the 4 hours), rounded up to `appointment_slot_min` (30), unless the booking gives `minutes`.
- **A dock fits** a time when: its direction takes the work; it is open the whole time (the start day's hours); no closure overlaps; no other live appointment overlaps; no open load without an appointment is at that dock then (its expected time + its dock minutes); and, for inbound, fewer than `max_inbound_appointments_per_slot` (0 = no limit) appointments in the warehouse start at that time. A booking that doesn't fit is a 409 with the reason (e.g. "Dock #1 is booked then (appointment 12)"). Without a dock the first dock that fits is taken.
- **Availability:** `GET /docks/availability?warehouseId&date&direction&minutes` gives, per dock that takes the direction, the slot starts on that local day free for the whole length.
- **Booking** (`POST /dock-appointments {loadIds, startsAt, dockId?, minutes?, reference?, contactEmail?, note?}`, MANAGE_OPERATIONS): 1–20 active, open loads in one warehouse and direction, none already in a live appointment (409). It sets each load's dock and expected time and resolves their LOAD_OVERDUE and NO_DOCK exceptions. `PUT /dock-appointments/{id}` moves a BOOKED one (start, dock, length, note) and moves its loads; `PUT /dock-appointments/{id}/cancel` cancels a BOOKED or ARRIVED one (the loads keep their dock and time). `GET /dock-appointments?warehouseId&date` (or `from&to`, `status`, `dockId`, `carrierCompanyId`) and `/{id}`; `GET /dock-appointments/unbooked-loads?warehouseId` lists open loads without one.
- **Automatic dock assignment** (§7) now skips docks of the wrong direction and docks with an appointment overlapping the load's window.
- **Arrival:** gate check-in (§15.7) matches the truck to a live appointment in the warehouse starting within 12 hours either side: by the visit's loads, then by a reference number, then by the carrier. A match becomes ARRIVED with `arrived_at` and `arrival_minutes` (negative early); within `appointment_grace_min` (15) either side is ON_TIME, otherwise EARLY or LATE. The appointment's loads are added to the visit, and the message says "(appointment 12, 8 min late)" or "(no appointment)"; the answer carries `appointment` (`UNSCHEDULED` when none).
- **No-shows:** the loading rules raise exception **26 APPOINTMENT_NO_SHOW** (Warning, ref APPOINTMENT) for a BOOKED appointment `appointment_no_show_min` (120) past its start. A load in a live appointment is not LOAD_OVERDUE: the appointment is its time. Actions: **260 Free the slot** (mark it NO_SHOW) and **261 Ask the carrier to rebook** (NO_SHOW, and email the carrier's portal users; needs SMTP_URL, otherwise 400; offered only when the carrier has active users). Arrival closes the exception.
- **Events:** `appointment.booked`, `appointment.changed`, `appointment.cancelled`, `appointment.arrived` (§15.4), schemaVersion 1, with the appointment, its loads and arrival.
- **Email:** when SMTP_URL is set, booking, moving and cancelling (and action 261) email the appointment's contact email and the carrier's active portal users (KI-101).
- **Reports** (MANAGE_OPERATIONS): `GET /reports/appointments?warehouseId&from&to&groupBy=carrier|vendor|week&format=csv` — appointments, early, on time, late, no-show and on-time % (of those that arrived or didn't show) with a total; `GET /reports/dock-utilization?warehouseId&from&to&format=csv` — per dock and local day, the minutes booked by live or done appointments against the minutes open (null when closed all day).

**Carrier accounts.** The first logins from outside the warehouse's company (decision D1).
- Role **carrier** with the one permission **BOOK_APPOINTMENTS** (admin and supervisor have it too). A carrier user belongs to a carrier company (`users.company_id`); they can't be made through `/users`, by a role change, an API key or SSO.
- **Scope, enforced at sign-in for every request:** the token check reads the user's role and company each time; a carrier user whose company is inactive or no longer a carrier is refused (401), and is refused with 403 on every path except `/api/carrier/*`, `/api/me`, `/api/me/password` and `/api/logout`. A test walks every route in the OpenAPI document as a carrier user and expects no success. Within the portal, every query is limited to the user's company: another company's load or appointment is a 404.
- **Invitations** (MANAGE_USERS): `POST /companies/{id}/users {emailAddress, firstName, lastName}` makes the user (username = email, a random password) and an invitation link `/invite/<token>`: single use, 72 hours, only its SHA-256 hash stored. It is emailed when SMTP_URL is set and always returned to show once. `POST /companies/{id}/users/{userId}/invite` makes a new link and ends the old ones; `GET /companies/{id}/users` lists them (accepted or not). `POST /invitations/accept {token, password}` (no login) sets the password; any bad, used or expired token gets the same 400. Deactivating the user (`PUT /users/{id}/active`) or the company ends access at once.
- **The portal** (`/carrier/*`, BOOK_APPOINTMENTS; staff pass `companyId` to see it as a carrier): `GET /carrier/loads` (the company's open loads with their live appointment), `GET /carrier/availability?loadIds&date&exceptAppointment`, `GET /carrier/appointments`, `POST /carrier/appointments`, `PUT /carrier/appointments/{id}`, `PUT /carrier/appointments/{id}/cancel`. Carriers book, move and cancel only from `appointment_min_notice_hours` (2) ahead (409 inside it) and up to `appointment_booking_days` (14) ahead (400 beyond); the availability leaves out times outside that window. `carrier_booking_enabled` ('true') turns the portal off per warehouse.
- **Web:** Ship & Receive → **Dock schedule** (`/docks/schedule`): a day of docks against time in the warehouse's clock, appointments coloured by status, drag to move, click to edit or cancel, **Book** (choose open loads, a time, a dock or the first free); a **Docks and hours** tab (direction, weekly hours, closures) and a **Reports** tab (on-time by carrier, vendor or week with CSV; the week's dock use). Admin → Companies: clicking a carrier opens its **portal users** (invite, new link, deactivate). The gate page shows the matched appointment and whether the truck is early, on time or late. A carrier user sees only the **carrier portal** (My loads with Book a time and Move, My appointments with Cancel, password, sign out), and `/invite/:token` sets the password.
- **Demo data** (`migrations/seed/9008_demo_appointments.sql`): Fresno's docks #1–#3 open 06:00–18:00 on weekdays, #1 inbound only; a week of past appointments for the reports; tomorrow's DEMO-APPT-1 booked and DEMO-APPT-2 to book; the carrier user `carrier` for Demo Freight Lines.

### 19.2 Receiving with discrepancies (D2)
Receive what actually arrived and report how it differed from the ASN (migration 0031). Code: `src/receipts/` (`service.rs` the rules, `mod.rs` the endpoints); `receive_pallet_for_load` in `src/loads/service.rs` calls it.
- **The vendor:** a receiving load has an optional vendor (`loads.vendor_company_id`, a company with `is_vendor`), from the ASN's `vendorCompanyId`, on load creation, or `PUT /loads/{id}/vendor {vendorCompanyId}` (MANAGE_OPERATIONS; open receiving loads only). A vendor may have its own `companies.receiving_report_email` (`PUT /companies/{id}/receiving-report-email`, a claims or returns desk); otherwise its `contact_email` is used. The on-time report's vendor grouping (§19.1) now takes the vendor from the appointment's loads.
- **Counting** (`PUT /loads/{id}/receive/{palletId}` with an optional body `{lots: [{lotId, qtyReceived, qtyDamaged?, damageReason?, note?, serials?, damagedSerials?}]}`): without a body everything is received as expected, as before. With one, each listed lot of the pallet is received as counted; lots not listed are received as expected.
  - Refused (400): an unknown lot or one counted twice, a count below 0, damage without a reason, counts on a transfer load, or more than expected beyond `receipt_over_pct` (0): "record the rest as an unexpected item". A pallet already received is a no-op ("Received 0 lots"), so an offline replay is harmless.
  - The lot's quantity becomes the good count, with a RECEIVE ledger row for it. **Damaged units** are split into their own lot on the same pallet (or, when all are damaged, the lot itself is the damaged one), received with their own RECEIVE row and put on a **DAMAGE** hold (§16.4); the QC sampling rule skips them. A lot counted at 0 becomes REMOVED with qty 0 and no ledger row.
  - **FULL serial items:** `serials` lists those that arrived (needed unless every registered serial arrived) and `damagedSerials` those of them that are damaged; serials that never arrived are deleted.
  - Every incoming lot gets a `receipt_lines` row: expected, received, damaged, reason, note, the damaged lot.
  - **Photo:** `PUT /loads/{id}/receive/{palletId}/photo` (JPEG, PNG or WebP, at most 5 MB, one per pallet, kept in `receipt_photos`); `GET` the same path serves it.
- **Exception 28 `DAMAGED_ON_RECEIPT`** (Warning, ref LOT, the damaged lot): raised for each damaged lot. Actions (MANAGE_QUALITY): **280 Release the damage hold** (cosmetic: sell it) and **282 Scrap it** (a QUALITY_REJECT adjustment, §16.3; when it posts the hold is released, when it waits for approval the lot stays held). 281 (return to the vendor) waits for Group C (KI-104).
- **Unexpected stock** (`POST /loads/{id}/extras {sku, qty, lotCode?, bestBy?, palletScanCode?, note?, serials?}`, floor work): stock that wasn't on the ASN goes onto a new pallet (`X-{load}-{n}` unless a scan code is given; one in use is a 409) as a RECEIVED lot with a RECEIVE row, reason UNEXPECTED, and a `receipt_extras` row. An unknown SKU, qty ≤ 0 or a transfer load is a 400. The load moves to UNLOADING; QC sampling and floor tasks run as for any receipt.
- **Completing a receiving load:** refused (400) when the load has pallets and none is received ("Nothing on load X is received yet…": cancel it instead), so a misclick can't report everything short. Otherwise pallets never received are recorded as short: their lots get `never_arrived` lines and become REMOVED with qty 0 and no ledger row (they were never on hand), and their EXPECTED serials are deleted.
- **The receipt report** (`receipt_reports`, one per load): per line expected, received, damaged, short and over; extras; photos; totals (lines, lines as expected, units expected, received, damaged, short, over, not on the ASN). A line is **as expected** when nothing is damaged and the difference is within tolerance: `receipt_tolerance_pct` and `receipt_tolerance_units` (both 0); with neither set any difference counts, otherwise it must be within every one that is set. The report has a **discrepancy** when a line isn't as expected or there are extras. Status OPEN → SENT (emailed) → ACKNOWLEDGED.
  - **Exception 27 `RECEIPT_DISCREPANCY`** (Warning, ref LOAD) when there is a discrepancy. Actions: **270 Resend to the vendor** (offered when there is an address) and **271 Acknowledge** (resolves it; so does acknowledging the report).
  - **Event** `receipt.completed` (§15.4) with the report, schemaVersion 1, for the ERP to adjust the purchase order and invoice.
- **Email to the vendor:** setting `receipt_report_email` (per warehouse): DISCREPANCY_ONLY (default), ALWAYS or NEVER. With no vendor, no address or no SMTP_URL the report records why ("Not emailed: …", `email_status` SKIPPED). Otherwise it is PENDING and sent at once with the report as text and an HTML table and the CSV attached (`receipt-{load}.csv`); a failure is retried by the 30-second loop with the webhook back-off up to `webhook_max_attempts`, then FAILED. `email_status`, `email_note`, `email_attempts`, `sent_at` and `sent_to` are on the report. `POST /loads/{id}/receipt-report/send` (MANAGE_OPERATIONS) sends it now (502 with the reason when the mail server refuses; it is tried again).
- **API:** `GET /loads/{id}/receipt-report` (JSON; `?format=csv` with spreadsheet formulas made safe, `?format=html` a printable page), `PUT /loads/{id}/receipt-report {status, note}` (MANAGE_OPERATIONS), `GET /receipt-reports?warehouseId&vendorId&from&to&discrepancyOnly`, `GET /receipt-reports/vendor-accuracy?warehouseId&vendorId&from&to` (per vendor and month: shipments and lines as expected, line accuracy %, units expected, received, short, over, damaged and not on the ASN).
- **Web:** the load dialog's **Receive** opens a panel: tick **Quantity differs** to enter received, damaged, damage reason and note per lot, and add a photo. **Unexpected item** (beside the Pallets heading) records extras. Open receiving loads have a **Vendor** select. Completed receiving loads show the **Receipt report** with Print, CSV, Send to vendor and Acknowledge, differing rows tinted. Reports → **Vendor accuracy** (with CSV). Admin → Companies: clicking a vendor sets its receipt report email.
- **Mobile:** the receive screen has **Quantity differs** (good, damaged and reason per incoming lot), **Take photo** (uploaded after the receipt when online) and **Unexpected item**. Counted receipts and extras go through the offline queue.
- **Demo data** (`migrations/seed/9009_demo_receipts.sql`): the vendor Valley Berry Farms on DEMO-RECV-1, DEMO-APPT-1 and -2, and six past deliveries from it (two with differences) for vendor accuracy.

### 19.3 Yard management (D3)
Which trailers are in the yard, where, whether they are loaded and how long they have waited; moves to doors as tasks (migration 0032). Code: `src/yard/` (`service.rs` the rules, `mod.rs` the endpoints); the gate (§15.7) calls it at check-in and check-out, and `change_load_status` after every load status change.
- **Yard spots** (`yard_spots`): name (unique per warehouse, case ignored), type PARKING, STAGING or DROP, an optional scan code (the name when not set) and an optional map position (all four or none; the yard may lie outside the floor). `GET|POST /warehouses/{id}/yard-spots`, `PUT|DELETE …/{spotId}` (MANAGE_SETTINGS). A spot with a trailer on it, or one a live move goes to, can't be removed (409). Docks get an optional `scan_code` too.
- **Trailers** (`yard_trailers`, with their loads in `yard_trailer_loads`): number, carrier, seal, state EMPTY, LOADED or PARTIAL, and where it is: a spot or a dock (never both; one trailer per spot and per dock, one per number on site), or "Not placed" when nothing was free. `arrived_visit_id`, `departed_visit_id`, `arrived_at`, `moved_at`, `departed_at`.
- **Check-in** with a trailer number creates the trailer with the visit's loads. It is LOADED when it brings a receiving load, else EMPTY (it comes to be loaded). It is placed at its appointment's dock when that dock is free and nothing busy is there, otherwise on the first free spot (STAGING, then PARKING, then DROP), otherwise not placed. A number already on site is a 409. The check-in message names the place ("; trailer T1: Dock #1"). Placing a trailer at its dock at check-in doesn't change its loads (they go AT_DOCK as in §19.1); a yard move to a dock does.
- **Drop and hook:** check-out takes an optional body `{dropTrailer: true}`: the driver leaves and the trailer stays (400 when the visit brought none). Without it the trailer leaves with the truck, as before. A check-in naming `hookTrailerNumber` takes a trailer from the yard (400 unknown, 409 already being collected); it leaves at that visit's check-out. In a swap (a trailer brought and one hooked) the arriving trailer gets the receiving loads and the hooked one the rest. A trailer can't leave a dock while one of its loads is UNLOADING or LOADING (409, at a move and at the gate). Leaving cancels its live move.
- **State** follows the loads: a receiving load UNLOADING makes it PARTIAL, all its receiving loads done make it EMPTY; a shipping load LOADING makes it PARTIAL, all its shipping loads COMPLETED make it LOADED. Staff can correct state, seal and note (`PUT /yard/trailers/{id}`, MANAGE_OPERATIONS).
- **Yard moves** (task kind **YARD_MOVE**, §21.1; `work_tasks.trailer_id`, `from_/to_yard_spot_id`, `from_/to_dock_id`):
  - `POST /yard/moves {trailerId, toSpotId | toDockId, priority?, note?}` (MANAGE_OPERATIONS). Refused: two destinations or none, or the trailer's own place (400); a trailer that can't leave its dock, an occupied destination, one another move goes to, or a trailer that already has a move (409).
  - The jockey claims it from `GET /mobile/yard-moves/next?warehouseId` (204 when none). The general queue never hands out YARD_MOVE unless asked for it by `kinds`.
  - `PUT /yard/moves/{id}/confirm {scanCode}` (floor work): the scan must be the destination's scan code or name, case ignored; a wrong one is a 400 and a REFUSED event. The destination is checked again. The trailer moves, the task is DONE, and at a dock its loads get that dock and SCHEDULED or IN_TRANSIT loads go AT_DOCK, and their appointments with them (§19.1).
  - A move is cancelled from the task board or the Yard page.
- **Dwell and detention:** dwell is the time since arrival (to departure once gone); detention is the time past the carrier's free hours (`companies.detention_free_hours`, default 2, 0–72; `PUT /companies/{id}/detention-free-hours`, carriers only), counted only while the trailer has a load not finished.
  - **Exception 29 `TRAILER_DETENTION`** (Warning, ref TRAILER) from the `trailer_detention` rule; it is resolved when the trailer leaves or its loads are finished.
  - **Action 290 Move to a dock:** offered when the trailer isn't at a dock and has no move; it makes a priority-1 move to the first free dock of the loads' direction (or BOTH).
- **Events** (§15.4): `yard.trailer_arrived`, `yard.trailer_moved`, `yard.trailer_departed`, each with the trailer.
- **API:** `GET /yard?warehouseId` (spots, docks with their trailer, trailers on site with location, loads, dwell, free hours, detention and move), `GET /yard/trailers/{id}` (also gone ones). **Report:** `GET /reports/yard-dwell?warehouseId&from&to&format=csv` (MANAGE_OPERATIONS; default the last 90 days): by carrier and month of arrival (UTC): trailers, still on site, average and longest dwell, trailers detained and detention hours.
- **Web:** Ship & Receive → **Yard** (`/yard`): the trailers with state, place, loads, waiting time and detention, Move (free docks and spots, priority), Cancel a move, Edit; the floor map with yard spots and trailers coloured by state (red outline past free time; click to move); a **Dwell and detention** tab with CSV. Warehouses: **Yard spots** next to docks. Gate: **Take a trailer from the yard** at check-in and **Drop trailer** at check-out. Companies → a carrier: **Free time in the yard**. The task board shows yard moves.
- **Mobile:** **Yard moves** (`/yardMoves`): the next move, the trailer, where from and to; scan the destination and Confirm, or Skip. Online only.
- **Demo data** (`migrations/seed/9010_demo_yard.sql`): six spots outside the Fresno building on its map, an empty trailer dropped a day ago and a loaded one waiting four hours (past Demo Freight Lines' free time).

### 19.4 Receiving labels on arrival (D4)
Label a pallet that arrived without a usable bar code, at the dock, and receive it in the same pass (migration 0033 adds settings only). Code: `src/labels/` (`service.rs` the SSCC, GS1-128 data and ZPL; `mod.rs` the endpoints); `client/frontend/src/LabelParts.tsx`.
- **The LPN:** `POST /loads/{id}/pallets/{palletId}/label {replace?}` (floor work). A pallet with no code, or with `replace` (its code won't scan), gets an SSCC-18 as its scan code: extension 1, `gs1_company_prefix`, the pallet's id as the serial (the same scheme as container LPNs, §16.7, so a pallet always gets the same SSCC and labelling it again reprints it). The code it replaced stays in `pallets_history` and no longer scans; the new one scans at once. Without `replace` a pallet with a code gets its label again. 404 when the pallet isn't on the load; 409 when another pallet already has the SSCC. Any pallet of the load can be labelled, including D2's unexpected-stock pallets (`X-{load}-{n}`).
- **The label** (`PalletLabel`): the LPN, its SSCC, from (the vendor) and to (the warehouse), the load reference, the item (when the pallet holds one SKU), quantity in units, the lot and best-by date (when all its lots share them), the lines, and the bar codes top to bottom.
  - **GS1_128** (the default `receiving_label_format`, when the LPN is an SSCC): a contents bar code and the SSCC as **(00)** at the bottom. The contents: **(01)** the GTIN of a unit holding exactly the pallet's quantity (the pallet is one trade unit), else **(02)** the GTIN of the largest unit with a GTIN that divides the quantity, with **(37)** the count; **(15)** the best-by date (YYMMDD); **(10)** the lot (1–20 printable characters, else left out). Fixed-length elements come first; an ASCII group separator (FNC1) follows each variable one but the last. A mixed pallet gets (00) only.
  - **CODE128** (or an LPN that isn't an SSCC, such as a vendor's code being reprinted): one plain Code 128 bar code of the LPN.
  - `GET /pallets/{id}/label` gives any pallet's or container's label as it is (400 when it has no code); `?format=zpl` on either endpoint returns ZPL for a 4×6 inch label at 203 dpi (Code 128 in UCC/EAN mode for GS1).
- **Scanning:** a GS1-128 scan of (00) comes as `00` and the SSCC (maybe after `]C1`, with more elements after it); the pallet scan, the load's pallet scan and the container lookup read the SSCC from it (`labels::service::lpn_from_scan`).
- **Printing:** the web prints through the browser (`.print-area`, as other labels). `receiving_label_printer` is kept for Group I's printers: until they exist the server sends nothing, and the ZPL is a download (KI-109). New empty containers (`POST /containers`) print their LPN labels with the same template, so the label part of KI-83 is closed.
- **Handheld list:** `GET /mobile/receiving/open-pallets?warehouseId` (floor work): receiving loads AT_DOCK or UNLOADING with their pallets still to receive (code, contents).
- **Web:** the load dialog has **Label** on each pallet to receive or put away (a pallet with a code: reprint, or tick that it won't scan to give it a new LPN); the label shows with Print and ZPL. Inventory → Containers: **Print LPN labels** for the containers just made and **Print label** for the one found.
- **Mobile:** the receive screen's **No label? Label this pallet** lists the pallets still to receive at the docks; choosing one gives it a new LPN, shows it, and goes on with the pallet as if it had been scanned. After **Unexpected item**, **Label pallet X-…** does the same for the new pallet. Online only.

## 20. Slotting and space (Group E)

Roadmap [roadmaps/group-e-slotting-space.md](roadmaps/group-e-slotting-space.md). Built: E1, E3 and E2, in one PR (decision D6). Code: `src/velocity/` (§20.1), `src/space/` (§20.2), `src/slotting/` (§20.3), `src/rules/daily.rs` (the daily jobs); `client/frontend/src/SpaceParts.tsx` (the ABC and space reports and their charts), `client/frontend/src/Slotting.tsx`.

**Daily jobs** (`src/rules/daily.rs`): the rules loop runs, once a day per tenant, each job whose hour (UTC, from its warehouse-0 setting) has passed. `job_runs` keeps the last day each ran and a note, so a restart doesn't run a job twice and a server down at the hour runs it when it comes back. The jobs: `VELOCITY` (`abc_run_hour`, default 2) and `SPACE` (`space_snapshot_hour`, default 1). Group H's scheduled reports can reuse `daily::claim`.

### 20.1 ABC velocity analysis (E1)
What each SKU did over `abc_window_days` (default 90) per warehouse, and its class (migration 0034).
- **From the ledger:** a pick line is a PICK row of a pick (`COUNT(DISTINCT ref_id)`); units and value come from the picked lot's row (`to_status` PICKED from another status), value at the row's cost, else the item's; orders are the distinct orders of those picks. A kit build consuming a component counts as a line of that component. Transfers and returns to vendor don't count. SKUs in stock with no picks are class **N**.
- **Classes:** SKUs are ranked by `abc_basis` (PICK_LINES, the default per D1; UNITS or VALUE). A SKU's `share_before` is the share of the basis taken by SKUs strictly ahead of it: **A** while it is below `abc_a_pct` (80), **B** below `abc_b_pct` (95), else **C**. Tied SKUs share a rank and a class. A picked SKU with nothing on the basis (no cost, by VALUE) is C.
- **Stored** in `item_velocity` (one row per warehouse and SKU: the numbers, `avg_daily_units`, rank, class, `computed_class`, basis, computed time). A SKU neither picked nor in stock drops out. Class changes go to `item_velocity_history` (RUN or MANUAL).
- **Locking:** `PUT /velocity/{warehouseId}/{sku}/class {abcClass}` (MANAGE_OPERATIONS) keeps a class through later runs (their numbers still update, and `computedClass` shows what they say); `{abcClass: null}` unlocks it.
- **API:** `POST /velocity/run {warehouseId}` (MANAGE_OPERATIONS; the job does every active warehouse), `GET /velocity?warehouseId&class&sku&page` (100 a page; `format=csv` all), `GET /velocity/report?warehouseId` (per class SKUs, lines, units, their shares; the Pareto curve; the last run's class changes). Value only with VIEW_FINANCIALS.
- **Cycle counts by class:** `schedule_due_counts` gives a location the shortest interval of the classes it holds: `cycle_count_interval_days_a`, `_b`, `_c` (30, 60, 90; 0 leaves the class out). N and unranked SKUs use `cycle_count_interval_days`, which at 0 still turns automatic counts off.
- **Pick face min and max:** `GET /velocity/face-suggestions?warehouseId`: for each active face whose SKU was picked, min = average daily units × `face_min_days` (1) and max × `face_max_days` (3), rounded up, the max no more than the base units that fit by volume when the shelf's and the unit's sizes are known (`capped`). Nothing changes until a planner applies them through `PUT /pick-faces/{id}`.
- **Web:** Reports → **ABC analysis**: Run now, the Pareto curve over the A/B/C bands, the class table, the class changes, the SKU list with a class filter and lock, CSV. Inventory → Stock has a **Class** column (`abcClass` on `/inventory`, per warehouse). Replenishment → **Suggest min/max**.

### 20.2 Space utilization (E3)
How full each warehouse is, now and over time (migration 0036). Code: `src/space/`.
- **Per location:** positions used (outermost containers, as put-away counts occupancy; loose lots without a pallet take none) against `capacity`; cube used (stored base units × the unit's volume, from the base unit or the item's default sizes) against the shelf volume; weight used. A location with no shelf size is left out of cube capacity and counted (`locationsUnknownSize`); stock without a size or weight is counted in units (`cubeUnknownUnits`, `weightUnknownUnits`), never as zero (principle 4).
- **Now:** `GET /space/utilization?warehouseId&groupBy` (warehouse, region the default, type or location; `location` also lists each location for the map; `format=csv`).
- **Snapshots:** the SPACE daily job stores today's row per warehouse, region and type in `space_snapshots` and prunes those older than `space_snapshot_days` (730). `POST /space/snapshot {warehouseId}` (MANAGE_SETTINGS) retakes today's. `GET /space/history?warehouseId&region&type&days` gives the daily totals (90 days by default).
- **Exception 30 `REGION_NEARLY_FULL`** (Warning, ref REGION: the region's first location): at each snapshot, a region (cross-dock lanes and locations without a region left out) whose positions or cube used is at or above `space_alert_pct` (90; 0 off). It resolves itself at the next snapshot below the level. Manual resolution only.
- **Web:** Reports → **Space utilization**: totals, the table by region, type or location with "nearly full" flags and unknown sizes, the 90-day trend (click a region for its own), CSV, Take snapshot now. Warehouses → a warehouse: the floor map's **Fill by volume used** switch.

### 20.3 Slotting optimization (E2)
Put fast movers where picking them costs least, and turn that into tasks (migration 0035). Code: `src/slotting/`.
- **Location data:** `storage_space.level_height` (the shelf floor's height, in the shelf sizes' units), `max_weight` (optional) and `slottable` (default true), in the location dialog and in bulk from CSV: `POST /slotting/location-attributes {warehouseId, csv}` (MANAGE_OPERATIONS; `location` by name or scan code plus any of `level_height`, `max_weight`, `slottable`, `pick_sequence`; all or nothing, errors by line).
- **Travel cost** (`travel cost = base + golden-zone penalty`): in **MAP** mode (the warehouse has an active OUTBOUND or BOTH dock on the map) the base is the distance from the location's centre to the nearest such dock; otherwise **SEQUENCE**, the base is `pick_sequence`. Without what the mode needs a location has no cost (left out, counted). The penalty is `golden_zone_weight` (2) per unit of height below `golden_zone_min` (24) or above `golden_zone_max` (60); none when the height isn't known. `GET /slotting/coverage?warehouseId` shows each location's cost and how many locations and items have a cost, height, size and weight.
- **Fit:** slottable, not QUARANTINE or CROSS_DOCK; the unit fits the shelf in some orientation; the SKU's units there weigh no more than `max_weight`; its temperature range holds the location's temperature; hazmat stays out of temperature-controlled locations (the stand-in for food, D3) and the golden zone; an item heavier than `heavy_item_weight` (50) per unit doesn't go above the golden zone. Unknown sizes and weights aren't checked.
- **A run** (`POST /slotting/runs {warehouseId, scope}`, MANAGE_OPERATIONS; 409 without an ABC run, without anything to slot, or when fewer than `slotting_min_coverage_pct` (50) of the candidate locations have a cost):
  - **Slots:** PICK_FACES (the default, D2): each active face holding only its own SKU. ALL adds every location holding one SKU, which share the SKU's pick lines (none when the SKU has a face), and empty slottable locations as targets. A location with live tasks is left alone.
  - Fastest first, each slot takes the cheaper place that saves most, a place used once: a **swap** with a slower SKU (saving (v₁ − v₂) × (c₁ − c₂), both must fit) or, for ALL, a **move** to an empty location (v × (c₁ − c₂)). Savings are in pick lines × travel over the window. Moves saving at least `slotting_min_saving` (1), best first, at most `slotting_max_moves` (50; a swap is two).
  - Stored as a DRAFT `slotting_runs` row (an earlier draft is discarded) with its `slotting_moves` (reason, costs, saving; a swap pair names each other), the average travel cost per pick weighted by velocity before and after, and the share of A picks from golden-zone locations before and after.
- **Applying** (`PUT /slotting/runs/{id}/apply {moveIds}`, MANAGE_OPERATIONS): accepted moves (a swap's pair with it) become ACCEPTED, the rest REJECTED; the run is APPLIED.
  - A move whose SKU's stock at the source changed since the run, is held, has other stock with it, is allocated or has tasks, or whose destination now holds other stock, is **SKIPPED** with the reason.
  - A direct move gets a MOVE task per lot (priority 4, `ref_type` SLOTTING_MOVE, `ref_id` the move). A swap goes through the nearest empty fitting location (by travel cost; skipped when there is none): the faster SKU goes out to it, then the other comes in, then the faster one goes on. Each leg's tasks are made when the leg before is confirmed (`moves::confirm_task` calls `slotting::advance`).
  - **Pick faces follow their stock:** a face's location changes when its leg's last task is confirmed (to the temporary location in between), so replenishment and picking keep working. Cancelling one of the tasks stops the move and its pair (SKIPPED, open tasks cancelled); stock already moved stays.
  - The ledger has the usual MOVE rows (ref WORK_TASK).
- **API:** also `GET /slotting/runs?warehouseId`, `GET /slotting/runs/{id}` (with the moves and their open and done tasks), `PUT /slotting/runs/{id}/discard`.
- **Web:** Inventory → **Slotting** (`/slotting`): what slotting knows (cost mode, golden zone, coverage), Propose moves (scope), the run's moves with reason, travel and saving (a swap's partner under it), accept by checkbox and Apply, Discard, progress; earlier runs; Import heights & weights. The location dialog has level height, max weight and slottable.
- **Mobile:** nothing new: the moves are Move tasks.
- **Demo data** (`migrations/seed/9011_demo_slotting.sql`, in Bakersfield so the Fresno counts tests use stay put): seven dry locations A-01–A-07 in pick-sequence order at two heights, six dry items with sizes, weights and costs, a face each with the fastest movers far down the aisle and high, 90 days of pick history, two weeks of space snapshots and a recent count of the aisle.

## 21. Labor and tasks (Group F)

Roadmap [roadmaps/group-f-labor-tasks.md](roadmaps/group-f-labor-tasks.md). Built: F1, F2 and F3 (gamification is not planned, decision D4). Code: `src/tasks/floor.rs` (kinds, sync, queue, supervisor actions, workers), `src/tasks/mod.rs` (the `/tasks` endpoints), `src/mobile/work.rs` (the handheld's queue), `src/labor/` (standards, settling, measures, indirect work, idle workers; `plan.rs` the plan), `client/frontend/src/TasksPage.tsx`, `client/frontend/src/LaborPage.tsx`, `client/mobile/lib/screens/count_screen.dart`, `client/mobile/lib/screens/my_day_screen.dart`.

### 21.1 Unified task management (F1)
Every piece of floor work is a row in `work_tasks`, handed out from one queue and controlled from one board.
- **Kinds:** PICK (follows its pick, §17.3), MOVE and REPLENISH (§16.5, §16.6), and new in F1:
  - **YARD_MOVE** (D3, §19.3): a trailer to a dock or yard spot, made by staff or action 290; handed out only to those asking for it (`/mobile/yard-moves/next`).
  - **RECEIVE**: a pallet with INCOMING lots on a receiving load that is AT_DOCK or UNLOADING (`pallet_id`, `load_id`). DONE when the pallet is received; CANCELLED if the load is cancelled first.
  - **PUTAWAY**: a pallet whose lots are RECEIVED and not stored (`pallet_id`, `load_id`, the suggested `to_storage_id`). DONE when it is put away (or picked, shipped or cross-docked from the dock); CANCELLED if its lots go.
  - **COUNT**: a pending cycle count (`cycle_count_id`, `from_storage_id`). DONE when submitted (`assigned_to` is who counted); CANCELLED with the count. Cancelling a COUNT task cancels its count.
- **Keeping in step** (`floor::sync_floor_tasks`, idempotent): creates the missing RECEIVE, PUTAWAY and COUNT tasks and closes those whose work is done or gone, refreshes each live task's `due_at` and `zone`, and records CREATED and finishing events. It runs in the same transaction as each cause (a load status change, receiving a pallet, putaway, cross-dock, scheduling, submitting or cancelling a count), before the queue and the board are read, and at startup (the backfill for work already pending).
- **Columns** (migration 0027): `cycle_count_id`; `claimed_at`; `due_at` (a pick: the wave cutoff, else the load's time; receiving: the load's time; a count: the end of its scheduled day); `zone` (the storage region of the first location); `held`. Partial unique indexes keep one live RECEIVE and one live PUTAWAY task per pallet and one COUNT task per count.
- **Suggested putaway:** a PUTAWAY task gets the first of `receiving::putaway_candidates` for its pallet when the queue or the board is read (outside the transaction, because the suggestion reads through the pool). The worker may still choose another location on the receive screen.
- **Events** (`work_task_events`: `task_id`, `event`, `user_id`, `at`, `detail`): CREATED, CLAIMED, STARTED, SKIPPED, PAUSED, RESUMED, REASSIGNED, REPRIORITIZED, HELD, RELEASED, DONE, SHORT, CANCELLED. Actions record theirs as they happen; how a task ended is recorded by the sync from the task itself, so every way a task can end is covered (a pick confirmed, a load cancelled). This is the time record F2 reads.
- **The queue** (`GET /mobile/tasks/next?warehouseId&kinds&zone&skip`, `floor::next_task`):
  - A task already the caller's (ASSIGNED or IN_PROGRESS, not held) comes first, the one in progress before the others.
  - Otherwise the best OPEN task the caller may do is claimed with a conditional update (`… WHERE status = 'OPEN' AND NOT held`), with the rest of its BATCH group. The claim runs in a `BEGIN IMMEDIATE` transaction, so two workers asking at once wait for each other instead of one failing.
  - **The kinds** the caller may do: their own list (`worker_task_kinds`, in their order), else their role's (`order_for`: a receiver RECEIVE, PUTAWAY, REPLENISH, MOVE, COUNT, PICK; a picker PICK, REPLENISH, COUNT, MOVE, PUTAWAY, RECEIVE; anyone else PICK, REPLENISH, RECEIVE, PUTAWAY, MOVE, COUNT), narrowed by `kinds`.
  - **Scoring:** priority; then late work (past `due_at`), the longest late first; then the kind in the caller's order; then the soonest due; then interleaving: a task in the region where the caller last finished a task with a location, then the shortest Manhattan distance on the floor from there (access point, else position; Group E's travel cost will replace it); then walk order (region, pick sequence, name); then id.
  - **Passed over:** held tasks; tasks the caller skipped in the last `task_skip_minutes` (10); tasks outside the caller's regions (`worker_zones`; none means all; a task without a zone is never outside) or outside `zone`; counts scheduled for a later day; open picks of CLUSTER waves (handed out by `POST /tasks/cluster`, §17.6).
  - The answer is a `WorkTask` (`kind`, `key` `KIND:taskId`, `status`, `taskId`, title, detail, where to go, what to scan). `skip` keys are skipped first, as `PUT /tasks/{id}/skip` does.
- **Working a task** (floor work): `PUT /tasks/{id}/start` (or resume; 409 when held or someone else's), `/pause` (stays the caller's, ASSIGNED), `/skip` (back to OPEN with its group; not a CLUSTER pick, whose tote is on the cart), `/confirm` (PICK: `{locationScan, itemScan, toScanCode, qty?, serials?}`; MOVE and REPLENISH: `{toStorageScanCode, qty?, toPalletScanCode?, serials?}`; the answer is `{task, pick?, picks, move?, moved?}`; RECEIVE, PUTAWAY and COUNT are finished by their own endpoints, so confirm is a 400 naming them), `/short` (picks only, §17.3). `POST /tasks/moves` asks for a move.
- **Supervising** (MANAGE_OPERATIONS): `GET /tasks?warehouseId&kind&status&assignedTo&zone&due&loadId&waveId&refType&refId` (live work in the queue's order, with `late`, `held`, due and age), `GET /tasks/{id}` (with its pick or move and its events), `PUT /tasks/{id}/assign {userId|null}`, `/priority {priority}`, `/hold` (not while in progress), `/release`, `/cancel` (moves, replenishments and counts; picks and receiving follow their cause and can only be held), and `PUT /tasks/bulk {ids, action: ASSIGN|PRIORITY|HOLD|RELEASE, userId?, priority?}`, all or nothing. `GET /tasks/workers?warehouseId` lists the floor users (clocked in first) with their task in progress and since when, how many are queued for them, and their kinds and regions; `PUT /tasks/workers/{id} {kinds, zones}` sets those. `GET /tasks/picks` and `GET /tasks/moves` keep the kind-specific lists the Pick tasks tab and the Moves page show.
- **Old endpoints removed** (decision D5): `/pick-tasks/*`, `/inventory/move-tasks/*` and `/mobile/move-tasks/next`. The handheld and the server are released together; `GET /api/version` (no sign-in) gives the server's version and `minMobileBuild` (2), and a handheld with an older build (`lib/app_version.dart`) asks to be updated at sign-in.
- **Exception 31 `TASK_STALLED`** (entity TASK, warning): a task IN_PROGRESS for longer than `task_stalled_minutes` (30) since it was started or resumed; raised once per task by the operations rules. Actions **310** return it to the queue and **311** give it to a free worker (clocked in, nothing in progress; up to five are offered). Until F2's standard times, the limit is the same for every kind. Codes 22–30 stay reserved for Group C.
- **Web:** Operations → Tasks (`/tasks`): a board with OPEN, ASSIGNED and IN_PROGRESS columns (late cards outlined, held ones faded), or a list with bulk assign, priority, hold and release; filters by kind, due (late, today) and zone; on each card the worker, priority and hold; drag a card onto a worker in the workers panel to give it to them, or onto the queue box to put it back. Both poll every 15 seconds. The Pick tasks tab and the Moves page link to it.
- **Mobile:** "Get next task" covers every kind and opens its screen: Pick, Move tasks (one task, started when it opens), the Receive screen (receive and putaway, the task started first), and the new **Count** screen (scan the location, enter what was found for each lot, blind; scanning a lot or pallet jumps to it; submitted through the offline queue). Start, Resume, Pause and Skip are recorded on the task.
- **Not yet** (known-issues KI-93 to KI-96): yard moves as a kind, and the travel-cost interleaving of Group E. The dashboard tiles and demo data for finished tasks came with F2 (§21.2).

### 21.2 Labor productivity (F2)
How productive each worker, team and kind of work is against a standard, and who is doing what now (`src/labor/`, migration 0028). Measured from what the system already records (task events and punches); no tracking beyond that.
- **Labor standards** (`labor_standards`): per warehouse (0 for all) and task kind, `base_seconds + per_unit_seconds × units + per_line_seconds × lines + per_distance_seconds × metres`. Two sources (decision D2):
  - **ENGINEERED**, entered by a manager (`PUT /labor/standards {warehouseId, kind, baseSeconds, perUnitSeconds, perLineSeconds, perDistanceSeconds}`, or `clear: true` to remove it). It wins.
  - **HISTORICAL**: the median actual time of the kind's DONE tasks in the last `labor_history_days` (30) in that warehouse, once there are at least 10; refreshed when a week old, by the operations rules (`labor::service::refresh_historical`). It is a base time only (per unit 0). The migration seeds all-warehouse starting points (`samples` 0) so every kind has a standard from the start.
  - The one in use: engineered before historical, the warehouse's own before the all-warehouse one, then the newest. Changing one ends the old row (`ended_at`) and adds a new one, so the history is kept (`GET /labor/standards?warehouseId` gives the one in use per kind and the history).
- **Settling a finished task** (`labor::service::settle`, run at the end of `sync_floor_tasks`, so every way a task ends is covered, and by the rules): sets `done_by` (who it was assigned to, else who finished it), `units` (pick: the quantity picked; move: its quantity or the pallet's; receive and putaway: the pallet's; count: what was counted), `lines` (a pallet's lots; a count's lines; else 1), `distance_m` (Manhattan on the floor plan from where the worker finished their previous task, plus from to destination for a move), `standard_id` and `standard_seconds` (the standard in use then, frozen: tasks already done are settled before a standard changes, so past results never change), and `actual_seconds` (from its events: each STARTED or RESUMED to the next PAUSED, SKIPPED, REASSIGNED or finish; a BATCH group's time is on its lead and shared between its tasks). A task never started on a handheld (done from the web, or closed by its cause) has no actual time and is left out of performance.
- **Indirect work** (`indirect_activities`): MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK or OTHER. `POST /labor/indirect {activity, note?}` (floor work, for yourself) pauses the task in progress and ends the open activity; starting a task ends it too; `PUT /labor/indirect/{id}/end` (yours, or anyone's with MANAGE_WORKFORCE).
- **Measures** (`GET /labor/performance?warehouseId&from&to&groupBy=worker|team|kind|day&userId&format=csv`; days are UTC days, a task counts on the day it finished):
  - **Performance** = standard seconds earned by the timed tasks ÷ their actual seconds (100% is at standard).
  - **Utilization** = time on tasks ÷ time clocked in (punches, cut at day boundaries; an open punch runs to now). Indirect and unaccounted time (clocked − tasks − indirect) beside it. Grouped by kind there is no clocked time.
  - Tasks, units and lines, per hour clocked in; short picks and **refused scans** (a confirm the server turned down for a wrong location, item or pallet is recorded as a REFUSED task event) as the quality measure next to speed.
  - Team is the worker's default shift. Worked out on demand; there is no `labor_daily` table (KI-97).
- **Live view** (`GET /labor/live?warehouseId`): everyone clocked in (or working): their task in progress, since when and its standard, their indirect activity, minutes idle, today's numbers.
- **Permissions** (decision D3): a worker sees only their own performance (`userId` is forced to theirs; another's is 403) and "My day"; MANAGE_WORKFORCE sees everyone's and the live view, and edits standards. Standards themselves can be read by anyone.
- **Exception 32 `WORKER_IDLE`** (entity USER, warning): clocked in, no task in progress, no open indirect activity (a break counts as one), and nothing since (the punch, a task event, an activity ending) for `worker_idle_minutes` (15, per warehouse; 0 turns it off). One per idle spell; it closes itself when the worker starts a task or an activity, or on the next rules run once they are busy. Action **320** gives them the next task from the queue (claimed for them); **321** records the idle time as an indirect activity (one action per activity).
- **Dashboard:** "Workers busy" (busy and idle of those clocked in) and "Open tasks" (by kind, late, the oldest waiting) tiles.
- **Web:** People → Labor (`/labor`): Live, Performance (period, grouping, a bar per row against 100%, CSV) and Standards (edit per kind, "Use historical" to clear); a worker without MANAGE_WORKFORCE sees "My performance" only, by day.
- **Mobile:** "My day" (clocked in since, the activity going on with End, tasks, units and percent of standard so far, the time split, the tasks finished with their time against standard) and "Indirect work" (choose an activity; also offered when the queue is empty). This personal feedback is what remains of gamification (decision D4): no leaderboards.
- **Demo data** (`9007_demo_labor.sql`): yesterday's shift for four workers with a dozen finished tasks each and two indirect activities.

### 21.3 Labor planning (F3)
For each shift of the coming days, the hours the known work needs against the hours scheduled, before the shift starts (`src/labor/plan.rs`, `GET /labor/plan?warehouseId&from&to&utilization`, MANAGE_WORKFORCE; migration 0029 adds only settings). Worked out on each request; there is no `labor_forecasts` table (KI-100).
- **Shifts:** those whose id's day (`YYYY-MM-DD-N`, as the schedule grid shows them) falls in the period: from today for `labor_forecast_days` (7) by default, a month at most.
- **Known work**, each piece in one shift of its warehouse:
  - **Inbound:** each pallet with INCOMING lots on a receiving load that isn't completed or cancelled is a RECEIVE and a PUTAWAY (its units and lots), in the shift containing the load's expected time. A load in a dock appointment (§19.1) takes the appointment's time, since booking sets its expected time.
  - **Outbound:** what is left to pick of each line of an open order (not picked, shipped, cancelled or on hold) is a PICK, in the last shift that starts before it is due: a live wave's cutoff, else the requested ship date. Packing is not counted (it has no task or standard yet).
  - **Counts:** each pending count, in the first shift of its day (units and lots at the location).
  - **Live putaway, moves and replenishments** (tasks already open), and anything late or without a time: the shift running now.
  - Work after the last shift of the period is left out; work in the period that no shift covers is reported as `unplacedHours`.
- **Required hours** = each piece's standard (§21.2, the one in use for its warehouse and kind; walking not counted) ÷ the expected utilization: `labor_plan_utilization` (85%), or `utilization` (5–100) for the what-if. The answer gives the last four weeks' actual utilization beside it.
- **Usual hours (baseline):** the standard seconds of tasks finished in the same hours on the same weekday in each of the last four weeks, averaged and divided by the same utilization: the work not yet known (orders still to come, replenishment). Shown beside the known work; the hours **needed** are the larger of the two.
- **Scheduled:** the workers assigned to the shift (§12) × its length less `shift_break_minutes` (30); per kind, how many of them may do it (their task kinds, §21.1). **People needed** = needed hours ÷ hours per worker, rounded up; the gap in hours and in people.
- **Web:** People → Labor → **Plan**: per day and shift the work by kind, known, usual and needed hours, workers with + and − for the what-if (worked out on the page), scheduled hours, people needed and the gap (short in red); a utilization field asks the server again. People → Shift schedule: a "Scheduled / needed" row with workers and people needed per shift each day.

## 22. Analytics and reporting (Group H)

The plan and decisions are in `roadmaps/group-h-analytics-reporting.md`. Built in the order H1 → H3, in one PR.

### 22.1 Standard KPIs (H1)

Each KPI is defined once, in `src/kpis/service.rs` (`DEFS`, decision D1), and **computed live** from its source records on every request (D2): one query returns the records in the range, each with a numerator and a denominator (for a median, its value), and they are put into the warehouse's local days, weeks (from Monday) or months in Rust. A week or a month is computed from its records, never by averaging days. Nothing is stored per day; an answer is kept in memory for `kpi_cache_seconds` (60; 0 = off), keyed by tenant, warehouse, range, grain and KPI, and cleared when a target changes.

| # | KPI | Value | Records |
|---|---|---|---|
| 1 | `dock_to_stock` | median hours from a receiving load's `actual_delivery` to each pallet's first PUTAWAY ledger row | pallets put away |
| 2 | `receipt_accuracy` | Σ lines as expected ÷ Σ lines, from receipt reports (§19.2) | receipts completed |
| 3 | `order_cycle_time` | median hours from order creation to ship confirmation: the latest `completed_at` of the completed SHIPPING loads its picked stock left on | orders SHIPPED |
| 4 | `on_time_shipment` | orders whose local ship day is on or before the requested ship date ÷ orders shipped with one | orders shipped |
| 5 | `fill_rate_line` | order lines whose **first** shipment carried all of `qty_ordered` ÷ lines shipped | lines, by first shipment |
| 6 | `fill_rate_unit` | units on each line's first shipment (capped at what was ordered) ÷ units ordered | the same |
| 7 | `order_accuracy` | orders shipped with no short pick task and no non-cancelled WRONG_ITEM RMA line ÷ orders shipped. A wrong item scan is refused at picking, so mispicks reach this only as returns. | orders shipped |
| 8–9 | `pick_rate_lines`, `pick_rate_units` | lines (units) on DONE PICK tasks ÷ their timed hours (`actual_seconds`, §21.2) | pick tasks finished |
| 10 | `inventory_accuracy_locations` | COUNTED cycle counts with no variance ÷ counts | counts submitted |
| 11 | `inventory_accuracy_units` | 1 − Σ |counted − expected| ÷ Σ counted | the same |
| 12 | `appointment_on_time` | arrivals within ±`appointment_grace_min` of the appointment ÷ arrivals (§19.1) | appointments arrived |
| 13 | `space_utilization` | positions used ÷ positions, from each day's snapshot (§20.2) | snapshots |

- **Days** are the warehouse's (`time_zone`): the range's local midnights are turned into UTC bounds, and each record's time back into its local day. Warehouse 0 is every warehouse, in the global zone. A range is at most 13 months; a bucket with no records has no value (not zero).
- **Targets:** `kpi_targets (warehouse_id, kpi, target, warning)`; a warehouse's row wins over warehouse 0's. Each series says `good`, `warning` (worse than the target, not the warning level) or `bad`, by the KPI's direction.
- **KPI_BELOW_TARGET (34):** once a day per warehouse, after its local midnight (job `KPI_TARGETS:{warehouse}` in `job_runs`, keyed on the day checked), each KPI with a target whose day was worse than its warning level (else its target) raises a Warning, `ref_id` = yyyymmdd × 100 + the KPI's number, so once per KPI and day.
- **API:** `GET /kpis?warehouseId&from&to&grain&kpi` (series with points, total, target and status), `GET /kpis/definitions`, `GET /kpis/{kpi}/definition`, `GET /kpis/{kpi}/records?warehouseId&day` (the drill-down), `GET/PUT /kpis/targets` (PUT: MANAGE_SETTINGS).
- **Web:** Reports → **KPIs** (`/kpis`): a tile per KPI for 7, 30 or 90 days with its status against the target; a tile opens its trend by day, week or month with the target line, its definition, and the records behind a day. **Targets** (MANAGE_SETTINGS) per warehouse or default. The dashboard shows four of them for the last 7 days.

### 22.2 Report library, saved views and schedules (H2)

- **Registry** (`src/reports/registry.rs`, D3): each report once, with its parameters (date, warehouse, select, bool, text, each with a default), its columns (`key`, label, kind: text, int, number, money, percent, fraction, date, datetime, bool) and the permission it needs. It runs the same function as its own endpoint; rows come back as objects keyed by column, so one engine chooses columns, sorts and exports. 15 reports: inventory valuation, the ledger (≤ 50,000 rows), adjustments, cost of goods shipped, returns, vendor returns, vendor accuracy, appointment on-time, dock utilization, yard dwell, labor performance, timesheets, velocity, space utilization and KPIs by day. The old report endpoints stay.
- **Relative dates:** a date parameter takes a date or `today`, `yesterday`, `today-N`, `week_start`, `month_start`, `last_month_start`, `last_month_end`, worked out in the warehouse's zone when the report runs. That is what makes a saved view worth scheduling.
- **API:** `GET /reports` (the ones the caller may run), `GET /reports/{id}/run?…params&columns&sort&desc&format=json|csv|xlsx` (XLSX through `rust_xlsxwriter`). Unknown parameters or columns are 400.
- **Views:** `report_views` (report, name, params, columns, sort, owner, shared). The owner changes or deletes one (deleting stops its schedules); a shared view is seen only by people who may run its report. `GET/POST /report-views`, `GET/PUT/DELETE /report-views/{id}`, `GET /report-views/{id}/run`.
- **Schedules** (D4): `report_schedules`: a view, CSV or XLSX, DAILY / WEEKLY (weekday) / MONTHLY (day 1–28) at a wall-clock time in a warehouse's zone, recipients as user ids. `next_run_at` is that time in UTC. The rules loop (every `polling_interval_min`) runs what is due, claiming each by moving `next_run_at` on first, so no run is sent twice. A run is made **as the owner**; each recipient is checked at every run and skipped when inactive, without an email address, or not allowed to run the report. Each run is a `report_runs` row (SENT, PARTIAL, FAILED or EMPTY; sent to; skipped); a FAILED first attempt is retried once 15 minutes later. `GET/POST /report-schedules` (`all=true`: MANAGE_SETTINGS), `PUT/DELETE /report-schedules/{id}`, `GET /report-schedules/{id}/runs`, `POST /report-schedules/{id}/send` (now), `GET /report-schedules/recipients?reportId` (names and whether each may see it; no email addresses).
- **Big files:** above `report_attachment_max_mb` (10) the file isn't attached: it is kept in `report_downloads` for 7 days and the email links to `/reports/downloads/{token}` on `PUBLIC_URL` (default the first `ALLOWED_ORIGINS` origin); with neither set it gives the path to open after signing in. `GET /report-downloads/{token}` gives it once, to a signed-in recipient of that run.
- **Web:** Reports → **Report library**: reports by category and saved views; parameters (dates as a day or relative), columns, sort; Run, CSV, Excel, Save as view (private or shared), Email on a schedule. **My schedules**: when each goes, last status, Send now, Change, Stop, and its runs.

### 22.3 Access for BI tools (H3)

- **Views** (D5, migration 0043): `rpt_inventory`, `rpt_ledger`, `rpt_orders`, `rpt_order_lines`, `rpt_shipments`, `rpt_receipts`, `rpt_tasks`, `rpt_items`, `rpt_locations`. Their columns are documented in `reporting-views.md` and checked against the views by a test; columns are only added, never renamed or removed without a new view name.
- **Reporting key:** role `reporting` (keys only: users can't be given it). The auth extractor refuses it on every path outside `/api/reporting`, as it does for carriers outside the portal. Other API keys may not read `/api/reporting`; a signed-in user may with MANAGE_INTEGRATIONS.
- **API:** `GET /reporting/$metadata` (views, columns, keys, KPI definitions), `GET /reporting/{view}?warehouseId&since&page&format=csv` (10,000 rows a page in key order; `nextPage`, or `X-Next-Page` for CSV; `since` on each view's change column), `GET /reporting/kpis`. Each key may make `reporting_requests_per_minute` (60; 0 = no limit) requests a minute, else 429. Pages are read whole, not streamed (KI-129).
- **Web:** Admin → Integrations: a key with role reporting, and what it may do.

## 24. Platform (Group J)

The platform carry-overs from the known issues (roadmap: `agent_docs/roadmaps/group-j-platform.md`).

### 24.1 Sessions: short-lived access tokens (KI-55)

- A sign-in gets an **access token** (JWT, `typ` "access", `access_token_minutes`, default 5) and a
  **refresh token** (random, stored hashed in `refresh_tokens`, one family per sign-in, with the
  device id for a handheld). Web refresh tokens last `refresh_web_hours`, mobile ones
  `refresh_mobile_days`.
- `POST /api/auth/refresh` rotates the pair; the new access token carries the user's current role.
  A rotated token presented again revokes its whole family (it was copied).
- A role change, deactivation, password or PIN change and "log out everywhere" revoke the user's
  refresh tokens, so access ends within `access_token_minutes`. Logging out revokes the family.
- Tokens without `typ` (the old 12-hour ones) are refused: **everyone signs in again once** after
  the upgrade. `JWT_EXPIRED_IN` and `JWT_MAXAGE` are ignored, with a warning in the log.
- The web client (`session.ts`) and the mobile client refresh on a 401 and retry once.

### 24.2 SSO signature check and webhook address blocking (KI-53, KI-46)

- The ID token's signature is checked against the provider's `jwks_uri` keys (RS256, ES256),
  cached and re-read once on an unknown `kid`. `OIDC_SKIP_SIGNATURE_CHECK=true` turns it off.
- Webhook URLs (`src/net_guard.rs`) may not resolve to loopback, private, CGNAT, link-local
  (incl. cloud metadata), unique-local or unspecified addresses, checked on save and at each
  delivery; the delivery connects to the checked address and never follows redirects.
  `ALLOW_PRIVATE_WEBHOOKS=true` allows them (on-premises installs). **Existing webhooks to private
  addresses stop being delivered** until that is set.

### 24.3 Retention and archiving (KI-48, KI-56, KI-62)

- Daily at `archive_run_hour`: history versions older than `history_retention_days`, and the ledger
  rows of lots no longer on hand older than `ledger_retention_days`, move to
  `<ARCHIVE_DIR>/<tenant>/<year>.db` (copied, verified by count and checksum, then removed).
- Delivery logs, sent or dead outbox rows (webhooks, receipts, pushes), report runs and spent
  refresh tokens are deleted after their `*_retention_days`.
- History and ledger APIs read the archive with `includeArchive=true`.
- KI-84: migration 0045 drops migration 0001's duplicate pallet history triggers.

### 24.4 Generated types and React Query everywhere (KI-59)

- `schema.ts` and `model.dart` are gone; web pages import `api-types.ts`, mobile screens
  `api_models.dart` (plus `lib/api_views.dart` for derived getters).
- The generator merges `allOf` (serde `flatten`) into one object and leaves null fields out of
  Dart `toJson`. Ids the server always sends are required (`value_type = i64`).
- Web data loading goes through React Query (`queries.ts` for shared queries such as
  `useWarehouses`). `legacyGuard.test.ts` and `legacy_guard_test.dart` fail if the old types,
  helpers, `api('GET'` inside a `useEffect`, or stray `fetch` calls come back.

### 24.5 Mobile push (KI-45)

- Optional: `FCM_CREDENTIALS` names a Google service account file (`FCM_API_URL` overrides the
  endpoint, for tests). Without it the in-app feed works as before.
- The app registers with `PUT /api/me/device` (needs `X-Device-Id`) into **`push_devices`**, one row
  per user and device. *Deviation from the roadmap:* it does not reuse `user_devices`, which holds
  one badge device per worker and is joined by the worker list.
- `GET/PUT /api/me/push-preferences`: exceptions, tasks and print jobs, each on or off.
- Pushes (title, short body, link; no warehouse data) go through `push_outbox` and are retried like
  webhooks up to `push_max_attempts`; a token FCM reports unregistered is removed. Signing out or
  revoked sessions clear the device's token.
- Triggers: a level-0 exception for its IN_APP subscribers, and a task assigned by a supervisor.
  Print jobs have no trigger yet (Group I hasn't landed).
- The Firebase plugin and project files are **not** in the app yet: they need the deployment's
  Firebase project. Until then the app uses `NoPushTokens` and the settings panel shows the
  preferences only.

### 24.6 Tenant admin (KI-54)

- A **control database** (`CONTROL_DATABASE_URL`, default `control.db` next to the main database;
  migrations in `migrations_control/`) lists tenants, platform admins and a `platform_audit` log.
  `TENANTS` entries are added to it at startup; after that, tenants come from it.
- **Platform admins** are created with `open-wms --create-platform-admin <username>` (password from
  `PLATFORM_ADMIN_PASSWORD`), which prints a TOTP secret once. Sign-in (`POST /api/platform/login`)
  needs the password and a fresh 6-digit code (RFC 6238, ±1 step, no reuse); five failures lock the
  account for 15 minutes. Their token has `typ` "platform", lasts an hour, lives in an HttpOnly,
  SameSite=Strict cookie scoped to `/api/platform`, and is refused by every tenant API; tenant
  tokens are refused by the platform API.
- `/api/platform` (outside tenant selection): list tenants (status, database size, active users,
  last activity; never their data), create one (a new SQLite file in `TENANT_DATA_DIR` or a given
  URL, migrated, with a first admin who gets an invitation link `/invite/<token>?tenant=<code>`,
  emailed when SMTP is set up), suspend and resume. All without a restart.
- A **suspended** tenant's requests get 503 `SUSPENDED` ("This organization is suspended") and its
  rules engine and outboxes pause. The default tenant can't be suspended.
- Tenant pools other than the default close idle connections after `TENANT_IDLE_MINUTES`
  (default 30) and reopen on the next request.
- The web console is at `/platform`: its own sign-in, no navigation bar.

### 24.7 Postgres port (KI-60): groundwork only

- Done: inserts that need the new id use `RETURNING id` (64 converted from `last_insert_rowid`).
  `src/tests/sql_guard.rs` keeps a per-file count of SQLite-only SQL that may only go down
  (`the_baseline_is_current` fails when a number can be lowered); 142 remain in 38 files.
- **Not done:** Postgres migrations, choosing the engine from `DATABASE_URL`, a CI job on both
  engines, and the SQLite to Postgres copy tool. SQLite remains the only engine.

## 25. Warehouse layout (L1 + L2)

The visual layout tool designed in [visual_warehouse_layout_tool.md](visual_warehouse_layout_tool.md), roadmap [roadmaps/layout-tool.md](roadmaps/layout-tool.md). §18–§24 are kept for Groups C–J. Built here: L1 (the plan editor) and L2 (locations generated from the plan), in one change. Code: `src/layout/` (model, generate, check, service, migrate) and `client/frontend/src/layout/`.

### 25.1 Versions and drafts
- **Tables** (migration 0026): `layout_versions` (per warehouse: `version`, `status` DRAFT / PUBLISHED / ARCHIVED, `units` FT or M, floor width, depth and clear height, `note`, `based_on`, `revision`, who published and when); `layout_objects` (per version: `object_key`, `kind`, `name`, `x`, `y`, `rotation` 0/90/180/270 clockwise, `width`, `depth`, `height`, `region`, `props` JSON); `layout_templates` (saved shapes per warehouse). One draft and one published version per warehouse (partial unique indexes).
- **Units:** sizes are integer millimetres; `units` only says how they are shown (feet by default, the `layout_units` setting). The old floor map's units are inches: 1 old unit = 1 inch = 25.4 mm.
- **Object kinds:** ZONE, RACK_RUN, SHELF_UNIT, FLOOR_BLOCK, AISLE, DOCK_DOOR, STAGING_LANE, QUARANTINE_AREA, WALL, COLUMN, and SPACE (a hand-made location placed on the plan, `props.storageId`). Zones are rectangles for now (KI-88).
- **Flow:** `POST /warehouses/{id}/layouts/draft {fromVersionId?}` copies the published version, or the given one (rollback is always through a new draft), or starts an empty 100 × 60 ft floor. 409 if a draft exists. `PUT /layouts/{id}/objects` replaces the draft's objects and floor; it sends the `revision` it read, and a stale one is a 409 (someone else saved). `DELETE /layouts/{id}` discards a draft (409 for any other status). Objects keep their `object_key` through copies, which is what keeps a location's row from version to version.
- **Who:** anyone may view (`GET /warehouses/{id}/layouts`, `GET /layouts/{id}`); everything else needs MANAGE_SETTINGS.

### 25.2 Generated locations
A rack run, shelf unit, floor block, staging lane or quarantine area makes `storage_space` rows when published. A location's identity is (warehouse, `layout_object_key`, `bay`, `level`, `position`), new columns with a unique index; `pos_x/y/z`, `access_x/y` (mm) and `capacity_type` are filled too.
- **Racks and shelves:** bays × levels × positions; back to back doubles them (side A faces the front, side B the back; position = (side − 1) · positions + p). `countFrom` END numbers bays from the far end. Level heights are the ones given, then the rest split evenly. Racks are RACK / PALLET, shelves SHELF / CASE; capacity is per position.
- **Floor blocks:** rows × columns (bay = column, position = row), FLOOR, capacity = stack.
- **Lanes and quarantine areas:** one location each (bay = level = position = 0), CROSS_DOCK (or FLOOR when `crossDock` is false) and QUARANTINE.
- **Naming:** each customer's own template (L-D9), e.g. `{aisle}-{bay:02}-{level}{pos}`, with `{name} {aisle} {side} {pos} {position} {bay} {level} {row} {col}` and an optional `:width` pad. A rack, shelf or floor block without one can't be published. The scan code template defaults to the name.
- **Region and temperature:** the object's own, else the zone its centre is in.
- **Limits:** 20,000 locations per object, 100,000 per layout, 5,000 objects.
- A generated location can't be edited on the storage page (`PUT /warehouses/{id}/storage/{sid}` → 400 "… is made by the warehouse layout").

### 25.3 Check and publish
- `POST /layouts/{id}/check` returns the problems and the location diff without changing anything. Errors: duplicate keys, unknown kinds, bad sizes or rotation, objects off the floor, overlapping solid objects (or a solid object in an aisle), aisles narrower than `layout_min_aisle_width` (1800 mm), dock doors with no dock or a blocked 3 m approach, links to a dock or location twice, missing naming templates, a back-to-back run whose template has no `{side}` (each side numbers its positions from 1), too many locations, and generated names or scan codes that are blank or clash with each other or with other locations in the warehouse. Warnings: a rack without a height, a dock door not on a wall, racks with no aisles (`NO_AISLES`), and aisles that don't all reach each other (`AISLES_NOT_CONNECTED`: aisles that don't meet, or a one-way aisle into a dead end) (§25.9).
- **The diff:** added, changed (name, scan code, region, type, capacity, size, temperature or position), removed (with what holds each one), and unchanged. A retired row that comes back is reactivated, keeping its id.
- **In use** (a location can't be removed): lots in stock, open tasks from or to it, an active LOCATION hold, a pending cycle count, an active pick face, an open kit work order assembling there.
- `POST /layouts/{id}/publish`: 400 with the first problem and the count; 409 naming the locations in use ("R-7 (2 lots)"). Otherwise, in one transaction: removed locations are retired (`active` false), the rest inserted or updated, linked docks and SPACE locations get their `map_*` (inches) and `layout_object_key`, the walk order is filled from the aisles (§25.9), the old published version is ARCHIVED and the draft PUBLISHED. Then the **`layout.published`** webhook event carries the version and the diff counts.
- **Docks** are linked only (`props.dockId`): publishing never creates or removes a dock. A dock whose door left the plan loses its map position.

### 25.4 The old floor map
- At startup each warehouse with a `warehouse_layouts` row and no versions gets a PUBLISHED version 1 (FT, "Moved from the floor map"): placed locations become SPACE objects and placed docks DOCK_DOOR objects (with `docks.layout_object_key` set). `warehouse_layouts` is kept but no longer read (KI-89).
- `GET /warehouses/{id}/layout` reads the size from the published version (in inches) and adds `layoutVersionId`; each location adds its `layoutObjectKey`. `PUT /warehouses/{id}/layout` sets the published version's floor size (creating version 1 when there is none), 409 if an object would end up off the floor.

### 25.5 Export, import, templates
- `GET /layouts/{id}/export` (MANAGE_SETTINGS) gives `{format: "open-wms-layout", formatVersion: 1, units, floor…, objects}`. `POST /warehouses/{id}/layouts/import` makes a draft from one, with new object keys and no dock or location links (400 for another format, 409 if a draft exists).
- `GET/POST /warehouses/{id}/layout-templates`, `DELETE /layout-templates/{id}`: saved shapes for the palette (409 for a duplicate name; dock and location links aren't saved).

### 25.6 Web
`/warehouse/:id/layout`, linked from the warehouse page and its floor map.
- **View:** the published plan (or any older version from the version menu), each generating object shaded by how full its locations are.
- **Edit** (MANAGE_SETTINGS): "Edit layout" opens a draft. A palette of built-in shapes (rack run, back-to-back run, shelf unit, floor block, one- and two-way aisle, dock door, staging lane, quarantine area, zone, wall, column) plus saved ones: click then click the plan, or drag. Drag to move, corner handles to resize, R to rotate, arrows to nudge (6 in or 100 mm; Shift for 10×), Delete, Ctrl+C / Ctrl+V, Ctrl+Z / Ctrl+Shift+Z (a drag is one step). Pan by dragging the floor, zoom with the wheel or the buttons; everything snaps to the step.
- The properties panel edits the selected object in the warehouse's units, including bays, levels, positions, back to back, level heights, the templates, and a preview of the first and last location names with the count. With nothing selected it edits the floor size, units and the version note.
- Save, Check (problems are listed, red on the plan, and select their objects when clicked; the diff below), Publish (checks, then confirms with the diff), Discard, Export and Import.
- The 3D view is §25.8 and pick paths §25.9.

### 25.7 Live overlays (L4)
`GET /warehouses/{id}/layout/overlay?kind&period` (any user; VALUE needs VIEW_FINANCIALS, 403 otherwise; 400 for an unknown kind or period) returns one value per location, `{storageId, name, objectKey, value, label, level}`, and the same rolled up per layout object, `{objectKey, value, label, level, locations}`, with the `unit`, the largest location value (`max`) and `generatedAt`. A location belongs to the object that generated it, or to the SPACE object it is placed as. Levels are NONE, OK, WARN and ALERT; an object takes its worst location's, except for occupancy.

| Kind | Value per location | Object | Levels |
|---|---|---|---|
| OCCUPANCY | % of pallet places used (outermost pallets of STORED lots, as on the floor map); every location with a capacity | overall % (used ÷ capacity) | ALERT full, WARN ≥ 85%, by the object's overall % |
| EXPIRY | days to the earliest best-by date of the stock there | the lowest | ALERT ≤ 0 days, WARN within `best_by_date_warning_days` (7) |
| ACTIVITY | PICK ledger rows from it in the last 24 hours (`period=24h`, default) or 7 days (`7d`), with the units | sum | none: a heat map |
| TASKS | open tasks from or to it, plus NEW exceptions about something there: a lot (codes 1, 6, 16, 17), a short-picked task (14) or a cycle count (12) | sum | ALERT with an error exception, WARN with a warning, else OK |
| HOLDS | lots on hold there (any scope, `lot_holds_v`), with the reasons | sum | ALERT |
| TEMPERATURE | lots whose item's range doesn't include the location's temperature | sum | ALERT |
| VALUE | quantity × the lot's cost under the warehouse's method (`lot_costs_v`); lots without a cost are counted in the label | sum | none: a heat map |
| REPLENISHMENT | a pick face's on-hand as % of its max (B6) | the lowest | ALERT empty, WARN at or below its min |

"In stock" for expiry, holds, temperature and value means not SHIPPED, EXPIRED or REMOVED. Web: on the published version an **Overlay** menu (Occupancy by default, or None) and a period for pick activity; the plan shades each object (occupancy and pick faces fill it from the bottom like a gauge, activity and value tint it relative to the busiest object, the rest tint it by level), a legend sits under the plan, and it refreshes every 30 seconds. With nothing selected the panel counts the locations at each level; a selected object lists its locations, worst first (the first 50).

### 25.8 3D view (L3)
- **Where:** the layout page's **2D plan / 3D view** switch, for any version and any user. three.js through `@react-three/fiber` and drei (L-D7) loads only when 3D is opened: `layout/View3D.tsx` is its own chunk, so the main bundle doesn't grow.
- **The model** (`layout/geometry3d.ts`): every location is a box, worked out from the plan exactly as the server generates it (`generate.rs`): the same bay, level and position numbers (side B of a back-to-back run continues after side A), the same place and the same name. A rack's levels stack by their level heights. Racks, shelves, floor blocks and lanes are drawn as boxes. Walls and columns stand to their height, or the clear height (9 m without one). Zones and aisles lie flat on the floor, and dock doors stand as panels. All the locations are one instanced mesh (one draw call), and each object's boxes are kept until the object changes: 50,000 locations are worked out in about 60 ms.
- **Looking:**
  - Orbit, pan and zoom.
  - **Walk:** first person at eye height (1.7 m). Click to look with the mouse, W A S D to move, Shift to go faster, Esc to stop.
  - A **levels** slider hides the levels above the one chosen.
  - Objects are labelled with their names (up to 80 objects).
- **Overlays** (§25.7) colour each location by its own value. Heat maps fade from the floor colour to the full colour with the value. Locations without a value are grey. With no overlay, boxes take their object's colour.
- **Clicking:**
  - A location selects its object and shows the location: its name, bay, level and position, and the overlay's label. On the published version, *Open the location* goes to `/warehouse/:id/storage?storage=<id>`, which now opens that location's details. In a draft it says the location is made on publishing.
  - A selected object is outlined, and its boxes are brightened, not recoloured, so an overlay stays readable.
- **Simple edits (L-D14):** in a draft, drag a selected object across the floor (snapping as on the plan; one drag is one undo step), R to rotate, the arrows to nudge. The properties panel works as on the plan. Placing, resizing and deleting with the mouse stay on the 2D plan.
- No WebGL: the 3D view says so and the 2D plan still works.

### 25.9 Pick paths (L5)
- **The aisle graph** (`layout/paths.rs`), worked out from the published version whenever it is needed; it is small (aisles, where they meet, and the stops), so nothing is stored (L-D17).
  - An aisle's centre line runs along its longer side.
  - A **one-way** aisle is walked from the start of that line to its end: along the object's width from 0 when it is wider than deep, otherwise along its depth. The plan's arrow shows the direction.
  - Aisles that touch or overlap meet where their centre lines cross. For a T, it's where one line would reach the other.
  - A location joins the nearest aisle at its access point (the middle of its face). The step between the access point and the centre line counts both ways.
  - A location from the old floor map, with no position, uses the centre of its map rectangle (inches converted to millimetres).
  - Walks are shortest paths (Dijkstra). Without aisles, or where one-way aisles leave no way through, a walk is the straight line.
- **The walk order:** publishing fills `pick_sequence` for the plan's locations with a serpentine.
  - It starts from the floor's corner and takes the nearest next aisle each time. Two-way aisles are entered at either end; one-way aisles only at their start.
  - Each aisle is walked end to end. Its locations come in the order they are passed, lower levels first, then by name.
  - Picks already sort by region, then `pick_sequence`, so pickers' task lists follow it with no other change.
  - A layout without aisles leaves `pick_sequence` as it was. The publish result counts the locations given a walk order (`walkOrder`).
- **The route call:** `POST /warehouses/{id}/layout/route`, with floor work. The body gives one of `waveId` (its open pick tasks), `taskIds` or `storageIds`.
  - Tasks at the same location are one stop. There are at most 1,000 stops.
  - The order starts at the first stop in walk order. It is built by nearest neighbour, then improved by 2-opt; reversing a stretch counts its one-way walks backwards.
  - If the result isn't shorter than the current walk order, the walk order is kept, so a route is **never longer than the walk order**.
  - The response has the stops in order, then any not on the plan. It also has the path as floor points, its length, the walk order's length for comparison, and whether the walk follows aisles.
- **Web:** on the published version, users with floor work get a **Route** picker of open waves (planned, released, picking).
  - The route is drawn on the plan with numbered stops, and as a line on the floor in 3D. It refreshes every 30 seconds.
  - The side panel gives the stops, the length, and how much shorter it is than the walk order.

## 26. End-to-end tests (Group K)

The plan, decisions and status are in `roadmaps/group-k-e2e-testing.md`; how to run and write
tests is in `e2e/README.md`. The conventions the product code has to keep:

- **What runs:** the production Docker image with its migrations and demo data, on a compose stack
  with Mailpit and a webhook catcher (`e2e/docker-compose-e2e.yml`). Browser tests are Playwright on
  Chromium (`e2e/tests`); the handheld's floor flows are Flutter `integration_test` on a desktop
  build (`client/mobile/integration_test`). Both run in CI on every PR.
- **Signing in:** `DEMO_PASSWORD` sets every demo user's password when `SEED_DEMO_DATA` loads the
  demo into a fresh database, and `INITIAL_ADMIN_PASSWORD` creates `admin` in a database with no
  users (the `beta` tenant). Neither changes an existing database.
- **Background work on demand:** `POST /api/rules/run` (MANAGE_SETTINGS; Settings → Run rules now)
  runs the periodic rules; velocity and space have their own run routes. Tests never wait for a timer.
- **Accessible names are the selectors.** Every control needs a name a screen reader would read
  (a label, or `aria-label` for icon buttons and table-cell inputs); tests find controls by role and
  name, not by test ids or CSS. axe runs on every menu page and fails on serious or critical issues.
- **The menu is the contract.** The smoke, roles and axe specs read `NavBar.tsx`'s `SECTIONS`. An
  entry's `needs` must match the route's `RequirePermission` and the server's check: a page a role
  can't open says "Not available", and a tab the server refuses isn't offered.
- **Cookie first:** the server reads the `token` cookie before an `Authorization` header, so a test
  client that should act as someone else must start without the browser's cookie.
- **No test writes to a database file.** Data is made through the API (factories), with unique
  names; the demo data is read, not relied on to stay unchanged, except the parts one spec owns.
