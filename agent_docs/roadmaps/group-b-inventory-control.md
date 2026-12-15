# Roadmap: Group B — Inventory control

This roadmap covers the nine Group B features of [features-proposed.md](../features-proposed.md#b-inventory-control):
- Inventory moves and transfers
- Replenishment
- Adjustments with reason codes
- Holds, quarantine and QC
- Units of measure and packaging
- Serial numbers
- License plates (LPN) and containers
- Kitting
- Costing by lot

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It is written to fit with the [Group A roadmap](group-a-outbound.md); section 3 covers how the two interleave.

**Status and decisions (2026-12-12):**
- Build order chosen: **B1 and B5 first**, then Group A in bundled PRs, then the rest of Group B.
- **B1 (inventory ledger) is done** (design.md §16.1).
- **B5 (units of measure) is done** (design.md §16.2). Group A's {A1, A2} bundle is next.
  - *As built:* the base-unit backfill runs at startup rather than in the migration (demo data loads after the migrations).
  - *As built:* `storage_uom` per location is left to B6, since nothing uses it before then.
- Group A is done.
- **B3 (adjustments with reason codes) is done** (design.md §16.3, 2026-12-13).
  - *As built:* the exception code is **18**, not 19, since codes run without gaps. Later Group B codes move down by one.
  - *As built:* the approver must be a different person from the requester. Exception actions 180/181 refuse (400) a role without APPROVE_ADJUSTMENTS.
  - *As built:* reasons are edited with `PUT /adjustment-reasons/{code}` (an upsert). COUNT_VARIANCE and EXPIRED can't be retired.
  - *As built:* counts and disposals keep their COUNT and DISPOSE ledger types, now with reason codes, and also record a POSTED adjustment.
  - *As built:* the mobile screen has no photo yet (KI-79).
- **B4 (holds, quarantine and QC) is done** (design.md §16.4, 2026-12-13).
  - *As built:* the exception codes are **19** PICK_ON_HELD_STOCK and **20** QC_OVERDUE (not 20 and 21), since codes run without gaps.
  - *As built:* a hold's scope is stored as `scope_id`, `sku` and `lot_code` columns rather than one `scope_ref`. The lot code is `lots.scan_code`, the same code orders already use.
  - *As built:* QC rules match a SKU, a vendor (the item's preferred vendor) or ALL; items have no category to match on. A failed inspection turns the hold into a new reason, QC_FAILED.
- **B2 (moves and transfers) is done** (design.md §16.5, 2026-12-13).
  - *As built:* the exception code is **21** TRANSFER_OVERDUE (not 18), since codes run without gaps.
  - *As built:* moves done on the web from the inventory dialog happen at once; "Ask for a move" makes a MOVE task. Move tasks have their own handheld queue (Move tasks), not "Get next task".
  - *As built:* a whole lot alone on its pallet keeps the pallet; part of a lot goes onto a new `MV-{id}` pallet or one scanned in the destination.
  - *As built:* transfer lines carry no lot code. While in transit the lots are INCOMING on the receiving load in the other warehouse (no ledger row until received); the sending side writes TRANSFER_OUT when it ships.
  - *As built:* the web Move action is on the inventory dialog's lots only, not the location views (KI-81).
- **B6 (replenishment) is done** (design.md §16.6, 2026-12-13). D1 is decided: roles are derived (see section 6).
  - *As built:* allocation takes from faces and reserve alike (faces first), so a shortage at allocation means reserve is empty too: there is no on-demand task at allocation, and pick tasks never wait (no BLOCKED status). A short pick at a face makes an urgent task.
  - *As built:* REPLENISH tasks are claimed through the handheld's Move tasks (urgent first), not "Get next task". The task list is `GET /inventory/move-tasks?kind=REPLENISH`; there is no separate `/replenishment/tasks`.
  - *As built:* no bulk CSV import of faces, and fill levels aren't on the floor map: they will be a layer of the layout tool (KI-82).
- **B7 (license plates and nested containers) is done** (design.md §16.7, 2026-12-13).
  - *As built:* `pallets` stays the container table, with `container_type` and `parent_id` (two levels), instead of a new `containers` table and a compatibility view: nothing had to migrate, and existing endpoints are the container endpoints.
  - *As built:* there is no CONTAINER hold scope: a PALLET hold covers the containers in it. Moving a container is `POST /inventory/moves {palletId}`; there is no `PUT /containers/{id}/move`.
  - *As built:* D2 is deferred: capacity still counts outermost containers (a pallet of cases is one), with no `capacity_type` yet. Cartons (A5) aren't migrated to CARTON containers, full-container picks and LPN label printing aren't built (KI-83).
- **B8 (serial number tracking) is done** (design.md §16.8, 2026-12-13).
  - *As built:* serials are registered on the incoming lot (`POST /serials`) rather than passed to the receive call, so the receive endpoint and the handheld's receive screen are unchanged; receiving checks the count. ASN import doesn't take serials yet.
  - *As built:* serials point at a lot (the container is the lot's pallet), with an EXPECTED status for registered, not yet received, units.
  - *As built:* a serial count reports missing and unexpected serials but changes nothing; packing, adjustments and transfers don't take serials yet, and the handheld has no serial capture at receipt (KI-85).
- **B9 (kitting and light assembly) is done** (design.md §16.9, 2026-12-13).
  - *As built:* components come to the assembly location as MOVE tasks (ref KIT_WORK_ORDER), not pick tasks: they are stock moves inside the warehouse, not picks for a load.
  - *As built:* the BOM editor is on the Kitting page, not in the item dialog. Kits built on demand (`kit_on_demand`) aren't built (KI-86).
- **B10 (costing by lot) is done** (design.md §16.10, 2026-12-13). D3 is decided: specific identification. **Group B is complete.**
  - *As built:* one view, `lot_costs_v`, gives each lot's cost under its warehouse's method; nothing stores a lot's value.
  - *As built:* the ledger export is `format=csv` on `GET /inventory/transactions`; the adjustment value report is the existing adjustments report, now at the lot's cost. The purchase-order integration doesn't send costs yet; ASNs and loads do (KI-87).
  - *As built:* held stock may still be adjusted and counted. Cross-dock plans leave it out.
  - *As built:* hold badges show on lots and the inventory list, not yet on storage location views (KI-80).
- **Layout tool:** the visual warehouse layout tool has its own roadmap, [layout-tool.md](layout-tool.md). Group B finished first, so the tool picks up what B6 and B7 deferred: pick face fill levels become a live overlay (L4, KI-82) and the location generator (L2) sets `capacity_type` (D2, KI-83).
- Design sections: Group B is design.md **§16** (built first), Group A is **§17**.

## 1. Where we start

What exists today (design.md §13.2, §13.3, §14.1, §14.2, §14.5–§14.7):

- **Lots carry the inventory.**
  - Each `lots` row is one SKU and quantity, with an optional best-by date and a `scan_code` (ASN import puts the lot code there).
  - It sits on a pallet (`pallet_id`) and, once stored, in a location (`storage_id`).
  - The lifecycle is in `lots.status`: INCOMING → RECEIVED → STORED → PICKED → SHIPPED, plus EXPIRED and REMOVED.
  - There is no hold or QC state, no unit of measure (quantities are a bare count, with `items.default_uom` as free text) and no serial numbers.
- **Pallets are flat.** A pallet holds lots and nothing else; there are no nested containers or totes.
- **Locations measure capacity in pallets.** `storage_space.capacity` counts pallets, and occupancy counts the distinct pallets stored there. The putaway fit checks room, temperature and size (§13.2).
- **There is no pick-face concept.** A location's `space_type` is SHELF, BIN, PALLET, RACK or FLOOR. Picking takes from any STORED or RECEIVED lot by FEFO.
- **Stock changes in only a few ways:**
  - Putaway.
  - The exception action "Move the lot to N" (action 60, temperature mismatch only).
  - Splitting a lot when a pick takes part of it.
  - Accepting a cycle-count variance (action 120 sets the lot quantity; a count of 0 marks it REMOVED).
  - Disposing of an expired lot (action 10).
  - There is no general move, transfer between warehouses or adjustment.
- **Low stock only raises an exception.** Code 5, LOW_STOCK, compares stock with `safety_stock_qty` and suggests `saftey_stock_reorder_qty`; nothing refills pick locations.
- **Valuation uses one cost per item.** It is quantity × `items.unit_cost` (KI-49).
- **History is kept per record.** `lots_history`, `pallets_history` and `loads_history` keep every version of a row, but there is no movement ledger: the history says what a lot looked like, not *why* its quantity changed.

## 2. Design principles

1. **One movement ledger.** Every change to quantity, location or status writes one row to `inventory_transactions`: who, when, what, from where, to where, the quantity, a reason and the source document. Receive, putaway, pick, move, adjust, count, hold, ship and kit all go through one service function (`inventory::post_transaction`). The ledger is what makes adjustments auditable, ERP sync possible and costing (B9) computable. The history tables stay as they are.
2. **Keep lots as the unit of stock.** A lot stays "a quantity of one SKU at one place". Units of measure, serials and license plates are added *around* lots, not instead of them, so FEFO allocation, putaway, cycle counts and reports keep working.
3. **Store quantities in the base unit.** Every stored quantity is in the item's base unit (the smallest one handled, usually "each"). Units of measure convert at the edges: input, display and labels. This avoids mixed-unit arithmetic everywhere.
4. **Holds are a separate table, not a lot status.** A lot can be STORED *and* on hold. Status stays the lifecycle; holds are overlays that allocation, picking and moves respect.
5. **Floor work becomes tasks.** Moves, replenishment and transfers become tasks in the generic `work_tasks` table (Group A decision D1), handed out by "Get next task" and done on the handheld.
6. **Every step is one PR**: migration, API, web, mobile, tests and docs together, in the style of Phases 1–3.
7. **New code uses the generated types, React Query and the `src/sql.rs` helpers.** Run `cargo run -- --generate-clients` after DTO changes.

## 3. Dependency order and how it fits with Group A

```
B1 Inventory ledger ─┬─► B2 Moves & transfers ──► B6 Replenishment
                     ├─► B3 Adjustments with reasons
                     ├─► B4 Holds, quarantine & QC
                     └─► B5 Units of measure ──┬─► B7 License plates (LPN) & containers ──► B8 Serial numbers
                                               └─► B9 Kitting
B1 + B5 ──────────────────────────────────────────► B10 Costing by lot
```

| Step | Feature(s) | Depends on | Size* |
|---|---|---|---|
| B1 | Inventory ledger (groundwork for all of Group B) | – | M |
| B2 | Inventory moves and transfers between warehouses | B1 | M |
| B3 | Adjustments with reason codes and approval | B1 | S |
| B4 | Holds, quarantine and QC on receipt | B1 | M |
| B5 | Units of measure and packaging (each/inner/case/pallet, GTINs) | B1 | L |
| B6 | Replenishment (min/max pick faces, on-demand) | B2 (and `work_tasks`) | M |
| B7 | License plates and nested containers | B5 | L |
| B8 | Serial number tracking | B7 | M |
| B9 | Kitting and light assembly | B1, B5 | M |
| B10 | Costing by lot (FIFO / average) | B1, B5 | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**How it fits with Group A:**
- **B1 first, before any Group A step.** Group A's picks, packing and shipments should write ledger rows from the start, rather than being retrofitted.
- **B5 (units of measure) before or with A1 (customer orders).** Then `order_lines` gets a unit column from the start, and ASN, CSV and order import all accept a unit at once. Building it after Group A means reworking the order, pick, pack and carton quantities.
- **B4 (holds) before A2 (order allocation)**, so allocation respects holds from the first version.
- **B6 (replenishment) after A3**, which creates `work_tasks`. If B6 comes first, it creates the `work_tasks` table itself, with Group A's design.
- **B7 (license plates) before A5 (packing station) if possible.** Cartons are then just containers of type CARTON, and A5 needs no separate `cartons` table. If A5 lands first, B7 migrates cartons into containers.

**Suggested combined sequence:** B1 → B3 → B4 → B2 → B5 → A1 → A2 → A3 → B6 → B7 → A5 → A6 → B8 → A4 → … → B9 → B10.

**Exception codes:** Group A reserves 13–16. Group B uses **17–21**.

## 4. Milestones

### B1. Inventory ledger

**Goal:** know why every unit moved, and give every later step one place to write.

- **Schema** (migration `0009_inventory_ledger.sql`, renumbered if Group A's lands first):
  - `inventory_transactions`:
    - What and where: `id`, `warehouse_id`, `txn_type` (RECEIVE, PUTAWAY, MOVE, PICK, SHIP, ADJUST, COUNT, HOLD, RELEASE, TRANSFER_OUT, TRANSFER_IN, KIT_BUILD, KIT_BREAK, DISPOSE, SPLIT), `sku`, `lot_id`, `qty` (how much the row is about), `qty_delta` (signed change in stock on hand, base unit), `from_storage_id`, `to_storage_id`, `from_status`, `to_status`.
    - *As built:* B1 uses RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT and DISPOSE (a partial pick is two PICK rows, not SPLIT); the other types arrive with their steps.
    - Why and who: `reason_code`, `ref_type` (load, pick, count, exception, order, transfer, kit, adjustment), `ref_id`, `note`, `created_at`, `created_by`.
    - Indexes on (warehouse, sku, created_at), (lot_id) and (ref_type, ref_id).
  - The table is append-only, with no updates or deletes. A trigger refuses UPDATE and DELETE.
- **Service:** `inventory::post_transaction(tx, Txn)`, called inside the same database transaction as the change. Existing code paths are moved over:
  - receive (`receiving`), putaway, pick confirm and split (`picking`), load completion to SHIPPED (`loads`);
  - count acceptance (`cycle_counts` via action 120);
  - dispose (action 10), move lot (action 60) and REMOVED.
- **API:**
  - `GET /inventory/transactions?warehouseId&sku&lotId&type&from&to&page`, any login.
  - `GET /inventory/{sku}/ledger` returns a running balance by warehouse.
- **Web:**
  - The inventory detail dialog gets a "Movements" tab.
  - The lot history view shows ledger rows next to the record versions.
- **Integrity check:** a test, and an optional rules-engine check, that the sum of the ledger per lot equals the lot's quantity. A mismatch raises exception code 17, LEDGER_MISMATCH, which should never happen. Opening balances for existing stock are written as one RECEIVE row per on-hand lot (`reason_code = 'OPENING_BALANCE'`). *As built:* this runs at startup after the demo data, not in the migration, because demo data is loaded after the schema migrations.
- **Tests:**
  - Each existing flow writes exactly the expected rows (receive, putaway, pick with a split, ship, count accept, dispose).
  - The ledger balances per lot after a full receive → pick → ship.
  - UPDATE and DELETE on the ledger are refused.
  - The opening-balance migration on the demo data balances.
- **Done when:** every existing quantity or location change leaves a ledger row, and the balance check passes on the demo data.

### B2. Inventory moves and transfers

**Goal:** move stock anywhere in the warehouse, or to another warehouse, by hand or as a task.

- **Moves within a warehouse:**
  - `POST /inventory/moves {lotId | palletId | storageId (whole location), toStorageScanCode, qty?}` (floor work).
  - A partial lot quantity splits the lot (reusing the pick split); a whole pallet or location moves everything on it.
  - The destination is checked with the putaway fit: room, temperature, size and holds (B4). A failed check is a 400 with the reason, as for putaway.
  - It writes MOVE rows.
  - A move requested on the web becomes a MOVE task in `work_tasks` for a worker; a move done on the handheld is done at once.
- **Transfers between warehouses:**
  - Schema `transfers`: `id`, `from_warehouse_id`, `to_warehouse_id`, `status` (DRAFT → PICKING → IN_TRANSIT → RECEIVED / CANCELLED), `ship_date`, `expected_date`, carrier, plus lines (SKU, quantity, optional lot).
  - Shipping a transfer reuses a shipping load in the sending warehouse: FEFO picks, then TRANSFER_OUT rows, and the lots go IN_TRANSIT, a new lot status counted in neither warehouse's available stock.
  - The receiving warehouse gets a receiving load created automatically, with the same pallets and lots (like ASN import), received and put away as usual (TRANSFER_IN).
  - Exception code 18, TRANSFER_OVERDUE: in transit past `expected_date` plus a grace period.
- **API:**
  - `POST /transfers`, `PUT /transfers/{id}/status`, `GET /transfers?warehouseId&status`, `GET /transfers/{id}`.
  - Permission MANAGE_OPERATIONS for transfers; floor work for moves.
- **Web:** a "Move" action on the inventory and location views, and a `/transfers` page.
- **Mobile:** a Move screen (scan the source lot, pallet or location → quantity → scan the destination), and MOVE tasks through "Get next task". Moves go through `sendOrQueue` (offline replay).
- **Tests:**
  - Move a whole lot, part of a lot (split), a pallet and a location.
  - The destination fit is refused with its reason.
  - The task flow.
  - Transfer end to end: stock leaves A, is in transit in neither, arrives in B; the ledger balances in both warehouses.
  - The overdue exception.
  - Offline replay of a move.
- **Done when:** a worker can move any stock with the handheld, and a planner can send stock to another warehouse and see it arrive.

### B3. Adjustments with reason codes

**Goal:** every unexplained gain or loss has a reason, a person and, above a threshold, an approval.

- **Schema:**
  - `adjustment_reasons`: code, description, direction (+, − or both), `requires_approval`, `active`. Seeded with DAMAGED, LOST, FOUND, EXPIRED, QUALITY_REJECT, SAMPLE, CORRECTION and COUNT_VARIANCE.
  - `adjustments`: lot, SKU, location, quantity delta, reason, note, status (PENDING_APPROVAL → POSTED / REJECTED), requested_by, approved_by, and an optional photo (reusing the maintenance photo storage).
- **Rules:**
  - An adjustment over `adjustment_approval_units` or `adjustment_approval_value` (quantity × unit cost) waits for approval. Exception code 18 (as built), ADJUSTMENT_APPROVAL, has actions to approve or reject.
  - Others post at once as ADJUST rows.
  - A negative adjustment can't take a lot below its allocated (pending-pick) quantity.
  - Accepting a cycle-count variance (action 120) becomes an adjustment with reason COUNT_VARIANCE, so all variances show in one report.
  - Disposing of an expired lot (action 10) posts reason EXPIRED.
- **API:** `POST /inventory/adjustments` (floor work to request), `PUT /inventory/adjustments/{id}/approve|reject` (a new permission, APPROVE_ADJUSTMENTS, given to admin and supervisor), `GET /inventory/adjustments?...`, `GET /adjustment-reasons`.
- **Reports:** an adjustments report by reason, item, user and period, in units and value, with CSV.
- **Web:** an Adjust action on lots, an approvals list, a reasons editor in Settings, and the report on the Reports page.
- **Mobile:** an Adjust screen (scan → quantity → reason → optional photo).
- **Events:** `inventory.adjusted` webhook, for ERP stock sync.
- **Tests:**
  - Post under the threshold; approval over it.
  - Rejection leaves stock unchanged.
  - Can't go below the allocated quantity.
  - Count acceptance now creates an adjustment.
  - Report totals.
  - Permission checks.
- **Done when:** no quantity changes without a reason code, and large changes need a second person.

### B4. Holds, quarantine and QC

**Goal:** stop stock from being picked or shipped until someone releases it, and inspect what needs inspecting on receipt.

- **Schema:**
  - `inventory_holds`:
    - scope: `scope_type` (LOT, LOCATION, PALLET, SKU, SKU_LOT_CODE: every lot of that SKU with that lot code, for recalls) and `scope_ref`;
    - details: `warehouse_id` (or 0 for all), `reason` (QC_PENDING, DAMAGE, RECALL, CUSTOMER, INVESTIGATION, TEMPERATURE), `note`;
    - lifecycle: `placed_by`/`placed_at`, `released_by`/`released_at`, `status` (ACTIVE / RELEASED).
  - `qc_rules`: per SKU, item category or vendor, `sample_pct` or `sample_qty`, the checklist (text items) and `on_fail` (HOLD or REJECT).
  - `qc_inspections`: lot, rule, sample size, a result per checklist item, PASS/FAIL, inspector, and photos.
- **Behaviour:**
  - "On hold" is computed: a lot is held when any active hold covers it. One SQL view, `lot_holds_v`, is used everywhere.
  - **Allocation** (FEFO), **pick confirmation**, **moves out of quarantine** (except to a quarantine or QC location) and **shipping** refuse held stock. An existing pending pick on newly held stock is flagged: exception code 19 (as built), PICK_ON_HELD_STOCK, with actions to re-allocate or release.
  - Placing and releasing write HOLD and RELEASE ledger rows (quantity 0, for the audit trail).
  - **QC on receipt:**
    - Receiving a pallet whose lot matches a QC rule places a QC_PENDING hold and sends putaway to a location with `space_type = QUARANTINE` (or any location, if none exist).
    - The inspection screen records the result: a pass releases the hold, a fail keeps it (or rejects into a REJECT adjustment, B3).
    - Exception code 20 (as built), QC_OVERDUE: pending longer than `qc_overdue_hours`.
  - Temperature mismatch (code 6) gets a "Place on hold" action.
- **API:** `POST /inventory/holds`, `PUT /inventory/holds/{id}/release`, `GET /inventory/holds?...`, `GET/POST/PUT /qc-rules`, `GET /qc/pending`, `POST /qc/inspections`. A new permission, MANAGE_QUALITY, given to admin and supervisor; inspections need floor work.
- **Web:**
  - Holds list with release.
  - Hold badges in inventory, location and lot views.
  - A QC queue and inspection form.
  - A QC rules editor.
- **Mobile:** an inspection screen (scan the lot → checklist → pass/fail → photo). Receive and putaway show "QC hold: take to quarantine".
- **Webhooks:** `inventory.hold_placed` and `inventory.hold_released`.
- **Tests:**
  - Each scope type holds the right lots.
  - Allocation skips held lots and the shortage report says why.
  - Pick confirmation on held stock is refused.
  - A QC rule triggers on receipt, routes to quarantine, and passing releases.
  - Failing rejects through an adjustment.
  - A SKU_LOT_CODE hold across warehouses.
  - The overdue exception.
- **Done when:** held stock can't leave the building, and QC-flagged receipts are inspected before they become available.

### B5. Units of measure and packaging

**Goal:** receive, store, pick and report in eaches, inners, cases or pallets, with conversions done by the system.

- **Schema:**
  - `item_uoms`:
    - which item: `item_id`, `uom_code` (EA, IN, CS, PL, or user-defined), `qty_in_base` (e.g. CS = 12), `is_base`;
    - how it is handled: `gtin` (unique), `weight`, dimensions, `is_receiving_default`, `is_picking_default`, `active`.
    - Exactly one base unit per item.
  - The migration creates an EA base unit for every item, from `default_uom` and the existing weight and dimensions, so nothing changes for current data.
  - `items.default_uom` stays readable but is no longer used.
- **Behaviour:**
  - Every API that takes a quantity accepts an optional `uom` (default: the item's base) and converts to base units on the way in: load creation, ASN import, receive, picks, moves, adjustments, counts, and orders (A1) when they exist. A quantity that isn't a whole number of base units is a 400.
  - Responses add `qtyDisplay` (for example "3 CS + 4 EA") using the item's units.
  - Scanning a GTIN resolves to the item and unit: a case barcode scanned at receive counts 12. This goes into `GET /pallets/scan` and every scan input.
  - Putaway size checks use the unit's dimensions when the lot was received in that unit.
  - Optional per-location `storage_uom` (a pick face that holds eaches, a reserve rack that holds cases). It is used by B6.
- **API:** `GET/PUT /items/{sku}/uoms`. `PATCH /items` sync accepts `uoms[]`, keeping units that aren't sent (as in §15.6). `GET /gtin/{code}` resolves a barcode.
- **Web:** a units editor in the item dialog, a unit picker next to every quantity field, and quantities shown in the display unit.
- **Mobile:** a unit picker on quantity inputs (defaults by context: receive in the receiving default, pick in the picking default) and GTIN scans.
- **Generated clients:** regenerate; the new `uom` fields are optional, so old clients keep working.
- **Tests:**
  - Conversions both ways.
  - A non-integral quantity is refused.
  - A GTIN scan resolves the unit.
  - Load creation, receive, pick, move and count with units.
  - Display formatting.
  - The migration gives every item an EA base unit.
  - Old clients that send no unit behave as before.
- **Done when:** a case GTIN can be received as cases and picked as eaches, with stock always correct in base units.

### B6. Replenishment

**Goal:** pick faces are refilled from reserve before pickers run out.

- **Schema:**
  - `pick_faces`: `storage_id`, `sku`, `min_qty`, `max_qty` (base units, entered in any unit), `replenish_uom` (e.g. move whole cases), `active`. One SKU per face; a SKU may have several faces.
  - Locations get a `zone_type`: PICK, RESERVE, STAGING, QUARANTINE (or reuse `space_type`; *decision D1*).
- **Behaviour:**
  - **Min/max:** the rules engine (and, immediately, each pick confirm from a face) checks the face's available quantity (on hand minus pending picks). Below min, it creates a REPLENISH task in `work_tasks` to move up to max from reserve. The source is chosen by FEFO from RESERVE locations, rounded to `replenish_uom`. There is one open task per face.
  - **On demand:** when allocation (A2) would short a line, or a picker reports a short at a face (A3), an urgent REPLENISH task is created, and the pick task waits for it (status BLOCKED, released when the replenishment is done).
  - **Picking from faces:** when pick faces exist for a SKU, FEFO allocation prefers face stock, then reserve full-case or full-pallet picks for large quantities. A `pick_from_reserve_threshold` setting controls this.
  - No reserve stock: the low-stock exception (code 5) is raised as today, with the face named.
  - A done REPLENISH task writes MOVE rows (`reason_code = 'REPLENISH'`).
- **API:** `GET/POST/PUT/DELETE /pick-faces`, `POST /replenishment/run {warehouseId}` (on demand, MANAGE_OPERATIONS), `GET /replenishment/tasks?...`.
- **Web:** a pick-face editor (per location or SKU, with bulk CSV import), a replenishment queue, and face fill levels on the floor map (min/max bars).
- **Mobile:** REPLENISH tasks in "Get next task", with priority above picks when urgent: scan the reserve lot → quantity → scan the face.
- **Tests:**
  - A task is created below min, and not duplicated.
  - The quantity rounds to the unit and caps at max.
  - FEFO source selection.
  - An urgent task blocks and then releases a pick.
  - Allocation prefers faces.
  - No reserve raises code 5.
  - Ledger rows.
- **Done when:** with faces set up, a day of picking never empties a face while reserve stock exists.

### B7. License plates (LPN) and nested containers

**Goal:** move, pick and ship a whole container (pallet, case, tote, carton) with one scan, including containers inside containers.

- **Schema:**
  - `containers`: `id`, `warehouse_id`, `lpn` (unique scan code; generated SSCC-18 by default), `container_type` (PALLET, CASE, TOTE, CARTON), `parent_container_id`, `storage_id`, `status` (OPEN, CLOSED, SHIPPED, EMPTY), `load_id`, weight and dimensions.
  - `lots.container_id` replaces `lots.pallet_id` for the innermost container.
- **Migration:** every pallet becomes a PALLET container with the same id-to-scan-code mapping, and `pallets` stays as a compatibility view for one release, so existing endpoints and the mobile app keep working.
- **Behaviour:**
  - A container's location is its own `storage_id`. The lots inside follow it: moving a container is one ledger row per lot inside, with `ref_type = container`.
  - Scanning an LPN anywhere a lot or pallet is accepted means "everything in it": move, pick a full container, ship, hold (B4 gets a CONTAINER scope).
  - Breaking a container (taking out part) splits the lots as today. Nesting means putting cases on a pallet, or cartons on an outbound pallet.
  - Capacity can count containers by type (a location holds 2 PALLET or 40 CASE). This needs a `capacity_type` column next to `capacity`; *decision D2*. When the layout tool's location generator (L2) has landed, it sets `capacity_type` too (PALLET for rack runs and floor blocks, CASE for shelf bins).
  - Group A's cartons (A5) become CARTON containers; when A5 has already landed, migrate them.
- **API:**
  - `GET /containers/{lpn}` (tree with contents), `POST /containers` (create or print LPN labels).
  - `PUT /containers/{id}/move`, `PUT /containers/{id}/nest {parentLpn}`, `PUT /containers/{id}/unnest`.
  - Existing pallet endpoints keep working as aliases.
- **Web:** a container view (a tree of containers and lots, with history), and LPN label printing on the Reports page.
- **Mobile:** scan an LPN in move, pick and receive; a "Build pallet" screen (scan the cases onto a pallet LPN).
- **Tests:**
  - The pallet migration is lossless (counts, locations, history).
  - Moving a nested container moves every lot.
  - A full-container pick.
  - A container hold.
  - The old pallet endpoints still work.
  - SSCC generation and check digit.
  - The ledger balances.
- **Done when:** a pallet of cases can be received, put away, moved and shipped with one LPN scan at each step, and any case can still be pulled from it.

### B8. Serial number tracking

**Goal:** for serialized items, know where each unit is and which customer it went to.

- **Schema:**
  - `items.serial_tracking`: NONE, OUTBOUND (captured at pick/pack only) or FULL (captured at receive and every move).
  - `serials`: `id`, `sku`, `serial` (unique per SKU), `lot_id`, `container_id`, `status` (IN_STOCK, PICKED, SHIPPED, RETURNED, SCRAPPED), `received_at`, `shipped_at`, `order_id`, `load_id`.
  - `serial_events` links serials to the ledger.
- **Behaviour:**
  - FULL items: receive requires one serial per unit (scanned, or imported from the ASN as `lines[].serials`); a count must match; moves of part of a lot name the serials.
  - Pick and pack of serialized items require scanning each serial; the scanned serial must be IN_STOCK in that lot or container.
  - Ship confirmation (A6) includes the serials.
  - A cycle count of a serialized lot can be a serial count (scan every unit), and it reports missing and unexpected serials.
- **API:** `GET /serials/{sku}/{serial}` (where it is, history, the customer it shipped to), `GET /serials?sku&status&lotId`. Serial lists are accepted on receive, ASN, pick confirm and pack.
- **Web:** serial lookup, and serials in the lot and order views.
- **Mobile:** serial capture loops on receive, pick and pack (scan until the count is met; duplicates refused).
- **Tests:**
  - Receiving requires the right number of serials.
  - Duplicates are refused.
  - Pick validation.
  - Lookup shows the customer.
  - A serial count reports missing and extra serials.
  - Items without serial tracking are unaffected.
- **Done when:** for a serialized item, any serial number can be looked up to its location or its customer.

### B9. Kitting and light assembly

**Goal:** build sellable kits from components in the warehouse, and break them back down.

- **Schema:**
  - `kit_boms`: the kit SKU, with lines (component SKU, quantity per kit in base units). Versioned with `effective_from`.
  - `kit_work_orders`: kit SKU, quantity, `warehouse_id`, status (PLANNED → PICKING → BUILDING → DONE / CANCELLED), the assembly location, `due_at`.
  - Kit-break orders use the same table with `direction = BREAK`.
- **Behaviour:**
  - Releasing a work order allocates components by FEFO (holds respected) and creates pick tasks to the assembly location (reusing A3, or MOVE tasks if Group A isn't built).
  - Completing it consumes the components (KIT_BUILD rows) and creates a new kit lot. Its best-by date is the earliest component best-by; its cost is the sum of the components (B10).
  - Breaking does the reverse.
  - Optional: kits built on demand, when an order line for a kit SKU can't be filled from stock and the components are available (setting `kit_on_demand`).
- **API:** `GET/PUT /kits/{sku}/bom`, `POST /kit-work-orders`, `PUT /kit-work-orders/{id}/status`, `GET /kit-work-orders?...`.
- **Web:** a BOM editor in the item dialog, and a `/kitting` page with work orders, progress and Complete.
- **Mobile:** component pick tasks, and a "Complete kit build" confirm at the assembly location.
- **Tests:**
  - Component allocation and shortage.
  - Completion consumes the components and creates the kit lot with the right best-by and quantity.
  - Break returns the components.
  - Holds are respected.
  - The ledger balances across a build.
- **Done when:** a planner can schedule a kit build, the floor picks and builds it, and the kits are in stock with the components consumed.

### B10. Costing by lot

**Goal:** inventory value that reflects what was actually paid, by FIFO or average cost (KI-49).

- **Schema:**
  - `lots.unit_cost` (cost per base unit at receipt).
  - `inventory_transactions.unit_cost` and `extended_cost`.
  - A costing method per warehouse (setting `costing_method`: STANDARD, the current `items.unit_cost`; FIFO; or AVERAGE).
- **Where cost comes from:**
  - The receipt cost comes from the ASN or load line (`unitCost`, new optional field) or the purchase-order integration; otherwise it defaults to `items.unit_cost`.
  - Transfers carry the cost across.
  - Kits sum their components.
  - Adjustments are valued at the lot's cost.
- **Calculation:**
  - FIFO is natural because lots are already receipt layers: a lot's value is its quantity × its unit cost, and consumption costs from the lot actually consumed. (FEFO picking means "first expired" layers are used; this is reported as *specific identification*, which is acceptable for lot-tracked goods. *Decision D3.*)
  - AVERAGE keeps a running average per SKU and warehouse, updated on each receipt.
- **Reports:**
  - The valuation report (§14.5) gets the method and value per lot.
  - New cost-of-goods-shipped (from SHIP rows) and adjustment value reports.
  - The ledger can be exported for the ERP.
- **Tests:**
  - FIFO value after receipts at different costs and partial picks.
  - The average updates on receipt.
  - Transfer cost carry-over.
  - Kit cost roll-up.
  - Shipped cost equals the sum of the consumed lots.
  - STANDARD matches today's report.
- **Done when:** valuation and cost of goods shipped match a hand calculation for mixed-cost receipts under each method.

## 5. Cross-cutting work

Each step includes its share of these:
- **Permissions:**
  - New permissions APPROVE_ADJUSTMENTS (B3) and MANAGE_QUALITY (B4), added to admin and supervisor in `rbac.rs`.
  - Moves, inspections and replenishment are floor work.
  - Transfers, pick faces, BOMs and work orders need MANAGE_OPERATIONS.
  - Costing reports need VIEW_FINANCIALS.
- **Routes and docs:**
  - New routes go in `swagger.rs` and the expected route list in `src/tests/cleanup.rs`.
  - Regenerate the clients after each DTO change.
- **Docs, per step:**
  - a design.md section: §16 "Inventory control", one subsection per step (§17 is Group A);
  - `feature-index.md` (endpoints, pages, screens, tables);
  - `architecture.md` (the ledger and how writes go through it);
  - `known-issues.md` (anything deferred);
  - `features-proposed.md` (mark the row done);
  - `ERD.md` (new tables).
- **Demo data:** a new seed `9006_demo_inventory.sql` with units for the demo items, pick faces, a quarantine location, a QC rule, a kit BOM and a serialized item. Never edit an applied seed.
- **Webhooks:** `inventory.adjusted`, `inventory.hold_placed`, `inventory.hold_released`, `inventory.moved` (optional, high volume), `transfer.shipped`, `transfer.received`, `kit.built`.
- **Dashboard:** stock on hold, pending QC, adjustments today by value, open replenishments, transfers in transit.
- **Concurrency:** moves, adjustments and replenishment must not double-spend stock. Use conditional updates (`… WHERE item_qty >= ? AND status = ?`, checking the rows affected) inside the transaction, the same rule as Group A's task claiming, so it holds on Postgres.
- **Performance:** the ledger grows fastest of all tables. Index it as described, and add it to the retention work in KI-48 (archive, never delete, since it is the audit trail).

## 6. Decisions needed

| # | Decision | Recommendation |
|---|---|---|
| D1 | Location roles (pick face, reserve, staging, quarantine): a new `zone_type` column, or reuse `space_type` | **Decided (B6): derived roles.** A pick face is a location with a `pick_faces` row; QUARANTINE and CROSS_DOCK stay space types; everything else is reserve. No `zone_type` column. |
| D2 | Capacity by container type (B7), or keep counting pallets | Add `capacity_type` (PALLET default) so current data is unchanged and shelves can count cases. **Deferred (B7):** capacity counts outermost containers; `capacity_type` is planned with the layout tool's generator (KI-83). |
| D3 | Costing under FEFO picking: specific identification (the cost of the lot actually picked) or strict FIFO layers regardless of which lot was picked | **Decided (B10): specific identification.** The FIFO method values each lot at its own cost; no layer table. |
| D4 | Order of Group A and B | The interleaved sequence in section 3 (B1, B3, B4, B2, B5 before Group A's order work) |
| D5 | Delivery | One PR per step, or bundles: {B1, B3}, {B4}, {B2}, {B5}, {B6}, {B7, B8}, {B9, B10} |

## 7. Risks

- **B1 and B7 touch every stock path.** The ledger and the pallet-to-container change must be done without changing behaviour. Land each behind the full existing test suite, with the balance check on demo data, before building on it.
- **Units of measure are cross-cutting.** Missing a conversion anywhere gives silently wrong stock. Mitigations: base units everywhere in storage, conversion only at the API edge, and a test per endpoint that takes a quantity.
- **Migrating pallets to containers** renames a core table. The compatibility view and alias endpoints keep the web and mobile apps working, and they are removed one release later, recorded as a known issue.
- **Mobile scope.** B2, B4, B6, B7 and B8 add handheld screens; each needs MockClient widget tests, and a device test before release is recommended.
- **Ledger volume on SQLite.** A busy warehouse writes many rows a day; check write throughput with a load test after B1, and treat it as a reason to bring the Postgres port (KI-60) forward if needed.
