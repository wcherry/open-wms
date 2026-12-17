# Visual warehouse layout tool

Dec 13, 2026 · @William Cherry

OpenWMS gets a layout tool in which admins draw the warehouse in real units, generate its storage locations from racks, publish the result as a versioned layout, and watch operations on it in 2D and 3D. Pick routes then come from the layout instead of a hand-typed `pick_sequence`.

## Goals

- **Design:** place zones, aisles, rack runs, docks, staging and quarantine areas, walls and columns on a scaled plan by dragging, instead of typing coordinates. Objects start from a small library of shape templates.
- **Generate locations:** a rack run with its bays, levels and positions creates its storage locations, names and scan codes in bulk.
- **Draft then publish:** edits go into a draft that is checked and then published as a new version; changes that would strand stock are refused.
- **See it in 3D:** the published layout as an orbitable 3D model, racks shown level by level.
- **Live view:** occupancy, expiry, pick activity and open tasks drawn over the layout.
- **Shorter picks:** walk order and travel distance computed from aisles and positions.
- **Not in the first version:** the mobile app, real-time worker tracking (RTLS), and CAD (DXF) import: layouts are drawn by hand in the tool.

## What exists today

OpenWMS already draws a read-only floor map, but nothing on it can be placed or edited by dragging (design.md §13.4).

| Piece | Where | What it does |
| --- | --- | --- |
| Floor size | `warehouse_layouts` (one row per warehouse) | Width and height of the floor, set with `PUT /warehouses/{id}/layout` (MANAGE\_SETTINGS) |
| Location positions | `storage_space.map_x`, `map_y`, `map_width`, `map_height` | A rectangle per storage space, typed in as numbers on the storage form (all four or none) |
| Dock positions | the same four columns on docks | A rectangle per dock |
| Location attributes | `storage_space` | Name, region, type (SHELF, RACK, FLOOR; CROSS\_DOCK lanes since A8; QUARANTINE since B4), scan code, shelf size, temperature, pallet capacity, `pick_sequence` |
| Map view | `FloorMap.tsx` on the warehouse page | SVG of spaces coloured by region and filled by occupancy, docks shaded by open loads; click a space to open it |
| Walk order | `src/tasks/service.rs` | Picks sort by region, then `pick_sequence`, then name; nothing is computed from position |

Gaps: no drag-and-drop placement, no aisles, racks or levels as objects, no units (positions are unitless), no bulk creation of locations, and walk order ignores the map.

## Users and use cases

| Who | Permission | Uses it to |
| --- | --- | --- |
| Warehouse admin / engineer | MANAGE\_SETTINGS | Set up a new building, re-rack an aisle, add a staging area, publish the change |
| Supervisor | any logged-in user (view) | See where stock is full, expiring or busy; spot congestion; find a location |
| Operations manager | VIEW\_FINANCIALS for value overlays | Review space utilization and slotting by zone |
| Pickers and receivers | FLOOR\_WORK | Indirectly: shorter pick routes (no screen in the first version) |

Typical stories:

1. An admin opens a new warehouse, sets the floor at 120 m × 80 m, draws 12 rack runs of 20 bays × 5 levels, and publishes; 1,200 bay positions become storage locations with scan codes ready to print.
2. An admin removes bay 7 of aisle C in a draft; publishing is refused because two of its locations hold stock, and the diff names them.
3. A supervisor switches the 3D view to *expiry* and sees a red cluster on level 4 of aisle F.
4. A wave is released; its pick tasks are ordered along the aisle path, and the plan shows the route and its length.

## Scope

Editing happens on a 2D plan; the 3D view allows only simple edits (move or rotate a selected object, L-D14). Precise placement is far easier from above, and this keeps most of the 3D work to drawing.

### What can be placed

