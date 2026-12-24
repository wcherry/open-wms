# Feature Index

Lookup tables for everything that exists in the code today. The **Status** column uses these values:
✅ works · ⚠️ partial/buggy · ❌ broken at runtime · 🔌 implemented but not routed · 🚧 stub/UI placeholder

Paths are relative to the repo root.

## 1. REST API endpoints

All endpoints are under `/api` and need an authenticated user (JWT cookie, Bearer token or `X-Api-Key`) unless the table says otherwise. Since Phase 3, "admin" in an Auth column means the permission that replaced the admin check (design.md §15.2; admins have them all) and "admin or worker" means floor work (FLOOR_WORK or an active worker record). Requests go to the tenant of their token, or of `X-Tenant` before login (§15.4).

All resource routes are plural. The old singular paths (`/load…`, `/warehouse…`, `/worker`, `/exception/…`, `/item`, and `PATCH /items/`) still work: `src/legacy_routes.rs` rewrites them and marks the response `Deprecation: true` with a `Link` to the plural path. Errors are `{status, message, code}` (design.md §3).

### Auth (`src/auth/mod.rs`, `src/auth/service.rs`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/register` | `register_user_handler` | admin | ✅ | Argon2 hash. 409 if the username exists. |
| POST | `/login` | `login_user_handler` | public | ✅ | Sets the HttpOnly `token` cookie and returns `{status, token, user, permissions, tenant}`; `X-Tenant` picks the tenant. Same 400 for an unknown user and a wrong password; 429 when locked out. |
| POST | `/pin/login` | `pin_login_handler` | public | ✅ | Badge code + device id from `user_devices`, PIN checked against its Argon2 hash. 429 when the user is locked out or the device has too many failures. Demo badges are seeded. |
| GET | `/logout` | `logout_handler` | any user | ✅ | Expires the cookie |
| GET | `/users?filter=workers` | `get_all_users` | MANAGE_USERS | ✅ | `filter=workers` returns users who are not yet workers |
| GET | `/me` | `get_me` | any | ✅ | The user, effective permissions, tenant and whether they are a worker |
| GET | `/roles` | `get_roles` | any | ✅ | Roles with descriptions and permissions (design.md §15.2) |
| PUT | `/users/{id}/role` | `put_user_role` | MANAGE_USERS | ✅ | `{role}`; not your own; applies at the user's next login |
| GET/POST | `/api-keys` | `get_api_keys`, `post_api_key` | MANAGE_INTEGRATIONS | ✅ | `{name, role}` (not admin); the key is returned once, only its hash is stored (§15.5) |
| DELETE | `/api-keys/{id}` | `delete_api_key` | MANAGE_INTEGRATIONS | ✅ | Revokes |
| GET | `/sso/config` | `get_sso_config` (`src/sso.rs`) | public | ✅ | `{enabled, label}` for the login page |
| GET | `/sso/login?tenant` | `get_sso_login` | public | ✅ | Redirects to the OpenID Connect provider (PKCE, state cookie); 404 when SSO is off (§15.3) |
| GET | `/sso/callback` | `get_sso_callback` | public | ✅ | Checks state and ID token, finds/links/creates the user, sets the login cookie, redirects to `/login?sso=1` or `/login?sso_error=…` |

### Companies (`src/companies/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/companies?type=ALL\|CARRIER\|VENDOR\|CUSTOMER` | `get_all_companies` | any | ✅ | `address` is null for a company with no address; `receivingReportEmail` for vendors |
| PUT | `/companies/{id}/receiving-report-email` | `put_receiving_report_email` (`src/receipts/`) | manage operations | ✅ | `{receivingReportEmail}` (null clears it: the contact email is used). 400 for a bad address or a company that isn't a vendor (design.md §19.2) |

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
| POST | `/warehouses/{id}/storage` | `post_storage` | admin | ✅ | Saves `storageRegion`, `capacity` (≥ 1) and the map position (all four or none). Shelf sizes are required. |
| PUT | `/warehouses/{wid}/storage/{sid}` | `put_storage` | admin | ✅ | Returns the id; 404 if the space isn't in the warehouse. Same fields and checks as POST. |

### Loads (`src/loads/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/loads` | `get_all_loads` | any | ✅ | Active loads by expected time, with `dockName`; `numberOfPallets` is counted from `pallets.load_id` |
| GET | `/loads/{id}` | `get_load` | any | ✅ | One load with `nextStatuses` |
| POST | `/loads` | `create_load` | admin | ✅ | Receiving: pallets and lots (lots `INCOMING`). Shipping: `lines` of `{sku, qty}`. Always starts `SCHEDULED`. 400 for unknown SKUs or bad quantities, 409 for a pallet code in use. Returns `{id, dockId, message}`. Sample: `samples/CreateLoad.json` Lots and lines take `uom` (a unit of the item) and `gtin`; quantities are stored in the base unit (design.md §16.2). |
| PUT | `/loads/{id}/status` | `put_load_status` | admin or worker | ✅ | Body `{status}`. Moves along the lifecycle (design.md §13.1); 400 for a move that isn't allowed or a failed completion guard. A shipping load with an open carton can't complete (409); completing loads its cartons and sends `shipment.confirmed` (§17.5) |
| PUT | `/loads/{id}/scan/{scanCode}` | `scan_pallet_for_load` | admin or worker | ✅ | Returns the pallet with its lots |
| GET | `/loads/{id}/pallets` | `get_all_pallets_for_load` | any | ✅ | |
| PUT | `/loads/{id}/receive/{palletId}` | `put_load_receive_pallet` | admin or worker | ✅ | Marks the pallet's `INCOMING` lots `RECEIVED`, sets `actual_delivery`, moves the load to UNLOADING. 400 for a shipping or finished load, 404 if the pallet isn't on the load. Returns `{id, message}`. Optional body `{lots: [{lotId, qtyReceived, qtyDamaged?, damageReason?, note?, serials?, damagedSerials?}]}` receives what was counted: damage split onto its own lot on a DAMAGE hold (exception 28), over beyond `receipt_over_pct` a 400, an already received pallet a no-op (design.md §19.2) |

### Receipts (`src/receipts/`, design.md §19.2)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/loads/{id}/extras` | `post_extra` | floor work | ✅ | `{sku, qty, lotCode?, bestBy?, palletScanCode?, note?, serials?}`: stock not on the ASN onto a new pallet (`X-{load}-{n}`), RECEIVE row reason UNEXPECTED. 400 unknown SKU, qty ≤ 0 or transfer load; 409 pallet code in use. Returns `{id, palletId, palletScanCode, lotId}` |
| PUT | `/loads/{loadId}/receive/{palletId}/photo` | `put_receipt_photo` | floor work | ✅ | JPEG, PNG or WebP body, at most 5 MB; one per pallet |
| GET | `/loads/{loadId}/receive/{palletId}/photo` | `get_receipt_photo` | any | ✅ | The photo; 404 when none |
| PUT | `/loads/{id}/vendor` | `put_load_vendor` | manage operations | ✅ | `{vendorCompanyId}` (null clears); open receiving loads only, the company must be a vendor |
| GET | `/loads/{id}/receipt-report?format=csv\|html` | `get_receipt_report` | any | ✅ | The report (schemaVersion 1): totals, lines, extras, photos, status and email state; CSV (formulas made safe) or a printable page. 404 until the load is completed |
| PUT | `/loads/{id}/receipt-report` | `put_receipt_report` | manage operations | ✅ | `{status: OPEN\|SENT\|ACKNOWLEDGED, note?}`; ACKNOWLEDGED resolves exception 27 |
| POST | `/loads/{id}/receipt-report/send` | `post_send_receipt_report` | manage operations | ✅ | Emails the report to the vendor now; 400 without a vendor, address or SMTP_URL; 502 when the mail server refuses (tried again later) |
| GET | `/receipt-reports?warehouseId&vendorId&from&to&discrepancyOnly` | `get_receipt_reports` | any | ✅ | Report summaries, newest first |
| GET | `/receipt-reports/vendor-accuracy?warehouseId&vendorId&from&to` | `get_vendor_accuracy` | any | ✅ | Per vendor and month: shipments and lines as expected, line accuracy %, units short, over, damaged and not on the ASN |

### Receiving and putaway (`src/receiving/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/pallets/scan/{scanCode}` | `get_pallet_by_scan_code` | any | ✅ | The pallet, its lots and load, `nextStep` (RECEIVE, PUTAWAY, CROSS_DOCK, NONE) and where it is stored; for CROSS_DOCK the plan (design.md §17.8) |
| PUT | `/pallets/{id}/cross-dock` | `put_cross_dock` | floor work | ✅ | `{storageScanCode?}`: moves the needed stock to a cross-dock lane (splitting off the rest) and makes its picks; 400 when nothing is needed (§17.8) |
| GET | `/pallets/{id}/putaway` | `get_putaway_suggestion` | any | ✅ | The suggested location with `capacity`/`occupied`. 400 if not received; 404 with reasons (and exception code 4) when nothing fits. |
| PUT | `/pallets/{id}/putaway` | `put_pallet_away` | admin or worker | ✅ | Body `{storageScanCode}`. Stores the lots there; 400 if the location doesn't fit, 404 for an unknown code |

### Picking (`src/picking/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/loads/{id}/lines` | `get_load_lines` | any | ✅ | Lines with item name, `allocated` and `picked` totals |
| GET | `/loads/{id}/picks` | `get_load_picks` | any | ✅ | Pick list: lot, best-by, source location and pallet, outbound pallet, and the pick's task status and picker (design.md §17.3) |
| POST | `/loads/{id}/picks` | `post_allocate_picks` | admin or worker | ✅ | FEFO allocation (design.md §13.3). Returns `{picks, shortages}`; moves the load to PICKING Order lines follow their lot requirement and holds; `?backorder=true` cuts short order lines (design.md §17.2). |
| PUT | `/loads/{id}/picks/{pickId}` | `put_confirm_pick` | admin or worker | ✅ | Body `{palletScanCode}`. Moves or splits the lot onto the outbound pallet; 409 if the pallet is on another load |
| DELETE | `/loads/{id}/picks/{pickId}` | `delete_pick` | admin | ✅ | Cancels a pending pick |

### Docks and floor map (`src/docks/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/warehouses/{id}/docks` | `get_docks` | any | ✅ | Active docks with `openLoads` |
| POST | `/warehouses/{id}/docks` | `post_dock` | admin | ✅ | Name 1–12 characters, unique (409); map position all or none |
| PUT | `/warehouses/{warehouseId}/docks/{dockId}` | `put_dock` | admin | ✅ | 404 if the dock isn't in the warehouse |
| DELETE | `/warehouses/{warehouseId}/docks/{dockId}` | `delete_dock` | admin | ✅ | Soft delete; 409 while it has open loads |
| GET | `/warehouses/{id}/layout` | `get_layout` | any | ✅ | Floor size (inches, from the published layout), storage spaces with occupancy and `layoutObjectKey`, docks, `layoutVersionId` |
| PUT | `/warehouses/{id}/layout` | `put_layout` | admin | ✅ | Body `{layoutWidth, layoutHeight}` (both > 0); sets the published layout's floor; 409 if an object would be off the floor |

### Warehouse layout (`src/layout/`, design.md §25)

| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/warehouses/{id}/layouts` | `get_layouts` | any | ✅ | Versions, newest first |
| GET | `/layouts/{id}` | `get_layout_version` | any | ✅ | `{version, objects}` |
| POST | `/warehouses/{id}/layouts/draft` | `post_draft` | MANAGE_SETTINGS | ✅ | `{fromVersionId?}`; copies the published (or given) version; 409 if a draft exists |
| PUT | `/layouts/{id}/objects` | `put_objects` | MANAGE_SETTINGS | ✅ | Replaces a draft's floor and objects; 409 on a stale `revision` |
| POST | `/layouts/{id}/check` | `post_check` | MANAGE_SETTINGS | ✅ | Problems and the location diff; changes nothing |
| POST | `/layouts/{id}/publish` | `post_publish` | MANAGE_SETTINGS | ✅ | Generates the locations; 400 with problems, 409 when a removed location is in use; `layout.published` |
| DELETE | `/layouts/{id}` | `delete_draft` | MANAGE_SETTINGS | ✅ | Discards a draft |
| GET | `/layouts/{id}/export` | `get_export` | MANAGE_SETTINGS | ✅ | `open-wms-layout` JSON |
| POST | `/warehouses/{id}/layouts/import` | `post_import` | MANAGE_SETTINGS | ✅ | A draft from an export, new keys, no links |
| GET/POST | `/warehouses/{id}/layout-templates` | `get_templates`, `post_template` | any / MANAGE_SETTINGS | ✅ | Saved shapes; 409 on a duplicate name |
| DELETE | `/layout-templates/{id}` | `delete_template` | MANAGE_SETTINGS | ✅ | |
| GET | `/warehouses/{id}/layout/overlay?kind&period` | `get_overlay` | any (VALUE: VIEW_FINANCIALS) | ✅ | One live overlay per location and per layout object (§25.7) |
| POST | `/warehouses/{id}/layout/route` | `post_route` | FLOOR_WORK | ✅ | The order to visit a wave's open picks, some tasks or locations, walking the aisles; never longer than the walk order (§25.9) |

### Schedules (`src/schedules/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/schedules/loads?warehouseId&date` | `get_load_schedule` | any | ✅ | Each shift of the day with its loads and the workers scheduled to each |
| POST | `/schedules/loads` | `post_build_load_schedule` | admin | ✅ | Body `{warehouseId, shiftId}` (shift code). Builds and saves the schedule (design.md §13.5) |
| PUT | `/schedules/assignments` | `put_assignment` | admin | ✅ | Body `{warehouseId, workerId, date, shiftNumber}`; `null` = day off. Creates the shift from the settings if needed |
| POST | `/schedules/copy` | `post_copy_week` | admin | ✅ | Body `{warehouseId, fromDate, toDate}`. Returns `{copied}` |

### Inventory (`src/inventory/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/inventory?warehouseId` | `get_all_inventory` | any | ✅ | SKU summary: total qty, lot count, earliest best-by date |
| GET | `/inventory/{sku}/lots` | `get_all_inventory_for_item` | any | ✅ | |
| GET | `/inventory/transactions?warehouseId&sku&lotId&type&from&to&page&pageSize&format` | `get_inventory_transactions` | any (CSV: VIEW_FINANCIALS) | ✅ | The inventory ledger, newest first, with each row's unit and extended cost; `x-total_count` header (design.md §16.1). `format=csv` exports every matching row for the ERP (§16.10) |
| GET | `/inventory/{sku}/ledger?warehouseId&limit` | `get_sku_ledger` | any | ✅ | Balances per warehouse (ledger vs lots) and the latest rows with the balance after each |
| GET | `/items/{sku}/uoms` | `get_item_uoms` | any | ✅ | The item's units of measure, largest first (design.md §16.2) |
| PUT | `/items/{sku}/uoms` | `put_item_uoms` | MANAGE_OPERATIONS | ✅ | Replaces the units; one base unit; 409 for a GTIN of another item or a base change with stock |
| GET | `/gtin/{code}` | `get_gtin` | any | ✅ | The item and unit a barcode is; 404 if none |
| GET | `/adjustment-reasons?all` | `get_adjustment_reasons` | any | ✅ | Active reasons (`all=true` includes retired) (design.md §16.3) |
| PUT | `/adjustment-reasons/{code}` | `put_adjustment_reason` | MANAGE_SETTINGS | ✅ | Adds or updates a reason; COUNT_VARIANCE and EXPIRED can't be retired or change direction |
| GET | `/inventory/adjustments?warehouseId&status&lotId&sku` | `get_adjustments` | any | ✅ | Adjustments, newest first |
| GET | `/inventory/adjustments/{id}` | `get_adjustment` | any | ✅ | |
| POST | `/inventory/adjustments` | `post_adjustment` | FLOOR_WORK | ✅ | `{lotId, qtyDelta, reasonCode, note?}`; posts, or waits for approval (exception 18) when large; 409 below the allocation |
| PUT | `/inventory/adjustments/{id}/approve` | `put_approve_adjustment` | APPROVE_ADJUSTMENTS | ✅ | Posts it; not by the requester (409) |
| PUT | `/inventory/adjustments/{id}/reject` | `put_reject_adjustment` | APPROVE_ADJUSTMENTS | ✅ | Stock unchanged |
| PUT | `/inventory/adjustments/{id}/photo` | `put_adjustment_photo` | requester or approver | ✅ | JPEG, PNG or WebP, up to 5 MB |
| GET | `/inventory/adjustments/{id}/photo` | `get_adjustment_photo` | any | ✅ | |
| GET | `/reports/adjustments?warehouseId&startDate&endDate&format` | `get_adjustments_report` | VIEW_FINANCIALS | ✅ | By reason, SKU and person, in units and value; `format=csv` |
| GET | `/inventory/holds?warehouseId&status&lotId&sku&reason` | `get_holds` | any | ✅ | Active holds (or RELEASED / ALL), with the lots and units each covers now (design.md §16.4) |
| GET | `/inventory/holds/{id}` | `get_hold` | any | ✅ | |
| POST | `/inventory/holds` | `post_hold` | MANAGE_QUALITY | ✅ | `{scopeType, scopeId?, sku?, lotCode?, warehouseId?, reason, note?}`; HOLD ledger rows; flags pending picks (exception 19); 409 for a duplicate |
| PUT | `/inventory/holds/{id}/release` | `put_release_hold` | MANAGE_QUALITY | ✅ | Optional `{note}`; RELEASE ledger rows; 409 if already released |
| GET | `/qc-rules?all` | `get_qc_rules` | any | ✅ | |
| POST | `/qc-rules` | `post_qc_rule` | MANAGE_QUALITY | ✅ | SKU, VENDOR or ALL; sampleQty or samplePct; checklist; onFail HOLD or REJECT |
| PUT | `/qc-rules/{id}` | `put_qc_rule` | MANAGE_QUALITY | ✅ | `active: false` retires it |
| GET | `/qc/pending?warehouseId&palletId&lotId` | `get_qc_pending` | any | ✅ | Lots waiting for QC, oldest first, with the sample size and checklist |
| GET | `/qc/inspections?warehouseId&lotId` | `get_qc_inspections` | any | ✅ | Newest first |
| POST | `/qc/inspections` | `post_qc_inspection` | FLOOR_WORK | ✅ | `{lotId, results:[{item, passed, note?}], note?, rejectQty?}`; a pass releases, a fail keeps it held (or rejects it under a REJECT rule) |
| PUT | `/qc/inspections/{id}/photo` | `put_qc_photo` | inspector or MANAGE_QUALITY | ✅ | JPEG, PNG or WebP, up to 5 MB |
| GET | `/qc/inspections/{id}/photo` | `get_qc_photo` | any | ✅ | |
| POST | `/inventory/moves` | `post_move` | FLOOR_WORK | ✅ | `{lotId|palletId|storageId, qty?, toStorageScanCode, toPalletScanCode?, note?}`; checks room, temperature, size and holds; splits part of a lot; MOVE ledger rows (design.md §16.5) |
| GET | `/transfers?warehouseId&status` | `get_transfers` | any | ✅ | To or from the warehouse, with lines and `overdue` |
| GET | `/transfers/{id}` | `get_transfer` | any | ✅ | |
| POST | `/transfers` | `post_transfer` | MANAGE_OPERATIONS | ✅ | A DRAFT transfer; lines in base units (or `uom`) |
| GET | `/pick-faces?warehouseId&sku&storageId&all` | `get_pick_faces` | any | ✅ | With on hand, available and the live REPLENISH task (design.md §16.6) |
| POST | `/pick-faces` | `post_pick_face` | MANAGE_OPERATIONS | ✅ | `{storageId, sku, minQty, maxQty, uom?, replenishUom?}`; one per location (409) |
| PUT | `/pick-faces/{id}` | `put_pick_face` | MANAGE_OPERATIONS | ✅ | |
| DELETE | `/pick-faces/{id}` | `delete_pick_face` | MANAGE_OPERATIONS | ✅ | Retires it; cancels its open task |
| GET | `/reports/cost-of-goods-shipped?warehouseId&startDate&endDate&format` | `get_cost_of_goods_shipped` | VIEW_FINANCIALS | ✅ | SHIP ledger rows by SKU with their cost (design.md §16.10) |
| GET | `/kits/{sku}/bom` | `get_bom` | any | ✅ | The bill of materials in effect (design.md §16.9) |
| PUT | `/kits/{sku}/bom` | `put_bom` | MANAGE_OPERATIONS | ✅ | `{lines:[{componentSku, qty}]}`: a new version from now |
| GET | `/kit-work-orders?warehouseId&status` | `get_work_orders` | any | ✅ | With lines (needed, at the assembly location) and moves |
| GET | `/kit-work-orders/{id}` | `get_work_order` | any | ✅ | |
| POST | `/kit-work-orders` | `post_work_order` | MANAGE_OPERATIONS | ✅ | `{warehouseId, direction?, kitSku, qty, assemblyStorageId, lotId?, dueAt?, note?}` |
| PUT | `/kit-work-orders/{id}/status` | `put_work_order_status` | MANAGE_OPERATIONS (DONE: FLOOR_WORK) | ✅ | PICKING (MOVE tasks; 409 when short), DONE (KIT_BUILD/KIT_BREAK), CANCELLED |
| GET | `/serials/{sku}/{serial}` | `get_serial` | any | ✅ | Where it is, or the order and customer, with its history (design.md §16.8) |
| GET | `/serials?sku&status&lotId&serial` | `get_serials` | any | ✅ | Up to 500 |
| POST | `/serials` | `post_serials` | FLOOR_WORK | ✅ | `{lotId, serials}` on a FULL item's lot: EXPECTED when incoming, else IN_STOCK; 409 for a known serial |
| POST | `/serials/count` | `post_serial_count` | FLOOR_WORK | ✅ | `{lotId|storageId, serials}`: `{expected, counted, missing, unexpected}`; changes nothing |
| PUT | `/items/{sku}/serial-tracking` | `put_serial_tracking` | MANAGE_OPERATIONS | ✅ | `{serialTracking: NONE|OUTBOUND|FULL}` |
| GET | `/containers/{lpn}` | `get_container` | any | ✅ | The container, its lots, and the containers in it (design.md §16.7) |
| POST | `/containers` | `post_containers` | FLOOR_WORK | ✅ | `{warehouseId, containerType, count?, parentLpn?}`: SSCC-18 LPNs |
| PUT | `/containers/{id}/nest` | `put_nest` | FLOOR_WORK | ✅ | `{parentLpn}`; moves stored stock to the pallet's location |
| PUT | `/containers/{id}/unnest` | `put_unnest` | FLOOR_WORK | ✅ | |
| POST | `/replenishment/run` | `post_replenishment_run` | MANAGE_OPERATIONS | ✅ | `{warehouseId}`; `{created, noReserve}`; no reserve raises code 5 |
| PUT | `/transfers/{id}/status` | `put_transfer_status` | MANAGE_OPERATIONS | ✅ | PICKING (shipping load, FEFO), IN_TRANSIT (TRANSFER_OUT, receiving load in the other warehouse) or CANCELLED |
| GET | `/items?search&warehouseId&limit` | `get_items` | any | ✅ | Items whose SKU or name contains `search`, with what's on hand (in `warehouseId`, or everywhere), for the web item picker; up to `limit` (default 20) |
| POST | `/items` | `post_item` | admin | ✅ | Takes `unitCost` (for the valuation report) |
| PATCH | `/items` | `patch_items` | admin | ✅ | Bulk upsert by SKU in one transaction. A repeated SKU: the last entry wins. New items get a new id and a base unit. Takes `unitCost`, and `uoms` (merged: units not sent are kept; design.md §16.2). |

### Exceptions (`src/exceptions/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/exceptions?warehouseId&timeframeId&status&pageNumber&pageSize` | `get_all_exceptions` | any | ✅ | Newest first. `x-total_count` is the number matching the filter. `timeframeId` 0 all, 1 last day, 2 current shift, 3 prior shift. Bad numbers are a 400. |
| GET | `/exceptions/codes` | `get_exception_codes` | any | ✅ | Every code with its name, description and what `refId` points at (design.md §14.1) |
| GET | `/exceptions/{id}/actions` | `get_resolve_actions` | any | ✅ | The actions for the exception's code that can be done now, "Resolved manually" last (design.md §14.2) |
| PUT | `/exceptions/{id}` | `put_exception_resolve` | admin | ✅ | Body: `{actionId, refId, note}`. Makes the action's change and resolves; 400 for an action not offered, 409 if not NEW. Returns `{id, message}` with what was done. |

### Notifications (`src/notifications/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/notifications?unreadOnly` | `get_notifications` | any | ✅ | The caller's latest 100 entries and `unread` count |
| PUT | `/notifications/{id}/read` | `put_notification_read` | any | ✅ | 404 unless it's the caller's and unread |
| PUT | `/notifications/read-all` | `put_notifications_read_all` | any | ✅ | `id` in the answer is how many were marked |
| GET | `/notifications/subscriptions` | `get_subscriptions` | any | ✅ | The caller's subscriptions with the last delivery |
| POST | `/notifications/subscriptions` | `post_subscription` | any | ✅ | Body `{channel, target, warehouseId, maxLevel}`. IN_APP, EMAIL or WEBHOOK (admins). 400 for a bad channel, address, URL, level or warehouse; 409 for a duplicate |
| DELETE | `/notifications/subscriptions/{id}` | `delete_subscription` | any | ✅ | Own subscriptions only (404 otherwise) |
| POST | `/notifications/subscriptions/{id}/test` | `post_test_subscription` | any | ✅ | Sends a test email or webhook; 400 with the reason if it fails |

### Cycle counts (`src/cycle_counts/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/cycle-counts?warehouseId&status` | `get_cycle_counts` | any | ✅ | Earliest first, with the location and the number of variances |
| GET | `/cycle-counts/{id}` | `get_cycle_count` | any | ✅ | With its lines: the lots there now while pending, the saved lines after |
| POST | `/cycle-counts` | `post_cycle_counts` | admin | ✅ | Body `{warehouseId, storageIds, scheduledFor}`. Returns `{created, skipped}` (locations with a pending count are skipped) |
| PUT | `/cycle-counts/{id}` | `put_cycle_count` | admin or worker | ✅ | Body `{lines: [{lotId, countedQty, uom?}], notes}`. Every lot once, nothing else; variances raise code 12. `uom` counts in another unit (design.md §16.2) |
| DELETE | `/cycle-counts/{id}` | `delete_cycle_count` | admin | ✅ | Cancels a pending count |

### Orders and load planning (`src/orders/`, design.md §17.1–17.2)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/orders?warehouseId&status&customerId&q&from&to&page&pageSize` | `get_orders` | any | ✅ | Most urgent first; `status` may list several; total in `x-total_count` |
| GET | `/orders/{id}` | `get_order` | any | ✅ | `{order, lines, loads}` with planned, allocated, picked and shipped quantities |
| POST | `/orders` | `post_order` | MANAGE_OPERATIONS | ✅ | Lines take `uom`/`gtin` and a lot requirement; a repeated number in the warehouse is a 409. Emits `order.created` |
| POST | `/orders/import?warehouseId` | `post_import_orders` | MANAGE_OPERATIONS | ✅ | CSV, one row per line; existing orders skipped; all-or-nothing |
| PUT | `/orders/{id}` | `put_order` | MANAGE_OPERATIONS | ✅ | Only NEW or ON_HOLD orders not on a load |
| PUT | `/orders/{id}/status` | `put_order_status` | MANAGE_OPERATIONS | ✅ | `{action: HOLD\|RELEASE\|CANCEL, reason}`; emits `order.status_changed` / `order.cancelled` |
| POST | `/orders/plan` | `post_plan_loads` | MANAGE_OPERATIONS | ✅ | `{warehouseId, date, groupBy, preview, orderIds}`: groups due orders and creates a load per group |
| POST | `/loads/{id}/orders` | `post_load_orders` | MANAGE_OPERATIONS | ✅ | `{orderIds, lines: [{orderLineId, qty}]}` onto a SCHEDULED/PICKING shipping load |
| DELETE | `/loads/{id}/orders/{order_id}` | `delete_load_order` | MANAGE_OPERATIONS | ✅ | Refused once part of the order is picked on the load |

