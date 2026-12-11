# Feature Index

Lookup tables for everything that exists in the code today. The **Status** column uses these values:
✅ works · ⚠️ partial/buggy · ❌ broken at runtime · 🔌 implemented but not routed · 🚧 stub/UI placeholder

Paths are relative to the repo root.

## 1. REST API endpoints

All endpoints are under `/api` and need an authenticated user (JWT cookie or Bearer) unless the table says otherwise. "Admin" means the handler calls `has_admin_role`.

### Auth (`src/auth/mod.rs`, `src/auth/service.rs`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/register` | `register_user_handler` | any user | ✅ | Argon2 hash. 409 if the username exists. |
| POST | `/login` | `login_user_handler` | public | ✅ | Sets the `token` cookie and returns `{status, token, user}` |
| POST | `/pin/login` | `pin_login_handler` | public | 🔌 | Not in `configure()`, so the mobile login gets a 404 |
| GET | `/logout` | `logout_handler` | any user | ✅ | Expires the cookie |
| GET | `/users?filter=workers` | `get_all_users` | admin (inline) | ✅ | `filter=workers` returns users who are not yet workers |

### Companies (`src/companies/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/companies?type=ALL\|CARRIER\|VENDOR\|CUSTOMER` | `get_all_companies` | any | ⚠️ | Panics if a company's address is missing (`unwrap`) |

### Warehouses (`src/warehouses/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/warehouses` | `get_all_warehouses` | any | ✅ | |
| GET | `/warehouses/summary` | `get_all_warehouses_summary` | any | ✅ | Address flattened to a single string |
| GET | `/warehouse/{id}?embed=address` | `get_warehouse` | any | ✅ | |
| POST | `/warehouse` | `create_warehouse` | admin | ✅ | Creates the name only (a skeleton warehouse) |
| GET | `/warehouses/{id}/workers` | `get_all_workers_for_warehouse` | any | ✅ | `id=0` returns all warehouses. Joins users, devices and addresses. |
| GET | `/schedules?warehouseId&startDate&endDate` | `get_all_schedules` | any | ✅ | Defaults to the current ISO week |
| POST | `/worker` | `create_worker` | admin | ✅ | |
| PATCH | `/workers/{id}/pin` | `patch_worker` | admin | ❌ | Updates `workers.badge_pin`, but that column lives in `user_devices` |
| GET/POST/PUT | `/warehouse/{id}/storage[/{sid}]` | duplicates | – | – | Also defined in `storage`. Storage is registered first, so the storage versions win. |

### Storage (`src/storage/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/warehouse/{id}/storage` | `get_all_storages` | any | ✅ | Casts DECIMAL to FLOAT |
| GET | `/warehouse/{wid}/storage/{sid}` | `get_storage` | any | ✅ | |
| POST | `/warehouse/{id}/storage` | `post_storage` | admin | ⚠️ | Doesn't save `storage_region` |
| PUT | `/warehouse/{wid}/storage/{sid}` | `put_storage` | admin | ⚠️ | Returns `last_insert_rowid` instead of the id. Doesn't save `storage_region`. |

### Loads (`src/loads/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/loads` | `get_all_loads` | any | ⚠️ | `number_of_pallets` is counted from `load_pallets`, which nothing ever fills, so it is always 0 |
| POST | `/load` | `create_load` | admin | ✅ | Creates the load, pallets and lots in a transaction, then assigns a dock. Returns `{id, dockId, message}`. Sample: `samples/CreateLoad.json` |
| PUT | `/load/{id}/scan/{scanCode}` | `scan_pallet_for_load` | any | ✅ | Returns the pallet with its lots |
| GET | `/load/{id}/pallets` | `get_all_pallets_for_load` | any | ✅ | |
| PUT | `/load/{id}/receive/{palletId}` | `put_load_receive_pallet` | any | ❌ | SQLite rejects the qualified `lots.updated_by` in SET |

### Inventory (`src/inventory/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/inventory?warehouseId` | `get_all_inventory` | any | ✅ | SKU summary: total qty, lot count, earliest best-by date |
| GET | `/inventory/{sku}/lots` | `get_all_inventory_for_item` | any | ✅ | |
| POST | `/item` | `post_item` | admin | ✅ | |
| PATCH | `/items/` | `patch_items` | admin | ⚠️ | Bulk upsert. `IN (?)` with a joined string only matches a single SKU, so existing items get re-inserted. |

