# Architecture

## 1. System overview

```mermaid
flowchart LR
  subgraph Clients
    W[React Web Admin<br/>client/frontend]
    M[Flutter Mobile App<br/>client/mobile]
    S[Swagger UI<br/>/swagger-ui/]
  end

  subgraph Server["open-wms (single Rust binary)"]
    H[Actix-web HttpServer<br/>:8080]
    A["/api scope<br/>11 feature modules"]
    F["Static file handler<br/>/{filename:.*} → CLIENT_PATH"]
    R[Rules Engine<br/>tokio background task]
    ST[(AppState<br/>pool + config + settings)]
  end

  DB[(SQLite<br/>DATABASE_URL)]

  W -- "fetch /api/* (cookie: token)" --> H
  M -- "http /api/* (Cookie header)" --> H
  S --> H
  H --> A
  H --> F
  A --> ST
  R --> ST
  ST --> DB
```

Open-WMS is a **modular monolith**. A single Actix-web process does three jobs:

1. It serves the JSON REST API under `/api`.
2. It serves the compiled React SPA from `CLIENT_PATH` (default `./client/frontend/build/`) through a catch-all GET route.
3. It runs a **periodic rules engine** as a detached Tokio task. The engine scans the database and raises *exceptions*: operational alerts that humans resolve.

The Flutter mobile app is a separate client for warehouse floor workers (badge login, clock in/out, scanning). It talks to the same API.

## 2. Runtime & startup (`src/main.rs`)

1. Load `.env` (`dotenv`) and initialise `env_logger` (default level `info`).
   With `--generate-clients` it instead writes the TypeScript and Dart API types and exits (design.md §15.8).
2. `Config::init()` reads env vars (see §7).
3. For each tenant (the `default` tenant from `DATABASE_URL`, plus `TENANTS`), `open_tenant` creates the `SqlitePool` (`max_connections = MAX_DB_CONNECTIONS`, default 200), runs the migrations (demo data only in `default`) and loads its settings into its own `AppState` (design.md §15.4). The states go in a `TenantRegistry`.
4. `load_settings()` reads the whole `settings` table into a `HashMap<warehouse_id, HashMap<name, value>>`. It is held in an `Arc<RwLock<…>>` shared by every copy of `AppState`, and reloaded before each rules run and by `POST /api/settings/reload` (admin).
5. Build `AppState { pool, config, settings }`. It is `Clone` and shared through `web::Data`.
6. Spawn one rules loop per tenant: `run_perodic_rules()` runs, then the task sleeps `POLLING_INTERVAL_MIN` minutes. Each pass also runs the **daily jobs** that are due (`rules/daily.rs`: VELOCITY at `abc_run_hour`, SPACE at `space_snapshot_hour`, UTC), once a day each, remembered in `job_runs` across restarts (design.md §20).
7. Start `HttpServer` on `0.0.0.0:PORT` with permissive CORS (any origin, method and header, plus credentials) and the request `Logger`.