### Tasks (`src/tasks/`, design.md §21.1, §17.3)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/tasks?warehouseId&kind&status&assignedTo&zone&due&loadId&waveId&refType&refId` | `get_tasks` | any | ✅ | Every kind (PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT), live ones first in the queue's order; `late`, `held`, due, zone; at most 500. Syncs the floor tasks first |
| GET | `/tasks/picks?warehouseId&loadId&status&assignedTo&waveId` | `get_pick_tasks` | any | ✅ | Pick tasks with everything the picker sees, in walk order; with wave, batch group total and tote |
| GET | `/tasks/moves?warehouseId&kind&status&assignedTo&refType&refId` | `get_move_tasks` | any | ✅ | MOVE and REPLENISH tasks with the move |
| POST | `/tasks/moves` | `post_move_task` | MANAGE_OPERATIONS | ✅ | `{lotId|palletId, qty?, toStorageId?, priority?, note?}`; a lot's quantity is reserved |
| GET | `/tasks/workers?warehouseId` | `get_workers` | any | ✅ | Floor users, clocked in first: task in progress and since when, queued count, kinds, regions |
| PUT | `/tasks/workers/{id}` | `put_worker` | MANAGE_OPERATIONS | ✅ | `{kinds, zones}`: the kinds they get, in order (empty: by role) and their regions (empty: all); 204 |
| PUT | `/tasks/bulk` | `put_bulk` | MANAGE_OPERATIONS | ✅ | `{ids, action: ASSIGN|PRIORITY|HOLD|RELEASE, userId?, priority?}`, all or nothing |
| GET | `/tasks/{id}` | `get_task` | any | ✅ | The task, its pick or move, and its events |
| PUT | `/tasks/{id}/assign` | `put_assign` | MANAGE_OPERATIONS | ✅ | `{userId}`; null puts it back in the queue |
| PUT | `/tasks/{id}/priority` | `put_priority` | MANAGE_OPERATIONS | ✅ | `{priority}` 1–5 |
| PUT | `/tasks/{id}/hold`, `/release` | `put_hold`, `put_release` | MANAGE_OPERATIONS | ✅ | A held task isn't handed out; 409 to hold one in progress |
| PUT | `/tasks/{id}/cancel` | `put_cancel` | MANAGE_OPERATIONS | ✅ | Moves, replenishments and counts (the count too); 400 for picks, receiving and putaway |
| PUT | `/tasks/{id}/start`, `/pause`, `/skip` | `put_start`, `put_pause`, `put_skip` | floor work | ✅ | Start or resume (409 if held or someone else's); pause keeps it the caller's; skip hands it back (not a cluster pick) |
| PUT | `/tasks/{id}/confirm` | `put_confirm` | floor work | ✅ | PICK `{locationScan, itemScan, toScanCode, qty?, serials?}`; MOVE/REPLENISH `{toStorageScanCode, qty?, toPalletScanCode?, serials?}`; `{task, pick, picks, move, moved}`; 400 for the kinds finished elsewhere |
| PUT | `/tasks/{id}/short` | `put_short` | floor work | ✅ | Picks only: `{qty, reason, locationScan, toScanCode, recount, serials?}`; picks what was found, re-allocates the rest, SHORT_PICK exception |

### Labor (`src/labor/`, design.md §21.2)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/labor/live?warehouseId` | `get_live` | MANAGE_WORKFORCE | ✅ | Everyone clocked in or working: task in progress, since when, its standard; indirect activity; minutes idle; today's numbers |
| GET | `/labor/performance?warehouseId&from&to&groupBy&userId&format` | `get_performance` | any (own numbers only) or MANAGE_WORKFORCE | ✅ | Per worker, team (shift), kind or day: tasks, units, lines, shorts, refused scans, earned vs direct (performance), direct vs clocked (utilization), indirect and unaccounted time, per hour; `total`; `format=csv`. Another worker's numbers without MANAGE_WORKFORCE: 403 |
| GET | `/labor/standards?warehouseId` | `get_standards` | any | ✅ | The standard in use per kind (engineered before historical, the warehouse's before all-warehouse) and the history |
| PUT | `/labor/standards` | `put_standard` | MANAGE_WORKFORCE | ✅ | `{warehouseId, kind, baseSeconds, perUnitSeconds, perLineSeconds, perDistanceSeconds, clear?}`; finished tasks are settled first so they keep theirs |
| POST | `/labor/indirect` | `post_indirect` | floor work | ✅ | `{activity, note?, warehouseId?}` for yourself (MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK, OTHER); pauses the task in progress; 201 |
| PUT | `/labor/indirect/{id}/end` | `put_end_indirect` | floor work (own) or MANAGE_WORKFORCE | ✅ | 409 when already ended. Starting a task also ends it |
| GET | `/labor/me` | `get_my_day` | any | ✅ | My day: clocked in since, the activity going on, today's numbers, tasks finished |
| GET | `/labor/plan?warehouseId&from&to&utilization` | `get_plan` | MANAGE_WORKFORCE | ✅ | Per shift (design.md §21.3): known work by kind (inbound pallets, order lines to pick, counts, live tasks) at the standards ÷ utilization, the usual hours (last four same weekdays), workers and scheduled hours, people needed, the gap. `utilization` is the what-if |

### Waves (`src/waves/`, design.md §17.6)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/wave-templates?warehouseId` | `get_wave_templates` | any | ✅ | Saved rules, strategy, cutoff time, cluster size |
| POST/PUT/DELETE | `/wave-templates`, `/wave-templates/{id}` | `post_wave_template`, `put_wave_template`, `delete_wave_template` | MANAGE_OPERATIONS | ✅ | A repeated name is a 409; DELETE retires |
| POST | `/waves/preview` | `post_wave_preview` | any | ✅ | `{templateId \| rules}`: the orders, lines, units and estimated picks a wave would take now |
| POST | `/waves` | `post_wave` | MANAGE_OPERATIONS | ✅ | `{name, strategy, templateId \| rules, cutoffAt, clusterSize}`: a PLANNED wave; 400 when no order matches |
| GET | `/waves?warehouseId&status`, `/waves/{id}` | `get_waves`, `get_wave` | any | ✅ | Open first, by cutoff, with task counts; the detail has orders (and totes) and progress by zone and picker |
| PUT | `/waves/{id}/release` | `put_release_wave` | MANAGE_OPERATIONS | ✅ | Allocates the wave's orders only, puts their tasks in the wave, groups BATCH tasks; returns shortages; 409 unless PLANNED |
| PUT | `/waves/{id}/cancel` | `put_cancel_wave` | MANAGE_OPERATIONS | ✅ | Cancels the pending picks; 409 once done or cancelled |
| POST | `/tasks/cluster` | `post_cluster` | floor work | ✅ | `{warehouseId, totes}`: up to the cluster size of orders from the most urgent CLUSTER wave, one per tote; 409 for a tote in use |

### Packing and ship confirmation (`src/packing/`, `src/shipping.rs`, design.md §17.4–17.5)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/carton-types?warehouseId` | `get_carton_types` | any | ✅ | Smallest first; warehouse 0 types apply everywhere |
| POST/PUT/DELETE | `/carton-types`, `/carton-types/{id}` | `post_carton_type`, `put_carton_type`, `delete_carton_type_handler` | MANAGE_OPERATIONS | ✅ | Inner size, max weight, tare; a repeated name is a 409; DELETE retires |
| GET | `/packing/find?scan` | `get_find_packable` | any | ✅ | Orders by number, or by the pallet or tote they were picked onto |
| GET | `/packing/{order_id}` | `get_packing` | any | ✅ | Lines (picked, packed, to pack), cartons, suggested cartons, unmeasured SKUs |
| GET | `/cartons?orderId\|loadId`, `/cartons/{id}` | `get_cartons`, `get_carton` | any | ✅ | With contents |
| POST | `/cartons` | `post_carton` | floor work | ✅ | `{orderId, cartonTypeId?}`; gets an SSCC-18 |
| PUT | `/cartons/{id}/items` | `put_carton_item` | floor work | ✅ | `{scan (SKU, GTIN or lot), qty}`; pack verification: 400 says why a scan is refused |
| DELETE | `/cartons/{id}/items/{content_id}`, `/cartons/{id}` | `delete_carton_item`, `delete_carton` | floor work | ✅ | Open cartons only; the second cancels the carton |
| PUT | `/cartons/{id}/close` | `put_close_carton` | floor work | ✅ | `{weight, length?, width?, height?, overrideNote?}`; 409 outside the weight tolerance unless a MANAGE_OPERATIONS note; may make the order PACKED |
| GET | `/cartons/{id}/label` | `get_carton_label` | any | ✅ | SSCC, ship-to, order, carton n of m, contents |
| GET | `/loads/{id}/shipment-notice` | `get_shipment_notice` | any | ✅ | The `shipment.confirmed` payload; 409 unless a completed shipping load. Cartons carry `trackingNumber`, `parcelCarrier` and `parcelService` |

### Parcel shipping (`src/parcel/`, design.md §17.9)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/cartons/{id}/rates` | `post_carton_rates` | floor work | ✅ | Address check, rates cheapest first, the recommended rate (service level, then cheapest on time); 400 when not set up (`PARCEL_API_KEY`) or no weight/size; 409 not closed or already labeled; 502 provider failure or timeout |
| POST | `/cartons/{id}/shipping-label` | `post_shipping_label` | floor work | ✅ | `{rateId}` from the latest quote; stores the PDF, sets the carton's tracking number |
| GET | `/cartons/{id}/shipping-label` | `get_shipping_label` | any | ✅ | The label file (PDF) |
| DELETE | `/cartons/{id}/shipping-label` | `delete_shipping_label` | floor work | ✅ | Voids it with the provider; 409 once manifested or delivered |
| GET | `/parcel/shipments?warehouseId&cartonId&orderId&status&carrier` | `get_parcel_shipments` | any | ✅ | Labels, newest first |
| POST | `/parcel/manifest` | `post_parcel_manifest` | floor work | ✅ | `{warehouseId, carrier}`: the carrier's labeled parcels onto one manifest (scan form); 400 when none |
| POST | `/parcel/tracking-webhook` | `post_tracking_webhook` | signature (`PARCEL_WEBHOOK_SECRET`) | ✅ | EasyPost tracker updates; `delivered` → DELIVERED and the `parcel.delivered` event; 401 for a bad signature |

### Dashboard, reports and history (`src/dashboard/`, `src/reports/`, `src/history/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/dashboard?warehouseId` | `get_dashboard` | any | ✅ | KPIs (design.md §14.4); 0 = all warehouses |
| GET | `/reports/inventory-valuation?warehouseId&byLot&format` | `get_inventory_valuation` | VIEW_FINANCIALS | ✅ | Value per warehouse and SKU (or lot, `byLot=true`) under the warehouse's costing method (§16.10); `format=csv` downloads it |
| GET | `/reports/timesheets?startDate&endDate&format` | `get_timesheet_export` | admin | ✅ | CSV of every punch (at most a year); `format=json` for the rows |
| GET | `/loads/{id}/manifest` | `get_load_manifest` | any | ✅ | Addresses, every lot on the load's pallets with weights, and totals |
| GET | `/loads/{id}/bol` | `get_bill_of_lading` | any | ✅ | VICS-style bill of lading: master and one underlying bill per consignee, handling units, pieces, weights, freight class, NMFC, hazmat, trailer and seal (design.md §17.7); 409 for a receiving load |
| GET | `/orders/{id}/packing-list?loadId` | `get_packing_list` | any | ✅ | Cartons and their contents with lots and best-by dates, loose picked stock, lines (§17.7) |
| GET/PUT | `/items/{sku}/freight` | `get_item_freight`, `put_item_freight` | any / MANAGE_OPERATIONS | ✅ | Freight class (NMFC 50–500), NMFC number, hazmat and its description (§17.7) |
| GET | `/history/{pallets\|lots\|loads\|orders}/{id}` | `get_history` | any | ✅ | Every version, oldest first, with who changed it |

### Maintenance (`src/maintenance/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/maintenance?warehouseId&status` | `get_all_maintenance_issues` | any | ✅ | |
| POST | `/maintenance` | `post_create_maintenance_issue` | admin or worker | ✅ | Always starts `OPEN`. 400 for a missing issue type or unknown warehouse. |
| PUT | `/maintenance/{id}/assign` | `put_assign_maintenance_issue` | admin | ✅ | Body `{assignee}` (a worker id). OPEN or ASSIGNED → ASSIGNED; `assignedBy` is the caller's worker record. 400 if resolved or not a worker, 404 if no issue. |
| PUT | `/maintenance/{id}/resolve` | `put_resolve_maintenance_issue` | admin | ✅ | Body `{resolver, note}`. OPEN or ASSIGNED → RESOLVED. Same 400/404 rules. |
| PUT | `/maintenance/{id}/photo` | `put_maintenance_photo` | admin or worker | ✅ | Raw JPEG, PNG or WebP body, up to 5 MB; replaces the earlier photo |
| GET | `/maintenance/{id}/photo` | `get_maintenance_photo` | any | ✅ | The photo with its content type; 404 if none |
| – | – | `update_mantainance_issue` (service) | – | 🔌 | Compile-checked `query!`, no route |

### Mobile (`src/mobile/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/mobile/worker` | `get_mobile_worker` | any | ✅ | Current or next shift and clock state (design.md §12). 404 if the user isn't a worker. |
| GET | `/mobile/worker/shifts?daysMax` | `get_mobile_worker_shifts` | any | ✅ | Shifts starting from 8 hours ago to `daysMax` (default 7) days ahead |
| PUT | `/mobile/worker/timecard/{IN\|OUT}` | `put_worker_timecard` | any | ✅ | Writes `timeclock`, linked to the shift. Rule violations return 400 (design.md §12). |
| GET | `/mobile/worker/timecard?startDate&endDate` | `get_worker_timecard` | any | ✅ | Punches grouped by weekday, with normal and overtime hours. Defaults to this week. |

### Integrations (`src/integrations/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/integrations/events` | `get_events` | any | ✅ | The webhook event names |
| GET/POST | `/integrations/webhooks` | `get_webhooks`, `post_webhook` | MANAGE_INTEGRATIONS | ✅ | `{name, url, events}`; the signing secret is returned once; the list shows each one's last delivery (design.md §15.6) |
| DELETE | `/integrations/webhooks/{id}` | `delete_webhook` | MANAGE_INTEGRATIONS | ✅ | |
| GET | `/integrations/webhooks/{id}/deliveries` | `get_deliveries` | MANAGE_INTEGRATIONS | ✅ | Last 50 attempts |
| GET | `/integrations/outbox?status` | `get_outbox` | MANAGE_INTEGRATIONS | ✅ | Queued deliveries: DEAD (default), PENDING or SENT (design.md §17.5) |
| PUT | `/integrations/outbox/{id}/retry` | `put_retry_outbox` | MANAGE_INTEGRATIONS | ✅ | Sends again now with fresh attempts; 409 once sent |
| POST | `/integrations/webhooks/{id}/test` | `post_test_webhook` | MANAGE_INTEGRATIONS | ✅ | Sends a `test` event now; 400 with the reason if it fails |
| POST | `/loads/asn` | `post_asn` | MANAGE_OPERATIONS | ✅ | ASN → receiving load; 409 for an ASN number already imported. Lines take `gtin` and `uom` (design.md §16.2) |
| GET | `/carriers` | `get_carriers` | any | ✅ | Companies with `is_carrier` |
| PUT | `/loads/{id}/carrier` | `put_load_carrier` | MANAGE_OPERATIONS | ✅ | `{carrierCompanyId}` or null |

### Gate (`src/gate/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/gate/check-in` | `post_check_in` | floor work | ✅ | Plate and driver required; loads by id or reference; 409 if the plate is on site (design.md §15.7). A trailer number puts the trailer in the yard (`trailer`: its place; 409 when that number is on site); `hookTrailerNumber` takes one from the yard (`hookedTrailerId`; 400 unknown, 409 already collected) (§19.3) |
| GET | `/gate/visits?warehouseId&all` | `get_visits` | floor work | ✅ | On site, or the last 7 days |
| PUT | `/gate/visits/{id}/check-out` | `put_check_out` | floor work | ✅ | 409 if already out. Optional `{dropTrailer: true}`: the trailer stays in the yard (400 without one); otherwise it and any hooked trailer leave. 409 when a trailer at a dock has a load UNLOADING or LOADING (§19.3) |

### Receiving labels (`src/labels/`, design.md §19.4)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/loads/{id}/pallets/{palletId}/label?format=zpl` | `post_label` | floor work | ✅ | `{replace?}`: a pallet with no code (or `replace`) gets its SSCC LPN, the old code kept in `pallets_history`; otherwise a reprint. Returns the label (or ZPL). 404 not on the load, 409 the SSCC is on another pallet |
| GET | `/pallets/{id}/label?format=zpl` | `get_label` | any | ✅ | Any pallet's or container's label as it is; 400 without a code |
| GET | `/mobile/receiving/open-pallets?warehouseId` | `get_open_pallets` | floor work | ✅ | Receiving loads AT_DOCK or UNLOADING with their pallets still to receive |

A GS1-128 scan of an LPN label (`00` + SSCC, maybe `]C1` first) is read as the SSCC by `GET /pallets/scan/{code}`, `PUT /loads/{id}/scan/{code}` and `GET /containers/{lpn}`.

### Returns (`src/returns/`, design.md §18)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/return-reasons` | `get_return_reasons` | any | ✅ | Reason codes for RMA lines |
| PUT | `/return-reasons/{code}` | `put_return_reason` | manage returns | ✅ | Add or edit a reason |
| GET | `/rmas?warehouseId&status&customerId&orderId&recallId&page` | `get_rmas` | any | ✅ | Newest first, 100 a page, with lines |
| GET | `/rmas/lookup?code&warehouseId` | `get_rma_lookup` | any | ✅ | By RMA, order or PO number (the handheld's scan) |
| GET | `/rmas/{id}` | `get_rma` | any | ✅ | With lines and receipts |
| POST | `/rmas` | `post_rma` | manage returns | ✅ | Against an order's shipped lines (capped at what shipped) or free SKU lines |
| PUT | `/rmas/{id}/status` | `put_rma_status` | manage returns | ✅ | CLOSED or CANCELLED (nothing received) |
| PUT | `/rmas/{id}/load` | `put_rma_load` | manage returns | ✅ | Attach a receiving load for a bulk return |
| POST | `/rmas/{id}/receipts` | `post_rma_receipt` | floor work or manage returns | ✅ | Lines with count, condition, lot code, serials, location: new lots on a RETURN_PENDING hold, RETURN ledger rows |
| GET | `/orders/{id}/returnable` | `get_returnable` | any | ✅ | Shipped lines by lot, less what RMAs authorized |
| GET/POST | `/returns/arrivals` | `get_arrivals`, `post_arrival` | any / floor work (CREATE_RMA: manage returns) | ✅ | Returns without an RMA: REFUSE raises exception 22; CREATE_RMA authorizes and receives |
| GET | `/returns/pending?warehouseId&lotId&pallet` | `get_pending` | any | ✅ | The disposition queue, with checklist, graded SKUs, overdue |
| POST | `/returns/dispositions` | `post_disposition` | floor work or manage returns | ✅ | Split a returned lot across RESTOCK (optionally regraded), QUARANTINE, REFURBISH, RETURN_TO_VENDOR, DISPOSE |
| GET | `/returns/dispositions?lotId&rmaId` | `get_dispositions` | any | ✅ | |
| PUT | `/returns/refurbish/{lotId}/complete` | `put_refurbish_done` | floor work or manage returns | ✅ | Refurbished: restock it |
| PUT/GET | `/returns/photos/{kind}/{id}` | `put_photo`, `get_photo` | floor work / any | ✅ | kind receipt, arrival or disposition |
| GET | `/vendor-returns?status&vendorId` | `get_vendor_returns` | any | ✅ | |
| GET | `/vendor-returns/candidates?warehouseId&vendorId` | `get_rtv_candidates` | any | ✅ | Held lots that can go back, with vendor and value |
| GET | `/vendor-returns/{id}` | `get_vendor_return` | any | ✅ | With lines, picks and serials |
| GET | `/vendor-returns/{id}/packing-list` | `get_rtv_packing_list` | any | ✅ | |
| POST | `/vendor-returns` | `post_vendor_return` | manage returns | ✅ | A DRAFT; 409 when a lot is on another open one |
| PUT | `/vendor-returns/{id}/status` | `put_vendor_return_status` | PICKING, SHIPPED floor work; others manage returns | ✅ | PICKING makes its load and picks; SHIPPED writes RTV rows and releases the holds; CLOSED records the credit; CANCELLED |
| GET | `/recalls?status&sku` | `get_recalls` | any | ✅ | With progress |
| GET | `/recalls/{id}` | `get_recall` | any | ✅ | With scopes and customers |
| GET | `/lots/{id}/recalls` | `get_lot_recalls` | any | ✅ | Recalls in force on a lot |
| POST | `/recalls`, PUT `/recalls/{id}` | `post_recall`, `put_recall` | manage quality | ✅ | Drafts only |
| POST | `/recalls/preview` | `post_recall_preview` | manage quality | ✅ | The trace a draft would have (rolled back) |
| PUT | `/recalls/{id}/status` | `put_recall_status` | manage quality | ✅ | ACTIVE: holds, customers, exception 33; CLOSED: 409 with unhandled stock, `force` + note with open customers |
| GET | `/recalls/{id}/trace?format=csv` | `get_recall_trace` | any | ✅ | On hand, in transit, in kits, shipped, handled |
| PUT | `/recalls/{id}/customers/{lineId}` | `put_recall_customer` | manage quality | ✅ | Notified, written off |
| GET | `/reports/returns?warehouseId&from&to&groupBy&format=csv` | `get_returns_report` | view financials | ✅ | By reason, customer, SKU or disposition |
| GET | `/reports/vendor-returns?warehouseId&from&to` | `get_vendor_returns_report` | view financials | ✅ | Sent, credited and outstanding by vendor |

### Velocity (`src/velocity/`, design.md §20.1)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| POST | `/velocity/run` | `post_run` | manage operations | ✅ | `{warehouseId}`: compute velocity and ABC classes now (the VELOCITY daily job does every warehouse) |
| GET | `/velocity?warehouseId&class&sku&page&format=csv` | `get_velocity` | any | ✅ | SKUs by rank with class, lines, units, orders, per day; value only with VIEW_FINANCIALS; 100 a page, CSV all |
| PUT | `/velocity/{warehouseId}/{sku}/class` | `put_class` | manage operations | ✅ | `{abcClass}` locks A/B/C/N, null unlocks; 404 unknown SKU |
| GET | `/velocity/report?warehouseId` | `get_report` | any | ✅ | Per class totals and shares, the Pareto curve, the last run's class changes |
| GET | `/velocity/face-suggestions?warehouseId` | `get_face_suggestions` | any | ✅ | Pick face min/max from average daily demand, capped by what fits |

### Space (`src/space/`, design.md §20.2)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/space/utilization?warehouseId&groupBy&format=csv` | `get_utilization` | any | ✅ | Positions, cube and weight used by warehouse, region (default), type or location; unknown sizes counted apart |
| GET | `/space/history?warehouseId&region&type&days` | `get_history` | any | ✅ | Daily snapshot totals (90 days by default) |
| POST | `/space/snapshot` | `post_snapshot` | manage settings | ✅ | `{warehouseId}`: retake today's snapshot and check REGION_NEARLY_FULL |

### Slotting (`src/slotting/`, design.md §20.3)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/slotting/coverage?warehouseId` | `get_coverage` | any | ✅ | Cost mode, settings, each location's travel cost (base, golden-zone penalty), and data coverage |
| POST | `/slotting/runs` | `post_run` | manage operations | ✅ | `{warehouseId, scope?}` (PICK_FACES, ALL): a DRAFT run of proposed swaps and moves; 409 without ABC, nothing to slot, or too few costs |
| GET | `/slotting/runs?warehouseId` | `get_runs` | any | ✅ | The last 100 runs |
| GET | `/slotting/runs/{id}` | `get_run` | any | ✅ | With its moves, their status, phase and tasks |
| PUT | `/slotting/runs/{id}/apply` | `put_apply` | manage operations | ✅ | `{moveIds}`: accepted moves (swap pairs together) get MOVE tasks (ref SLOTTING_MOVE), stale ones are SKIPPED; 409 not a draft |
| PUT | `/slotting/runs/{id}/discard` | `put_discard` | manage operations | ✅ | 409 not a draft |
| POST | `/slotting/location-attributes` | `post_location_attributes` | manage operations | ✅ | `{warehouseId, csv}`: level height, max weight, slottable, pick sequence by location; all or nothing |

The location endpoints (`/warehouses/{id}/storage`) also take `levelHeight`, `maxWeight` and `slottable`; `/inventory` returns each item's `abcClass` for the warehouse.

### Yard (`src/yard/`, design.md §19.3)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/yard?warehouseId` | `get_yard` | any | ✅ | Spots with their trailer, docks with their trailer, trailers on site: location, state, loads, dwell, free hours, detention minutes, live move |
| GET | `/warehouses/{id}/yard-spots` | `get_spots` | any | ✅ | Active spots |
| POST | `/warehouses/{id}/yard-spots` | `post_spot` | manage settings | ✅ | `{name, spotType?, scanCode?, mapX?, mapY?, mapWidth?, mapHeight?}`; 409 duplicate name, 400 bad type or partial map position |
| PUT | `/warehouses/{id}/yard-spots/{spotId}` | `put_spot` | manage settings | ✅ | The same body |
| DELETE | `/warehouses/{id}/yard-spots/{spotId}` | `delete_spot` | manage settings | ✅ | 409 with a trailer on it or a move going to it |
| GET | `/yard/trailers/{id}` | `get_trailer` | any | ✅ | Also a trailer that has left |
| PUT | `/yard/trailers/{id}` | `put_trailer` | manage operations | ✅ | `{state?, sealNumber?, note?}` |
| POST | `/yard/moves` | `post_move` | manage operations | ✅ | `{trailerId, toSpotId \| toDockId, priority?, note?}` makes a YARD_MOVE task; 400 none/both or its own place, 409 occupied, already targeted, already moving, or can't leave its dock |
| PUT | `/yard/moves/{id}/confirm` | `put_confirm` | floor work | ✅ | `{scanCode}` of the destination (or its name); wrong scan 400 (REFUSED event). At a dock its loads go AT_DOCK with their appointments |
| GET | `/mobile/yard-moves/next?warehouseId` | `get_next_move` | floor work | ✅ | The next yard move claimed for the caller; 204 when none |
| PUT | `/companies/{id}/detention-free-hours` | `put_free_hours` | manage operations | ✅ | `{detentionFreeHours}` 0–72; carriers only |
| GET | `/reports/yard-dwell?warehouseId&from&to&format=csv` | `get_dwell` | manage operations | ✅ | By carrier and UTC month of arrival: trailers, on site, average and longest dwell, detained, detention hours; default the last 90 days |

Check-in also matches the truck to a dock appointment (by its loads, a reference, then the carrier, ±12 h), marks it ARRIVED and answers `appointment` with EARLY, ON_TIME, LATE or UNSCHEDULED (design.md §19.1).

### Dock appointments (`src/appointments/`, design.md §19.1)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/docks/availability?warehouseId&date&direction&minutes` | `get_availability` | any | ✅ | Per dock taking the direction, the free slot starts that local day |
| GET | `/dock-appointments?warehouseId&date` (or `from&to`, `status`, `dockId`, `carrierCompanyId`) | `get_appointments` | any | ✅ | With loads, arrival, the time zone |
| GET | `/dock-appointments/{id}` | `get_appointment` | any | ✅ | |
| GET | `/dock-appointments/unbooked-loads?warehouseId` | `get_unbooked_loads` | any | ✅ | Open loads without a live appointment |
| POST | `/dock-appointments` | `post_appointment` | MANAGE_OPERATIONS | ✅ | `{loadIds, startsAt, dockId?, minutes?, reference?, contactEmail?, note?}`; sets the loads' dock and time; 409 with the reason when it doesn't fit; 201 |
| PUT | `/dock-appointments/{id}` | `put_appointment` | MANAGE_OPERATIONS | ✅ | Move a BOOKED one (start, dock, length, note); 409 otherwise |
| PUT | `/dock-appointments/{id}/cancel` | `put_cancel` | MANAGE_OPERATIONS | ✅ | BOOKED or ARRIVED |
| GET | `/warehouses/{id}/dock-settings` | `get_dock_settings` | any | ✅ | Docks with direction and hours, closures ahead, the time zone |
| PUT | `/docks/{id}/settings` | `put_dock_settings` | MANAGE_SETTINGS | ✅ | `{direction, hours: [{weekday, opens, closes}]}`; empty hours = around the clock |
| POST | `/warehouses/{id}/dock-closures` | `post_closure` | MANAGE_SETTINGS | ✅ | `{dockId (0 = every dock), startsAt, endsAt, reason}`; 201 |
| DELETE | `/dock-closures/{id}` | `delete_closure` | MANAGE_SETTINGS | ✅ | |
| GET | `/reports/appointments?warehouseId&from&to&groupBy&format` | `get_on_time` | MANAGE_OPERATIONS | ✅ | On time by carrier, vendor or week, with a total; `format=csv` |
| GET | `/reports/dock-utilization?warehouseId&from&to&format` | `get_dock_utilization` | MANAGE_OPERATIONS | ✅ | Booked against open minutes per dock and day; `format=csv` |

### Carrier portal and carrier users (`src/appointments/carrier.rs`, `accounts.rs`, design.md §19.1)
Carrier users may call only these, `/me`, `/me/password` and `/logout`; everything else is 403.

| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/carrier/loads` | `get_loads` | BOOK_APPOINTMENTS | ✅ | The company's open loads and their live appointment. Staff pass `companyId` |
| GET | `/carrier/availability?loadIds&date&exceptAppointment` | `get_availability` | BOOK_APPOINTMENTS | ✅ | Within the notice and booking-days window; another company's load is 404 |
| GET | `/carrier/appointments` | `get_appointments` | BOOK_APPOINTMENTS | ✅ | The company's |
| POST | `/carrier/appointments` | `post_appointment` | BOOK_APPOINTMENTS | ✅ | `{loadIds, startsAt, dockId?, reference?, contactEmail?, note?}`; 409 inside the notice, 400 beyond the booking days; 201 |
| PUT | `/carrier/appointments/{id}` | `put_appointment` | BOOK_APPOINTMENTS | ✅ | Move; same window |
| PUT | `/carrier/appointments/{id}/cancel` | `put_cancel` | BOOK_APPOINTMENTS | ✅ | Same window |
| GET | `/companies/{id}/users` | `get_users` | MANAGE_USERS | ✅ | The carrier's portal users, accepted or not |
| POST | `/companies/{id}/users` | `post_user` | MANAGE_USERS | ✅ | `{emailAddress, firstName, lastName}`: the user and a 72-hour single-use link (emailed when SMTP_URL is set); 400 for a company that isn't a carrier; 201 |
| POST | `/companies/{id}/users/{userId}/invite` | `post_reinvite` | MANAGE_USERS | ✅ | A new link; earlier ones end |
| POST | `/invitations/accept` | `post_accept` | none | ✅ | `{token, password}`; any bad token is the same 400 |

### Work queue (`src/mobile/work.rs`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/mobile/tasks/next?warehouseId&kinds&skip&zone` | `get_next_task` | floor work | ✅ | The next task of any kind, claimed for the caller from the one queue (design.md §21.1): their own first, else by priority, lateness, their kind order, due time and nearness; held, recently skipped and out-of-zone tasks passed over; a batch is claimed whole; cluster picks come only from a started cluster (§17.6). A `WorkTask` with `taskId` and `status`; 204 when none |
| GET | `/version` | `get_version` | none | ✅ | `{version, minMobileBuild}`: the handheld asks to be updated when its build is older |
| – | any POST/PUT/PATCH with `X-Device-Id` + `X-Client-Request-Id` | `replay` middleware | – | ✅ | The first answer is saved for 7 days and replayed (`X-Replayed: true`) for a resend |

### Workers / timesheets (`src/workers/`)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/workers/timeclocks?startWeek` | `get_all_timeclocks` | MANAGE_WORKFORCE | ✅ | Closed punches for the week, with daily normal time (up to 8h) and overtime |

### KPIs (`src/kpis/`, design.md §22.1)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/kpis?warehouseId&from&to&grain&kpi` | `get_kpis` | any | ✅ | The 13 KPIs computed live by local day, week or month (≤ 13 months), each with points, total, target and status; cached `kpi_cache_seconds` |
| GET | `/kpis/definitions` | `get_definitions` | any | ✅ | Every KPI's formula, unit, direction and source |
| GET | `/kpis/{kpi}/definition` | `get_definition` | any | ✅ | One KPI's definition |
| GET | `/kpis/{kpi}/records?warehouseId&day` | `get_records` | any | ✅ | The records behind one local day's value |
| GET | `/kpis/targets?warehouseId` | `get_targets` | any | ✅ | Targets in force (the warehouse's, else the default) |
| PUT | `/kpis/targets` | `put_target` | MANAGE_SETTINGS | ✅ | `{warehouseId, kpi, target, warning}`; both empty removes it. A day past the warning level raises exception 34 |

### Report library (`src/reports/library.rs`, `registry.rs`, `schedules.rs`, design.md §22.2)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/reports` | `get_reports` | any | ✅ | The registered reports the caller may run, with parameters and columns |
| GET | `/reports/{id}/run?…&columns&sort&desc&format` | `get_report_run` | the report's | ✅ | JSON, `csv` or `xlsx`; dates may be relative (`today-6`, `month_start`, …) |
| GET/POST | `/report-views` | `get_views`, `post_view` | any | ✅ | Own and shared views of reports the caller may run |
| GET/PUT/DELETE | `/report-views/{id}` | `get_view`, `put_view`, `delete_view` | any (change: owner) | ✅ | Deleting stops its schedules |
| GET | `/report-views/{id}/run?format` | `get_view_run` | any | ✅ | Runs the view |
| GET/POST | `/report-schedules` | `get_schedules`, `post_schedule` | any (`all=true`: MANAGE_SETTINGS) | ✅ | DAILY/WEEKLY/MONTHLY at a local time, CSV or XLSX, to users |
| GET | `/report-schedules/recipients?reportId` | `get_recipients` | any | ✅ | Active users by name, whether each has an email and may see the report |
| PUT/DELETE | `/report-schedules/{id}` | `put_schedule`, `delete_schedule` | owner or MANAGE_SETTINGS | ✅ | |
| GET | `/report-schedules/{id}/runs` | `get_runs` | owner or MANAGE_SETTINGS | ✅ | Last 100 runs: status, sent to, skipped |
| POST | `/report-schedules/{id}/send` | `post_send` | owner or MANAGE_SETTINGS | ✅ | Runs and sends it now |
| GET | `/report-downloads/{token}` | `get_download` | a recipient of the run | ✅ | A file too big to email: once, within 7 days; 409 after |

### Reporting API for BI tools (`src/reporting/`, design.md §22.3, reporting-views.md)
| Method | Path | Handler | Auth | Status | Notes |
|---|---|---|---|---|---|
| GET | `/reporting/$metadata` | `get_metadata` | reporting key, or MANAGE_INTEGRATIONS | ✅ | Views, columns, keys, `since` columns, KPI definitions |
| GET | `/reporting/{view}?warehouseId&since&page&format` | `get_view` | the same | ✅ | 10,000 rows a page of an `rpt_` view; CSV with `X-Next-Page`; 429 past `reporting_requests_per_minute` |
| GET | `/reporting/kpis?warehouseId&from&to&grain` | `get_kpis` | the same | ✅ | As `GET /kpis` |

### Settings (`src/settings.rs`)
| Method | Path | Handler | Status |
|---|---|---|---|
| GET | `/settings` | `get_all_settings` | ✅ |
| GET | `/settings/warehouse` | `get_all_settings_group_by_warehouse` | ✅ |
| POST | `/settings/reload` | `post_reload_settings` | ✅ MANAGE_SETTINGS. Reloads the settings cache from the database. |
| POST | `/rules/run` | `post_run_rules` | ✅ MANAGE_SETTINGS. Reloads the settings and runs the periodic rules now; answers `{settings, openExceptions, durationMs}`. Settings → **Run rules now**. |
| PUT | `/settings` | `put_setting` | ✅ MANAGE_SETTINGS. Body `{warehouseId, name, value}`; validated (`time_zone` an IANA zone, `country_code` a locale), upserted, reloaded at once (design.md §13.6) |
| DELETE | `/settings/{warehouseId}/{name}` | `delete_setting` | ✅ MANAGE_SETTINGS. Removes a warehouse override; 400 for a global setting |

### Non-API routes (`src/main.rs`)
| Path | Status | Notes |
|---|---|---|
| `/healthcheck` | ✅ | Used by the Docker `HEALTHCHECK` and compose (design.md §15.1). Runs `SELECT 1` (2 s timeout): 200 `{status, database}` when up, 503 when the database doesn't answer |
| `/swagger-ui/` and `/api-docs/openapi.json` | ✅ | Every route, with its plural path (a test checks the list) |
| `/{filename:.*}` | ✅ | Serves the SPA files. Paths with no file extension outside `/api/` fall back to `index.html`, so a refresh on a client route works. |

## 2. Web UI pages (`client/frontend/src`)

| Route | Component | Backend calls | Status |
|---|---|---|---|
| `/` | `LandingPage` | `GET /dashboard` | ✅ Dashboard: KPI tiles (click through to the pages; workers busy and idle, open tasks by kind with late and oldest, design.md §21.2), next loads, open exceptions; warehouse filter; refreshes every minute. Redirects to `/login` when logged out. |
| `/notifications` | `NotificationsPage` | notification endpoints | ✅ Feed (mark read, mark all read) and subscriptions (add, test, remove). The nav bar shows the unread count, polled every minute. |
| `/packing` | `PackingPage` | packing, carton type and parcel endpoints | ✅ Station (scan order or tote, open carton, scan items, weigh, close, print label; then "Rate & label", print or void the parcel label), Carton types and Parcels (labels and tracking, close out a carrier for the day) tabs; floor work |
| `/tasks` | `TasksPage` (`TasksPage.tsx`) | `GET /tasks`, `GET /tasks/workers`, `PUT /tasks/{id}/assign\|priority\|hold\|release\|cancel`, `PUT /tasks/bulk` | ✅ Operations → Tasks (design.md §21.1): board by status or list; filters by kind, due and zone; per card worker, priority, hold; drag a card onto a worker to reassign; bulk assign, priority, hold, release; the workers panel; polls every 15 s |
| `/orders` | `OrdersPage`, `OrderDetailsModal`, `PickTasks` | order, planning and `/tasks/picks` endpoints | ✅ List, New order, Import CSV, Load planning tab, Pick tasks tab (reassign, reprioritise; links to the Tasks board), Waves tab (`Waves`: plan from a template or rules with preview, Release, Cancel, progress by zone and picker, template editor); the dialog holds, releases, cancels and plans onto loads |
| `/cycle-counts` | `CycleCountsPage` | cycle count endpoints | ✅ List by warehouse and status, Schedule counts (pick locations and a day), and a count dialog (blind entry, submit, cancel) |
| `/login`, `/logout` | `LoginPage` | `POST /login`, `GET /logout`, `GET /sso/config`, `GET /me` | ✅ Optional Organization (tenant) field; SSO button when configured; returns to `?next=` |
| `/gate` | `GatePage` | gate endpoints, `GET /carriers`, `GET /warehouses`, `GET /yard` | ✅ Check-in kiosk form and the on-site list with Check out (FLOOR_WORK); Take a trailer from the yard (hook) and Drop trailer (§19.3) |
| `/slotting` | `SlottingPage` (`Slotting.tsx`) | the slotting endpoints | ✅ Inventory → Slotting (design.md §20.3): coverage, Propose moves, accept and Apply, Discard, progress, Import heights & weights |
| `/reports?tab=abc`, `?tab=space` | `AbcReportView`, `SpaceReportView` (`SpaceParts.tsx`) | the velocity and space endpoints | ✅ Reports → ABC analysis (Pareto, classes, lock, CSV) and Space utilization (by region/type/location, trend, snapshot, CSV) (§20.1–§20.2) |
| `/yard` | `YardPage` (`YardPage.tsx`), `FloorMap` | the yard endpoints, `GET /warehouses/{id}/layout`, `PUT /tasks/{id}/cancel` | ✅ Ship & Receive → Yard (design.md §19.3): trailers with state, place, loads, waiting and detention; Move, Cancel a move, Edit; the map with spots and trailers; Dwell and detention report with CSV |
| `/integrations` | `IntegrationsPage` | API key and webhook endpoints, `GET /roles` | ✅ Create/revoke keys and add/test/remove webhooks; secrets shown once (MANAGE_INTEGRATIONS) |
| `/exceptions` | `ExceptionsPage`, `ExceptionDetailsModal` | `GET /exceptions`, `GET /exceptions/codes`, `GET /exceptions/{id}/actions`, `PUT /exceptions/{id}` | ✅ Filters: warehouse, timeframe, status. Paging. Level and type columns; the dialog offers the code's actions with a note and shows the server's answer or error. |
| `/inventory` | `InventoryPage`, `InventoryDetailsModal`, `InventoryMovements`, `ItemUnits` | `GET /inventory`, `GET /inventory/{sku}/lots`, `GET /inventory/{sku}/ledger`, `GET`/`PUT /items/{sku}/uoms` | ✅ Quantities in units ("3 PL + 6 CS"); the dialog's Movements tab shows the SKU's ledger and its Units tab edits the units; each lot has an Adjust button (`AdjustLotDialog`) |
| `/adjustments` | `AdjustmentsPage` (`Adjustments.tsx`) | `GET /inventory/adjustments`, `PUT /inventory/adjustments/{id}/approve\|reject` | ✅ Adjustments waiting for approval (Approve/Reject with APPROVE_ADJUSTMENTS) and the latest; under Inventory in the menu |
| `/quality` | `QualityPage` (`Quality.tsx`) | `GET`/`POST /inventory/holds`, `PUT /inventory/holds/{id}/release`, `GET /qc/pending`, `POST /qc/inspections`, `GET`/`POST`/`PUT /qc-rules` | ✅ Holds & QC under Inventory: holds (place, release), the QC queue with its inspection form, inspections, QC rules; lots in the inventory dialog show hold chips and a Hold button |
| `/moves` | `MovesPage` (`Moves.tsx`) | `GET`/`POST /tasks/moves`, `PUT /tasks/{id}/cancel`, `POST /inventory/moves` | ✅ Moves under Inventory: the move and replenish task queue, Ask for a move, a link to the Tasks board; stored lots in the inventory dialog have a Move button (`MoveLotDialog`) |
| `/replenishment` | `ReplenishmentPage` (`Replenishment.tsx`) | `GET`/`POST`/`PUT`/`DELETE /pick-faces`, `POST /replenishment/run` | ✅ Replenishment under Inventory: pick faces with fill bars, editor, Retire, Replenish now |
| `/kitting` | `KittingPage` (`Kitting.tsx`) | `GET`/`POST /kit-work-orders`, `PUT /kit-work-orders/{id}/status`, `GET`/`PUT /kits/{sku}/bom` | ✅ Kitting under Inventory: work orders with progress, Plan, Release, Complete, Cancel; the bill of materials editor |
| `/serials` | `SerialsPage` (`Serials.tsx`) | `GET /serials/{sku}/{serial}`, `GET`/`POST /serials`, `PUT /items/{sku}/serial-tracking` | ✅ Serials under Inventory: look up a serial (where, or which customer, and history), list an item's, register serials on a lot, set tracking |
| `/containers` | `ContainersPage` (`Containers.tsx`) | `GET`/`POST /containers`, `PUT /containers/{id}/nest`, `PUT /containers/{id}/unnest` | ✅ Containers under Inventory: find an LPN, its tree, New LPNs, Put on, Take off; Print LPN labels (the new ones) and Print label (`GET /pallets/{id}/label`, §19.4) |
| `/transfers` | `TransfersPage` (`Transfers.tsx`) | `GET`/`POST /transfers`, `PUT /transfers/{id}/status` | ✅ Transfers under Inventory: create, start picking, ship, cancel; late ones are flagged |
| `/returns` | `ReturnsPage` (`Returns.tsx`) | `/rmas*`, `/return-reasons`, `/orders/{id}/returnable`, `/returns/pending`, `/returns/dispositions`, `/returns/arrivals` | ✅ Returns under Orders (design.md §18): RMAs with progress, the RMA dialog (label, receipts, attach a load, close, cancel), Create RMA, the disposition queue (split, regrade, checklist), returns without an RMA. The order dialog has Create return and its returns |
| `/vendor-returns` | `VendorReturnsPage` (`VendorReturns.tsx`) | `/vendor-returns*` | ✅ Vendor returns under Inventory: new from held candidates, start picking, ship, close with credit, cancel |
| `/recalls` | `RecallsPage` (`Recalls.tsx`) | `/recalls*` | ✅ Recalls under Inventory: draft editor with preview, activate, the trace tabs, the customer checklist, close (force with a note). Inventory → Stock shows `RecallBanner` while one is in force |
| `/ship-receive` | `ShipRecvPage`, `LoadDetailsModal`, `CreateLoadModal` | loads, receiving, picking and history endpoints | ✅ Status and dock columns, New load (with CSV/ASN import, `loadCsv.ts`), lifecycle buttons, Receive per pallet (a panel: Quantity differs for counts, damage and a photo; §19.2), Unexpected item, the Vendor of a receiving load, the Receipt report of a completed one (Print, CSV, Send to vendor, Acknowledge), Put away per pallet, Label per pallet (`LabelParts.tsx`: new LPN or reprint, Print, ZPL; §19.4), and for shipping loads the lines, FEFO allocation and the pick list. The dialog shows the load's change history and opens its manifest, VICS BOL and packing lists. Auto-refreshes every 30 seconds. |
| `/schedule` | `SchedulePage` | `GET /schedules`, `PUT /schedules/assignments`, `POST /schedules/copy`, `GET /labor/plan` | ✅ Weekly worker × day grid. Click a cell for Shift 1/2/3/Off, drag a shift to move it, Copy previous week. With "All" warehouses, changes go to the worker's default warehouse. A "Scheduled / needed" row gives workers against people needed per shift each day (MANAGE_WORKFORCE; design.md §21.3). |
| `/schedule/loads` | `LoadSchedulePage` | `GET /schedules/loads`, `POST /schedules/loads` | ✅ A day's shifts, their loads and the assigned workers; Build schedule per shift |
| `/warehouses` | `WarehousesPage`, `WarehouseCreateModel` | `GET /warehouses/summary`, `POST /warehouses` | ✅ |
| `/warehouse/:id` | `WarehousePage`, `FloorMap` | `GET /warehouses/{id}?embed=address`, docks and layout endpoints | ✅ Address, the SVG floor map (size editor, regions coloured, occupancy shown) and dock management; Yard spots (add, edit, remove; §19.3); links to the layout editor |
| `/warehouse/:id/layout` | `layout/LayoutPage`, `PlanCanvas`, `PropertiesPanel` | the layout endpoints | ✅ The plan and the 3D view (lazy-loaded; walk, level filter, click a location, move and rotate in a draft) (§25.8); view with live overlays, refreshed every 30 s; a wave's pick route on the plan and in 3D (§25.9); edit a draft: palette, drag, resize, rotate, undo, check, publish, versions, import/export) (§25.6) |
| `/warehouse/storage` | `WarehouseStoragePage`, `StorageDetailsModal` | `GET /warehouses/{id}/storage`, `GET /settings/warehouse`, `GET /warehouses` | ✅ Create New POSTs to `/warehouses/{id}/storage`; clicking a row edits it with PUT |
| `/workers` | `WorkersPage`, `WorkerDetailsModal`, `UserDeviceRegisterModal` | `GET /warehouses/{id}/workers`, `GET /users?filter=workers`, `POST /workers`, `PATCH /workers/{id}/pin` | ⚠️ Setting the PIN fails (see the API table) |
| `/users` | `UsersPage` | `GET /users`, `GET /roles`, `PUT /users/{id}/role` | ✅ Users with a role picker (MANAGE_USERS) |
| `/labor` | `LaborPage` (`LaborPage.tsx`) | `GET /labor/live`, `GET /labor/performance`, `GET`/`PUT /labor/standards` | ✅ People → Labor (design.md §21.2): Live (who is doing what, against standard, idle), Performance (period, group by, bar against 100%, CSV), Plan (per shift needed against scheduled, what-if workers and utilization; §21.3), Standards (edit per kind, use historical). Without MANAGE_WORKFORCE: My performance only |
| `/timesheets` | `TimesheetPage` | `GET /workers/timeclocks` | ⚠️ Works. The page fills the weekday columns from `days[0..6]` by position, so a worker who skips a day has the following days shifted left. |
| `/companies` | `CompaniesPage`, `CarrierUsersDialog`, `VendorReportEmailDialog` | `GET /companies?type=`, the carrier user endpoints, `PUT /companies/{id}/receiving-report-email` | ✅ Click a carrier for its portal users: invite (shows the link), new link, deactivate. Click a vendor to set where its receipt reports go (§19.2). A carrier's dialog also sets its free time in the yard (§19.3) |
| `/docks/schedule` | `DockSchedulePage` | the dock appointment endpoints | ✅ Ship & Receive → Dock schedule (design.md §19.1): the day by dock in the warehouse's clock, drag to move, edit, cancel, Book; Docks and hours (direction, weekly hours, closures); Reports (on time, dock use, CSV) |
| `/carrier` (and every path, for a carrier user) | `CarrierPortal` | the `/carrier/*` endpoints | ✅ A carrier user's whole app: My loads (book a time, move), My appointments (cancel), password, sign out. No staff navigation |
| `/invite/:token` | `InvitePage` | `POST /invitations/accept` | ✅ Set a password from an invitation link; no session |
| `/settings` | `SettingsPage` | `GET /settings`, `PUT /settings`, `DELETE /settings/…` | ✅ Global values or one warehouse's overrides; Save, Reset to global, Add; below, the adjustment reasons editor (`AdjustmentReasonsEditor`, `PUT /adjustment-reasons/{code}`) |
| `/maintenance` | `MaintenancePage` | maintenance endpoints | ✅ Filters, Report issue (with photo), and a detail dialog to assign, resolve and view or replace the photo |
| `/reports?tab` | `ReportsPage` | `GET /loads`, `/loads/{id}/pallets`, `/warehouses/{id}/storage`, `/warehouses/{id}/workers`, report endpoints | ✅ Tabs: Labels & badges (pallet labels for a load, location labels, worker badges with QR codes; print), Inventory valuation (table, by lot, costing method, CSV, print), Cost of goods shipped (dates, returned units and cost, CSV, ledger CSV; §16.10), Returns (by reason, customer, SKU with return rate, or disposition, CSV; vendor returns sent, credited and waiting; `?tab=returns`, §18), Timesheets (CSV download), Manifest / BOL (simple or VICS format; print; `?tab=manifest&loadId=N&format=vics`), Packing lists (every order on a load; `?tab=packing&loadId=N`), Vendor accuracy (by vendor and month, CSV; `?tab=vendors`, §19.2) |

Shared components (design.md §9, Group M): `src/ui/` — `DataTable`, `PageHeader`, `Section`, `StatusChip`, `KeyValueList`, `StatTile`, `Quantity`, `DateTime`, `Duration`, `Progress`, `ParetoChart`, `TrendChart`, `EmptyState`, `ErrorAlert`, `Loading`, `FormDialog`, `DetailDialog`, `ConfirmDialog` with `useConfirm()`, toasts with `useNotify()`, `SelectField`, `NumberField`, `DateField`, `DateTimeField`, `SearchField`, `ScanField`, `WarehouseSelect`, `ItemPicker`, `LocationPicker`, `CsvImportDialog`, `PaperSheet` — each with Storybook stories (`yarn storybook`). `src/components/` keeps `Page`, `BarCode` and `QRCode`.

App shell (design.md §15.10): `NavBar` (collapses to icons, entries filtered by permission), `auth.tsx` (session, `RequireAuth`, `RequirePermission`), `queryClient.ts` (React Query), `locale.ts` (dates in the warehouse `time_zone` and `country_code`), `api-types.ts` (generated from the OpenAPI document; `cargo run -- --generate-clients`). Unknown routes show "Page not found".

## 3. Mobile screens (`client/mobile/lib`)

| Route | Screen | Backend calls | Status |
|---|---|---|---|
| `/` | `LoginScreen` (QR badge scan + PIN, drawer menu) | `POST /pin/login`, `GET /version` | ✅ An app build older than the server's `minMobileBuild` asks to be updated and can't sign in. The app sends its own device id (Settings shows it) and Organization (`X-Tenant`); the badge must be registered on that device in the web Workers page. The token is kept in secure storage, and a saved login skips this screen. |
| `/start` | `LandingScreen` (welcome, shift list, clock in/out, notifications) | `GET /mobile/worker`, `GET /mobile/worker/shifts`, `PUT /mobile/worker/timecard/{dir}`, `GET /notifications`, `PUT /notifications/{id}/read` | ✅ Backend fixed (T7–T10); not re-tested on a device. `NotificationsCard` lists unread notifications, polled every minute. Get next task; an offline card with Sync now when changes are queued; Log out. |
| `/settings` | `SettingsPanel` (device id, server, organization, theme) | – | ✅ Server and organization are saved on the device |
| `/nextTask` | `NextTaskScreen` | `GET /mobile/tasks/next`, `PUT /tasks/{id}/start\|pause\|skip`, `POST /tasks/cluster` | ✅ Get next task for every kind (design.md §21.1): Start or Resume opens its screen (Pick, Move tasks, Count, or Receive for receive and putaway); Pause, Skip (recorded on the task; not for a cluster pick), Done; a zone button and Start cluster (scan totes). The Pick screen shows batch totals and the tote |
| `/yardMoves` | `YardMovesScreen` (`yard_moves_screen.dart`) | `GET /mobile/yard-moves/next`, `PUT /yard/moves/{id}/confirm`, `PUT /tasks/{id}/skip` | ✅ Yard moves (design.md §19.3): the trailer, from and to; scan the destination and Confirm, or Skip. Online only |
| `/myDay` | `MyDayScreen` (`my_day_screen.dart`) | `GET /labor/me`, `POST /labor/indirect`, `PUT /labor/indirect/{id}/end` | ✅ My day (design.md §21.2): clocked in since, indirect work with End, tasks, units, percent of standard, time split, tasks finished against standard. "Indirect work" on the landing screen and when the queue is empty chooses an activity; queued offline |
| (from Next task) | `CountScreen` (`count_screen.dart`) | `GET /cycle-counts/{id}`, `PUT /cycle-counts/{id}`, `PUT /tasks/{id}/start` | ✅ Scan the location, enter what was found for each lot (blind), scan a lot or pallet to jump to it, submit; queued offline |
| (from Next task) | `PickScreen` | `GET /tasks/{id}`, `PUT /tasks/{id}/start`, `confirm`, `short` | ✅ Scan location → item or lot → pallet or tote; Short; confirms queue offline (design.md §17.3) |
| `/barCodeScanner` | `QuickScanPanel` | – | 🚧 Shows the scanned value only |
| `/receive` | `ReceiveScreen` | `GET /pallets/scan/{code}`, `PUT /loads/{id}/receive/{pallet}`, `GET`/`PUT /pallets/{id}/putaway` | ✅ Scan (or type) a pallet, receive it, see the suggested location, scan the location to store it; or, when an order needs it soon, the cross-dock plan and scan the lane (`PUT /pallets/{id}/cross-dock`, online only). Opened from the landing screen. Offline, receive and putaway are queued and sent later, once (design.md §15.8). Quantity differs (good, damaged and reason per lot), Take photo and Unexpected item (`POST /loads/{id}/extras`, queued offline; §19.2). No label? Label this pallet (`GET /mobile/receiving/open-pallets`, `POST /loads/{id}/pallets/{pallet}/label`, online only; §19.4) and Label pallet after an unexpected item. |
| `/reportIssue` | `ReportIssueScreen` | `GET /mobile/worker`, `POST /maintenance`, `PUT /maintenance/{id}/photo` | ✅ Type, priority, description and a photo (camera or gallery, `image_picker`), filed in the worker's default warehouse |
| `/adjust` | `AdjustScreen` | `GET /pallets/scan/{code}`, `GET /adjustment-reasons`, `POST /inventory/adjustments` | ✅ Scan a pallet, choose the lot, remove or add a quantity with a reason that fits; queued offline. Opened from the landing screen (Adjust stock) |
| `/inspect` | `InspectScreen` | `GET /pallets/scan/{code}`, `GET /qc/pending?palletId`, `POST /qc/inspections`, `PUT /qc/inspections/{id}/photo` | ✅ Scan a pallet, choose the lot waiting for QC, pass or fail each checklist item, an optional photo; online only. Opened from the landing screen (QC inspect). The receive screen shows a held pallet's note ("QC hold: take it to quarantine") |
| `/returnReceive` | `ReturnReceiveScreen` (`return_receive_screen.dart`) | `GET /rmas/lookup`, `POST /rmas/{id}/receipts`, `POST /returns/arrivals` | ✅ Receive a return (design.md §18.1): scan the RMA label or order number, count each line with its condition, an optional returns location; receipts are queued offline. No RMA records the parcel as refused (online only). Opened from the landing screen |
| `/returnDisposition` | `ReturnDispositionScreen` (`return_disposition_screen.dart`) | `GET /returns/pending?pallet`, `POST /returns/dispositions` | ✅ Decide a return (§18.2): scan the pallet, answer the checklist, split into parts with a disposition each (restock as a graded SKU); queued offline. The move screen warns when the lot is recalled (`GET /lots/{id}/recalls`) |
| `/move` | `MoveScreen` (`move_screen.dart`) | `GET /pallets/scan/{code}`, `POST /inventory/moves` | ✅ Scan a pallet, choose the lot, quantity (part of it splits), scan the destination; queued offline. Opened from the landing screen (Move stock) |
| `/kitBuilds` | `KitBuildScreen` (`kit_build_screen.dart`) | `GET /kit-work-orders?status=BUILDING`, `PUT /kit-work-orders/{id}/status` | ✅ Kit work orders ready to complete; scan the assembly location, Complete; online only. Opened from the landing screen (Kit builds) |
| `/buildPallet` | `BuildPalletScreen` (`build_pallet_screen.dart`) | `GET /containers/{lpn}`, `PUT /containers/{id}/nest` | ✅ Scan a pallet LPN, then each case, tote or carton onto it; online only. Opened from the landing screen (Build pallet) |
| `/moveTasks` | `MoveTasksScreen` (`move_screen.dart`) | `GET /mobile/tasks/next?kinds=MOVE,REPLENISH`, `GET /tasks/{id}`, `PUT /tasks/{id}/start`, `PUT /tasks/{id}/confirm` | ✅ Claim the next move or replenish task (or do the one opened from Get next task), scan the destination, Done; confirmations are queued offline |

## 4. Background rules (`src/rules/`)

| Rule fn | File | Exception code | Settings used |
|---|---|---|---|
| `inventory_best_buy_date_near_or_past` | `inventory_rules.rs` | 1 | `best_by_date_warning_days` (default 7) |
| `load_unload_is_overdue` | `loading_rules.rs` | 2 | – |
| (inline) no dock available | `loads/service.rs::save_load` | 3 | `pallet_unload_time_min`, `max_load_unload_time_min` |
| (inline) no storage fits | `receiving/service.rs::suggest_putaway` | 4 | – |
| `low_stock` | `operations_rules.rs` | 5 | `items.safety_stock_qty` |
| `temperature_mismatch` | `operations_rules.rs` | 6 | – |
| `missed_clock_in` | `operations_rules.rs` | 7 | `max_late_clock_in_min` (default 10) |
| `dock_over_capacity` | `operations_rules.rs` | 8 | – |
| `dock_idle` | `operations_rules.rs` | 9 | `dock_idle_min` (default 60) |
| `not_put_away` | `operations_rules.rs` | 10 | `putaway_overdue_min` (default 120) |
| `empty_load` | `operations_rules.rs` | 11 | `empty_load_warning_hours` (default 24) |
| (inline) count variance | `cycle_counts/service.rs::submit_count` | 12 | – |
| `schedule_due_counts` (schedules counts, no exception) | `cycle_counts/service.rs` | – | `cycle_count_interval_days` (default 30; 0 = off), and by ABC class `cycle_count_interval_days_a`/`_b`/`_c` (30/60/90; the shortest held wins; design.md §20.1) |
| `task_stalled` | `operations_rules.rs` | 31 | `task_stalled_minutes` (default 30; design.md §21.1) |
| `appointment_no_show` | `loading_rules.rs` | 26 | `appointment_no_show_min` (default 120; design.md §19.1). `load_unload_is_overdue` (2) leaves out loads with a live appointment |
| (inline) receipt with differences | `receipts/service.rs::after_complete` | 27 | `receipt_tolerance_pct`, `receipt_tolerance_units` (design.md §19.2). Actions 270 resend to the vendor, 271 acknowledge |
| `trailer_detention` | `loading_rules.rs` | 29 | `companies.detention_free_hours` (default 2; design.md §19.3). Action 290 a priority-1 move to a free dock |
| (inline) damaged on receipt | `receipts/service.rs::raise_damaged` | 28 | – (§19.2). Actions 280 release the DAMAGE hold, 282 scrap (QUALITY_REJECT); 281 send it back to the vendor on a vendor return (§18.3) |
| `region_alerts` (in the SPACE daily job) | `space/service.rs` | 30 | `space_alert_pct` (default 90; 0 = off; design.md §20.2). Resolves itself below the level |
| `daily_jobs`: VELOCITY and SPACE once a day (no exception) | `rules/daily.rs` | – | `abc_run_hour` (2), `space_snapshot_hour` (1), UTC; `job_runs` remembers the day |
| `worker_idle` (also settles finished tasks and refreshes historical standards) | `operations_rules.rs` | 32 | `worker_idle_minutes` (default 15; 0 = off), `labor_history_days` (default 30; design.md §21.2) |
| `return_not_dispositioned` (also expires RMAs) | `operations_rules.rs` | 23 | `return_disposition_overdue_hours` (48), `rma_valid_days` (30; design.md §18). Action 230 restock as is |
| `rtv_pending_stale` | `operations_rules.rs` | 24 | `rtv_pending_days` (14). Action 240 start a vendor return |
| `kpis::check_targets` (in the daily jobs, per warehouse after its local midnight) | `kpis/service.rs` | 34 | `kpi_targets` per KPI and warehouse; job `KPI_TARGETS:{warehouse}` remembers the day checked (design.md §22.1) |
| `reports::schedules::run_due` (every pass; no exception) | `reports/schedules.rs` | – | scheduled reports due, and retries of failed runs (design.md §22.2) |
| (inline) return without an RMA | `returns/rma.rs` | 22 | – (§18.1). Action 220 confirm the RMA made at the dock |
| (inline) recalled stock moved out of quarantine | `moves/service.rs` → `recalls::guard_moved` | 25 | – (§18.4) |
| (inline) recall activated | `returns/recalls.rs::after_activated` | 33 | – (§18.4), Error level, one per warehouse; resolved when the recall closes |

## 5. Settings keys (seeded in `migrations/0002_bootstrap.sql`, global `warehouse_id = 0`)

| Key | Seed value | Read by code? |
|---|---|---|
| `best_by_date_warning_days` | 7 | ✅ inventory rule |
| `pallet_unload_time_min` | 10 | ✅ dock assignment, scheduling |
| `max_load_unload_time_min` | 240 | ✅ dock assignment, scheduling |
| `max_early_clock_in_min` | 10 | ✅ mobile clock-in |
| `default_storage_region` | '' (migration 0006) | ✅ putaway region when the item has no preference |
| `task_skip_minutes` | 10 (migration 0027) | ✅ the task queue: a skipped task isn't given to the same worker again for this long |
| `task_stalled_minutes` | 30 (migration 0027) | ✅ TASK_STALLED rule |
| `worker_idle_minutes` | 15 (migration 0028) | ✅ WORKER_IDLE rule; 0 turns it off |
| `labor_history_days` | 30 (migration 0028) | ✅ the window historical labor standards are worked out from |
| `labor_forecast_days` | 7 (migration 0029) | ✅ the days the labor plan covers by default |
| `labor_plan_utilization` | 85 (migration 0029) | ✅ the utilization (%) the labor plan assumes |
| `shift_break_minutes` | 30 (migration 0029) | ✅ taken off each shift's length in the labor plan |
| `appointment_slot_min` | 30 (migration 0030) | ✅ dock appointment slot grid and rounding |
| `appointment_grace_min` | 15 (migration 0030) | ✅ within this either side of the start an arrival is on time |
| `appointment_no_show_min` | 120 (migration 0030) | ✅ APPOINTMENT_NO_SHOW rule (code 26) |
| `appointment_booking_days` | 14 (migration 0030) | ✅ how far ahead carriers may book |
| `appointment_min_notice_hours` | 2 (migration 0030) | ✅ carriers book, move and cancel only this far ahead |
| `max_inbound_appointments_per_slot` | 0 (migration 0030) | ✅ inbound appointments starting together per warehouse; 0 = no limit |
| `carrier_booking_enabled` | 'true' (migration 0030) | ✅ turns the carrier portal's booking off per warehouse |
| `receipt_tolerance_pct` | 0 (migration 0031) | ✅ a receipt line within this % of expected (and within every other limit set) is as expected (§19.2) |
| `receipt_tolerance_units` | 0 (migration 0031) | ✅ the same, in units |
| `receipt_over_pct` | 0 (migration 0031) | ✅ how far over expected a lot may be counted; beyond it, record an unexpected item |
| `receipt_report_email` | DISCREPANCY_ONLY (migration 0031) | ✅ when the receipt report is emailed to the vendor: DISCREPANCY_ONLY, ALWAYS or NEVER |
| `receiving_label_format` | GS1_128 (migration 0033) | ✅ GS1_128 (contents and (00) bar codes) or CODE128 (the LPN alone) for pallet labels (§19.4) |
| `receiving_label_printer` | blank (migration 0033) | 🚧 a ZPL printer for Group I; unused until printers exist (KI-109) |
| `abc_window_days`, `abc_basis`, `abc_a_pct`, `abc_b_pct` | 90, PICK_LINES, 80, 95 (migration 0034) | ✅ the ABC analysis (§20.1) |
| `abc_run_hour` | 2 (migration 0034) | ✅ the VELOCITY daily job's hour (UTC, warehouse 0) |
| `cycle_count_interval_days_a`, `_b`, `_c` | 30, 60, 90 (migration 0034) | ✅ count intervals by class; 0 leaves the class out |
| `face_min_days`, `face_max_days` | 1, 3 (migration 0034) | ✅ pick face min/max suggestions |
| `space_alert_pct`, `space_snapshot_days`, `space_snapshot_hour` | 90, 730, 1 (migration 0036) | ✅ REGION_NEARLY_FULL, snapshot retention, the SPACE job's hour (§20.2) |
| `kpi_cache_seconds` | 60 (migration 0041) | ✅ how long a KPI answer is kept in memory; 0 recomputes every time (§22.1) |
| `report_attachment_max_mb` | 10 (migration 0042) | ✅ a scheduled report bigger than this is sent as a one-time download link (§22.2) |
| `reporting_requests_per_minute` | 60 (migration 0043) | ✅ requests each reporting key may make a minute; 0 = no limit (§22.3) |
| `golden_zone_min`, `golden_zone_max`, `golden_zone_weight` | 24, 60, 2 (migration 0035) | ✅ slotting's golden zone and its travel-cost penalty (§20.3) |
| `slotting_max_moves`, `slotting_min_saving`, `heavy_item_weight`, `slotting_min_coverage_pct` | 50, 1, 50, 50 (migration 0035) | ✅ slotting run limits and fit |
| `shift_{1,2,3}_{start,end}_time` | 08:00 / 16:00 / 24:00 | ✅ when a shift is created by schedule editing |
| `max_late_clock_in_min` | 10 | ✅ missed clock-in rule (code 7) |
| `putaway_overdue_min` | 120 (migration 0007) | ✅ not-put-away rule (code 10) |
| `dock_idle_min` | 60 (migration 0007) | ✅ idle-dock rule (code 9) |
| `empty_load_warning_hours` | 24 (migration 0007) | ✅ empty-load rule (code 11) |
| `cycle_count_interval_days` | 30 (migration 0007) | ✅ automatic cycle count scheduling |
| `max_early_clock_out_min` | 10 | ✅ mobile clock-out |
| `max_late_clock_out_min` | 10 | ❌ Reserved for a lateness rule |
| `pallet_load_time_min`, `max_load_load_time_min` | 10 / 240 | ✅ dock time and scheduling for shipping loads |
| `time_zone`, `country_code` | UTC (0008 maps the old PST to America/Los_Angeles) / en-US | ✅ IANA zone and locale; shift windows, the dashboard's day and web dates use them (design.md §15.9) |

## 6. Database tables (see `ERD.md` for the columns)

| Table | Used by code | Notes |
|---|---|---|
| `addresses` | warehouses, companies, workers | |
| `users`, `user_devices`, `workers` | auth, warehouses, mobile | |
| `auth_events` | – | Planned for an audit trail of logins |
| `timeclock` | workers (timesheets), mobile | The only punch store. Mobile clock in/out writes it; `shift_worker_id` links a punch to its shift. |
| `warehouses`, `warehouse_layouts`, `docks`, `storage_space` | warehouses, storage, loads, docks, receiving | One layout per warehouse; docks are soft-deleted; storage has `capacity` and map positions |
| `loads`, `pallets`, `lots`, `items` | loads, inventory, rules, receiving, picking | Load and lot statuses: design.md §13 (lots also EXPIRED and REMOVED, §14). `items.unit_cost` for valuation. |
| `load_lines`, `picks` | picking | What a shipping load needs, and the FEFO picks that fill it |
| `maintenance_photos` | maintenance | One active photo per issue |
| `item_uoms` | inventory (units of measure), loads, integrations, cycle_counts | Each item's units: base unit, units holding N base units, GTINs (design.md §16.2) |
| `inventory_transactions` | inventory (ledger), receiving, picking, loads, cycle_counts, exceptions | Append-only ledger of every stock change (design.md §16.1) |
| `pallets_history`, `lots_history`, `loads_history` | history | Every version, written by triggers (migration 0007, design.md §14.7) |
| `notification_subscriptions`, `notifications`, `notification_deliveries` | notifications | Subscriptions, the in-app feed, and email/webhook attempts |
| `orders`, `order_lines`, `orders_history` | orders, picking, loads | Customer orders; quantities computed from `load_lines`/`picks` via `order_line_id` (design.md §17) |
| `carton_types`, `cartons`, `carton_contents` | packing, shipping, loads | Packing (design.md §17.4): carton sizes; cartons with SSCC, weight and size, OPEN → CLOSED → LOADED; contents by pick |
| `integration_outbox` | integrations | Webhook deliveries to send or retry; DEAD after `webhook_max_attempts` (design.md §17.5) |
| `work_tasks` | tasks, picking, mobile, labor | Floor work as tasks, every kind (design.md §21.1); settled with `done_by`, units, lines, distance, standard and actual seconds when finished (§21.2); SHORT tasks hold their quantity off allocation until a count (design.md §17.3). `storage_space.pick_sequence` sets the walk |
| `work_task_events`, `worker_task_kinds`, `worker_zones` | tasks, labor | What happened to each task (§21.1); what each worker may do and where |
| `labor_standards`, `indirect_activities` | labor | Standards per kind (engineered, historical; ended rows kept), time on work that isn't a task (§21.2) |
| `cycle_counts`, `cycle_count_lines` | cycle_counts | One count per location and day; lines are written on submit |
| `schedule_pallets` | schedules | The saved load schedule: one row per unit of work (shift, worker assignment, load, pallet, dock, times). Rebuilt by migration 0006. |
| `shifts`, `shift_workers` | mobile, warehouses, schedules | The only schedule model. Schedule editing creates shifts; assignments are deactivated, never deleted. |
| `exceptions`, `exception_resolve_actions` | exceptions, rules | Resolving records the action, its ref and note on both |
| `settings` | common, settings | |
| `companies` (+ a legacy `company` in `temp.db`) | companies | |
| `dock_hours`, `dock_closures` | appointments | Dock opening hours per weekday and closures (design.md §19.1); `docks.direction` |
| `dock_appointments`, `appointment_loads` | appointments, gate, loads, rules | A dock and time for loads, its status and arrival |
| `user_invitations` | appointments (accounts) | Carrier user invitation links: hashed token, expiry, used, accepted; `users.company_id` |
| `receipt_lines`, `receipt_extras` | receipts, loads | What arrived of each expected lot (expected, received, damaged, reason, never arrived) and stock not on the ASN (design.md §19.2) |
| `receipt_photos` | receipts | One photo per received pallet |
| `job_runs` | rules (daily) | The last day each daily job ran, and a note (design.md §20) |
| `item_velocity`, `item_velocity_history` | velocity, cycle counts, slotting, inventory | Per warehouse and SKU: pick lines, units, value, orders, rank, class (locked or computed); class changes (§20.1) |
| `space_snapshots` | space | Daily positions, cube and weight per warehouse, region and type (§20.2) |
| `slotting_runs`, `slotting_moves` | slotting, moves | Proposed and applied moves (§20.3); `storage_space.level_height`, `max_weight`, `slottable` |
| `yard_spots`, `yard_trailers`, `yard_trailer_loads` | yard, gate, loads, rules | Yard spots, trailers on site (and gone) with their place and state, and their loads (design.md §19.3); `companies.detention_free_hours`, `docks.scan_code`, `work_tasks.trailer_id` and the from/to spot and dock |
| `receipt_reports` | receipts | One per completed receiving load: totals, discrepancy, status, email state; `loads.vendor_company_id`, `companies.receiving_report_email` |
| `container_details`, `container_loads` | gate, integrations | Gate visits (truck, driver, carrier, in/out) and their loads (design.md §15.7) |
| `api_keys` | auth | Hashed integration keys with a role |
| `integration_webhooks`, `integration_deliveries` | integrations | Event webhooks and their delivery attempts |
| `mobile_requests` | mobile (replay) | Saved answers per (device, request id), 7 days |
| `maintenance_issues` | maintenance | |
| `return_reasons`, `rmas`, `rma_lines`, `rma_receipts`, `return_arrivals` | returns (C1) | RMAs, their receipts (each a lot on a RETURN_PENDING hold) and returns without one (design.md §18.1) |
| `return_dispositions` | returns (C2) | Each part's disposition (receipts, arrivals and dispositions keep their photo on the row). `qc_rules.context` RECEIPT or RETURN; `items.graded_from_sku` |
| `vendor_returns`, `vendor_return_lines` | returns (C3) | Returns to vendor; `loads.vendor_return_id` links its shipping load |
| `recalls`, `recall_scopes`, `recall_customers` | returns (C4) | Recalls, what they cover, the customers who got the stock; `inventory_holds` has `date_field`, `date_from`, `date_to`, `recall_id` (scope SKU_DATE_RANGE) |
