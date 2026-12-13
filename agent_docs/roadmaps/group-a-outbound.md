# Roadmap: Group A — Outbound (orders, picking, packing, shipping)

This roadmap covers the eight Group A features of [features-proposed.md](../features-proposed.md#a-outbound-orders-picking-packing-shipping):
- Customer orders
- Wave, batch, cluster and zone picking
- Mobile pick and confirm
- Packing station
- Parcel shipping
- Freight documents
- Cross-docking
- Ship confirmation

It sets the order they are built in, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means.

**Status:**
- **A1 (customer orders), A2 (planning and allocation), A3 (pick tasks and mobile picking), A4 (waves), A5 (packing), A6 (ship confirmation), A7 (freight documents), A8 (cross-docking) and A9 (parcel shipping) are done** (design.md §17.1–17.9). Group A is complete.
  - *As built (A9):* the label endpoints are `/cartons/{id}/shipping-label` (POST buys, GET prints, DELETE voids), since `GET /cartons/{id}/label` is already the SSCC carton label. The provider is on when `PARCEL_API_KEY` is set, for every warehouse, rather than a per-warehouse setting; the units are the settings `parcel_weight_unit` and `parcel_length_unit`. There is one parcel load per warehouse and day rather than per carrier, because the carrier is chosen when a carton is labeled, after picking; the manifest is per carrier. `GET /parcel/shipments` lists labels, and the Packing page has a Parcels tab to close out the day.
  - *As built (A7):* `GET /loads/{id}/bol` is the VICS bill; the simple format stays `GET /loads/{id}/manifest` rather than a `format` parameter on one endpoint. Freight fields have their own endpoint (`/items/{sku}/freight`). Special instructions come from a new order field, `deliveryInstructions`.
  - *As built (A8):* a lane is a location with `space_type` CROSS_DOCK rather than STAGING plus a flag. Only orders planned onto a load count as demand (a pick needs a load line); the outbound dock is named in the plan, but the stock waits in a lane, not at the dock. A cross-dock is confirmed online only. Lanes aren't checked for temperature or size.
  - *As built (A4):* tasks stay in `work_tasks` (A3's generic table), with `wave_id`, `group_id`, `order_id` and `tote_scan_code`. A batch is a group of tasks claimed and confirmed together rather than one merged task, so each order keeps its own pick. Waves are a tab on the Orders page rather than their own `/waves` page. Templates have no zone list: a picker chooses their zone on the handheld (kept until the app closes), not in Settings. The risk margin is the `wave_risk_margin_min` setting (default 60).
  - *As built (A5):* a carton holds one order's stock on one load. Packed quantities are computed from `carton_contents` (by pick) rather than stored. The fill factor, weight tolerance and GS1 prefix are settings (`carton_fill_pct`, `pack_weight_tolerance_pct`, `gs1_company_prefix`). Batch-to-order sorting waits for A4 (KI-72).
  - *As built (A6):* every webhook event, not only `shipment.confirmed`, goes through the retry outbox. A load with an open carton can't complete.
  - *As built (A3):* the table is `work_tasks` with `kind` (D1). The walk order is computed when asked for (priority, due time, region, `pick_sequence`, name) rather than stored as `sequence`.
  - *As built (A3):* a short pick doesn't lower the lot (the ledger changes only through a count). It holds the short quantity off allocation until the location is counted. The exception's "cancel line" action ships without the missing quantity.
  - *As built (A3):* `/assign` takes `{userId}` (users, not worker records). `GET /pick-tasks/pickers` lists who can pick.
  - *As built:* planned, allocated, picked and shipped quantities are computed from `load_lines` and `picks` rather than stored on `order_lines`, so they can't drift.
  - *As built:* the lot requirement is two columns, `lot_scan_code` and `min_days_to_expiry`.
  - *As built:* a PARTIALLY_SHIPPED status covers a partial shipment.
  - *As built:* `POST /orders/plan` also takes `orderIds`; the order dialog's "New load" uses it.
  - *As built:* plans may go on SCHEDULED or PICKING loads.

**Decisions (2026-12-12):**
- **Order of work:** Group B's inventory ledger (B1, done) and units of measure (B5) come first. A1 therefore gets units of measure on order lines from the start, and every Group A stock change writes ledger rows.
- **Delivery (D5):** bundled PRs {A1, A2}, {A3}, {A5, A6}, {A4}, {A7, A8}, {A9}, with a review after each.
- **Task table (D1):** a generic `work_tasks` table with `kind`.
- **Parcel provider (D3):** EasyPost.
- D2 and D4 follow the recommendations in section 6.
- **Numbering:** migrations start after Group B's (0009 is the ledger), and the design section is §17 (§16 is Group B).

## 1. Where we start

What exists today (design.md §13.3, §15.6, §15.8):

- **Shipping loads carry their own lines.** `load_lines` (load, SKU, quantity) is the only demand. There is no customer, ship-to address, order number or requested date.
- **FEFO allocation is per load.** `POST /loads/{id}/picks` creates `picks` (a lot and a quantity for a load line, status PENDING → PICKED / CANCELLED). Available stock is the lot quantity minus its pending picks.
- **Picks are confirmed on the web.** `PUT /loads/{id}/picks/{pickId} {palletScanCode}` puts a pick on an outbound pallet and splits the lot when needed.
- **Mobile has no pick screen.** "Get next task" (`GET /mobile/tasks/next`) offers PICK tasks, but they must be done on the web (KI-58). Tasks are computed when asked for, not stored.
- **Shipping documents and events are basic.**
  - Completing a shipping load ships its lots.
  - `GET /loads/{id}/manifest` prints a manifest/BOL that names the carrier.
  - Webhooks send `load.completed`.
- **Item data is partial.**
  - Items have weight and dimensions (`default_uom_weight/height/width/depth`) and a preferred storage region.
  - Storage locations have `storage_region` and `space_type`.
  - Companies have `is_customer` and `is_carrier`.
- **Supporting pieces exist:** API keys, HMAC webhooks and ASN import (inbound only) are in place, and the mobile offline queue and replay cover POST/PUT requests.

## 2. Design principles

1. **Loads stay the shipment.** An order is what a customer wants; a load is what leaves the dock. Orders are planned onto loads, and one load can carry several orders (multi-stop or consolidated). The load lifecycle, docks, gate, schedule and manifest are kept as they are.
2. **Keep `load_lines` and `picks`, and link them to orders.**
   - Planning an order line onto a load creates a `load_lines` row with `order_line_id`.
   - Loads created the old way (lines only, no order) keep working.
   - FEFO allocation, the shortage report and pick confirmation are reused, not rewritten.
3. **Every step is one PR**: migration, API, web, mobile, tests and docs together, shippable on its own, in the style of Phases 1–3.
4. **New code uses the generated types and React Query** (`api-types.ts`, `api_models.dart`, `--generate-clients`). Every new query uses the `src/sql.rs` helpers, so the later Postgres port (KI-60) stays open.
5. **External carriers sit behind a trait.** Parcel rating and labels go through a `ParcelProvider` trait. Tests use a mock provider server (like the mock IdP and webhook receiver in `src/tests/platform.rs`). Real provider keys go in `.env` only, never in git or the tests.

## 3. Dependency order

```
A1 Customer orders ──► A2 Order planning & allocation ──► A3 Pick tasks & mobile picking ──► A4 Waves, batch, cluster, zone
                                   │                                  │
                                   │                                  └──► A5 Packing station ──► A6 Ship confirmation ──► A7 Freight documents
                                   │                                                                    │
                                   └──► A8 Cross-docking (needs open order demand)                      └──► A9 Parcel rating & labels
```

| Step | Feature(s) | Depends on | Size* |
|---|---|---|---|
| A1 | Customer orders | – | M |
| A2 | Order planning onto loads + allocation | A1 | M |
| A3 | Persisted pick tasks + mobile pick and confirm | A2 | L |
| A4 | Waves; batch, cluster and zone picking | A3 | L |
| A5 | Packing station (cartons, pack verify, weights) | A3 | L |
| A6 | Ship confirmation (outbound shipment notice) | A2, A5 | S |
| A7 | Freight documents (BOL details, VICS BOL, packing list) | A5 | M |
| A8 | Cross-docking | A2 | M |
| A9 | Parcel shipping: rate shopping, labels, tracking, end-of-day manifest | A5, A6 | L |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

A4, A5 and A8 can be built in parallel once A3 (or A2 for A8) is merged. The suggested sequence is **A1 → A2 → A3 → A5 → A6 → A4 → A7 → A8 → A9**. Packing and ship confirmation come before waves because they finish the end-to-end order flow, while waves only make it faster.

## 4. Milestones

### A1. Customer orders

**Goal:** take orders from an ERP, a store or a person, and see their status.

- **Schema** (the next free migration number, e.g. `0011_orders.sql`):
  - `orders`:
    - Identity: `id`, `warehouse_id`, `order_number` (unique per warehouse), `customer_company_id` (a company with `is_customer`), `customer_po`.
    - Ship-to: name, address lines, city, state, postal code, country, phone and email (kept on the order, because a customer ships to many places).
    - Dates and service: `requested_ship_date`, `requested_delivery_date`, `priority` (1–5), `ship_method` (LTL, FTL, PARCEL, PICKUP), `carrier_company_id`, `service_level`.
    - `status`: NEW → ALLOCATED → PICKING → PICKED → PACKED → SHIPPED, plus ON_HOLD and CANCELLED.
    - `notes`, plus the usual audit columns.
  - `order_lines`: `id`, `order_id`, `line_number`, `sku`, `qty_ordered`, `qty_allocated`, `qty_picked`, `qty_shipped`, `lot_requirement` (optional: a specific lot, or a minimum days to expiry), `status`.
  - `orders_history` trigger, as in migration 0007.
- **API** (`src/orders/`):
  - `GET /orders?warehouseId&status&customer&from&to&page` and `GET /orders/{id}` (with lines and the loads it is on).
  - `POST /orders`. A repeated `order_number` for the same warehouse is a 409, so an ERP can resend safely, as with ASN import.
  - `POST /orders/import` takes CSV, reusing the `loadCsv.ts` parsing style.
  - `PUT /orders/{id}` edits an order while it is NEW or ON_HOLD.
  - `PUT /orders/{id}/status` holds, releases or cancels. Cancelling releases its pending picks.
  - Permission MANAGE_OPERATIONS; reading needs any login.
  - API keys can create orders, which is the ERP path.
- **Events:** `order.created`, `order.status_changed`, `order.cancelled`.
- **Web:** an `/orders` page with a list and filters, an order dialog (lines with allocated, picked and shipped quantities, plus history), New order and CSV import.
- **Rules:** exception code 13, ORDER_LATE: not shipped by `requested_ship_date`, with actions to reschedule or set priority.
- **Tests:** create, the duplicate 409, validation (unknown SKU, quantity below 1, a customer that isn't a customer), status transitions, cancel releasing picks, an API-key create, the CSV import, and the event being emitted.
- **Done when:** an ERP can push an order with an API key, and staff can see and hold or cancel it.

### A2. Order planning onto loads, and allocation

**Goal:** turn orders into shipments and reserve stock for them.

- **Schema:** add `load_lines.order_line_id` (nullable) and `picks.order_line_id`.
- **API:**
  - `POST /loads/{id}/orders {orderIds}` plans whole orders, or chosen lines with quantities (partial shipments), onto a SCHEDULED shipping load. It refuses a load in another warehouse, or an order that is on hold or cancelled.
  - `DELETE /loads/{id}/orders/{orderId}` unplans an order, if nothing has been picked yet.
  - `POST /orders/plan {warehouseId, date, groupBy: carrier|customer|ship_method}` suggests loads. It creates SCHEDULED loads for the open orders due by that date, grouped as asked. This is the "load planning" screen.
  - `POST /loads/{id}/picks` (existing FEFO allocation) also honours each line's `lot_requirement` and fills in `order_lines.qty_allocated`. Shortages are reported per order line, and can optionally backorder (split the line).
- **Order status follows its lines:** ALLOCATED when every line is covered, PICKING when the first pick is confirmed, and so on.
- **Web:**
  - The order dialog gets "Add to load / New load".
  - A Load planning view shows unplanned orders grouped by carrier or date, which can be selected and planned onto a load.
  - The load dialog lists its orders.
- **Tests:**
  - Plan and allocate across two orders on one load.
  - A partial shipment.
  - The lot requirement (a lot expiring too soon is skipped).
  - Unplanning.
  - Old loads without orders still allocate and pick.
  - Two loads can't double-allocate the same stock.
- **Done when:** a day's orders can be planned onto loads and allocated, and the existing load picking works for them unchanged.

### A3. Persisted pick tasks and mobile pick and confirm

**Goal:** pickers work on the handheld, and supervisors can see and steer the work. This closes KI-58.

- **Schema:** `pick_tasks`:
  - `id`, `warehouse_id`, `pick_id` (one task per pick; A4 adds grouping), `kind` (PICK), `status` (OPEN → ASSIGNED → IN_PROGRESS → DONE, or SHORT / CANCELLED).
  - `assigned_to`, `priority`, `from_storage_id`, `sequence` (walk order), `started_at`, `finished_at`, `short_qty`, `short_reason`.
  - Allocation creates the tasks, and cancelling a pick cancels its task.
  - This table is meant to grow into Group F's unified task table: keep the name generic (`work_tasks` with `kind`) if Group F is planned soon. *(Decision D1.)*
- **Pick path:** sort the tasks by storage region, then location code (aisle, bay, level). The first version is a simple location-code sort. Storage locations get an optional `pick_sequence` integer for warehouses whose codes don't sort into a sensible walk.
- **API:**
  - `GET /mobile/tasks/next` hands out persisted pick tasks (claiming one sets ASSIGNED, so two pickers never get the same task), and still computes receive, putaway and count on the fly.
  - `PUT /pick-tasks/{id}/start`.
  - `PUT /pick-tasks/{id}/confirm {locationScan, itemScan (SKU, GTIN or lot code), qty, toScanCode (pallet or tote)}`. It checks each scan, then runs the existing confirm logic, including the lot split.
  - `PUT /pick-tasks/{id}/short {qty, reason}`:
    - confirms what was found;
    - raises exception code 14, SHORT_PICK, at that location, with actions to recount, re-allocate or cancel the line;
    - re-allocates the rest from another lot when possible, creating a new task;
    - optionally triggers a cycle count of the location.
  - `PUT /pick-tasks/{id}/assign {workerId}` and `/priority` (MANAGE_OPERATIONS).
- **Mobile:** a `PickScreen` opened from "Get next task" or a pick list:
  - shows the location, item, lot and quantity;
  - scan location → scan item → quantity (defaults to the full amount) → scan the pallet or tote;
  - Short pick with a reason;
  - goes to the next task automatically.
  - All confirms go through `sendOrQueue`, so picking works offline and is replayed once (§15.8).
- **Web:** a Pick tasks view (by load, wave or worker; reassign; reprioritize), and the load dialog's pick list shows the task status and who has it.
- **Tests:**
  - A claim race (two workers, one task).
  - Scan checks (wrong location, wrong item, wrong lot: 400 with a clear message).
  - A short pick that re-allocates and raises the exception.
  - Offline replay of a confirm.
  - The order line's `qty_picked` updates.
  - A mobile widget test of the pick flow with MockClient.
- **Done when:** a picker can pick a whole order on the handheld without the web, including short picks.

### A4. Waves; batch, cluster and zone picking

**Goal:** release work in planned groups, and let one picker fill several orders in one walk.

- **Schema:**
  - `waves`: `id`, `warehouse_id`, `name`, `status` (PLANNED → RELEASED → PICKING → DONE / CANCELLED), `strategy` (DISCRETE, BATCH, CLUSTER, ZONE), `cutoff_at`, `released_at`, `released_by`.
  - Add `wave_id` to `pick_tasks`, and `group_id` for batched tasks.
  - `wave_templates`: saved selection rules (carrier, ship method, cutoff, priority, zone list, max orders, max lines).
- **Strategies:**
  - **Discrete:** one order per picker, the A3 behaviour.
  - **Batch:** combine the tasks for the same SKU, lot and location across the wave's orders into one task. The picker takes the total, and it is sorted to orders at packing (A5) or at a put wall.
  - **Cluster:** one picker, up to N totes. Each tote is one order (scanned at the start), and the handheld says which tote each pick goes into.
  - **Zone:** tasks split by `storage_region`. Each zone's pickers see only their zone, and orders are consolidated at packing.
- **API:**
  - `POST /waves/preview {templateId | rules}` shows the orders, lines and estimated tasks.
  - `POST /waves`, then `PUT /waves/{id}/release` (allocates, if not already, and creates the tasks) or `PUT /waves/{id}/cancel`.
  - `GET /waves?warehouseId&status` and `GET /waves/{id}`, with progress.
- **Rules:** exception code 15, WAVE_AT_RISK: a wave not done by its cutoff minus a margin.
- **Web:** a `/waves` page with a template editor, a preview, Release, and per-wave progress (tasks done / total, by zone and by picker).
- **Mobile:**
  - The pick screen supports cluster mode (scan the totes, and see "put 3 in tote B" after each pick) and batch mode (pick the total).
  - The worker's zone is chosen in Settings, or taken from their default region.
- **Tests:** each strategy creates the right tasks; batch totals equal the sum of the orders; cluster tote checks (the wrong tote is refused); zone filtering in "next task"; releasing twice is refused; cancelling releases the picks.
- **Done when:** a supervisor can release a carrier's afternoon wave as a zone or cluster pick, and the floor works it on handhelds.

### A5. Packing station

**Goal:** check what goes into each carton, and record carton weights and dimensions for documents and parcel labels.

- **Schema:**
  - `carton_types`: name, inner dimensions, maximum weight, tare weight, `active`.
  - `cartons`: `id`, `load_id`, `order_id`, `carton_type_id`, `scan_code` (an SSCC-18 label), `status` (OPEN → CLOSED → LOADED), `weight` (measured), `length`/`width`/`height`, `packed_by`, `closed_at`.
  - `carton_contents`: carton, order line, lot and quantity.
  - Pallets get an optional link to cartons, so cartons can be stacked onto an outbound pallet.
- **Cartonization (suggestion only):**
  - Pick the smallest active carton type that fits an order's items by volume (with a fill factor setting, default 80%) and by weight.
  - When none fits, split the order greedily across several cartons.
  - The suggestion is shown to the packer, who can override it.
- **API:**
  - `GET /packing/{orderId}` returns what to pack: picked quantities not yet in a carton, and the suggested cartons.
  - `POST /cartons {orderId, cartonTypeId}` opens a carton and prints its label.
  - `PUT /cartons/{id}/items {scan, qty}` scans an item in. The scan must match a picked, unpacked line of that order, otherwise it is a 400 "not on this order", which is pack verification.
  - `PUT /cartons/{id}/close {weight, dims?}` closes the carton. Its weight is checked against the expected weight (items plus tare ± a tolerance setting); outside the tolerance is a 409, unless a supervisor override with a note.
  - `GET /cartons/{id}/label` returns the label.
  - When all an order's picked quantity is packed, the order becomes PACKED.
  - Batch-picked stock (A4) is sorted to its orders here: scanning an item at packing assigns it to the open carton's order.
- **Web:** a `/packing` station page, designed for a scanner and keyboard: scan an order or tote → contents to pack → open a carton → scan items → weigh (entered by hand, or by a scale later, Group I) → close and print. Large type and sounds for good and bad scans.
- **Tests:**
  - Cartonization picks the smallest fit.
  - Over-packing is refused.
  - A wrong item is refused.
  - The weight tolerance and the override.
  - The order moves to PACKED.
  - Batch-to-order sorting.
  - The SSCC check digit.
- **Done when:** every order can be packed with every unit scanned, and each carton has a label, weight and size.

### A6. Ship confirmation

**Goal:** tell the ERP exactly what shipped.

- **Behaviour:** when a shipping load moves to COMPLETED:
  - each of its orders gets `qty_shipped` per line and becomes SHIPPED (or stays partly open if lines were short or backordered);
  - cartons become LOADED;
  - the stock leaves inventory, as it does today.
- **Event** `shipment.confirmed`:
  - payload: load, carrier, trailer/seal (from the gate visit), ship date, per order → lines → shipped quantity, lot and best-by → cartons (SSCC, weight, tracking number once A9 exists);
  - the format is documented in design.md and versioned (`"schemaVersion": 1`).
- **API:** `GET /loads/{id}/shipment-notice` returns the same JSON, for ERPs that pull instead of using webhooks.
- **Retries:** this event matters most, so do the webhook retry work (KI-56) here: exponential backoff, up to N attempts, and a dead-letter view on the Integrations page.
- **Tests:** the payload contents for a load with two orders, one partial; orders move to SHIPPED; the retry schedule (a mock receiver fails twice, then succeeds).
- **Done when:** the ERP receives one reliable message per shipment with lots and cartons.

### A7. Freight documents

**Goal:** documents an LTL or FTL carrier will accept.

- **BOL contents:**
  - Add to the existing manifest/BOL: shipper and consignee (from the order's ship-to; one BOL per stop when a load has several), handling unit count, piece count, weight per line, freight class and NMFC number (new optional item fields), hazmat flag, special instructions, and the seal and trailer numbers from the gate.
  - A **VICS-style straight BOL** layout (master BOL plus underlying BOLs for multi-stop loads), printable.
  - A **packing list per order**: cartons and their contents, lots and best-by dates.
- **API:** `GET /loads/{id}/bol?format=vics|simple`, `GET /orders/{id}/packing-list`.
- **Web:** the Reports page Manifest/BOL tab gets a format choice and a packing-list tab, and the load dialog gets "Print BOL / packing lists".
- **Tests:** the BOL totals equal the sum of the carton weights; a multi-stop load produces one underlying BOL per consignee; the packing list matches the carton contents.
- **Done when:** a dock clerk can print a BOL and packing lists for a loaded truck without editing anything by hand.

### A8. Cross-docking

**Goal:** stock that is needed today goes from the inbound dock straight to outbound, skipping storage.

- **Behaviour:**
  - When a pallet is received (`PUT /loads/{id}/receive/{pallet}`), check open demand: allocated-but-short or unallocated order lines for the same SKU in that warehouse, shipping within a `cross_dock_window_hours` setting (default 24).
  - If there is demand, the putaway suggestion is a **cross-dock lane**: a storage location with `space_type = STAGING` and a `cross_dock` flag, or the outbound load's dock when one is planned.
  - The suggestion also creates picks directly from the received lot (FEFO is bypassed for that line, and the order records that it was cross-docked).
  - Partial pallets split: the needed quantity goes to the cross-dock, the rest to normal putaway.
  - Exception code 16, CROSS_DOCK_STALE: stock sitting in a cross-dock lane longer than N hours.
- **API:**
  - `GET /pallets/scan/{code}` already says what to do next; it gains a `CROSS_DOCK` action with the destination.
  - `PUT /pallets/{id}/cross-dock` confirms the move.
- **Settings:** `cross_dock_enabled` (default false), `cross_dock_window_hours`.
- **Mobile:** the receive screen shows "Cross-dock to Door 4 for order X" instead of the putaway location.
- **Tests:**
  - Demand within the window cross-docks, and outside it doesn't.
  - Partial split.
  - Turned off by default.
  - The stale-stock exception.
  - The order's picks point at the received lot.
- **Done when:** with cross-docking on, a pallet that fills a same-day order never goes to storage.

### A9. Parcel shipping: rate shopping, labels, tracking

**Goal:** ship small orders by parcel, carrier by carrier, without a separate shipping program.

- **Design:**
  - A `ParcelProvider` trait with `validate_address`, `rate(shipment) -> Vec<Rate>`, `buy_label(rate) -> Label{tracking, label_pdf/zpl}`, `void_label` and `end_of_day_manifest`.
  - The first implementation targets one aggregator API, so that several carriers come from one integration. *(Decision D3: EasyPost, Shippo, or direct carriers.)*
  - Settings per warehouse: the provider, plus the account reference. Keys go in env vars (`PARCEL_API_KEY`), in `.env` only, never in git; check `.gitignore` as the standing rule requires.
- **Schema:**
  - `parcel_shipments`: carton(s), provider, carrier, service, rate, `tracking_number`, a label stored like maintenance photos, `status` (LABELED, VOIDED, MANIFESTED, DELIVERED), `manifested_at`.
  - `ship_method` PARCEL orders skip load planning onto trucks: a daily parcel "load" per carrier is created automatically for dock, pickup and manifest purposes. *(Decision D4.)*
- **Rate shopping:** the cheapest rate whose delivery date meets `requested_delivery_date`. When the order names a service level, only that service is used. Address validation runs first, and corrections are shown to the packer.
- **API:**
  - `POST /cartons/{id}/rates`, `POST /cartons/{id}/label {rateId}`, `DELETE /cartons/{id}/label` (void).
  - `POST /parcel/manifest {warehouseId, carrier}` closes out the day.
  - `POST /parcel/tracking-webhook` receives tracking updates from the provider. It is signature-checked, and updates the status to DELIVERED.
- **Integration with earlier steps:**
  - The packing station (A5) gets "Rate & label" after closing a carton.
  - The label prints from the browser now; ZPL to a thermal printer comes with Group I.
  - The tracking number is added to `shipment.confirmed` (A6).
  - A new `parcel.delivered` event.
- **Tests:**
  - A mock provider HTTP server: rates are chosen by price and date, label purchase, void, a manifest, a tracking webhook with a good and a bad signature, and a provider timeout surfacing as a clear 502.
  - No real provider calls in tests or CI.
- **Done when:** a packer can close a carton, get the best rate, print the label, and the ERP receives the tracking number.

## 5. Cross-cutting work

Each step includes its share of these:
- **Permissions:**
  - Floor work for picking and packing.
  - MANAGE_OPERATIONS for orders, planning, waves and parcel setup.
  - A new SHIP permission is probably not needed. *(Revisit in A5 if packers should not manage orders.)*
- **Routes and docs:**
  - New routes are added to `swagger.rs` and the expected route list in `src/tests/cleanup.rs`.
  - Regenerate the clients (`cargo run -- --generate-clients`).
- **Docs, per step:**
  - a design.md section: §17 "Outbound", one subsection per step;
  - `feature-index.md` (endpoints, pages, screens, tables);
  - `architecture.md` (new modules);
  - `known-issues.md` (anything deferred);
  - `features-proposed.md` (mark the row done).
- **Demo data:** a new seed `9005_demo_outbound.sql` with customers, orders, carton types and a staging lane. Never edit an applied seed.
- **Dashboard:** order KPIs (orders due today, picked, packed, shipped; late orders), added as each step lands. Group H takes them further.
- **Performance:** index `orders(warehouse_id, status, requested_ship_date)`, `order_lines(order_id)`, `pick_tasks(warehouse_id, status, assigned_to)` and `cartons(order_id)`. Test the allocation and wave preview with a few thousand order lines.

## 6. Decisions needed

| # | Decision | Recommendation |
|---|---|---|
| D1 | A pick-only `pick_tasks` table, or a generic `work_tasks` table now (ahead of Group F) | `work_tasks` with `kind`: about the same work now, and it avoids a migration when putaway, replenishment and moves become tasks |
| D2 | Batch-pick sorting: at the packing station only, or also a put wall | Packing station only at first; a put wall is a later add-on |
| D3 | Parcel provider | One aggregator (EasyPost or Shippo) behind the trait; direct carrier adapters only if needed |
| D4 | How parcel orders relate to loads | An automatic daily parcel load per carrier, so docks, gate pickup and the manifest work unchanged |
| D5 | Delivery | One PR per step (nine PRs), or bundles: {A1, A2}, {A3}, {A5, A6}, {A4}, {A7, A8}, {A9} |

## 7. Risks

- **Allocation changes are the riskiest part.** A2 touches FEFO allocation, which shipping already depends on. Keep the existing tests green and add order-aware tests before changing it.
- **Concurrency.** Task claiming and allocation must be safe under parallel requests. SQLite serializes writes; claim with a conditional `UPDATE … WHERE status = 'OPEN'` and check the rows affected, so it also holds on Postgres.
- **Mobile scope.** A3, A4 and A8 add the most mobile code; widget tests with MockClient are required, and a device test is still recommended before release (the backend was fixed earlier without one).
- **External dependency.** A9 depends on a third-party API and an account. Its trait and mock keep it testable, but going live needs the user's provider account and keys, set by the user.