Route registration order inside `/api`: auth, companies, exceptions, inventory, maintenance, mobile, loads, settings, storage, warehouses, workers. The `/api` scope is wrapped, outermost first, by `legacy_routes::rewrite` (deprecated singular paths), `tenancy::select_tenant` (puts the request's tenant `AppState` in front of the default one) and `mobile::work::replay` (offline replay by device and request id); it has a JSON 404 default service. Other routes: `/healthcheck` (see known issues), `/swagger-ui/{_:.*}` and `/api-docs/openapi.json`.

## 3. Backend module layout

```
src/
├── main.rs          # bootstrap, server, route wiring, static files
├── config.rs        # env → Config
├── common.rs        # AppState, DbPool/DbError/IdResult, ServiceError, settings helpers,
│                    #   week/date helpers, warehouse time zones and shift windows, bucket/bucket_map
├── tenancy.rs       # one database per tenant: registry and tenant-selecting middleware (§15.4)
├── sso.rs           # OpenID Connect single sign-on (§15.3)
├── sql.rs           # SQL fragments that differ between SQLite and Postgres (§15.10)
├── codegen.rs       # TypeScript/Dart types from the OpenAPI document (§15.8)
├── integrations/    # webhooks (HMAC-signed events), ASN import, carriers (§15.6)
├── gate/            # truck and driver check-in/out (§15.7); matches arrivals to dock appointments
├── appointments/    # dock appointments (§19.1): hours, closures, availability, booking, arrival, no-shows, reports (service.rs); the carrier portal (carrier.rs); carrier users and invitations (accounts.rs)
├── labels/         # receiving labels (§19.4): SSCC LPNs at the dock, GS1-128 label data, ZPL, GS1 scans of LPNs (service.rs); routes (mod.rs)
├── velocity/       # ABC velocity (§20.1): pick lines, units, value per SKU from the ledger, classes, locks, the report, face min/max suggestions (service.rs); routes (mod.rs)
├── space/          # space utilization (§20.2): positions, cube and weight by location and group, daily snapshots, REGION_NEARLY_FULL (service.rs); routes (mod.rs)
├── slotting/       # slotting (§20.3): travel cost, fit, runs of swaps and moves, applying them as MOVE tasks a leg at a time, faces following stock, the CSV import (service.rs); routes (mod.rs)
├── yard/           # yard management (§19.3): spots, trailers placed at check-in, drop and hook, YARD_MOVE tasks and their confirm, trailer state from loads, detention, the dwell report (service.rs); routes (mod.rs)
├── returns/        # returns (§18): RMAs, returns receiving and arrivals without one (rma.rs), dispositions, regrades, refurbish, the returns report (disposition.rs), return to vendor on its own load (vendor.rs), recalls with trace, activation, recovery and closing (recalls.rs); routes (mod.rs)
├── kpis/           # standard KPIs (§22.1): definitions, live queries by local day/week/month, cache, targets, the daily KPI_BELOW_TARGET check (service.rs); routes (mod.rs)
├── reports/        # report endpoints and helpers (mod.rs); the report registry, runs, CSV/XLSX (registry.rs); saved views, schedules, runs and downloads (schedules.rs); their routes (library.rs) (§22.2)
├── reporting/      # the read-only reporting API for BI tools over the rpt_ views, with the per-key rate limit (§22.3)
├── receipts/       # receiving with discrepancies (§19.2): counted receipts, damage splits and holds, unexpected stock, photos, the receipt report (CSV, HTML), vendor email with retries, vendor accuracy (service.rs); routes (mod.rs)
├── inventory/ledger.rs # the inventory ledger: every stock change goes through ledger::record (§16.1)
├── inventory/uom.rs # units of measure and GTINs; quantities converted to base units at the API edge (§16.2)
├── adjustments/ # stock adjustments with reason codes, approval, photo and report (§16.3)
├── quality/ # holds (lot_holds_v), QC rules, QC on receipt and inspections (§16.4)
├── moves/ # moves within a warehouse, MOVE/REPLENISH tasks (§16.5)
├── transfers/ # transfers between warehouses on shipping and receiving loads (§16.5)
├── replenishment/ # pick faces, min/max and urgent REPLENISH tasks (§16.6)
├── containers/ # LPNs (SSCC-18) and nested containers on the pallets table (§16.7)
├── serials/ # serial tracking: registration, receipt, moves, picks, ship, lookup, count (§16.8)
├── kitting/ # bills of materials and kit work orders (build, break) (§16.9)
├── costing/ # costing methods (STANDARD, FIFO, AVERAGE), lot costs, running averages (§16.10)
├── orders/          # customer orders, load planning; order status follows load lines and picks (§17)
├── packing/         # carton types, cartonization, SSCC, pack verification, weight check (§17.4)
├── shipping.rs      # the shipment notice (shipment.confirmed) of a completed load (§17.5)
├── tasks/           # work_tasks, the one model of floor work (§21.1): every kind in one queue (floor.rs: RECEIVE, PUTAWAY, COUNT kept in step, scoring, events, hold, bulk, workers); pick tasks follow their picks (service.rs, §17.3)
├── labor/           # labor productivity (§21.2): standards (engineered, historical), settling finished tasks (standard and actual time), indirect work, performance and utilization, the live view, idle workers; the labor plan per shift (§21.3, `plan.rs`)
├── waves/           # waves and templates: choosing orders, release, batch groups, cluster totes, progress (§17.6)
├── freight/         # item freight descriptions, the VICS bill of lading, packing lists (§17.7)
├── parcel/          # parcel shipping: the provider trait and EasyPost client, rates, labels, manifests, tracking (§17.9)
├── layout/          # warehouse layout: versions and drafts, location generation (generate.rs), the check, publish, the floor-map migration, live overlays (overlay.rs) (§25)
├── model.rs         # shared domain structs: Address, Carrier, LotItem, Setting
├── dto.rs           # shared DTOs: CreateResponseDto, BadgeSignInDto, AddressDto
├── settings.rs      # /settings endpoints (single-file module)
├── swagger.rs       # utoipa OpenApi aggregation (every handler)
├── legacy_routes.rs # deprecated singular /api paths → plural ones
├── rules/           # periodic rules engine
│   ├── mod.rs           RulesEngine::run_perodic_rules (try_join! of rule groups), then the daily jobs
│   ├── daily.rs         daily jobs once a day per tenant (job_runs): velocity, space snapshots
│   ├── inventory_rules.rs   best-by-date near/past
│   ├── loading_rules.rs     overdue loads
│   └── operations_rules.rs  low stock, temperature, missed clock-in, docks, putaway, empty loads,
│                            and scheduling due cycle counts (design.md §14.1)
├── loads/status.rs  # LoadStatus: the load lifecycle (design.md §13.1)
├── receiving/       # pallet scan, putaway suggestion and confirmation (§13.2), cross-docking (§17.8)
├── picking/         # load lines, FEFO allocation, pick confirmation (§13.3)
├── docks/           # dock CRUD and the warehouse floor map (§13.4)
├── schedules/       # load schedule, shift assignment, copy week (§13.5)
├── exceptions/actions.rs # resolve actions per exception code and the changes they make (§14.2)
├── notifications/   # subscriptions, the in-app feed, email (lettre) and webhook (reqwest) delivery (§14.3)
├── dashboard/       # the landing page KPIs (§14.4)
├── reports/         # inventory valuation, timesheet CSV, load manifest (§14.5)
├── cycle_counts/    # scheduled counts per location, variances to exceptions (§14.6)
├── history/         # version history of pallets, lots and loads (§14.7)
└── <feature>/       # one folder per bounded area
    ├── mod.rs       # HTTP handlers + utoipa annotations + configure()
    ├── service.rs   # SQL and business logic (async fns taking &SqlitePool or &AppState)
    ├── domain.rs    # FromRow structs mirroring tables
    └── dto.rs       # request/response shapes (camelCase serde)
```

Feature modules: `auth`, `companies`, `cycle_counts`, `dashboard`, `docks`, `exceptions`, `history`, `inventory`, `loads`, `maintenance`, `mobile`, `notifications`, `picking`, `receiving`, `reports`, `schedules`, `storage`, `warehouses`, `workers`. Workflow modules return `common::FlowError` (404/400/409/500), which converts to `ServiceError`.

Cross-module dependencies (simplified):

```mermaid
flowchart TD
  rules --> exceptions
  rules --> inventory
  loads --> exceptions
  loads --> warehouses
  loads --> model
  receiving --> loads
  receiving --> exceptions
  picking --> loads
  schedules --> loads
  docks --> warehouses
  inventory --> loads
  exceptions --> notifications
  exceptions --> receiving
  exceptions --> cycle_counts
  rules --> cycle_counts
  cycle_counts --> exceptions
  reports --> workers
  mobile --> workers
  warehouses --> model
  companies --> model
  all[every handler] --> auth/jwt_auth
  all --> common
```

## 4. Request flow

```
HTTP request
  → CORS / Logger middleware
  → /api scope route match
  → handler extractors (order per README): Path → Query → Json body → AuthenticatedUser → Data<AppState>
       AuthenticatedUser::from_request:
         token = cookie "token"  OR  "Authorization: Bearer <jwt>"
         decode HS256 with JWT_SECRET → TokenClaims{sub,role,tenant_id,iat,exp}
         (tenant_id must be the request's tenant)
         OR "X-Api-Key" → api_keys (SHA-256) → the key's role
         → 401 JSON if missing/invalid
  → rbac::require(&auth, Permission::…) or rbac::require_floor(&auth, pool)   (403 names the role)
  → service fn (raw SQL via sqlx::query / query_as, a few compile-checked query! macros)
  → map DbError → ServiceError::{InternalServerError|BadRequest|NotFound}
  → HttpResponse::Ok().json(...)
```

Stock changes: a handler that changes lots snapshots them before and after the change and calls `inventory::ledger::record` in the same transaction (design.md §16.1); new write paths must do the same, or the ledger check raises exception 17.

Orders: code that changes picks or a shipping load's status calls `orders::service::refresh_load_orders` in the same transaction and `emit_changes` after commit, so order statuses and `order.status_changed` stay in step (design.md §17.1).

Tenant selection is middleware; authorization is not. Each handler includes the `AuthenticatedUser` extractor and calls `rbac::require` (a role permission) or `rbac::require_floor` (floor work) — design.md §15.2.

## 5. Data architecture

### Storage engine
- **Engine:** SQLite through `sqlx` 0.9 (`sqlite, macros, chrono, bigdecimal`). The `query!` macros (maintenance writes) are checked against the committed `.sqlx/` data: `.cargo/config.toml` sets `SQLX_OFFLINE=true`, so no build needs a database. Regenerate with `cargo sqlx prepare` against a migrated database after changing a query.
- **Migrations:** `src/db.rs` runs `sqlx::migrate!()` at startup; the app creates the DB file if it is missing.
  - `migrations/0001_schema.sql`: the schema (`IF NOT EXISTS`, so a pre-migration DB such as `temp.db` is adopted).
  - `migrations/0002_bootstrap.sql`: required global settings (inserted only if missing).
  - `migrations/0003_punch_schedule_model.sql`: one punch model and one schedule model (design.md §12). Adds `timeclock.shift_worker_id`, drops the `shift_workers` clock columns and the `schedules` table.
  - `migrations/0004_login_protection.sql`: lockout settings and `auth_events` indexes (T21).
  - `migrations/0005_data_correctness.sql`: drops `load_pallets` (pallet counts come from `pallets.load_id`), gives "no dock" exceptions code 3, adds indexes (T22, T27).
  - `migrations/0006_core_workflows.sql`: the Phase 1 schema (design.md §13). Maps load statuses to the lifecycle, adds storage capacity and map positions, dock map positions, one layout per warehouse, `load_lines`, `picks`, `maintenance_photos`, a rebuilt `schedule_pallets`, and unique `(warehouse_id, name)` settings.
  - `migrations/0007_operational_intelligence.sql`: the Phase 2 schema (design.md §14). Rule settings, `items.unit_cost`, notification subscriptions, feed and deliveries, cycle counts and their lines, and the `pallets_history`, `lots_history` and `loads_history` tables with their triggers.
  - `migrations/seed/`: demo data, applied only when `SEED_DEMO_DATA=true`. `9000_demo_data.sql` loads only into a DB with no users; later files (`9001_demo_badges_and_shifts.sql`: badges, and a week of shifts from the load date; `9002_demo_workflows.sql`: storage temperatures and capacities, a floor map, a receiving load DEMO-RECV-1, stored strawberries and a shipping load DEMO-SHIP-1; `9003_demo_operational.sql`: unit costs, a safety stock for the strawberries, an in-app subscription for the admin, a cycle count of Fresh Veggies due today, and the right codes for 9000's old exceptions) are also added to a DB that already has `9000`. Applied demo files are not checksum-checked again, so an old file can be edited to fit a newer schema.
- **Legacy:** `sql/0001_schema.sql` is the old MySQL/MariaDB schema used by `start_db`; the app no longer uses it.

### Tests
- `src/tests/` (compiled only for `cargo test`). `harness.rs` builds an isolated in-memory SQLite DB per test from the migrations and demo data, and an app wired by the same `configure_app()` as `main`. Seeded users get the password `test-password`.
- `smoke.rs`, `mobile.rs` (badge login, worker profile, shifts, clock in/out rules, timecard), `security.rs` (CORS, cookie, login errors, roles, lockout), `data_correctness.rs` (pallet counts, item sync, storage, docks, companies, exceptions, scheduling), `robustness.rs` (400s for bad input, settings reload, SPA fallback), `cleanup.rs` (error format, plural routes and aliases, OpenAPI coverage, badge registration) `broken_flows.rs` (badge PINs, receiving pallets, the maintenance lifecycle, the health check), `timesheets.rs`, `workflows.rs` (Phase 1) and `operations.rs` (Phase 2: rules, resolve actions, notifications, cycle counts, dashboard, reports, history). Nothing is `#[ignore]`d.

### Core entities

```mermaid
erDiagram
  users ||--o| workers : "is"
  users ||--o{ user_devices : "badge/pin/device"
  users ||--o{ timeclock : punches
  addresses ||--o{ warehouses : ""
  addresses ||--o{ companies : ""
  warehouses ||--o{ docks : ""
  warehouses ||--o{ storage_space : ""
  warehouses ||--o{ loads : ""
  warehouses ||--o{ shifts : ""
  shifts ||--o{ shift_workers : ""
  workers ||--o{ shift_workers : ""
  shift_workers ||--o{ timeclock : "shift_worker_id"
  loads ||--o{ pallets : "load_id"
  pallets ||--o{ lots : ""
  items ||--o{ lots : "sku"
  storage_space ||--o{ lots : "storage_id"
  exceptions ||--o{ exception_resolve_actions : ""
  warehouses ||--o{ maintenance_issues : ""
  warehouses ||--o{ settings : "0 = global"
  container_details ||--o{ container_loads : ""
  loads ||--o{ container_loads : ""
```

**Floor work is tasks.** Every piece of work on the floor (pick, move, replenish, receive, put away, count) is a `work_tasks` row: made and closed in step with its cause, handed out by one queue (`GET /mobile/tasks/next`), controlled from one board (`/tasks`), with what happened to it in `work_task_events` (design.md §21.1). New kinds of floor work should be new task kinds, not new queues.

The inventory model is **Load → Pallet → Lot → Item(sku)**. A lot is a quantity of one SKU with a best-by date, sitting on a pallet, and optionally placed in a `storage_space`. Inventory is the sum of lots grouped by SKU.

Every table carries the same **metadata columns**: `created_at`, `updated_at`, `created_by`, `updated_by`, `active`. Soft-delete through `active` is designed but not used.

The full column list is in `ERD.md`.

## 6. Clients

### Web admin (`client/frontend`)
- Vite + TypeScript, React 19, React Router and MUI 9; TanStack Query for server data. The Vite dev server proxies `/api` to `http://127.0.0.1:8080/`.
- `App.tsx` holds the providers (query client, auth, theme, `NotificationProvider` for toasts, `ConfirmProvider` for confirmations) and the route table. `NavBar` appears only when the user is logged in.
- Look and layout: `src/theme/` builds the MUI theme from three choices the user makes in the top bar's Appearance menu (kept per browser in `localStorage` under `appearance`): a theme (`ThemeDefinition`: fonts, radius, colour tokens for light and dark), a colour mode (light, dark or system) and a density (compact, normal, spacious: spacing, type and control sizes). To add a theme, write a definition in `src/theme/themes/` and list it in `THEMES` (`registry.ts`). Components take colours from the theme (`useAppTheme()` for the tokens), never hex values. `NavBar` is a top bar of sections with the current section's pages as tabs (a drawer on narrow screens); pages sit in `components/Page` and head with `ui/PageHeader`; print previews use `ui/PaperSheet`, which stays light in dark mode.
- `service.ts` has `api(method, url, body)`, which throws an `ApiError` with the server's message, and `errorMessage()`; pages no longer use the older `fetchAll`/`create`/… wrappers, which swallow errors. On a 401 it clears storage and redirects to `/login`. Auth relies on the `token` **cookie** that `/api/login` sets.
- `schema.ts` holds hand-written TypeScript mirrors of the backend DTOs; `api-types.ts` is generated from the OpenAPI document (`cargo run -- --generate-clients`, checked by `cargo test`), and new code uses it.
- Phase 3 shell (design.md §15.10): `QueryClientProvider` (React Query) → `Router` → `AuthProvider` (`auth.tsx`: session with permissions and tenant, refreshed from `/api/me`) → routes wrapped in `RequireAuth`/`RequirePermission`. `locale.ts` formats dates in the warehouse time zone.
- Printing: `index.css` prints only the `.print-area` and hides `.no-print` (the nav bar and the report controls), so the Reports page and manifests print as labels or documents.
- Tests: `npx vitest run` (41 files in `src/`, including every Storybook story in light and dark mode with axe, and the guard tests in `ui/hygiene.test.ts`). End-to-end: `e2e/` (Playwright against the Docker image).
- Storybook: `yarn storybook` (port 6006) and `yarn build-storybook` (to `storybook-static/`, gitignored; CI uploads it as the `storybook` artifact).
- Page components are under `src/*.tsx`. Shared UI is in `src/ui/` (design.md §9; the rules in ui-ux-standards.md); `src/components/` keeps `Page`, `BarCode` and `QRCode`. Pages take no app-level props: they use `useNotify()`, `useConfirm()` and `useAuth()`.

### Mobile (`client/mobile`)
- Flutter 3 / Material 3. Routes: `/` (Login), `/settings`, `/start` (Landing), `/barCodeScanner`.
- Notifications: `components/notifications_card.dart` on the landing screen polls `GET /notifications` every minute (the in-app channel; there is no FCM/APNs push yet).
- `DeviceSettings` (`device_settings.dart`) keeps the server address and this installation's device id in `shared_preferences`. The id is a random UUID made on first launch; Settings shows it so an admin can register the worker's badge on this device.
- `Service` holds the `DeviceSettings`, the `token` (kept in `flutter_secure_storage` by `TokenStore`, restored at launch), an injectable `http.Client` and the `OfflineQueue` (`offline_queue.dart`). Requests send `Cookie: token=...` and `X-Device-Id`; receive and putaway go through `sendOrQueue`, which queues them offline with an `X-Client-Request-Id` (design.md §15.8). `api_models.dart` is generated from the OpenAPI document.
- State moves up the widget tree through custom `Notification`s (`LoginNotification`, `SettingsNotification`) caught in `main.dart`.

## 7. Configuration

| Env var | Required | Default | Used for |
|---|---|---|---|
| `DATABASE_URL` | yes | – | SQLx connection string |
| `JWT_SECRET` | yes | – | HS256 signing key |
| `JWT_EXPIRED_IN` | yes | – | Read but **unused** (expiry is hard-coded to 12h) |
| `JWT_MAXAGE` | yes | – | Read but **unused** (cookie max-age is hard-coded to 24h) |
| `DEMO_PASSWORD` | no | – | The password every demo user gets when `SEED_DEMO_DATA` loads the demo into a fresh database (development and the e2e tests). |
| `INITIAL_ADMIN_PASSWORD` | no | – | Creates user `admin` with this password in a database that has no users (a new tenant). |
| `POLLING_INTERVAL_MIN` | no | `60` | Rules engine interval: minutes, or `1h`/`30m`. At least 1. The old name `POLLING_INTERVAL` is still read, with a warning. |
| `MAX_DB_CONNECTIONS` | no | `200` | Pool size |
| `PORT` | no | `8080` | HTTP port |
| `CLIENT_PATH` | no | `./client/frontend/build/` | SPA static files |
| `SMTP_URL` | no | – | SMTP server for email notifications, e.g. `smtps://user:password@smtp.example.com` (lettre URL format). Unset: email subscriptions record a FAILED delivery. Keep it in `.env`, never in git. |
| `SMTP_FROM` | no | `OpenWMS <wms@localhost>` | Sender of notification emails |
| `TENANTS` | no | – | More tenants: `code=database_url` pairs, comma-separated. `DATABASE_URL` is the `default` tenant (design.md §15.4). |
| `OIDC_ISSUER` | no | – | Turns single sign-on on (design.md §15.3). Then `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET` (keep it in `.env` only) and `OIDC_REDIRECT_URL` (this server's `/api/sso/callback`) are required. |
| `OIDC_LABEL` | no | `Sign in with SSO` | The login page's SSO button |
| `OIDC_AUTO_CREATE` | no | `false` | Create a `user`-role account for a verified email with none |
| `PARCEL_API_KEY` | no | – | Turns parcel shipping on with this EasyPost key (design.md §17.9). Use a test key until going live. Keep it in `.env` only, never in git. |
| `PARCEL_API_URL` | no | `https://api.easypost.com/v2` | The provider's API |
| `PARCEL_WEBHOOK_SECRET` | no | – | The secret EasyPost signs tracking webhooks with; without it `/api/parcel/tracking-webhook` refuses every call. `.env` only. |
| `PARCEL_TIMEOUT_SECS` | no | `20` | How long to wait for the provider before answering 502 |

Runtime business settings live in the `settings` table (see `feature-index.md`). They resolve by warehouse first, then global (`warehouse_id = 0`), then a hard-coded default.

## 8. Build & deployment

- `cargo build --release` builds the backend binary `open-wms`. The `cargo check` run during this analysis succeeded with 42 warnings.
- `yarn build` in `client/frontend` builds the SPA that the backend serves.
- The `Dockerfile` is a multi-stage build: a node stage builds the web app; `cargo-chef` caches the Rust dependencies and builds with the committed `.sqlx` data (`SQLX_OFFLINE=true`); the runtime (`debian:trixie-slim`) runs as a non-root user with the web build, `DATABASE_URL` on the `/data` volume and a `HEALTHCHECK` on `/healthcheck` (design.md §15.1).
- `docker-compose.yaml` runs it with a named volume, reading secrets from `.env`.
- CI: `.github/workflows/ci.yml` — backend tests (including the generated-client check) and clippy correctness, web build and vitest, flutter analyze and test, an image build, then the end-to-end jobs on that image: `e2e` (Playwright) and `handheld` (Flutter `integration_test` on a Linux desktop build). See `e2e/README.md`.
- Repo hygiene: no databases or build archives are committed; `.gitignore` covers `*.db`, `client.tar`, `client/mobile/build/` and `.DS_Store` (and `.env`).
