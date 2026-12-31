# Known Issues

These issues were found by reading the code on branch `sql-lite_db` (`277ecf5`) and comparing it against the live `temp.db` schema. `cargo check` passes, so every item below is a **runtime or logic** defect. None of them are tracked as GitHub issues yet.

Severity: **P1** breaks a user-facing flow · **P2** wrong data or a security weakness · **P3** cleanup, consistency or tech debt.

## Backend: broken flows

| # | Sev | Where | Problem | Fix |
|---|---|---|---|---|
| 1 | P1 | `src/auth/mod.rs` `configure()` | `pin_login_handler` isn't registered, so mobile login (`POST /api/pin/login`) returns 404 | Add `.service(pin_login_handler)` **Fixed (T7).** |
| 2 | P1 | `src/mobile/service.rs` `find_worker_info` | Joins `worker_shifts`, but the table is `shift_workers`. Every mobile worker call fails. | Rename the table in the query. Also filter to current/future shifts instead of `ORDER BY shift_start LIMIT 1`. **Fixed (T8).** |
| 3 | P1 | `src/mobile/service.rs` `update_worker_timecard` | The early clock-in check is inverted (`shift_start < now - N`). Clock-out reuses `max_early_clock_in_min`. Punches go to `shift_workers`, not `timeclock`, so timesheets never see them. | Change the check to `shift_start - N > now` and use `max_early_clock_out_min`. Decide which table is the source of truth (see #20). **Fixed (T9).** |
| 4 | P1 | `src/mobile/mod.rs` | `get_worker_timecard` isn't registered, and `map_timeclocks_to_punch` always returns `Vec::new()` | Register the route and implement the mapping **Fixed (T10).** |
| 5 | P1 | `src/mobile/service.rs` `find_worker_shifts` | `date('now - 8 hours')` isn't valid SQLite and evaluates to NULL | `datetime('now','-8 hours')` **Fixed (T8).** |
| 6 | P1 | `src/workers/service.rs` `find_all_timeclocks` | `TIMESTAMPDIFF(MINUTE, …)` is MySQL-only, so the timesheets page fails | `CAST((julianday(clock_out)-julianday(clock_in))*1440 AS INTEGER)` **Fixed (T11).** |
| 7 | P1 | `src/maintenance/service.rs` | create: 13 `?` placeholders for 7 binds. assign/resolve: mismatched quote `'ASSIGNED\``, MySQL `now()`, `select worker_id from workers` (the column is `id`), an extra `)`, a missing comma before `updated_by`. assign/resolve also return `last_insert_rowid`. | Rewrite the three queries. Use `rows_affected`. Ideally use `query!` so they're compile-checked. **Fixed (T14).** |
| 8 | P1 | `src/loads/service.rs` `receive_pallet_for_load` | `SET lots.updated_by` (a qualified column) is a syntax error in SQLite | `SET updated_by = ?` **Fixed (T13).** |
| 9 | P1 | `src/warehouses/service.rs` `update_pin` | Updates `workers.badge_pin/badge_code`, but those columns are in `user_devices` | Upsert into `user_devices` by `user_id` **Fixed (T12, with T38: one badge per worker, registered on a device).** |
| 10 | P1 | `client/frontend/src/StorageDetailsModal.tsx` | The save handler POSTs the storage object to `/api/worker` | POST to `/api/warehouse/{id}/storage`, or PUT for an edit **Fixed (T15).** |
| 11 | P2 | `src/main.rs` `health_check` | Takes a `web::Path<String>` the route doesn't have, so extraction fails. It also reports the DB as "Ok" without checking it. | Remove the param. Run `SELECT 1`. **Fixed (T16).** |

## Backend: data correctness

| # | Sev | Where | Problem |
|---|---|---|---|
| 12 | P2 | `loads::find_all_loads` and others | `number_of_pallets` is counted from `load_pallets`, but `save_load` only sets `pallets.load_id`, so the count is always 0. Dock-window estimates then fall back to the 240-minute maximum. **Fixed (T22).** |
| 13 | P2 | `inventory::sync_items` | `WHERE sku IN (?)` bound to `"a,b,c"` matches nothing when there are several SKUs, so existing items take the "new" path (`INSERT OR REPLACE` with `id = NULL`). That duplicates rows or fails on the UNIQUE sku. **Fixed (T23).** |
| 14 | P2 | `storage::update_storage` | Returns `last_insert_rowid()` after an UPDATE. Neither insert nor update writes `storage_region`. **Fixed (T24).** |
| 15 | P2 | `loads::compute_dock_for_load` | It runs on the pool while the load is still uncommitted inside a transaction. The overlap check is asymmetric: it adds the *other* load's window to the wrong side. A failed dock search writes an exception outside the transaction. **Fixed (T25).** |
| 16 | P2 | `loads::find_workers_for_warehouse_during_shift` | Queries the table `schedule` (it should be `schedules`) and references `loads.warehouse_id` without a join. Unused today, but `build_schedule_for_loads` depends on it, and that function divides by `num_workers`, which can be 0. **Fixed (T28).** |
| 17 | P2 | `loads::find_next_available_storage_location_in_region` | `todo!()` panics if anything reaches it **Fixed (T28).** |
| 18 | P2 | `exceptions` | `x-total_count` holds the page length, not the total. `timeframeId` is ignored. `add_unique_exception` fetches every NEW exception on each call (O(n) per candidate). Exception code `1` is reused for "no dock". `insert_exception` writes `created_by = 0`. **Fixed (T27).** |
| 19 | P2 | `companies::find_all_companies` | `.unwrap()` on the address lookup panics when a company has no address, and `IN ()` with an empty list is invalid SQL **Fixed (T26).** |
| 20 | P3 | Schema | Two models for the same thing: `timeclock` and `shift_workers.clock_in/out` for punches, and `schedules` (string `shift_id`) and `shifts` (table) for scheduling. `shift_workers.clock_in/clock_out` are `NOT NULL`, which makes "scheduled but not clocked in" impossible to represent. **Fixed (T8–T10): see [design.md §12](design.md#12-decision-one-punch-model-and-one-schedule-model-t6-ki-20).** |

## Security

| # | Sev | Problem |
|---|---|---|
| 21 | P2 | The CORS policy is `allow_any_origin()` together with `supports_credentials()`, which lets any site make authenticated requests from the browser **Fixed (T17).** |
| 22 | P2 | The JWT cookie isn't `HttpOnly` or `Secure` and has no `SameSite`. The token is also returned in the body and kept by the web client. **Fixed (T18).** |
| 23 | P2 | Login with an unknown username returns the raw DB error as a 400 (user enumeration). If a user has a NULL password, `user.password.unwrap()` and `PasswordHash::new(..).unwrap()` panic. **Fixed (T19).** |
| 24 | P2 | `/register` needs only *some* authenticated user, not an admin. Maintenance writes, pallet receive and the scan endpoints have no role checks. **Fixed (T20).** |
| 25 | P2 | A badge PIN is a 4-digit plaintext string compared in SQL, with no rate limiting or lockout. `auth_events` exists but nothing writes to it. **Fixed (T21).** |
| 26 | P3 | `JWT_EXPIRED_IN`/`JWT_MAXAGE` are required but ignored (12h and 24h are hard-coded). The authorization header parse uses `split_at(7)` and `to_str().unwrap()`, so a short or invalid header panics. **Fixed (T18).** |
| 27 | P3 | All seed users share one password hash. (Not an issue: `.env` is correctly git-ignored, and git history shows it has never been committed. It must stay that way.) |

## Robustness

| # | Sev | Problem |
|---|---|---|
| 28 | P2 | Query-param parsing uses `.expect()` (`/exceptions`, `/mobile/worker/shifts`, `/mobile/worker/timecard`). Bad input panics the worker thread. **Fixed (T29).** |
| 29 | P3 | `POLLING_INTERVAL` is read, but `.env` sets `POLLING_INTERVAL_MIN`, so the rules run hourly no matter what. **Fixed (T30).** |
| 30 | P3 | Settings are cached once at startup, so changing them requires a restart **Fixed (T31).** |
| 31 | P3 | The SPA catch-all has no `index.html` fallback for unknown paths, so a browser refresh on `/inventory` returns 404 **Fixed (T32 (fallback shipped in #11)).** |

## Duplication & consistency

| # | Sev | Problem |
|---|---|---|
| 32 | P3 | The storage endpoints are defined in both `warehouses/mod.rs` and `storage/mod.rs`, with matching service functions and a `Storage` struct in each. The `storage` registration wins. The `warehouses` copies are dead code and also lack the DECIMAL→FLOAT casts. **Fixed (T33).** |
| 33 | P3 | `swagger.rs` leaves out maintenance, mobile, storage, workers, `put_load_receive_pallet`, `get_all_pallets_for_load` and `get_warehouse`. Some annotations have the wrong paths or descriptions (for example `get_all_users` is documented as `/api/logout`). **Fixed (T34).** |
| 34 | P3 | Two error JSON shapes (`{"error"}` and `{"status","message"}`), plus some plain-string responses (`put_exception_resolve`) **Fixed (T35).** |
| 35 | P3 | Singular and plural routes are mixed (see `agent-os/standards/backend/api-urls.md`) **Fixed (T36).** |
| 36 | P3 | `sql/sqlite/0001_schema.sql` still has MySQL syntax: `UNSIGNED`, `CREATE TABLE … SELECT`, `ALTER … FIRST`, `default(uuid())`. It can't recreate `temp.db` cleanly. The SQLite DB seems to have been built by hand. **Fixed (T1): the schema now lives in `migrations/`.** |
| 37 | P3 | There's no migration tooling (`sqlx migrate` isn't used). The Dockerfile sets `SQLX_OFFLINE=true`, but no `.sqlx/` data is committed. **Fixed (T2, T5; `.cargo/config.toml` makes offline builds the default since T16).** |
| 38 | P3 | The frontend mixes `@material-ui/core` v4 and `@mui/material` v5, and `NavItem` relies on v4 `activeClassName` **Fixed (T37; the MUI move itself landed in #11).** |
| 39 | P3 | The mobile app hard-codes `hostName` and `deviceId` (`1111-2222-3333-4444`), so every device presents the same id **Fixed (T38).** |
| 40 | P3 | Large artifacts are committed: `client.tar` (12 MB) and `temp.db`. `.DS_Store` and the Flutter `build/` folder are untracked but not git-ignored. **Fixed (T39).** |
| 41 | P3 | There are no automated tests: backend, frontend and mobile have only the default scaffold tests **Fixed:** backend (T3, T4: `src/tests/`, run by `cargo test`), mobile (`device_settings_test.dart` from T38, `workflows_test.dart` from Phase 1), frontend (`loadCsv.test.ts`, run by `npm test`, from Phase 1). The web pages had no component tests; Phase 2 added `ExceptionDetailsModal.test.tsx`, the rest still have none. |

## Found while building Phase 1

| # | Sev | Problem |
|---|---|---|
| 42 | P2 | `items` DECIMAL columns hold whole numbers as INTEGER (SQLite NUMERIC affinity), so `GET /inventory` failed with a decode error once an item had a whole-number size or temperature. **Fixed** (the inventory queries cast to REAL). |
| 43 | P3 | Times are stored without a zone and sent as UTC, so the web shows them shifted into the browser's zone (a 08:00 shift shows as 0:00 in PST), and the demo seed's "today" is the UTC date. The `time_zone` setting isn't used yet. **Fixed in Phase 3** (design.md §15.9): `time_zone` is an IANA zone; shift windows and the dashboard's day use the warehouse zone, and the web formats every time in it (`locale.ts`). Times are still stored as UTC without a zone (KI-52). |
| 44 | P3 | The iOS app had no camera usage description, so scanning would crash on a device. **Fixed** (`NSCameraUsageDescription` and `NSPhotoLibraryUsageDescription` added for the scanner and issue photos). |

## Found while building Phase 2

| # | Sev | Problem |
|---|---|---|
| 45 | P3 | Mobile "push" notifications are the in-app feed, polled every minute while the landing screen is open. Real push needs FCM/APNs device tokens and a provider account. **Fixed (J5, design.md §24.5)**: FCM push, optional; the Firebase app plugin still needs the deployment's Firebase project. |
| 46 | P3 | Webhooks are limited to admins and don't follow redirects, but the server will still POST to any http(s) URL an admin enters, including internal addresses. Block private and loopback ranges before letting other roles add webhooks. Since Phase 3 this needs MANAGE_INTEGRATIONS, and the same applies to integration webhooks (§15.6). **Fixed (J3, design.md §24.2).** |
| 47 | P3 | Seed 9000's demo exceptions all used code 9, which now means DOCK_IDLE. **Fixed** (seed 9003 gives them codes 3, 4 and 0 from their messages). |
| 48 | P3 | `pallets_history`, `lots_history` and `loads_history` grow with every write and have no retention or archiving. **Fixed (J1, design.md §24.3).** |
| 49 | P3 | Inventory valuation uses one `unit_cost` per item: there is no FIFO or average costing by lot or receipt. **Fixed (B10, design.md §16.10).** |
| 50 | P3 | The rule thresholds are evaluated on each engine pass (`POLLING_INTERVAL_MIN`, default 60), so a pallet not put away after 120 minutes may be reported up to an hour later. |

| 51 | P3 | Refreshing `/` while logged in went to the login page: `App` read the saved user in an effect, after the landing page had already redirected. **Fixed** (`App` reads it on the first render). |

## Found while building Phase 3

| # | Sev | Problem |
|---|---|---|
| 52 | P3 | Times are stored as UTC without a zone marker, and the web formats them in the global `time_zone`, not a warehouse's override. The mobile app formats in the device's zone. |
| 53 | P3 | Single sign-on checks the ID token's issuer, audience, expiry and nonce but not its signature (it comes straight from the token endpoint over TLS, which OpenID Connect allows). There is no JWKS check, no single logout, and the provider's discovery document is fetched on every sign-in. **Fixed (J3, design.md §24.2).** |
| 54 | P3 | Tenants are fixed at startup (`TENANTS`); adding one needs a restart and there is no tenant admin API. Each tenant has its own pool of up to `MAX_DB_CONNECTIONS`. **Fixed (J6, design.md §24.6).** |
| 55 | P3 | A role change applies at the user's next login: the role is in the token, which lasts up to `JWT_EXPIRED_IN` (12 h). Revoking access now means deactivating the user. **Fixed (J2, design.md §24.1).** |
| 56 | P3 | Integration webhooks are sent once, with no retry or backoff, and `integration_deliveries` has no retention. **Fixed for retries** (A6: `integration_outbox`, backoff, dead deliveries; design.md §17.5). Neither table has a retention period yet. **Retention fixed too (J1, design.md §24.3).** |
| 57 | P3 | The mobile offline queue covers receive and putaway only; clock in/out, maintenance reports and scans still need the network. A replayed answer is keyed by device and request id, not by user. |
| 58 | P3 | "Get next task" hands out picks and counts, but the mobile app has no pick or count screen yet: they are done on the web. **Fixed for picks** (A3: the Pick screen, design.md §17.3). **Fixed (F1):** the Count screen (design.md §21.1). |
| 59 | P3 | The hand-written `schema.ts` and `model.dart` types remain for the older pages and screens; only new code uses the generated `api-types.ts` / `api_models.dart`. **Fixed (J4, design.md §24.4).** |
| 60 | P3 | Database portability is groundwork only (design.md §15.10): SQLite is the only engine, and some SQLite-only SQL remains outside `sql.rs`. **Partly fixed (J7, design.md §24.7)**: `RETURNING id` and a ratcheting guard; Postgres itself is still to do. |
| 61 | P3 | Checking a truck in links its loads but doesn't move them (e.g. to AT_DOCK); the dock team still changes the load status. **Fixed (2026-12-30):** a trailer the gate puts straight at its appointment's dock takes its loads there and AT_DOCK, as a yard move does. A truck without a trailer number (no yard placement) still leaves the load status to the dock team. |

## Found while building Group B

| # | Sev | Problem |
|---|---|---|
| 62 | P3 | The inventory ledger (`inventory_transactions`) has no retention or archiving, like the history tables (KI-48). It must be archived, never deleted, because it is the audit trail. **Fixed (J1, design.md §24.3).** |
| 63 | P3 | Stock that existed before the ledger has only an opening balance, timed when the ledger started, so the ledger can't explain earlier movements. |
| 64 | P3 | The mobile app has no unit picker: it has no quantity entry yet (receive and putaway take whole pallets). Putaway size checks use the item's base dimensions, not the unit a lot was received in. |
| 65 | P3 | `items.default_uom` is still editable but only names the base unit when the item is created; afterwards the units come from `item_uoms`. |
| 66 | P3 | A test assumed missed clock-ins exist whenever it runs, so it failed late in the day (UTC). **Fixed** (it now only looks for one when some are missed). |
| 67 | P3 | Orders can't be cancelled while something is picked but not shipped, and there is no "unpick" yet to return picked stock to a location. Until one exists, ship the load or fix it through a cycle count. |
| 68 | P3 | `POST /orders/plan` creates its loads one at a time, each in its own transaction. Two planners running it at once for the same orders could plan an order twice; planning onto one load (`POST /loads/{id}/orders`) is a single transaction. **Fixed (2026-12-30):** planning reads what is left and makes every load in one write transaction (`loads::save_load_in`), so a second planner waits and finds the orders planned. |
| 69 | P3 | The mobile app has no order screens yet (orders are office work; pick tasks came with A3). The dashboard has no order KPIs yet. |
| 70 | P3 | A short pick's missing quantity stays on the lot, held off allocation until its location is counted (design.md §17.3). Until then the lot's on-hand figures still include it, and the hold covers every short on that lot. |
| 71 | P3 | Pick tasks are one per pick; batching of several picks at one location came with waves (A4, **fixed**, design.md §17.6). An offline confirm is checked only for the location and SKU or lot on the device; a GTIN is checked when it reaches the server, and a refusal there shows in the queue's failures. |
| 72 | P3 | Batch picks are sorted to orders at packing by scanning the pallet or tote they were picked onto (A4, see KI-75). Cartons aren't stacked onto outbound pallets in the data. A cancelled load's cartons stay as they were, like its picked stock (KI-67). |
| 73 | P3 | Weights are entered by hand at the packing station; there is no scale integration yet (Group I). Sizes and weights have no unit of their own: carton types must use the same units as the items. |
| 74 | P3 | Waves (A4): a picker's zone is chosen on the handheld and forgotten when the app closes; there is no default zone per worker yet. Template cutoff times are UTC, not the warehouse's time zone. A wave can't take more orders once planned; cancel it and plan again. |
| 75 | P3 | A batch is sorted to orders at packing, which finds the orders by the pallet or tote they were picked onto (§17.4); there is no put wall yet. A cluster tote isn't checked to be empty of other stock, only to hold no other live order. |
| 76 | P3 | Freight documents (A7): freight is described per item, not per unit of measure. Carrier (commodity) lines show net item weight × pieces, while a stop's weight is gross (carton weights), so with packed stock the lines don't add up to the stop total. Pallets are counted as handling units only when they hold unpacked stock, and a pallet holding stock for two stops counts on each, so the master total can be higher than the pallets on the truck; there is no pallet build of cartons yet (KI-72). |
| 77 | P3 | Cross-docking (A8): lanes aren't checked for temperature or shelf size, so a cold item can be cross-docked to an ambient lane. Demand counts only orders planned onto a load. A cancelled cross-dock pick leaves its stock in the lane (it can then be allocated to any order, or moved), and CROSS_DOCK_STALE reports it. |
| 78 | P3 | Parcel shipping (A9): built against EasyPost's documented API and tested only with a mock; try it with an EasyPost test key before buying real postage. The tracking webhook has no login, so it reaches the default tenant only (other tenants' parcels aren't updated). Labels are PDF only (ZPL for thermal printers waits for Group I). A carton's parcel is one package: there is no multi-piece shipment, no customs form for international parcels, and no insurance or signature options. |
| 79 | P3 | Adjustments (B3): the mobile Adjust screen has no photo yet (the API and web take one). Adjustments find a lot through its pallet scan, so a lot is adjusted from the pallet it is on. Approval thresholds are checked when the adjustment is requested, not again at approval (stock is re-checked). The adjustments report counts posted adjustments only; counts and disposals accepted before B3 aren't in it (they are in the ledger). |
| 80 | P3 | Holds and QC (B4): QC rules run only when a pallet is received, not for stock already on hand or created by other paths (an ASN's lots are checked when they are received). A VENDOR rule matches the item's preferred vendor, since loads don't record a vendor, and there is no item category to match on. A LOCATION hold covers what is in the location now, not stock put there later. The mobile inspection rejects the whole lot under a REJECT rule (the web form can reject part). Storage location views don't show hold badges yet (lots and the inventory list do). |
| 81 | P3 | Moves and transfers (B2): a whole-pallet move task doesn't reserve its stock, so allocation can pick from a pallet that is about to move (the pick task follows the lot when it moves). The web Move action is on the inventory dialog only, not on location views; the handheld moves one lot at a time (the API also moves a pallet or a location). A transfer can't be part-shipped or have its lines changed once picking starts; cancel it and make another. Transfers have no lot codes on their lines. |
| 82 | P3 | Replenishment (B6): pick faces have no bulk CSV import (their fill levels are on the layout's pick-face overlay since L4, §25.7). A REPLENISH task moves one lot, so a face refilled from several small lots takes several tasks, one after another. An empty face may be overfilled by up to one `replenish_uom`. There is no demand-based (forecast) replenishment and no STAGING role. |
| 83 | P3 | Containers (B7): capacity counts outermost containers only; there is no `capacity_type`, so a shelf can't count cases (decision D2, deferred). Picks are by lot: there is no full-container pick or ship of a case by its LPN. Packing cartons (A5) aren't CARTON containers. LPN labels can't be printed yet (the LPN is in the container view). **Fixed (D4)** for LPN labels: Inventory → Containers prints them (design.md §19.4). Unnesting a container doesn't check that its location has a free slot. Cross-docking a pallet covers only its own lots, not the cases on it. |
| 84 | P3 | `pallets` has two sets of history triggers (migrations 0001 and 0007), so each pallet change writes two `pallets_history` rows with different `version_op` codes. Found while building B7; `lots` and `loads` have one set each. **Fixed (J1, migration 0045).** |
| 85 | P3 | Serials (B8): registered on the web or API only; the handheld captures serials at pick, not at receipt, and ASN import doesn't take them. Packing doesn't check serials per carton, the shipment notice doesn't list them, and adjustments, disposals, cycle counts and transfers of a FULL item don't name serials (an adjusted-out unit keeps an IN_STOCK serial; the serial count shows it as missing). Returns (RETURNED) and scrapping (SCRAPPED) have no flow yet. Turning tracking to FULL with stock on hand needs that stock's serials registered by hand. |
| 86 | P3 | Kitting (B9): stock already at the assembly location counts toward a work order but isn't reserved for it, so allocation or another order can take it before completion (completion then fails with what is short). The new kit or component lot goes on a new pallet without a room check. Serial-tracked components or kits aren't handled (their serials aren't consumed or created). Kits aren't built on demand for orders. |
| 87 | P3 | Costing (B10): components from a broken kit take their item cost, not a share of the kit's. The purchase-order integration doesn't carry a cost to receipts. Changing a warehouse's method doesn't rebuild its averages, and ledger rows from before B10 have no cost. An AVERAGE receipt and a FIFO pick in the same SKU can't mix, since the method is per warehouse. |
| 88 | P3 | Warehouse layout (L1+L2): zones are rectangles, not polygons, so an L-shaped zone takes two. Objects rotate in quarter turns only. A layout object's region and temperature apply only to the locations it generates; a hand-made location placed on the plan (SPACE) keeps its own. Overlaps are checked between footprints, so a back-to-back rack's spine and a tunnel aisle under a rack can't be drawn. Two admins can't edit one draft at once: the second save is refused (stale revision) and must reload. |
| 89 | P3 | `warehouse_layouts` is kept after its rows move into layout version 1 (§25.4) but nothing reads it any more; drop it in a later migration. The `map_*` columns of `storage_space` and `docks` are now filled by publishing a layout for placed objects, and the storage and dock forms still accept them for locations and docks not on the plan. |
| 90 | P3 | Layout overlays (L4): workers aren't shown at their last scan. Pick activity counts PICK ledger rows only (moves and replenishments aren't activity). The tasks overlay maps exceptions to locations only for lot, short-pick and cycle-count exceptions; the others (loads, docks, orders, waves, holds) aren't about one location. Value is the cost of stock, not its selling price. Overlays read the live tables on each 30-second refresh, with no caching, so a very large warehouse may want one later. |
| 91 | P3 | Layout 3D view (L3): the 30 fps goal for 50,000 locations hasn't been measured on a mid-range laptop. Building the slots is fast (about 60 ms for 50,000) and they're one draw call, but rendering hasn't been profiled. Walking has no collision (it walks through racks), and walk mode wasn't tested by automation (pointer lock needs a real click). Labels show only when a layout has 80 objects or fewer. A slot clicked in a draft can't open a location until it's published, and the published version can't be shown side by side with a draft. |
| 92 | P3 | Pick paths (L5): a route starts at its first stop in walk order, not where the picker is. Where one-way aisles or unjoined aisles leave no way through, a walk is a straight line (the check warns about such layouts). A location joins its nearest aisle even when it is far from it (a lane across the floor). Lane heights and levels don't add travel. The walk order changes only when a layout is published, and it is filled only for the plan's locations; hand-made locations off the plan keep theirs. Pickers' task lists use the walk order, not each wave's route. |
| 93 | P3 | Unified tasks (F1): the queue sorts every OPEN task the worker may do on each request, then claims from the first 50. Fine for hundreds of open tasks; a large queue needs the roadmap's pre-filter (top N by priority and due time per kind and zone) before scoring. The interleaving uses Manhattan distance on the floor, not Group E's travel cost, and a task without a location counts as anywhere. |
| 94 | P3 | Unified tasks (F1): the dashboard has no task tiles yet (open tasks by kind and age, workers busy and idle), and the demo data has no finished tasks or task events. Both come with F2. Yard moves aren't a task kind until Group D adds the yard. **Fixed (F2)** for the dashboard tiles (workers busy and idle, open tasks) and the demo data (`9007_demo_labor.sql`). **Fixed (D3)** for yard moves (YARD_MOVE, design.md §19.3). |
| 95 | P3 | Unified tasks (F1): TASK_STALLED uses one limit (`task_stalled_minutes`) for every kind until F2's standard times. A paused task keeps its claim, so a worker who pauses and walks away holds the task until a supervisor reassigns it; nothing raises a stalled paused task. F2 has standard times now, but TASK_STALLED still uses the flat limit; WORKER_IDLE doesn't see a worker who paused a task and walked away either (a paused task isn't in progress, so they show as idle, which is the point, but the task stays theirs). |
| 96 | P3 | Unified tasks (F1): handhelds older than build 2 can't pick or move against this server (the old endpoints are gone, decision D5); they are told to update at sign-in only if they already have the version check, which builds before 2 don't. Release the app and server together. |
| 97 | P3 | Labor (F2): performance and utilization are worked out on demand from tasks, punches and activities; there is no `labor_daily` table built nightly (the roadmap's plan; Group E's daily job helper, `rules/daily.rs`, now exists for it). Fine for a warehouse's month; a year across all warehouses would be slow. Days are UTC days, and a task counts entirely on the day it finished. |
| 98 | P3 | Labor (F2): historical standards are a base time only (the median time of a task), so they don't scale with units or lines the way an engineered one can; distance uses Manhattan distance on the floor plan, not Group E's travel cost; units for a received or put-away pallet are what is on the pallet when it is settled. Team means the worker's default shift, not the shift they worked. |
| 99 | P3 | Labor (F2): the worker's page (the Workers edit dialog) has no Performance tab, as the roadmap asked; workers see their numbers on People → Labor (My performance) and on the handheld's My day. Labor planning (F3) is next. **Fixed (2026-12-31):** the Workers dialog has a Performance tab: the worker's numbers by day or kind of work, from the same report as People → Labor. |
| 100 | P3 | Labor plan (F3): worked out on each request (the page refreshes every five minutes), not stored in `labor_forecasts` hourly as the roadmap planned. Known inbound work is only pallets already on a load (a load without pallets counts nothing); appointments (Group D) and expected replenishment from item velocity (Group E) aren't there yet, so the "usual" baseline stands in for them. Packing isn't counted (no task kind or standard). The what-if for workers is on the page only; it doesn't change the schedule. |
| 101 | P3 | Dock appointments (D1): vendor and customer aren't set on appointments yet (the columns exist), so the on-time report by vendor puts everything under "No vendor"; they come with D2's receipts. **Fixed (D2)** for the vendor: the on-time report takes it from the appointment's loads; customer is still unset. Emails to the carrier need SMTP_URL; without it nothing is sent and invitation links are shown to the admin to pass on. | Fill vendor and customer from the loads in D2 |
| 102 | P3 | Dock appointments (D1): opening hours are checked from the start day's hours only, so an appointment crossing midnight into a closed day is allowed; the dock-use report doesn't take closures off the open minutes; the schedule grid doesn't shade closed hours or closures; a load without pallets holds a dock for the 4-hour maximum. **Partly fixed (2026-12-30):** a booking is checked against the joined opening windows of the days around it, so a night shift runs into a closed morning and two days open to midnight join; the dock-use report takes closures off the open hours; the schedule grid shades closed hours (including a night shift past midnight) and closures. A load without pallets still holds a dock for the 4-hour maximum (nothing to size it by). |
| 103 | P2 | Carrier accounts (D1) are the first logins from outside the company. Scope is enforced at the token check (carriers are refused on every non-portal path, tested over every route), but the design asks for its own security review before release: rate limits on `/invitations/accept`, invitation emails, and the portal's queries. **Reviewed (2026-12-29).** Portal queries: every handler scopes by the caller's company (`scope`, `booking_loads`, `owned`), another company's load or appointment is a 404, and availability shows only free slots and dock names: no change. Fixed: `/invitations/accept` allows 10 bad links per connecting address in 15 minutes, then 429 (in memory, per process; behind a reverse proxy the limit is shared by everyone), and turns a bad link away with a read instead of the write lock; accepting a link records PASSWORD_RESET and ends the user's other sign-ins, as an admin reset does; an invitation isn't emailed when `ALLOWED_ORIGINS` is empty (the link would have no host). | Done |
| 104 | ✅ | Fixed with Group C: action 281 sends damaged stock back to its vendor on a DRAFT vendor return (design.md §18.3), beside release (280) and scrap (282). | |
| 105 | P3 | Receiving with discrepancies (D2): the vendor email attaches the CSV but doesn't link the photos (they are behind the login); the printable page and the web report show them. Email goes out from the 30-second loop in the server, not a separate outbox, so a restart between attempts only delays the next try. A photo taken offline on the handheld isn't queued: the receipt is, and the screen says to add the photo from the web. | |
| 106 | P3 | Receiving with discrepancies (D2): counts are refused on transfer loads (a transfer's lots move as a whole); a short transfer is handled at the sending warehouse. Tolerance is per line, not per load or per vendor. The receipt report is built once, at completion: counts can't be corrected afterwards except by an inventory adjustment, which the report doesn't show. | |
| 107 | P3 | Yard management (D3): a trailer placed at its appointment's dock at check-in doesn't move its loads AT_DOCK (the D1 behaviour is kept: staff or the dock schedule do that); only a yard move to a dock does. Placement takes the first free spot of the best type, not the nearest one, and there is no map-distance suggestion. A trailer can't be in two warehouses' yards, but a trailer number is only unique while on site, so history may repeat numbers. **Fixed in part (2026-12-30):** a trailer placed at its appointment's dock at check-in now takes its loads there and AT_DOCK (KI-61). Nearest-spot placement and repeated trailer numbers in history stand. |
| 108 | P3 | Yard management (D3): detention counts only while a trailer has an unfinished load, so an empty trailer dropped for outbound never accrues it; there is no carrier invoice or charge rate, only hours. The dwell report groups by the UTC month of arrival, not the warehouse's time zone. Yard moves are online only on the handheld (no offline queue), and the map draws a trailer at a dock just below the dock's shape. | |
| 109 | P3 | Receiving labels (D4): there are no printers yet (Group I), so `receiving_label_printer` is unused: labels print from the browser and ZPL is a download; the handheld shows the new LPN but can't print it. A pallet's SSCC is fixed by its id, so relabelling a pallet that already has its SSCC reprints the same code. Only (15) best-by is printed, never (17) expiry. The GS1 FNC1 separators in the web's bar codes (JsBarcode) and the ZPL haven't been checked with a scanner. Only the pallet, load-pallet and container lookups read a GS1 scan of (00); other scan fields need the plain LPN. | Send ZPL to printers with Group I |
| 110 | P3 | ABC velocity (E1): counted from PICK ledger rows and kit builds only, so a pick done before the ledger existed, or stock shipped some other way, isn't counted. A pick split across lots counts once per pick. Daily jobs run by the UTC hour, not the warehouse's time zone, and the job runs every warehouse in one pass (fine for thousands of SKUs; not timed on a large data set yet). The item dialog doesn't show the class (Stock, the ABC report and slotting do). | Time on a large generated data set |
| 111 | P3 | Space utilization (E3): cube uses the base unit's (or the item's default) size for every unit, so cases stored as cases are counted as so many base units; a location's shelf size of 0 means unknown. Region alerts refer to the region's first location (exceptions have no text ref). The snapshot keeps only totals per region and type, not per location, so the map's volume layer is live only. | |
| 112 | P3 | Slotting (E2): the plan is greedy (fastest first, best single trade), not an optimal assignment, and only swaps and moves to empty locations: no three-way rotations. "Food" for hazmat (D3) is taken to be temperature-controlled locations; there is no food flag on items. MAP distance is straight-line to the nearest outbound dock, not along aisles. Scope ALL treats each single-SKU location as a slot and doesn't yet suggest an item's preferred region. | |
| 113 | P3 | Slotting (E2): a swap's legs are made one after another as tasks are confirmed; cancelling a leg stops the swap and leaves the stock where it is (the temporary location may hold it, with its face pointing there) for a planner to sort out. Moves run at priority 4 with no release window, and the dashboard has no slotting or utilization tiles yet. | Dashboard tiles |
| 114 | P3 | API schema names must be unique across modules (utoipa keys them by type name): a second `RunDto` or `ImportResult` silently replaced the first in the generated clients until renamed (`VelocityRunDto`, `SlottingRunDto`, `AttributesImportResult`). **Fixed:** `swagger::schema_name_tests` now fails on a repeated name. | |

## Found while building Group K (end-to-end tests)

Fixed in the same change, found by the new suites: the Stock page answered 500 when every lot of
an item had no best-by date (summary `bestByDate` is now optional); `GET /api/workers/timeclocks`
gave everyone's hours to any signed-in user (now MANAGE_WORKFORCE, like the page); `/packing` opened
for roles without floor work; Reports offered the valuation, cost-of-goods and timesheet tabs to roles
the server refuses; `POST /api/waves` could fail with "database is locked" (wave routes now take the
write lock first); the whole app remounting when the locale arrived, which closed a dialog opened in the first half second (pages now wait for it); and the axe findings (rows announced as checkboxes, unnamed selects and settings
fields, unlinked location labels, low-contrast toggles and hints, a nameless progress bar).

| # | Sev | Problem |
|---|---|---|
| 115 | ✅ | Fixed: every write transaction starts with `crate::db::begin_write` (`BEGIN IMMEDIATE`), so a second writer waits on the busy timeout instead of failing with "database is locked". A deferred transaction that read and then wrote failed at once if another connection wrote in between (seen on `POST /api/waves`). A test (`transactions_start_with_begin_write`) refuses `pool.begin()` in `src/`. |
| 116 | P3 | The handheld's badge login needs the camera: the scanner dialog has no typed entry, so a device without a camera (or a wedge scanner) can't sign in. The e2e handheld tests sign in through the same service call instead. The floor screens' scan fields do take typed scans. **Fixed (2026-12-30):** the login screen's badge is a text field that takes typing or a wedge scanner (Enter moves to the PIN), with the camera as a button in it; the PIN takes 4 to 8 digits like the server; a refused sign-in says so; a handheld e2e test signs in through the screen. |
| 117 | P3 | A notification subscription's test email is titled "[OpenWMS] Error in warehouse 0: Exception"; only the body says it is a test. |
| 118 | P3 | A worker's open "Next task" claims the first task before they pick a zone, and a claimed task is offered first whatever the zone, so setting a zone afterwards doesn't change what they get until they skip or finish it. **Fixed (2026-12-30):** asking for a task with a zone puts back a task the queue claimed for the worker outside it, if not started, and gives one in the zone; a task a supervisor assigned stays theirs. |
| 119 | P3 | Items can only be created through the API (`POST /api/items`, CSV import or an integration): the web app has no page to add one. **Fixed (2026-12-30):** Inventory → Stock has a New item button (MANAGE_OPERATIONS) with SKU, name, base unit, cost, size, weight and temperature range; `POST /api/items` now refuses a SKU in use (409) or a bad value (400) with the reason instead of a 500. |
| 120 | ✅ | Fixed: the handheld CI job (Linux desktop under xvfb) passed on its first run on `main` (2026-12-23). |
| 121 | P3 | Every new location gets a cycle count due the next day, so the e2e stack accumulates count tasks as specs make locations. Harmless for the tests (they set their worker's zone), but it shows on the Tasks page of a long-lived dev stack. |

## Found while building Group M (UI components)

Fixed in the same change: the worker dialog's Last name field wrote the first name, and saving an
existing worker made a new one; the Schedule page's Skill filter did nothing; several pages took
"today" as the UTC day; and a `FormDialog` moved focus back to its first field if the user clicked
into another before the opening transition ended. The last pages on the old `fetchAll`/`create`
helpers, which swallow errors, moved to `api()`.

| # | Sev | Problem |
|---|---|---|
| 122 | P3 | The M7 guard rails are tests (`ui/hygiene.test.ts`), not ESLint: there is no `jsx-a11y` lint. The stories' axe check and the E2E axe smoke cover accessibility meanwhile. Adding ESLint (flat config, `jsx-a11y` recommended, the same import rules) is open. |
| 123 | P3 | A worker can't be edited: the server has no update route for workers (`POST /api/workers` always inserts), so the web dialog shows an existing worker read-only. Their name and email are the user account's (Admin → Users). **Fixed (2026-12-30):** `PUT /api/workers/{id}` (MANAGE_WORKFORCE) changes the phone, warehouse, shift and skills, and the worker dialog edits them; the name and email stay the user account's. |

## Found while building Group C (returns)

Fixed in the same change: a lot split from a held lot (`moves::split_lot`) didn't carry the lot's
LOT holds, so part of a held lot could be moved or picked; putaway could suggest a returns area
(RETURNS and REFURBISH spaces are now never suggested); and KI-104 (action 281).

| # | Sev | Problem |
|---|---|---|
| 124 | P3 | A recall scoped by RECEIVED date matches a lot by its own received time, so a lot split off after receipt (a move of part of it, a return's split) carries its split time and can fall outside the range. Lot-code and best-by scopes are not affected. |
| 125 | P3 | Exception 25 (recalled stock moved out of quarantine) is written inside the move's transaction and doesn't notify subscribers; it shows on the exceptions page and the dashboard only. **Fixed (2026-12-30):** exceptions raised inside a transaction (`add_unique_in`) are queued in `exception_outbox` with it and the 30-second outbox loop notifies their subscribers once it has committed. |
| 126 | P3 | Returns receiving into a RETURNS location skips the location fit and temperature checks that putaway applies: a chilled return can be put in an ambient returns cage. **Fixed (2026-12-30):** returns receiving applies putaway's room, temperature and size checks. The demo returns cage (RET-1) is chilled (36°) so it takes the demo's produce. |
| 127 | P3 | The RMA label is printed from the web dialog (the browser's print); there is no ZPL label for the label printer, and the handheld can't print one. |
| 128 | P3 | No dashboard tile for returns: open RMAs, the disposition queue and recalls in force are on their own pages and in exceptions 22–25 and 33. **Fixed (2026-12-31):** the dashboard has a Returns to decide tile (lots waiting for a disposition, open RMAs, recalls in force; red while a recall is in force) that opens Returns. |

## Found while building Group H (analytics and reporting)

| # | Sev | Problem |
|---|---|---|
| 129 | P3 | The reporting API reads each page whole (10,000 rows) into memory before sending it; nothing is streamed. Fine for the views' sizes today; a very large ledger read is many pages. |
| 130 | P3 | Schedules run from the rules loop, so a report goes out up to `polling_interval_min` after its time; the KPI cache and the reporting rate limit are per server process, so with several servers each keeps its own. |
| 131 | P3 | The demo data has no history, so most KPI tiles are empty on a fresh demo until orders ship and counts are made; there is no demo seed of 90 days of records. |
| 132 | P3 | Order accuracy can't see a mispick that was shipped, because the handheld refuses a wrong scan: it counts short picks and WRONG_ITEM returns only. |
| 133 | P3 | A big report's download link uses the first `ALLOWED_ORIGINS` origin; with none set the email has a path without a host. **Fixed (2026-12-30):** links in emails use `PUBLIC_URL` (default the first `ALLOWED_ORIGINS` origin). With neither set, the report email gives the path to open after signing in, and invitations aren't emailed. |

