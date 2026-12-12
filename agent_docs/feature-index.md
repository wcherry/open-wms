# Feature Index

Lookup tables for everything that exists in the code today. The **Status** column uses these values:
✅ works · ⚠️ partial/buggy · ❌ broken at runtime · 🔌 implemented but not routed · 🚧 stub/UI placeholder

Paths are relative to the repo root.

## 1. REST API endpoints

All endpoints are under `/api` and need an authenticated user (JWT cookie or Bearer) unless the table says otherwise. "Admin" means the handler calls `has_admin_role`.

All resource routes are plural. The old singular paths (`/load…`, `/warehouse…`, `/worker`, `/exception/…`, `/item`, and `PATCH /items/`) still work: `src/legacy_routes.rs` rewrites them and marks the response `Deprecation: true` with a `Link` to the plural path. Errors are `{status, message, code}` (design.md §3).

### Auth (`src/auth/mod.rs`, `src/auth/service.rs`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/register` | `register_user_handler` | admin | ✅ | Argon2 hash. 409 if the username exists. |
| POST | `/login` | `login_user_handler` | public | ✅ | Sets the HttpOnly `token` cookie and returns `{status, token, user}`. Same 400 for an unknown user and a wrong password; 429 when locked out. |
| POST | `/pin/login` | `pin_login_handler` | public | ✅ | Badge code + device id from `user_devices`, PIN checked against its Argon2 hash. 429 when the user is locked out or the device has too many failures. Demo badges are seeded. |
| GET | `/logout` | `logout_handler` | any user | ✅ | Expires the cookie |
| GET | `/users?filter=workers` | `get_all_users` | admin | ✅ | `filter=workers` returns users who are not yet workers |

### Companies (`src/companies/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/companies?type=ALL\|CARRIER\|VENDOR\|CUSTOMER` | `get_all_companies` | any | ✅ | `address` is null for a company with no address |

### Warehouses (`src/warehouses/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/warehouses` | `get_all_warehouses` | any | ✅ | |
| GET | `/warehouses/summary` | `get_all_warehouses_summary` | any | ✅ | Address flattened to a single string |
| GET | `/warehouses/{id}?embed=address` | `get_warehouse` | any | ✅ | `id` is numeric, so `/warehouses/summary` isn't mistaken for it |
| POST | `/warehouses` | `create_warehouse` | admin | ✅ | Creates the name only (a skeleton warehouse) |
| GET | `/warehouses/{id}/workers` | `get_all_workers_for_warehouse` | any | ✅ | `id=0` returns all warehouses. Joins users, devices and addresses. |
| GET | `/schedules?warehouseId&startDate&endDate` | `get_all_schedules` | any | ✅ | Defaults to the current ISO week. One row per shift assignment (`shift_workers` + `shifts`). |
| POST | `/workers` | `create_worker` | admin | ✅ | |
| PATCH | `/workers/{id}/pin` | `patch_worker` | admin | ✅ | Body `{badgePin, deviceId, badgeCode?}`. Registers the worker's one badge on a device (`user_devices`, PIN hashed); a worker without a badge gets a new code. Returns `{id, badgeCode, deviceId, message}`. |

### Storage (`src/storage/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/warehouses/{id}/storage` | `get_all_storages` | any | ✅ | Casts DECIMAL to FLOAT |
| GET | `/warehouses/{wid}/storage/{sid}` | `get_storage` | any | ✅ | |
| POST | `/warehouses/{id}/storage` | `post_storage` | admin | ✅ | Saves `storageRegion` |
| PUT | `/warehouses/{wid}/storage/{sid}` | `put_storage` | admin | ✅ | Returns the id; 404 if the space isn't in the warehouse. Saves `storageRegion`. |

### Loads (`src/loads/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/loads` | `get_all_loads` | any | ✅ | `numberOfPallets` is counted from `pallets.load_id` |
| POST | `/loads` | `create_load` | admin | ✅ | Creates the load, pallets and lots in a transaction, then assigns a dock. Returns `{id, dockId, message}`. Sample: `samples/CreateLoad.json` |
| PUT | `/loads/{id}/scan/{scanCode}` | `scan_pallet_for_load` | admin or worker | ✅ | Returns the pallet with its lots |
| GET | `/loads/{id}/pallets` | `get_all_pallets_for_load` | any | ✅ | |
| PUT | `/loads/{id}/receive/{palletId}` | `put_load_receive_pallet` | admin or worker | ✅ | Marks the pallet's lots `RECEIVED`. 404 if the pallet isn't on the load. Returns `{id, message}`. |

### Inventory (`src/inventory/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/inventory?warehouseId` | `get_all_inventory` | any | ✅ | SKU summary: total qty, lot count, earliest best-by date |
| GET | `/inventory/{sku}/lots` | `get_all_inventory_for_item` | any | ✅ | |
| POST | `/items` | `post_item` | admin | ✅ | |
| PATCH | `/items` | `patch_items` | admin | ✅ | Bulk upsert by SKU in one transaction. A repeated SKU: the last entry wins. New items get a new id. |