### Exceptions (`src/exceptions/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/exceptions?warehouseId&timeframeId&status&pageNumber&pageSize` | `get_all_exceptions` | any | ✅ | `timeframeId` is ignored. Non-numeric input panics. |
| GET | `/exception/{id}/actions` | `get_resolve_actions` | any | 🚧 | Always returns one action, "Manually resolved" |
| PUT | `/exception/{id}` | `put_exception_resolve` | admin | ✅ | Body: `{actionId, refId, note}` |

### Maintenance (`src/maintenance/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/maintenance?warehouseId&status` | `get_all_maintenance_issues` | any | ✅ | |
| POST | `/maintenance` | `post_create_maintenance_issue` | any | ❌ | 13 placeholders for 7 binds |
| PUT | `/maintenance/{id}/assign` | `put_assign_maintenance_issue` | any | ❌ | Mismatched quote `'ASSIGNED\``, MySQL `now()`, nonexistent `worker_id` column, extra `)` |
| PUT | `/maintenance/{id}/resolve` | `put_resolve_maintenance_issue` | any | ❌ | Same quote/`now()` problems, plus a missing comma |
| – | – | `update_mantainance_issue` (service) | – | 🔌 | Compile-checked `query!`, no route |

### Mobile (`src/mobile/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/mobile/worker` | `get_mobile_worker` | any | ❌ | Joins `worker_shifts`, but the table is named `shift_workers` |
| GET | `/mobile/worker/shifts?daysMax` | `get_mobile_worker_shifts` | any | ⚠️ | `date('now - 8 hours')` is invalid SQLite and returns NULL |
| PUT | `/mobile/worker/timecard/{IN\|OUT}` | `put_worker_timecard` | any | ❌ | Depends on `find_worker_info`. Writes `shift_workers`, not `timeclock`. The early-clock-in check is inverted. |
| GET | `/mobile/worker/timecard?start_date&end_date` | `get_worker_timecard` | any | 🔌 | Not registered. `map_timeclocks_to_punch` returns an empty list. |

### Workers / timesheets (`src/workers/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/workers/timeclocks?startWeek` | `get_all_timeclocks` | any | ❌ | `TIMESTAMPDIFF` is MySQL-only, so this fails on SQLite |

### Settings (`src/settings.rs`)
| Method | Path | Handler | Status |
|---|---|---|---|
| GET | `/settings` | `get_all_settings` | ✅ |
| GET | `/settings/warehouse` | `get_all_settings_group_by_warehouse` | ✅ |

### Non-API routes (`src/main.rs`)
| Path | Status | Notes |
|---|---|---|
| `/healthcheck` | ❌ | The handler extracts a `web::Path<String>` the route doesn't have, and it doesn't check the DB |
| `/swagger-ui/` and `/api-docs/openapi.json` | ⚠️ | `swagger.rs` doesn't list the maintenance, mobile, storage or workers endpoints, or several load endpoints |
| `/{filename:.*}` | ✅ | Serves the SPA files. Deep-link refresh doesn't fall back to `index.html`. |

## 2. Web UI pages (`client/frontend/src`)

