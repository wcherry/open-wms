# Roadmap: Visual warehouse layout tool

This roadmap covers the visual warehouse layout tool designed in [visual_warehouse_layout_tool.md](../visual_warehouse_layout_tool.md): a 2D plan editor drawn from shape templates, locations generated from racks, draft-then-publish versions, a 3D view, live overlays and pick paths. That document holds the design: objects, data model, API, UI and the decisions L-D1 to L-D16. This roadmap holds the order, how it fits with Groups A and B, and the status.

**Status and decisions (2026-12-13):**
- Designed; not started.
- It is independent of the other groups. Nothing waits for it, and it needs nothing that isn't built. Group B's decision D1 is now settled (derived roles, see section 2).
- *Update (2026-12-14):* Group B finished before the tool started, so L2 and L4 pick up what B6 and B7 deferred (KI-82, KI-83). Group E (slotting and space) plans the tool as its own group; when both are built, E2's location heights come from the drawn racks rather than a CSV import.
- Answered: feet by default, each customer's own naming template, rollback only through a draft, drawing by hand from shape templates (no DXF), no weight limits.
- Answered (2026-12-17): simple edits in 3D (move or rotate a selected object) for L3; the main editing stays on the 2D plan.
- *Update (2026-12-17):* **L1 and L2 built together** (design.md §25). Decisions made on the way: one old floor-map unit is 1 inch; dock doors link to existing docks only (publishing never creates or retires a dock). Deferred: polygon zones (KI-88), dropping `warehouse_layouts` (KI-89). Next: L3 or L4.
- *Update (2026-12-17):* **L4 built on the 2D plan** (design.md §25.7): occupancy, expiry, pick activity, tasks and exceptions, holds, temperature, value and pick-face fill (closing KI-82's map gap). Its 3D overlays wait for L3; workers at their last scan aren't shown yet (KI-90). Next: L3 or L5.
- *Update (2026-12-17):* **L3 built** (design.md §25.8): the 3D view, lazy-loaded, with one box per location, overlays, walking, a level filter, opening a clicked location, and simple edits (move, rotate). Deferred: KI-91. Next: L5 (pick paths).
- *Update (2026-12-17):* **L5 built** (design.md §25.9): the aisle graph (one-way aisles respected), the serpentine walk order filling `pick_sequence` at publish, and the route call (nearest neighbour + 2-opt, never longer than the walk order), drawn for a wave on the plan and in 3D. The graph isn't stored (L-D17). Deferred: KI-92. Next: L6 (mobile map), later.

## 1. Steps

```
L1 Plan editor ──► L2 Locations ──┬─► L3 3D view
      │                           └─► L5 Pick paths ──► L6 Mobile map (later)
      └─► L4 Live overlays (2D after L1; 3D after L3)
```

| Step | What | Depends on | Size* |
|---|---|---|---|
| L1 | Plan editor: versions, drafts, shape templates, check and publish; migrates `warehouse_layouts` | – | L |
| L2 | Location generation from racks, shelf units, floor blocks and lanes; the location diff; refuses removing locations in use | L1 | M |
| L3 | 3D view (three.js, lazy-loaded) | L2 | M |
| L4 | Live overlays: occupancy, expiry, pick activity, tasks, holds, value | L1 (2D), L3 (3D) | M |
| L5 | Pick paths: the aisle graph, `pick_sequence` filled from it, the route call | L2 | M |
| L6 | Mobile where-to-go map | L5 | later |

\*Sizes as in the Group B roadmap. Tests and done-when per step are in the design doc's build steps table.

## 2. How it fits with Groups A and B

| Other step | Touch point | Rule |
|---|---|---|
| Group B **D1** (location roles) | The layout's zones carry a role: pick, reserve, staging, quarantine | **Decided (B6): derived roles, no `zone_type` column.** A zone's role maps onto what exists: pick zones hold the `pick_faces` locations, quarantine and staging generate QUARANTINE and CROSS\_DOCK space types, and everything else is reserve. |
| **B6** Replenishment (done) | Pick faces live on locations; their fill levels aren't on any map yet (KI-82) | Pick faces stay on whatever locations L2 generates (ids are kept). The fill levels become an L4 overlay. |
| **B7** License plates (done) | Decision D2, `capacity_type`, deferred by B7 (KI-83) | The L2 generator adds and sets `capacity_type` (PALLET for rack runs and floor blocks, CASE for shelf bins). |
| **B4** Holds (done) | QUARANTINE locations; holds on locations | The layout has a quarantine area object. Publishing refuses to remove a location with an active hold. L4 can show held stock. |
| **A8** Cross-docking (done) | CROSS\_DOCK lanes | The staging lane object can generate a CROSS\_DOCK location. |
| **A3 / A4** Picking and waves (done) | Walk order (`pick_sequence`) and wave routes | No change to their code: L5 fills `pick_sequence`, and the route call is new. |
| B2, B8, B9, B10 | none | Independent. B2's moves can feed the activity overlay later. |

**Suggested sequence:** L1 → L2, then L3, L4 and L5 in any order. Group B is complete, so nothing on it waits for the tool.

**Migrations:** L1 and L2 change `storage_space`, as do Group E's E2 (heights and weights) and Group J's J7 (the Postgres port). Keep one of those branches open at a time, so the migration numbers and the column changes don't conflict; if E2 lands first, L2 fills its `level_height` from the drawn racks.

## 3. Cross-cutting work

Each step includes its share of these, as in the other roadmaps:
- New routes in `swagger.rs` and in the route list in `src/tests/cleanup.rs`; regenerate the clients after DTO changes.
- Docs per step: a design.md section (§25, "Warehouse layout"; §18–§24 are taken by Groups C–J), `feature-index.md`, `architecture.md` (a `layout/` module), `known-issues.md` for anything deferred, `ERD.md` (repo root) for the new tables, and the status above.
- Permissions: editing needs MANAGE\_SETTINGS; viewing is open to any user; the value overlay needs VIEW\_FINANCIALS; the route call is FLOOR\_WORK.
- Webhook: `layout.published`, with the location diff.
- Demo data: a published layout for the Fresno demo warehouse in a new seed, covering its existing locations. Never edit an applied seed.

## 4. Risks

- **Renaming or moving generated locations must keep their `storage_space` ids**, or stock and history would move to new rows. L2's identity rule (rack run plus bay, level and position) and its re-publish tests guard this.
- **3D performance** on large warehouses: instanced rendering and a 50,000-slot test in L3.
- **Migrating existing maps:** L1 must keep every placed space and dock, so the current floor map keeps working.