| Object | Size and attributes | Becomes storage locations? |
| --- | --- | --- |
| Zone | Rectangle or polygon; name, region code, temperature class, role (pick, reserve, staging, quarantine: Group B decision D1, decided as derived roles) | No: locations inside take its region and role |
| Rack run | Length in bays; bay width, depth, level count and heights, positions per bay, single or back-to-back | Yes: one per bay × level × position |
| Floor block | Rectangle of pallet spots in rows × columns, stack height | Yes: one per spot |
| Shelf unit | Like a rack run with small bins | Yes: one per bin |
| Aisle | Centre line and width; one-way or two-way | No: the walking and driving path |
| Dock door | Position on a wall; linked to a dock record | No (uses `docks`) |
| Staging / cross-dock lane | Rectangle; capacity | Yes: one location (CROSS\_DOCK for a lane) |
| Quarantine area | Rectangle; capacity | Yes: one location of type QUARANTINE, where held stock goes (design.md §16.4) |
| Wall, column, obstacle | Rectangle or line | No: blocks paths and checks overlaps |

### Shape templates

Objects are placed from a basic library of templates rather than drawn freehand, and there is no CAD import:

- rack run (single and back-to-back), shelf unit, floor block;
- aisle (one-way and two-way), dock door, staging lane, quarantine area;
- zone (rectangle or polygon), wall, column.

A template fills in typical sizes (for example a 2.7 m bay, 1.1 m deep, 5 levels), and every value can be changed once it is placed. Admins can save a configured object as a new template for their warehouse, such as "our standard 20-bay pallet run".

### Location generation

- Each customer brings its own naming convention, so OpenWMS ships no default template. A rack run, shelf unit or floor block needs a naming template before it can be published (the check reports a missing one). For example, `{aisle}-{bay:02}-{level}{pos}` gives `C-07-3A`. The scan code template defaults to the naming template.
- The last template used in the warehouse is offered for the next object, so a customer types its convention once.
- Bays count from either end; levels count from the floor (1) up.
- A location's identity is its rack run plus bay, level and position, so renaming or moving a rack keeps the same `storage_space` rows and their stock.
- Capacity, shelf size and region come from the rack and its zone, and can be overridden per level. Racks carry no weight limits, and putaway doesn't check weight.
- Locations made by hand without a layout keep working and show as *not on the map*.

### Draft, check, publish

1. *Edit draft:* one draft per warehouse, copied from the published version.
2. *Check:* overlaps, objects off the floor, aisles narrower than `layout_min_aisle_width`, docks blocked, duplicate names or scan codes, generating objects without a naming template, and the diff of locations added, changed and removed.
3. *Publish:* refused (409) while a location to be removed holds stock or has open tasks, reservations or holds; otherwise one transaction creates and updates the locations, retires removed ones, recomputes pick paths and archives the old version.

Published versions are kept for history. A rollback is never direct: an older version is copied into a new draft, which goes through the same checks and is published like any other change.

### Live view

Overlays over the 2D plan and the 3D model, refreshed every 30 seconds:

- occupancy (% of pallet capacity, and empty locations);
- expiry (days to the earliest best-by date);
- pick activity (picks per location in the last 24 hours or 7 days, from the ledger);
- open tasks and exceptions per location;
- temperature class against the items stored there;
- value per location (VIEW\_FINANCIALS only).

Workers appear at the location of their last scan, not tracked live.

### Pick paths

- At publish, the aisles become a graph: aisle centre lines, their crossings and each location's access point on its aisle.
- Distances between access points are shortest paths on that graph.
- `pick_sequence` is filled from a serpentine walk through the aisles, so existing walk order improves with no other change.
- A route call orders a set of tasks (a wave, cluster or batch) with nearest-neighbour plus 2-opt and returns the path and its length.

## Data model

Layouts become versioned rows; `storage_space` keeps the locations and gains a link back to the rack slot it was made from.