| Route | Component | Backend calls | Status |
|---|---|---|---|
| `/` | `LandingPage` | – | 🚧 Empty. Redirects to `/login` when logged out. |
| `/login`, `/logout` | `LoginPage` | `POST /login`, `GET /logout` | ✅ |
| `/exceptions` | `ExceptionsPage`, `ExceptionDetailsModal` | `GET /exceptions`, `GET /exception/{id}/actions`, `PUT /exception/{id}` | ✅ Filters: warehouse, timeframe, status. Paging. |
| `/inventory` | `InventoryPage`, `InventoryDetailsModal` | `GET /inventory`, `GET /inventory/{sku}/lots` | ✅ |
| `/ship-receive` | `ShipRecvPage`, `ReceiveDetailsModal` | `GET /loads`, `GET /load/{id}/pallets` | ⚠️ Read-only. Auto-refreshes every 30 seconds. The modal can't receive pallets yet. |
| `/schedule` | `SchedulePage` | `GET /schedules`, `GET /warehouses/{id}/workers`, `GET /warehouses` | ⚠️ Weekly worker × day grid. The NavBar's "Loads" schedule link points to the same page (issue #2). |
| `/warehouses` | `WarehousesPage`, `WarehouseCreateModel` | `GET /warehouses/summary`, `POST /warehouse` | ✅ |
| `/warehouse` | `WarehousePage` | `GET /warehouse/{id}?embed=address` | ✅ The id comes from router `location.state` |
| `/warehouse/storage` | `WarehouseStoragePage`, `StorageDetailsModal` | `GET /warehouse/{id}/storage`, `GET /settings/warehouse`, `GET /warehouses` | ⚠️ The modal's save POSTs to `/api/worker` instead of the storage endpoint |
| `/workers` | `WorkersPage`, `WorkerDetailsModal`, `UserDeviceRegisterModal` | `GET /warehouses/{id}/workers`, `GET /users?filter=workers`, `POST /worker`, `PATCH /workers/{id}/pin` | ⚠️ Setting the PIN fails (see the API table) |
| `/users` | `UsersPage` | – | 🚧 One button. The register modal was removed. |
| `/timesheets` | `TimesheetPage` | `GET /workers/timeclocks` | ❌ The backend query fails on SQLite |
| `/companies` | `CompaniesPage` | `GET /companies?type=` | ✅ |
| `/settings` | `SettingsPage` | `GET /settings` | ⚠️ Read-only list plus a hard-coded demo QR code |
| `/reports`, `/maintenance` | `BlankPage` | – | 🚧 Placeholders |

Shared components: `BasicTable`, `PanelBar`, `Page`, `Title`, `Spacer`, `SearchBar`, `WarehouseDropdown`, `TimeFrameDropdown`, `CollapsableListItem`, `NavItem`, `BarCode`, `QRCode`.

## 3. Mobile screens (`client/mobile/lib`)

| Route | Screen | Backend calls | Status |
|---|---|---|---|
| `/` | `LoginScreen` (QR badge scan + PIN, drawer menu) | `POST /pin/login` | ❌ The endpoint isn't routed |
| `/start` | `LandingScreen` (welcome, shift list, clock in/out) | `GET /mobile/worker`, `GET /mobile/worker/shifts`, `PUT /mobile/worker/timecard/{dir}` | ❌ Fails because of the backend bugs above |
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
| `max_early_clock_in_min` | 10 | ✅ mobile clock in/out (also wrongly reused for clock-out) |
| `default_storage_region` | (not seeded) | ✅ putaway (unfinished) |
| `shift_{1,2,3}_{start,end}_time` | 08:00 / 16:00 / 24:00 | ❌ Shift times are hard-coded in `loads/service.rs` and the SQL `CASE` |
| `max_late_clock_in_min`, `max_early_clock_out_min`, `max_late_clock_out_min` | 10 | ❌ |
| `pallet_load_time_min`, `max_load_load_time_min` | 10 / 240 | ❌ |
| `time_zone`, `country_code` | PST / en-US | ❌ |

## 6. Database tables (see `ERD.md` for the columns)

| Table | Used by code | Notes |
|---|---|---|
| `addresses` | warehouses, companies, workers | |
| `users`, `user_devices`, `workers` | auth, warehouses, mobile | |
| `auth_events` | – | Planned for an audit trail of logins |
| `timeclock` | workers (timesheets), mobile (read) | Nothing writes to it. Seed data only. |
| `warehouses`, `warehouse_layouts`, `docks`, `storage_space` | warehouses, storage, loads | `warehouse_layouts` isn't used |
| `loads`, `pallets`, `lots`, `items` | loads, inventory, rules | |
| `load_pallets` | `find_all_loads` (count) | Never written. Redundant with `pallets.load_id`. |
| `pallets_history` | – | MySQL-only DDL. Its audit triggers are commented out. |
| `schedules`, `schedule_pallets` | warehouses (read) | `schedule_pallets` isn't used |
| `shifts`, `shift_workers` | mobile | Nothing creates shifts. Seed data only. |
| `exceptions`, `exception_resolve_actions` | exceptions, rules | |
| `settings` | common, settings | |
| `companies` (+ a legacy `company` in `temp.db`) | companies | |
| `container_details`, `container_loads` | – | Planned trailer/driver tracking |
| `maintenance_issues` | maintenance | |