### Exceptions (`src/exceptions/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/exceptions?warehouseId&timeframeId&status&pageNumber&pageSize` | `get_all_exceptions` | any | ✅ | Newest first. `x-total_count` is the number matching the filter. `timeframeId` 0 all, 1 last day, 2 current shift, 3 prior shift. Bad numbers are a 400. |
| GET | `/exceptions/{id}/actions` | `get_resolve_actions` | any | 🚧 | Always returns one action, "Manually resolved" |
| PUT | `/exceptions/{id}` | `put_exception_resolve` | admin | ✅ | Body: `{actionId, refId, note}`. Returns `{id, message}`. |

### Maintenance (`src/maintenance/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/maintenance?warehouseId&status` | `get_all_maintenance_issues` | any | ✅ | |
| POST | `/maintenance` | `post_create_maintenance_issue` | admin or worker | ✅ | Always starts `OPEN`. 400 for a missing issue type or unknown warehouse. |
| PUT | `/maintenance/{id}/assign` | `put_assign_maintenance_issue` | admin | ✅ | Body `{assignee}` (a worker id). OPEN or ASSIGNED → ASSIGNED; `assignedBy` is the caller's worker record. 400 if resolved or not a worker, 404 if no issue. |
| PUT | `/maintenance/{id}/resolve` | `put_resolve_maintenance_issue` | admin | ✅ | Body `{resolver, note}`. OPEN or ASSIGNED → RESOLVED. Same 400/404 rules. |
| – | – | `update_mantainance_issue` (service) | – | 🔌 | Compile-checked `query!`, no route |

### Mobile (`src/mobile/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/mobile/worker` | `get_mobile_worker` | any | ✅ | Current or next shift and clock state (design.md §12). 404 if the user isn't a worker. |
| GET | `/mobile/worker/shifts?daysMax` | `get_mobile_worker_shifts` | any | ✅ | Shifts starting from 8 hours ago to `daysMax` (default 7) days ahead |
| PUT | `/mobile/worker/timecard/{IN\|OUT}` | `put_worker_timecard` | any | ✅ | Writes `timeclock`, linked to the shift. Rule violations return 400 (design.md §12). |
| GET | `/mobile/worker/timecard?startDate&endDate` | `get_worker_timecard` | any | ✅ | Punches grouped by weekday, with normal and overtime hours. Defaults to this week. |

### Workers / timesheets (`src/workers/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/workers/timeclocks?startWeek` | `get_all_timeclocks` | any | ✅ | Closed punches for the week, with daily normal time (up to 8h) and overtime |

### Settings (`src/settings.rs`)
| Method | Path | Handler | Status |
|---|---|---|---|
| GET | `/settings` | `get_all_settings` | ✅ |
| GET | `/settings/warehouse` | `get_all_settings_group_by_warehouse` | ✅ |
| POST | `/settings/reload` | `post_reload_settings` | ✅ Admin only. Reloads the settings cache from the database. |

### Non-API routes (`src/main.rs`)
| Path | Status | Notes |
|---|---|---|
| `/healthcheck` | ✅ | Runs `SELECT 1` (2 s timeout): 200 `{status, database}` when up, 503 when the database doesn't answer |
| `/swagger-ui/` and `/api-docs/openapi.json` | ✅ | Every route, with its plural path (a test checks the list) |
| `/{filename:.*}` | ✅ | Serves the SPA files. Paths with no file extension outside `/api/` fall back to `index.html`, so a refresh on a client route works. |

## 2. Web UI pages (`client/frontend/src`)

| Route | Component | Backend calls | Status |
|---|---|---|---|
| `/` | `LandingPage` | – | 🚧 Empty. Redirects to `/login` when logged out. |
| `/login`, `/logout` | `LoginPage` | `POST /login`, `GET /logout` | ✅ |
| `/exceptions` | `ExceptionsPage`, `ExceptionDetailsModal` | `GET /exceptions`, `GET /exceptions/{id}/actions`, `PUT /exceptions/{id}` | ✅ Filters: warehouse, timeframe, status. Paging. |
| `/inventory` | `InventoryPage`, `InventoryDetailsModal` | `GET /inventory`, `GET /inventory/{sku}/lots` | ✅ |
| `/ship-receive` | `ShipRecvPage`, `ReceiveDetailsModal` | `GET /loads`, `GET /loads/{id}/pallets` | ⚠️ Read-only. Auto-refreshes every 30 seconds. The modal can't receive pallets yet. |
| `/schedule` | `SchedulePage` | `GET /schedules`, `GET /warehouses/{id}/workers`, `GET /warehouses` | ⚠️ Weekly worker × day grid. The NavBar's "Loads" schedule link points to the same page (issue #2). |
| `/warehouses` | `WarehousesPage`, `WarehouseCreateModel` | `GET /warehouses/summary`, `POST /warehouses` | ✅ |
| `/warehouse` | `WarehousePage` | `GET /warehouses/{id}?embed=address` | ✅ The id comes from router `location.state` |
| `/warehouse/storage` | `WarehouseStoragePage`, `StorageDetailsModal` | `GET /warehouses/{id}/storage`, `GET /settings/warehouse`, `GET /warehouses` | ✅ Create New POSTs to `/warehouses/{id}/storage`; clicking a row edits it with PUT |
| `/workers` | `WorkersPage`, `WorkerDetailsModal`, `UserDeviceRegisterModal` | `GET /warehouses/{id}/workers`, `GET /users?filter=workers`, `POST /workers`, `PATCH /workers/{id}/pin` | ⚠️ Setting the PIN fails (see the API table) |
| `/users` | `UsersPage` | – | 🚧 One button. The register modal was removed. |
| `/timesheets` | `TimesheetPage` | `GET /workers/timeclocks` | ⚠️ Works. The page fills the weekday columns from `days[0..6]` by position, so a worker who skips a day has the following days shifted left. |
| `/companies` | `CompaniesPage` | `GET /companies?type=` | ✅ |
| `/settings` | `SettingsPage` | `GET /settings` | ⚠️ Read-only list plus a hard-coded demo QR code |
| `/reports`, `/maintenance` | `BlankPage` | – | 🚧 Placeholders |