| Table | Key columns | Notes |
| --- | --- | --- |
| `layout_versions` (new) | warehouse\_id, version, status (DRAFT, PUBLISHED, ARCHIVED), units (M or FT), floor width, depth and clear height, published\_by, published\_at, note | One DRAFT and one PUBLISHED per warehouse at most |
| `layout_objects` (new) | version\_id, object\_key (stable across versions), kind, name, x, y, rotation (0/90/180/270), width, depth, height, zone/region, `props` JSON | `props` holds the kind's settings: bays, levels, level heights, positions, templates, aisle direction |
| ~~`layout_paths`~~ | – | Not built: the aisle graph is worked out from the published version when needed (L-D17) |
| `storage_space` (changed) | + layout\_object\_key, bay, level, position, pos\_x, pos\_y, pos\_z, access\_x, access\_y | Centre and aisle access point in floor units; `map_*` kept and filled from the layout for the existing map |
| `docks` (changed) | + layout\_object\_key | Its door on the plan |
| `warehouse_layouts` (retired) | – | Migrated into version 1 of each warehouse, then dropped |

- **Migration:** each warehouse with a floor size gets a PUBLISHED version 1. Its placed spaces and docks become simple objects, so nothing on the existing map is lost.
- **Units:** positions are stored in millimetres as integers whatever the display unit, so feet and metres convert without rounding drift.
- **Settings:** `layout_units` (FT by default for new warehouses, or M), `layout_min_aisle_width` (mm), `layout_refresh_seconds` (30).
- **Ledger and history:** publishing writes no stock rows; location changes go through the existing storage audit columns, and the version table is the layout's history.

## API

All routes live in a new `src/layout/` module and go in `swagger.rs` and the cleanup route list; the existing `GET /warehouses/{id}/layout` keeps its shape, read from the published version.

| Method | Path | Permission | Does |
| --- | --- | --- | --- |
| GET | `/warehouses/{id}/layouts` | any | Versions, newest first |
| GET | `/layouts/{id}` | any | A version with its objects |
| POST | `/warehouses/{id}/layouts/draft` | MANAGE\_SETTINGS | Opens the draft (a copy of the published or a chosen version); 409 if one exists |
| PUT | `/layouts/{id}/objects` | MANAGE\_SETTINGS | Saves the draft's objects in one call (DRAFT only) |
| POST | `/layouts/{id}/check` | MANAGE\_SETTINGS | Problems plus the location diff, nothing changed |
| POST | `/layouts/{id}/publish` | MANAGE\_SETTINGS | Publishes; 400 with the problems, 409 for locations still in use |
| DELETE | `/layouts/{id}` | MANAGE\_SETTINGS | Discards a draft |
| GET | `/layouts/{id}/export` · POST `/warehouses/{id}/layouts/import` | MANAGE\_SETTINGS | JSON copy of a layout, to reuse one building's design in another |
| GET | `/warehouses/{id}/layout/overlay?kind&period` | any (value: VIEW\_FINANCIALS) | Per-location values for one overlay |
| POST | `/warehouses/{id}/layout/route` | FLOOR\_WORK | Body `{taskIds}` or `{storageIds}`; the ordered stops, the path and its length |

A `layout.published` webhook carries the version and the location diff for systems that mirror locations.

## Web and mobile UI

A new **Layout** page per warehouse (`/warehouse/:id/layout`) with three modes; the mobile app is unchanged in the first version.

- **Edit (2D plan, MANAGE\_SETTINGS):**
  - SVG canvas like `FloorMap.tsx`, with pan, zoom, a grid and snapping (100 mm or 6 in).
  - A palette of shape templates (see Shape templates); drag to place, handles to resize, R to rotate, arrow keys to nudge, copy and paste, undo and redo.
  - A properties panel for the selected object; a rack run previews its location names.
  - Problems from the check shown on the objects; a diff panel lists locations added, changed and removed before Publish.
- **3D view (any user):**
  - three.js through `@react-three/fiber`, loaded only when the tab opens so the main bundle stays small.
  - Racks drawn as instanced boxes, one per slot, so 50,000 locations stay smooth; orbit, zoom and a first-person walk.
  - Click a slot to open its location; a level filter hides the levels above.
  - Draft and published versions can both be shown, to review a change before publishing.
