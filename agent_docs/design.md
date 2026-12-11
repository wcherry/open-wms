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
| **Shift / schedule** | `shifts` are concrete time windows. `shift_workers` assigns workers to them and records clock in/out. `schedules` uses a string `shift_id` of the form `YYYY-MM-DD-N`. There are two parallel models (see known-issues). |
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
- Most queries are runtime strings through `sqlx::query`/`query_as` with `?` binds. A few use the compile-checked `query!` macro: `maintenance::update_mantainance_issue` and `mobile::clock_in/clock_out`.
- "Optional filter" idiom: `WHERE (? = 0 OR warehouse_id = ?)` with the same value bound twice. `'ALL'` plays the same role for status filters.
- `IN (...)` lists are built with `format!` from `i64` ids. That is safe for numbers, but it doesn't scale and is inconsistent with the rest of the code.
- Multi-step writes use `pool.begin()` transactions (`save_load`, `save_item`, `sync_items`, `resolve_exception`).

## 3. Error handling

`common::ServiceError` is a `derive_more::Display` enum whose display strings are JSON (`{"error":"..."}`). `ResponseError` maps it to:

| Variant | Status |
|---|---|
| `InternalServerError(String)` | 500 |
| `BadRequest(String)` | 400 |
| `_Unauthorized` | 401 (unused) |
| `NotFound(String)` | 404 |

Services return `Result<T, DbError>` where `DbError = sqlx::error::BoxDynError`. Business-rule failures are raised as `DbError::from("message")` (for example in `mobile::update_worker_timecard`). The auth extractor returns its own `{status:"fail", message}` JSON shape, so the API has **two error formats**. Some handlers `expect()` while parsing query params, so bad input causes a panic, which Actix turns into a 500.

## 4. Authentication & authorization

- **Password login** (`POST /api/login`): Argon2id verify, then an HS256 JWT `{sub: user_id, role, tenant_id: "0", iat, exp: +12h}`. The response sets the `token` cookie (path `/`, max-age 24h, **not HttpOnly**) and also returns the token in the JSON body.
- **Badge login** (`POST /api/pin/login`): looks up `user_devices` by `(badge_code, badge_pin, device_id)` and issues the same JWT. The handler exists but **is not registered** in `auth::configure`, so this route currently returns 404 (see known-issues).
- **Token transport:** cookie `token` or `Authorization: Bearer <jwt>`.
- **Roles:** a single `users.role` string. Only `admin` is checked, by `has_admin_role` on create/update endpoints and inside `get_all_users`. Every other authenticated user can read everything.
- **Registration** (`POST /api/register`) requires an authenticated caller but no admin role. The handler records the caller as `created_by`.

## 5. Settings model

`settings(warehouse_id, name, value)` is a key/value store with warehouse-level overrides. `AppState::get_setting_as_{string,i64}_or_default(warehouse_id, key, default)` resolves warehouse first, then global (`0`), then the default. The frontend mirrors this in `helper.ts::getDict`. Settings are cached in memory at startup, and the API exposes them read-only.

## 6. Rules engine (exception-driven operations)

This is the core design idea of the system. Rules **never mutate business data**. They only raise exceptions, and people resolve them.

```
loop every POLLING_INTERVAL minutes:
  try_join!(inventory_rules, loading_rules)
    → compute candidate ExceptionDto{message, warehouse_id, level, code, ref_id}
    → add_unique_exception(): skip if a NEW exception already matches (warehouse, level, code, ref_id, active)
    → insert_exception()
```

| Code | Rule | Level |
|---|---|---|
| 1 | Lot best-by date has passed (level 0) or falls within `best_by_date_warning_days` (level 1) | 0/1 |
| 2 | RECEIVING load still `TRANSIT`, or SHIPPING load still `DOCK`, past `expected_delivery` | 0 |
| 1 (reused) | Load creation found no free dock (raised inline in `loads::save_load`, not by the engine) | 0 |

Exception codes are bare integers with no enum. Code `1` is reused for two different meanings.

Resolution: `GET /exception/{id}/actions` returns the possible actions. Today the only one is "Manually resolved". `PUT /exception/{id}` sets the exception to `RESOLVED` and writes `exception_resolve_actions`.

## 7. Load scheduling & dock assignment design

`loads::save_load`:
1. Insert the load, then each pallet, then each lot, in one transaction.
2. `compute_dock_for_load` loads every dock in the warehouse and every load within ±4h of the new load's `expected_delivery`. It picks the first dock with no overlapping load. Overlap uses `number_of_pallets × pallet_unload_time_min`, falling back to `max_load_unload_time_min`.
3. If no dock is free, it raises an exception and leaves `dock_id` null.

Designed but unfinished (code with `TODO`/`todo!()`):
- `build_schedule_for_loads` splits workers across the loads in a shift. It doesn't save anything.
- `compute_storage_location_for_scaned_item` picks a putaway location from the item's preferred region, then the previous lot's region, then the `default_storage_region` setting. `find_next_available_storage_location_in_region` is `todo!()`.

## 8. API conventions

- Prefix `/api`. JSON bodies and responses use **camelCase**.
- Creation returns `CreateResponseDto { id, message }`.
- Embedding: `GET /warehouse/{id}?embed=address`.
- Paging: `pageNumber` and `pageSize` on `/exceptions` (LIMIT offset,size), with an `x-total_count` header that actually holds the page length, not the total.
- Date filters: `startDate`/`endDate` (default: the current ISO week), `startWeek`.
- URL naming is inconsistent: singular for mutations (`POST /warehouse`, `POST /load`, `POST /worker`) and plural for lists. The standard (`agent-os/standards/backend/api-urls.md`) says plural from now on.

## 9. Frontend design

- **Layout:** fixed left `NavBar` (280px, light-yellow background) with collapsible sections (`CollapsableListItem`). The content is a `Page` wrapper. A floating "?" help FAB is a stub.
- **Data pattern:** each page owns its state with `useState`/`useEffect`, calls `fetchAll`/`fetchOne` and renders a `BasicTable` (header config holds `id`, `label`, `minWidth` and an optional `format`). Detail and create flows use modals (`*DetailsModal`, `WarehouseCreateModel`).
- **Filters:** `WarehouseDropdown`, `TimeFrameDropdown` and `SearchBar` components.
- **Live refresh:** Shipping & Receiving polls every 30 seconds.
- **Utilities:** `helper.ts` (date/phone formatting, week math, settings lookup, shift lookup), plus `BarCode` and `QRCode` components for printable labels and badges.
- **No global state library and no API types generated from OpenAPI.** `schema.ts` is maintained by hand.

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
