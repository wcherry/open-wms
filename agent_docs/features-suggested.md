# Suggested Features & Improvements

These suggestions are ordered by how much value they unlock given where the app is now. The schema already anticipates many of them (tables with no code), which keeps them cheap to build. Open GitHub issues are cross-referenced as `#n`. Defect fixes are listed in [known-issues.md](known-issues.md) and referenced here as `KI-n`.

## Phase 0: Stabilize what exists ✅ done

The best return comes from finishing the half-built flows, before adding new surface area. **All six items are done**: they were carried out as T1–T39 in [fix-tasks.md](fix-tasks.md) (PRs #11–#20). The task each item maps to is noted after it.

1. **Fix the floor-worker loop end to end.** This covers badge login, the worker profile, clock in/out and timesheets (KI-1 to KI-6). *Done: T6–T11; the decision is in [design.md §12](design.md#12-decision-one-punch-model-and-one-schedule-model-t6-ki-20).* It is the only mobile journey and is entirely broken right now. Decide on a single punch store (`timeclock`, or `shift_workers` with nullable clock columns) and a single schedule model (`shifts` + `shift_workers`, or `schedules`).
2. **Make SQLite a first-class target.** Replace the MySQL-isms, port `sql/sqlite/0001_schema.sql` so it really runs, adopt `sqlx migrate` (`migrations/`), and commit `.sqlx/` offline data so the Docker build works (KI-36, KI-37). *Done: T1, T2, T5.*
3. **Add a backend test harness.** Use `#[actix_web::test]` with an in-memory SQLite pool, seeded from the migrations. Start with the handlers listed as ❌ in the feature index. A smoke test per endpoint would have caught most of the P1 issues. *Done: T3, T4 (`src/tests/`).*
4. **Harden auth.** Tighten CORS to a configured origin list. Make the cookie `HttpOnly`/`Secure`/`SameSite`. Honour `JWT_EXPIRED_IN`. Return a generic message for login failures. Require admin for `/register`. Add a lockout for badge PINs and write to `auth_events` (KI-21 to KI-26). *Done: T17–T21.*
5. **Remove the duplicate storage code** from `warehouses` and finish the Swagger coverage (KI-32, KI-33). *Done: T33, T34.*
6. **Use one error envelope** (`{status, message, code}`) everywhere, and replace `expect()` on input with 400 responses (KI-28, KI-34). *Done: T29, T35.*

## Phase 1: Complete the core WMS workflows (done)

All ten are implemented (design.md §13; tests in `src/tests/workflows.rs`). The status after each feature names what was built.

| Feature | Why | Builds on |
|---|---|---|
| **Receiving workflow** (mobile + web) | ✅ Web: Receive and Put away on the load dialog. Mobile: the Receive screen (scan pallet → receive → suggestion → scan location). `GET /pallets/scan/{code}` says what to do next.<br> Scan the pallet, then receive it (lots go to RECEIVED and `actual_delivery` is set), then get a putaway suggestion and scan the storage location to confirm. This is the core WMS loop. | `scan_pallet_for_load`, `receive_pallet_for_load` (KI-8), `compute_storage_location_for_lot` (finish `find_next_available_storage_location_in_region`) |
| **Putaway & location assignment** | ✅ `receiving::suggest_putaway`: capacity, temperature and size checks, region preference, exception code 4 when nothing fits.<br> Fill `lots.storage_id`. Respect item temperature range vs. location temperature, and the dimensions. | `items.temperture_*`, `storage_space.*` |
| **Load lifecycle & status transitions** | ✅ `loads::status::LoadStatus`, `PUT /loads/{id}/status`, receiving and shipping paths, migration 0006 maps the old statuses.<br> Define a status enum (`SCHEDULED` → `IN_TRANSIT` → `AT_DOCK` → `UNLOADING` → `COMPLETED`). Add endpoints to advance a load. Set `actual_delivery`/`completed_at`. The overdue rule then works correctly. | `loads.status`, `completed_at` index |
| **Load creation UI** | ✅ `CreateLoadModal` with CSV/ASN import (`loadCsv.ts`).<br> Today a load can only be created through the API with JSON. A web form (with a CSV/ASN import) is needed. | `POST /load`, `ReceiveDetailsModal` |
| **Shipping / picking** | ✅ `picking`: FEFO allocation with shortages, confirm onto an outbound pallet (splitting lots), cancel; completing the load ships the lots.<br> Pick lists by FEFO (first-expired-first-out) from `lots.item_best_by_date`, pallet build, load out. | lots, `SHIPPING` loads |
| **Maintenance issues UI** | ✅ `MaintenancePage` (list, report with photo, assign, resolve) and the mobile Report Issue screen; photos in `maintenance_photos`.<br> The `/maintenance` page is a placeholder. Fix the SQL (KI-7) and add list, create, assign and resolve, plus a mobile "report issue" with photo. | `maintenance_issues` |
| **Dock & layout management** | ✅ `docks` module (CRUD, soft delete) and the SVG floor map on the warehouse page.<br> CRUD for docks. Use `warehouse_layouts` for a visual floor map of storage regions. | `docks`, `warehouse_layouts` |
| **Schedule by load page** (#2) | ✅ `schedules::build_schedule_for_loads` saves to `schedule_pallets`; `LoadSchedulePage` at `/schedule/loads`.<br> Show the load schedule with the workers assigned to unload/load each one. Finish `build_schedule_for_loads` and persist to `schedule_pallets`. | `build_schedule_for_loads`, `ScheduleLoad`, `schedule_pallets` |
| **Worker schedule editing** | ✅ Click a cell for Shift 1/2/3/Off, drag a shift to move it, Copy previous week.<br> Create, copy-week and drag-assign shifts on the weekly grid. | `SchedulePage`, `shifts`, `shift_workers` |
| **Settings editor** | ✅ `PUT`/`DELETE /settings` with validation and an immediate reload; `SettingsPage` edits global values and per-warehouse overrides.<br> Edit global and per-warehouse settings in the UI, with a hot reload of `AppState.settings` (use `RwLock` or re-read on change). | `settings` |

## Phase 2: Operational intelligence (done)

All seven are implemented (design.md §14; tests in `src/tests/operations.rs`). The status after each feature names what was built.

| Feature | Notes |
|---|---|
| **More rules** | ✅ `rules/operations_rules.rs`: codes 5 low stock, 6 temperature mismatch, 7 missed clock-in, 8 dock over capacity, 9 dock idle, 10 not put away, 11 empty load; settings for each threshold (design.md §14.1).<br> Low stock (`safety_stock_qty`, then raise a reorder exception), temperature mismatch (lot stored outside the item's range), a worker didn't clock in for a scheduled shift, a dock idle or over capacity, lots received but never put away, loads with no pallets. Each needs a documented exception code. |
| **Exception code enum & richer resolve actions** | ✅ `ExceptionCode` with names and `GET /exceptions/codes`; `exceptions/actions.rs` offers per-code actions (dispose, reschedule, cancel, use dock N, put away, move lot, mark absent, start work, accept count, recount) that make the change (design.md §14.2).<br> Replace the bare integers with an enum. Offer actions that depend on the code, for example "reschedule load", "mark lot expired/dispose", "move to dock N". Let actions trigger domain changes. |
| **Notifications** | ✅ `notifications`: per-user subscriptions by warehouse and level; in-app feed (web page, nav badge, mobile card, polled), email (SMTP) and webhook (admins), with delivery records and a test button. Real mobile push is KI-45.<br> Push (mobile), email or webhook when a level-0 exception is raised. A per-user subscription by warehouse. |
| **Dashboard / landing page** | ✅ `GET /dashboard` and the landing page tiles, next loads and open exceptions.<br> `/` is empty today. Show KPIs: open exceptions by level, today's inbound/outbound loads, dock utilization, inventory near expiry, workers on shift. |
| **Reports & printables** | ✅ `ReportsPage`: pallet and location labels, worker badges, inventory valuation (`items.unit_cost`, CSV), timesheet CSV, manifest/BOL (`GET /loads/{id}/manifest`).<br> `/reports` is a placeholder. Add pallet and location labels (the `BarCode`/`QRCode` components already exist), worker badge printing, inventory valuation, timesheet export (CSV), and a load manifest/BOL. |
| **Cycle counting** | ✅ `cycle_counts`: manual and automatic scheduling (`cycle_count_interval_days`), blind counting on the web, variances to code 12 with accept/recount actions.<br> Scheduled counts per location. Variances go to exceptions. |
| **Audit history** | ✅ Migration 0007 triggers for pallets, lots and loads; every write to them sets `updated_by`; `GET /history/{entity}/{id}` and the History section of the load dialog.<br> Finish the `pallets_history` triggers in SQLite syntax and extend them to lots and loads. Fill `created_by`/`updated_by` everywhere (#5). |

## Phase 3: Platform & integration

| Feature | Notes |
|---|---|
| **Docker & deployment** (#4) | A `docker-compose.yaml` (app + volume for SQLite, or Postgres), an image that includes the frontend build, a health check, and GitHub Actions CI (cargo test/clippy, frontend build, flutter analyze). |
| **SSO** (#3) | OIDC (Azure AD/Google/Okta) for office users. Keep badge+PIN for the floor. |
| **Proper RBAC** | Roles such as admin, supervisor, receiver, picker, maintenance and HR, with permissions on each route. The project began as a copy of a "permissions" project (see history), so that model could be brought back. |
| **Multi-tenancy** | `tenant_id` is already in the JWT claims. Add `tenant_id` to the tables, or use one DB per tenant. |
| **Database portability** | Abstract over SQLite and Postgres (sqlx `Any`, or feature flags) for production scale. Move business settings to typed config. |
| **ERP / integration APIs** | Finish `PATCH /items/` bulk sync, add ASN (advance ship notice) import for inbound loads, webhooks for load and receipt events, and carrier integration using `companies.is_carrier` + `container_details`. |
| **Container/trailer & driver check-in** | The `container_details` and `container_loads` tables exist. Add a gate check-in kiosk/mobile flow that captures the plate, driver and license. |
| **Generated API client** | Generate the TypeScript types and Dart models from the utoipa OpenAPI spec instead of the hand-written `schema.ts`/`model.dart`. |
| **Mobile hardening** | Persist settings and the token (secure storage), use real device ids, support offline scanning with a sync queue, and add a "Get next task" work queue (a TODO in `service.dart`). |
| **Frontend modernization** | Finish the move to MUI v5, fix NavBar collapse/expand and styling (#1), add React Query for data fetching, add route guards, and migrate CRA to Vite. |
| **i18n / time zones** | The `time_zone` and `country_code` settings exist but aren't used. All times are UTC today, and shift times are hard-coded. |