- **Live (2D or 3D, any user):** an overlay picker, a legend, and the 30-second refresh; a route can be drawn for a wave or a pick list.
- **Elsewhere:** the warehouse page's floor map links to the Layout page; storage forms show a location's rack, bay and level and stop accepting typed map positions once a layout exists.
- **Mobile (later):** a where-to-go map on pick and putaway screens, using the same route call.

## Build steps, tests and done-when

Five steps, one PR each, starting with the editor; the location generator is the hinge that both the 3D view and pick paths need. L6 comes later.

```
L1 Plan editor ──► L2 Locations ──┬─► L3 3D view
      │                           └─► L5 Pick paths ──► L6 Mobile map (later)
      └─► L4 Live overlays (2D after L1; 3D after L3)
```

L4 can start on the 2D plan as soon as L1 lands; its 3D overlays wait for L3.

| Step | Size | Tests | Done when |
| --- | --- | --- | --- |
| L1 Plan editor | L | Migration keeps every existing map position; the shape templates place with their default sizes, and saved templates are reused; draft save and discard; check finds overlaps and off-floor objects; only MANAGE\_SETTINGS edits; vitest for drag, snap and undo | A warehouse is drawn and published without typing a coordinate, and the old floor map still works |
| L2 Locations | M | Template naming and scan codes; publishing without a naming template is refused; re-publish keeps `storage_space` ids; removing a stocked, reserved or tasked location is a 409; the diff matches the change | A 1,000-location rack run is created by drawing it |
| L3 3D view | M | Slot count equals generated locations; clicking a slot opens the right location; 50,000 slots render at 30 fps on a mid-range laptop | Supervisors can find any location in 3D |
| L4 Live overlays | M | Each overlay's numbers match the source tables; value overlay needs VIEW\_FINANCIALS | Occupancy, expiry, activity and tasks show on both views |
| L5 Pick paths | M | Shortest paths on a known graph; one-way aisles respected; route never longer than the old walk order on the demo warehouse | Wave routes are shorter, and `pick_sequence` needs no hand entry |
| L6 Mobile map | later | Widget test of the highlighted target | Pickers see where to go |

## Decisions and open questions

| # | Decision | Choice |
| --- | --- | --- |
| L-D1 | Purpose | All four: design, location generation, live view, pick paths |
| L-D2 | Detail | Full 3D view; editing stays on the 2D plan |
| L-D3 | Going live | Draft, check, publish, with versions kept |
| L-D4 | Who edits | MANAGE\_SETTINGS; everyone can view |
| L-D5 | Mobile | Not in the first version |
| L-D6 | Stored units | Integer millimetres; display in M or FT per warehouse |
| L-D7 | 3D library | three.js via `@react-three/fiber`, lazy-loaded |
| L-D8 | Default display unit | Feet for new warehouses; each warehouse can switch to metres |
| L-D9 | Location naming | Each customer brings its own template; no built-in default |
| L-D10 | Rollback | Always through a new draft, never directly |
| L-D11 | Drawing input | Drawn by hand in the tool from a basic set of shape templates; no DXF / CAD import |
| L-D12 | Weight limits | None: racks carry no weight limits, and putaway doesn't check weight |
| L-D14 | Editing in 3D | Simple edits (move, rotate a selected object) in 3D; everything else on the 2D plan |
| L-D15 | Old floor map units | 1 unit = 1 inch (25.4 mm) when the floor map moves into version 1 |
| L-D16 | Docks on the plan | Dock doors link to existing docks; publishing never creates or retires a dock |
| L-D17 | Storing the aisle graph | Not stored: worked out from the published version when needed (it is small), so it can never be stale; `pick_sequence` is the only thing written at publish |
| L-D13 | Roadmap fit | Its own roadmap ([roadmaps/layout-tool.md](roadmaps/layout-tool.md)), independent of the other groups. Group B is complete, so L2 and L4 pick up what B6 and B7 deferred (KI-82, KI-83) |

Open questions:

- [x] Can racks be edited in the 3D view, or only on the 2D plan? Answered (2026-12-17): simple edits in 3D (move or rotate a selected object); the main editing stays on the 2D plan. See L-D14.