Shared components: `BasicTable`, `PanelBar`, `Page`, `Title`, `Spacer`, `SearchBar`, `WarehouseDropdown`, `TimeFrameDropdown`, `CollapsableListItem`, `NavItem`, `BarCode`, `QRCode`.

## 3. Mobile screens (`client/mobile/lib`)

| Route | Screen | Backend calls | Status |
|---|---|---|---|
| `/` | `LoginScreen` (QR badge scan + PIN, drawer menu) | `POST /pin/login` | ✅ The app sends its own device id (Settings shows it); the badge must be registered on that device in the web Workers page |
| `/start` | `LandingScreen` (welcome, shift list, clock in/out) | `GET /mobile/worker`, `GET /mobile/worker/shifts`, `PUT /mobile/worker/timecard/{dir}` | ✅ Backend fixed (T7–T10); not re-tested on a device |
| `/settings` | `SettingsPanel` (hostname, theme) | – | ✅ Local only, not persisted |
| `/barCodeScanner` | `QuickScanPanel` | – | 🚧 Shows the scanned value only |

## 4. Background rules (`src/rules/`)

| Rule fn | File | Exception code | Settings used |
|---|---|---|---|
| `inventory_best_buy_date_near_or_past` | `inventory_rules.rs` | 1 | `best_by_date_warning_days` (default 7) |
| `load_unload_is_overdue` | `loading_rules.rs` | 2 | – |
| (inline) no dock available | `loads/service.rs::save_load` | 1 | `pallet_unload_time_min`, `max_load_unload_time_min` |

## 5. Settings keys (seeded in `migrations/0002_bootstrap.sql`, global `warehouse_id = 0`)

| Key | Seed value | Read by code? |
|---|---|---|
| `best_by_date_warning_days` | 7 | ✅ inventory rule |
| `pallet_unload_time_min` | 10 | ✅ dock assignment, scheduling |
| `max_load_unload_time_min` | 240 | ✅ dock assignment, scheduling |
| `max_early_clock_in_min` | 10 | ✅ mobile clock-in |
| `default_storage_region` | (not seeded) | ✅ putaway (unfinished) |
| `shift_{1,2,3}_{start,end}_time` | 08:00 / 16:00 / 24:00 | ❌ Shift times are hard-coded in `loads/service.rs` and the SQL `CASE` |
| `max_early_clock_out_min` | 10 | ✅ mobile clock-out |
| `max_late_clock_in_min`, `max_late_clock_out_min` | 10 | ❌ Reserved for a lateness rule |
| `pallet_load_time_min`, `max_load_load_time_min` | 10 / 240 | ❌ |
| `time_zone`, `country_code` | PST / en-US | ❌ |

## 6. Database tables (see `ERD.md` for the columns)

| Table | Used by code | Notes |
|---|---|---|
| `addresses` | warehouses, companies, workers | |
| `users`, `user_devices`, `workers` | auth, warehouses, mobile | |
| `auth_events` | – | Planned for an audit trail of logins |
| `timeclock` | workers (timesheets), mobile | The only punch store. Mobile clock in/out writes it; `shift_worker_id` links a punch to its shift. |
| `warehouses`, `warehouse_layouts`, `docks`, `storage_space` | warehouses, storage, loads | `warehouse_layouts` isn't used |
| `loads`, `pallets`, `lots`, `items` | loads, inventory, rules | |
| `pallets_history` | – | MySQL-only DDL. Its audit triggers are commented out. |
| `schedule_pallets` | – | Not used yet. Points at `shift_workers` (T28). `schedules` was dropped in migration 0003. |
| `shifts`, `shift_workers` | mobile, warehouses (`/schedules`) | The only schedule model. No API creates shifts yet; the demo data seeds a week of them. |
| `exceptions`, `exception_resolve_actions` | exceptions, rules | |
| `settings` | common, settings | |
| `companies` (+ a legacy `company` in `temp.db`) | companies | |
| `container_details`, `container_loads` | – | Planned trailer/driver tracking |
| `maintenance_issues` | maintenance | |
