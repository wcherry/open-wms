# Roadmap: Group E — Slotting and space

This roadmap covers the three Group E features of [features-proposed.md](../features-proposed.md#e-slotting-and-space):
- ABC velocity analysis (P2)
- Slotting optimization (P2)
- Space utilization reporting (P3)

The **visual layout editor** that earlier work deferred to "the layout tool" (KI-82, and Group B's decision D2 on capacity by container type) is not part of Group E: it gets a roadmap of its own (decision D4).

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It follows the Group [A](group-a-outbound.md), [B](group-b-inventory-control.md), [C](group-c-returns.md) and [D](group-d-dock-yard-inbound.md) roadmaps.

**Status (2026-12-20):** built, E1 → E3 → E2 in one PR (design.md §20). Open points are KI-110 to KI-114. **Decisions (2026-12-14):** every decision in section 6 is made:
- **D1:** ABC ranks by **pick lines** by default; units and value stay as settings.
- **D2:** slotting re-slots **pick faces first**, with reserve regions as a second scope.
- **D3:** hazmat items are kept away from food and temperature-controlled items and out of the golden zone.
- **D4:** the visual layout editor is **its own group**, planned separately. E2 gets location heights and weights from the location dialog and a CSV import.
- **D5:** the golden zone is defined by shelf height.
- **D6:** all of Group E ships in **one PR**.

## 1. Where we start

What exists today (design.md §13.2, §13.4, §14.6, §16.2, §16.6, §17.3):

- **Locations** (`storage_space`) have a name, region, `space_type`, scan code, shelf width, height and depth, a temperature, a capacity in pallets (outermost containers), a map position and an optional `pick_sequence` (walk order).
  - They have **no height from the floor** (so no "golden zone" at waist height), **no weight limit**, no aisle, bay or level, and no distance to a dock other than what the map positions imply.
  - Docks also have map positions, so a straight-line distance from a location to a dock can be computed.
- **Items** have a weight and dimensions for the base unit; each unit of measure (`item_uoms`) has its own weight and dimensions. Items have a preferred region and warehouse, a temperature range and a hazmat flag.
- **Putaway** prefers the item's region, then the region it was last stored in, then the default region; then location id. Nothing knows how fast an item moves.
- **Pick faces** (§16.6) are locations assigned to one SKU with a min and max, refilled by REPLENISH tasks. They are set up by hand; there is no bulk import (KI-82).
- **Demand history is in the ledger:** every pick is a PICK row with SKU, lot, quantity, location, time and cost (§16.1, §16.10). Order lines and waves give lines per order.
- **Cycle counts** are scheduled by the rules engine for every location with stock not counted within `cycle_count_interval_days`, the same interval for every item.
- **Occupancy** is shown on the floor map as pallets used against capacity, now. Nothing is recorded over time, and nothing measures cube (volume) used.
- **Move tasks** (§16.5) move lots or pallets to a destination, claimed on the handheld.

## 2. Design principles

1. **Velocity is computed, stored and dated.** A nightly job computes each SKU's picks, units and value per warehouse over a window, and its ABC class. The result is a table with the date it was computed, so other features read one number and a user can see why an item is class A.
2. **Recommend, then act through tasks.** Slotting never moves stock by itself. It proposes moves with the reason and the expected saving; a planner accepts some or all, and each accepted move becomes a MOVE task (and a pick face change), done on the handheld like any other.
3. **A location's travel cost is explicit.** Slotting needs to compare locations. Each gets a travel cost: from its distance to the nearest outbound dock on the map, or from its `pick_sequence`, plus a penalty for height outside the golden zone. The formula is in one function and shown in the UI.
4. **Unknown is not zero.** Items or locations without dimensions or weight are left out of cube and weight checks, counted and listed, never treated as zero.
5. **History by snapshot.** Space over time comes from a daily snapshot table, not from replaying the ledger.
6. **One PR for the group** (D6), built and tested step by step.

## 3. Dependency order

```
E1 ABC velocity ──┬─► E2 Slotting optimization
                  └─► cycle counts by class, replenishment suggestions
E3 Space utilization (independent)
```

The layout editor (its own group) would later feed E2 with levels and aisles drawn rather than imported.

| Step | Feature | Depends on | Size* |
|---|---|---|---|
| E1 | ABC velocity analysis, with counts by class and min/max suggestions | B1 ledger, B6 pick faces | M |
| E2 | Slotting optimization | E1; location heights and weights (entered or imported in E2) | L |
| E3 | Space utilization reporting | B5 units, B7 containers | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** E1 → E3 → E2, delivered as **one PR** (D6).

**Numbers** (assuming Groups C and D land first; renumber otherwise): exception code **30**, migrations **`0034`–`0036`**, design.md **§20** "Slotting and space (Group E)".

## 4. Milestones

### E1. ABC velocity analysis

**Goal:** know which items move fastest, and use it to count, replenish and slot.

- **Schema** (migration `0034_velocity.sql`):
  - `item_velocity`: `warehouse_id`, `sku`, `window_days`, `pick_lines` (PICK rows), `units` (base units picked), `value` (units × cost, §16.10), `orders` (distinct orders), `avg_daily_units`, `rank`, `abc_class` (A, B, C, or N for no movement), `class_locked` (a manual class kept by later runs), `computed_at`.
  - `item_velocity_history`: one row per SKU, warehouse and run where the class changed, for the trend.
  - Settings (per warehouse): `abc_window_days` (90), `abc_basis` (PICK_LINES, UNITS or VALUE; decision D1), `abc_a_pct` (80) and `abc_b_pct` (95): the cumulative share where A and B end.
- **Calculation:**
  - Runs nightly in the rules engine loop (once a day per tenant, after `abc_run_hour`), and on demand with `POST /velocity/run {warehouseId}` (MANAGE_OPERATIONS).
  - Ranks SKUs by the basis, then classes them by cumulative share: A up to `abc_a_pct`, B up to `abc_b_pct`, the rest C. SKUs with stock but no picks in the window are N.
  - Kit components consumed by KIT_BUILD count as picks of the component (§16.9); transfers and RTVs don't.
- **Uses:**
  - **Cycle counts by class:** `cycle_count_interval_days_a`, `_b` and `_c` (default 30, 60, 90; 0 off). A location's interval is the shortest among the classes it holds. The existing setting stays as the default for N and for warehouses that don't set the class intervals.
  - **Min/max suggestions for pick faces:** `GET /velocity/face-suggestions?warehouseId` gives, per face, a suggested min (`avg_daily_units` × `face_min_days`, default 1) and max (× `face_max_days`, default 3), capped at what fits in the location when sizes are known. A planner applies them; they never change by themselves.
  - **Putaway:** A items prefer locations with a lower travel cost once E2 adds it; until then, no change.
- **API:** `GET /velocity?warehouseId&class&sku&page` (any login), `PUT /velocity/{warehouseId}/{sku}/class {class | null}` to lock or unlock (MANAGE_OPERATIONS).
- **Reports:** an ABC report (class, share of picks and units, number of SKUs per class, Pareto chart) and class changes since the last run, with CSV.
- **Web:** Reports → ABC analysis; a Class column and filter on the inventory list; the class and its numbers in the item dialog; Apply suggestions on the Replenishment page.
- **Mobile:** none.
- **Tests:**
  - Classes from a known pick history for each basis, including ties and SKUs with no picks.
  - A locked class survives a run; the history records changes only.
  - Count intervals by class schedule the right locations.
  - Face suggestions from demand, capped by fit.
- **Done when:** every SKU has a dated class, A locations are counted more often than C, and pick face min/max can be set from demand.

### E2. Slotting optimization

**Goal:** put fast movers where picking them costs least, and turn the recommendation into tasks.

- **Schema** (migration `0035_slotting.sql`):
  - `storage_space.level_height` (height of the shelf floor above the ground, in the same units as the shelf sizes), `storage_space.max_weight` (optional), `storage_space.slottable` (default true; false for locations slotting must never use).
  - `slotting_runs`: `warehouse_id`, `scope` (PICK_FACES or ALL), the settings it used, `status` (DRAFT, APPLIED, DISCARDED), `created_by`, `created_at`, totals (moves, expected saving).
  - `slotting_moves`: `run_id`, `sku`, `from_storage_id`, `to_storage_id`, `swap_with_move_id` (for pairs), `reason`, `travel_saving`, `status` (PROPOSED, ACCEPTED, REJECTED, TASKED, DONE), `work_task_id`.
  - Settings: `golden_zone_min` and `golden_zone_max` (shelf heights counted as waist height), `golden_zone_weight` (how much a height outside it costs), `slotting_max_moves` (50 per run).
- **Travel cost per location:**
  - The distance on the floor map from the location's centre to the nearest active OUTBOUND or BOTH dock (§13.4, D1's `docks.direction`).
  - Where a warehouse has no map positions, `pick_sequence` order is used instead (lower is cheaper).
  - Plus the golden-zone penalty from `level_height`. Heavy items (above `heavy_item_weight`) are only placed at or below the golden zone.
- **What a run proposes** (`POST /slotting/runs {warehouseId, scope}`, MANAGE_OPERATIONS):
  - Ranks SKUs by velocity (E1, picks per cube moved) and locations by travel cost, and pairs them: the fastest movers to the cheapest locations that fit.
  - A fit means size (the unit or case dimensions fit the shelf), weight (`max_weight`), temperature, hazmat kept out of locations holding food items (decision D3), not QUARANTINE or CROSS_DOCK, and `slottable`.
  - For PICK_FACES scope it reassigns pick faces: a face's SKU moves to a better face and the faces' stock follows. For ALL it also suggests a better home region for reserve stock (the item's preferred region).
  - It proposes only moves that save more than `slotting_min_saving`, at most `slotting_max_moves`, best first. Two SKUs that trade places are a swap pair.
- **Applying** (`PUT /slotting/runs/{id}/apply {moveIds}`):
  - Accepted moves become MOVE tasks (§16.5, ref SLOTTING_RUN), in an order that works: a swap uses a temporary location (the nearest empty fitting one), so A goes out, B goes in, A goes in.
  - Pick face rows change when the stock arrives (on task confirmation), not before, so replenishment and picking keep working during the change.
  - A move whose stock has changed since the run (picked, moved, held) is skipped with the reason.
- **Reports:** before and after: average travel cost per pick, weighted by velocity, and the share of A picks in the golden zone.
- **Web:** Inventory → Slotting (`/slotting`): run, review the proposed moves (with the reason and saving, and a map view of from and to), accept or reject each, apply; progress of the tasks. Location dialogs get height, max weight and slottable; a CSV import sets them in bulk.
- **Mobile:** none new; the moves come through Move tasks.
- **Tests:**
  - Travel cost from map distance, from pick sequence, and with the golden zone penalty.
  - Fit refuses size, weight, temperature, hazmat and special locations.
  - A run on a known layout proposes the expected moves and respects the limits.
  - Swaps are sequenced through a temporary location; faces change only when the stock arrives.
  - Stale moves are skipped.
- **Done when:** a planner can run slotting, accept the moves that make sense, and the floor carries them out as tasks, with the saving reported.

### E3. Space utilization reporting

**Goal:** see how full each warehouse, region and location type is, by position and by volume, over time.

- **Schema** (migration `0036_space_snapshots.sql`):
  - `space_snapshots`: one row per day, warehouse, region and space type: `positions_capacity`, `positions_used`, `cube_capacity`, `cube_used`, `cube_unknown_units` (stock whose size isn't known), `weight_used`, `locations_empty`.
  - Setting `space_alert_pct` (90, per warehouse; 0 off).
- **Measures:**
  - **Positions:** capacity and outermost containers, as occupancy is counted today.
  - **Cube:** a location's capacity is shelf width × height × depth × capacity. Used cube is the sum over its lots of quantity × the unit's volume, using the largest unit of measure the quantity fills when its size is known (a full case is the case's volume), else the base unit's.
  - Stock with no known size is counted in `cube_unknown_units` and listed, not guessed.
- **Snapshot:** taken nightly by the rules engine loop; `POST /space/snapshot` takes one now (admin). Snapshots are kept for `space_snapshot_days` (730).
- **Exception 30, `REGION_NEARLY_FULL`** (entity REGION, level 1): a region's positions or cube above `space_alert_pct` at the snapshot. Manual resolution only.
- **API:** `GET /space/utilization?warehouseId&groupBy=region|type|location` (now), `GET /space/history?warehouseId&region&from&to` (from snapshots), CSV on both.
- **Web:**
  - Reports → Space utilization: now by region and type (positions and cube), and a chart over time.
  - The floor map gets layers: occupancy (positions), cube used, and pick face fill level, which closes the map part of KI-82.
- **Tests:**
  - Cube from base units and from full cases; stock with no size is counted apart.
  - A snapshot's totals match the live measures at that moment.
  - The alert fires above the threshold.
  - History returns the snapshots in range.
- **Done when:** a manager can see how full each region is by space and volume today and over the last year, and is warned before a region fills up.

## 5. Cross-cutting work

- **Permissions:** running ABC and slotting, applying suggestions and editing location attributes need MANAGE_OPERATIONS. Snapshots on demand need MANAGE_SETTINGS. Reports are for any login, except values (VIEW_FINANCIALS).
- **Scheduled jobs:** E1's nightly run and E3's snapshot are the first daily jobs. Add a small "daily job" helper in the rules engine loop (per tenant, per job, last run stored in a `job_runs` table) so they run once a day even across restarts. Group H's scheduled reports will reuse it.
- **Exception codes:** 30 `REGION_NEARLY_FULL`.
- **Ledger:** no new types; slotting moves are MOVE rows with ref SLOTTING_RUN.
- **Routes and docs:** new routes in `swagger.rs` and `src/tests/cleanup.rs`; regenerate the clients; per step a design.md §20.x, `feature-index.md`, `architecture.md` (the daily jobs), `known-issues.md`, `features-proposed.md`, `ERD.md`.
- **Navigation:** Slotting in Inventory; ABC and Space utilization in Reports.
- **Demo data:** a new seed with a few months of pick history across items (so ABC has something to rank), and location heights and weights.
- **Dashboard:** utilization by region (positions and cube), A items not in the golden zone, slotting moves in progress.
- **Performance:** E1 and E3 read the whole ledger window and every lot once a day. Index PICK rows by (warehouse, created_at); run off-peak; time both on a large generated data set.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | What ABC ranks by | **Pick lines** (how often an item is visited), which is what drives travel. Units or value are settings. |
| D2 | Slotting scope | **Pick faces first** (PICK_FACES), with reserve regions as a second scope. |
| D3 | Hazmat in slotting | **Kept out of locations holding food or temperature-controlled items, and out of the golden zone.** A segregation table by hazard class can come later. |
| D4 | The visual layout editor | **Its own group**, planned separately. E2 takes heights and weights from the location dialog and a CSV import; `capacity_type` (Group B's D2) and the pick face import (KI-82) move there too. |
| D5 | Golden zone | **By height** (`level_height` between two settings). |
| D6 | Delivery | **One PR** for all of Group E, built and tested step by step in the order E1 → E3 → E2. |

## 7. Risks

- **Bad data gives bad slotting.** Without item sizes, weights and location heights, slotting either can't fit items or fits them wrongly. Show the data coverage (how many items and locations have what slotting needs) before a run, and refuse to run below a threshold.
- **Moves disrupt picking.** Re-slotting during a shift competes with picks. Limit moves per run, let the planner choose when tasks are released, and keep faces working until stock arrives.
- **Velocity windows hide seasons.** A 90-day window misses seasonal items. Allow the window per warehouse and show the trend; locked classes cover known exceptions.
