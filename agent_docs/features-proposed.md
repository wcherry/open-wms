# Proposed Features (after Phase 3)

`features-suggested.md` Phases 0–3 are done. This list compares OpenWMS with what commercial and open-source warehouse management systems offer, and proposes what to build next. It is a proposal to review, not a plan: nothing here is scheduled yet.

**How it was made.** The capability lists of established systems were compared with the feature index (`feature-index.md`):
- Commercial: Manhattan Active WM, Oracle WMS Cloud, Infor WMS, IBM Sterling WMS.
- ERP-based: Odoo Inventory, ERPNext, Acumatica.
- Open source: OpenBoxes, myWMS.
- Vendor and analyst checklists: Zoho, Umbrex, SelectHub, IFS, NetSuite, Logistics Management.
- 3PL-focused systems: Extensiv, Datex, Deposco, Zenventory, SphereWMS.

Most of these sources are vendor marketing, so they show *what* systems offer, not how well. Sources are at the end.

Status column:
- 🆕 not in OpenWMS.
- 🟡 partly there (the note says what exists).
- ✅ done.
- ⛔ not planned.

Priority:
- **P1**: expected of any WMS; its absence blocks real use.
- **P2**: common in mid-market systems.
- **P3**: advanced, or only for some operations.

## What OpenWMS already covers

Measured against the baseline checklists, OpenWMS already has these:
- Receiving and directed putaway: capacity, temperature, size and region rules.
- FEFO picking for shipping loads.
- Load lifecycle, docks and a floor map.
- Cycle counting with variance handling.
- An exceptions/rules engine.
- Notifications, a dashboard, labels and a manifest/BOL.
- Audit history.
- Gate check-in.
- Worker scheduling and a timeclock.
- Maintenance issues.
- RBAC, SSO and multi-tenancy.
- ASN import, webhooks and API keys.
- A mobile receive/putaway flow with an offline queue and "Get next task".

The clearest gaps are:
- **Outbound order handling:** orders, waves, packing, parcel shipping.
- **Inventory control:** moves, replenishment, holds, units of measure.
- **Returns.**
- **Dock appointments and yard.**
- **Labor productivity.**
- **3PL billing**, if third-party logistics is a target market.

## A. Outbound: orders, picking, packing, shipping

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Customer orders** | ✅ | P1 | Done, with load planning (design.md §17.1–17.2). Today a shipping load carries its own lines. Most WMSs take *orders* (from an ERP or a store) and plan them onto loads/shipments. Add `orders` + `order_lines` (customer, ship-to, requested date, priority, status), import by API/webhook/CSV, and allocate orders to loads. |
| **Wave, batch, cluster and zone picking** | ✅ | P1 | Done (design.md §17.6). The checklists treat discrete, batch, cluster, zone and wave picking as standard, with waveless "order streaming" in the newest systems (Manhattan). Group open orders into waves by carrier, cut-off time or zone; release a wave to create pick tasks; one picker picks several orders at once into totes. |
| **Mobile pick and confirm** | ✅ | P1 | Done (design.md §17.3): stored pick tasks, the handheld Pick screen, short picks with exception 14. Before: "Get next task" handed out picks, but there was no mobile pick screen (KI-58). Scan location → scan item/lot → quantity → scan tote or pallet; short picks raise an exception and re-allocate. |
| **Packing station** | ✅ | P1 | Done (design.md §17.4): carton types, suggested cartons, SSCC labels, every unit scanned, weight check. Pack verification is standard in Manhattan, Odoo and ShipStation: scan each item into a carton, block the label if a scan doesn't match, and record weight and dimensions. Add carton types and suggested cartonization. |
| **Parcel shipping: rate shopping and labels** | ✅ | P2 | Done (design.md §17.9), through EasyPost. Acumatica, Freightpop and ShipStation rate-shop carriers (cheapest service that meets the date), validate addresses, print labels and manifest at end of day. Integrate through an aggregator API (EasyPost, Shippo) or per-carrier adapters; store tracking numbers and send them on via webhooks. |
| **Freight (LTL/FTL) documents** | ✅ | P2 | Done (design.md §17.7). A BOL exists. Add pallet counts, weights and freight class on the BOL, and VICS BOL and packing-list formats. |
| **Cross-docking** | ✅ | P2 | Done (design.md §17.8). Route received goods straight to an outbound load or staging lane instead of storage when an open order needs them (Umbrex, NetSuite). Putaway suggests the cross-dock lane when there is demand. |
| **Ship confirmation to ERP** | ✅ | P2 | Done (design.md §17.5): `shipment.confirmed` with lots and cartons, a pull endpoint, and webhook retries. Before: webhooks fired on load completion. Add an outbound shipment notice payload (what shipped, lots, serials, tracking) in a documented format. |

## B. Inventory control

Progress: Group B is done (design.md §16.1–§16.10); the steps and as-built notes are in `roadmaps/group-b-inventory-control.md`.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Inventory moves and transfers** | ✅ | P1 | Done (B2, design.md §16.5): moves by lot, pallet or location with the putaway checks, move tasks, transfers between warehouses on shipping and receiving loads, and mobile Move screens. |
| **Replenishment (min/max pick faces)** | ✅ | P1 | Done (B6, design.md §16.6): pick faces with min/max, REPLENISH tasks from reserve by FEFO, urgent refills on a short pick, allocation preferring faces. Demand-based replenishment is still open (KI-82). |
| **Inventory adjustments with reason codes** | 🆕 | P1 | Damage, found, lost, expired: an adjustment with a reason and an approval threshold, posted to history and sent to the ERP. Cycle-count acceptance becomes one kind of adjustment. |
| **Holds, quarantine and QC** | ✅ | P1 | Done (B4, design.md §16.4). Lots have statuses (EXPIRED, REMOVED), but there is no hold. Infor supports holds by lot, location or license plate, plus inbound QC sampling. Add holds with a reason (allocation and picking skip held stock), QC-on-receipt sampling rules per item or vendor, and release or reject. |
| **Units of measure and packaging** | ✅ | P1 | Done (design.md §16.2). Items have one quantity unit. Add an each/inner/case/pallet hierarchy with conversions, GTINs per level, and receive/pick in any level. |
| **Serial number tracking** | ✅ | P2 | Done (B8, design.md §16.8): FULL and OUTBOUND tracking, serials required at receipt, split moves and picks, SHIPPED on ship, lookup to the customer, serial counts. Packing, returns and handheld capture at receipt are still open (KI-85). |
| **License plates (LPN) and containers** | ✅ | P2 | Done (B7, design.md §16.7): container types, cases and totes nested on pallets, SSCC-18 LPNs; receive, put away, move and hold a pallet of cases with one scan. Full-container picks and LPN labels are still open (KI-83). |
| **Kitting and light assembly** | ✅ | P3 | Done (B9, design.md §16.9): versioned bills of materials, build and break work orders with component moves by FEFO, kit lots with the earliest component best-by. Kits on demand are still open (KI-86). |
| **Inventory costing by lot** | ✅ | P3 | Done (B10, design.md §16.10): STANDARD, FIFO (specific identification) or AVERAGE per warehouse; valued ledger, valuation by lot, cost of goods shipped. |

## C. Returns (reverse logistics)

Built 2026-12-23: `roadmaps/group-c-returns.md`, design.md §18.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **RMA and returns receiving** | ✅ | P1 | Returns processing is in every baseline checklist, as well as in Manhattan, ERPNext, OpenBoxes and Shopify. Add an RMA (authorized items, reason, original order), a mobile returns receipt, and inspection with a disposition per unit: restock, quarantine, refurbish, return to vendor, dispose. Notify the ERP. |
| **Return to vendor** | ✅ | P2 | Pick and ship rejected or recalled stock back to a supplier, with a document. |
| **Recalls** | ✅ | P2 | Lot history exists. Add a recall by item and lot range that places a hold, lists where the stock is and where it shipped (customers), and tracks recovery. |

## D. Dock, yard and inbound planning

Planned: `roadmaps/group-d-dock-yard-inbound.md` (decisions made 2026-12-14). D1 to D4 are built (design.md §19.1–§19.4): Group D is complete.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Dock appointment scheduling** | ✅ | P1 | Done (design.md §19.1): dock directions, hours and closures, availability, booking by staff or by carriers in their own portal (invited carrier accounts), gate check-in matching with early/on time/late, exception 26 APPOINTMENT_NO_SHOW, on-time and dock-use reports. Before: Manhattan lists appointment scheduling with guard check-in; 3PL systems offer carrier/vendor time windows. Add appointment slots per dock and window (capacity rules), booking by staff or by carriers through a portal link, gate check-in matching the appointment, and on-time/late tracking (it can feed the existing dock rules). |
| **Yard management** | ✅ | P2 | Done (D3, design.md §19.3). Track where trailers sit in the yard (spots), yard moves (spot → door) as tasks, dwell time, and empty/loaded state. The gate check-in already records the trailer. |
| **Inbound receipt with discrepancies** | 🟡 | P2 | Receiving checks pallets one by one. Add an overage/shortage/damage report against the ASN at load completion, with photos, sent back to the vendor/ERP. |
| **Receiving labels on arrival** | 🟡 | P3 | Print LPN labels for unlabeled pallets at receipt (label printing exists for loads). |

## E. Slotting and space

Planned: `roadmaps/group-e-slotting-space.md` (decisions made 2026-12-14; one PR). E1, E3 and E2 are built (design.md §20.1–§20.3): Group E is complete. The visual layout editor that earlier work deferred to "the layout tool" is planned as a group of its own.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **ABC velocity analysis** | ✅ | P2 | Done (design.md §20.1): pick lines, units, value and orders per SKU, classes with locks, counts by class, face min/max suggestions, the ABC report. Before: classify items by picks or units over N days. It drives slotting, cycle-count frequency (A items counted more often) and replenishment. |
| **Slotting optimization** | ✅ | P2 | Done (design.md §20.3): travel cost by map or pick sequence plus the golden zone, fit rules, runs of swaps and moves, applied as MOVE tasks with faces following the stock. Before: dynamic slotting is listed as a key travel-time saver (IFS, Manhattan). Suggest re-slotting: fast movers near docks and at waist height, with size and weight fit, as a list of recommended moves that create move tasks. |
| **Space utilization reporting** | ✅ | P3 | Done (design.md §20.2): positions, cube and weight by region, type and location, daily snapshots and trend, REGION_NEARLY_FULL, a volume layer on the map. Before: the floor map shows occupancy. Add cube utilization by region over time. |

## F. Labor and tasks

Planned: `roadmaps/group-f-labor-tasks.md` (decisions made 2026-12-14). Group F is done: F1, F2 and F3 (each its own PR). Gamification is not planned.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Unified task management** | ✅ | P1 | Done (design.md §21.1): every kind is a stored task in one queue (priority, lateness, kind order, nearness), the Operations → Tasks board, a handheld Count screen, exception 31 TASK_STALLED. Yard moves wait for Group D. Before: "Get next task" computed tasks on the fly. Persist tasks (pick, putaway, replenish, move, count, yard move) with priority, assignment, start/finish and status, so supervisors can see, reassign and reprioritize work, and the system can interleave tasks (a putaway on the way to a pick). |
| **Labor productivity** | ✅ | P2 | Done (design.md §21.2): engineered and historical standards, performance and utilization per worker, team, kind and day, the live view, indirect work, exception 32 WORKER_IDLE, My day on the handheld. Before: Manhattan, Infor and the checklists include labor management: units/tasks per hour per worker, compared with engineered or historical standards, plus a supervisor view of who is doing what. Built on timeclock + task times. |
| **Gamification and feedback** | ⛔ | P3 | Manhattan adds goals and leaderboards on the mobile app. **Not planned** (Group F, decision D4); workers keep their own progress on the handheld. |
| **Labor planning** | ✅ | P3 | Done (design.md §21.3): per shift, hours the known work needs at the standards against hours scheduled, the usual hours, people needed and the gap, with a what-if. Before: the load schedule existed. Forecast hours needed per shift from inbound appointments and order volume against scheduled workers. |

## G. 3PL (third-party logistics), if that is a target market

**Not planned** (decided 2026-12-14): 3PL is not a target market for now.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Inventory owner / client** | 🆕 | P2 | One warehouse holds stock for several clients. Add an owner on items, lots and orders; keep each owner's stock separate in allocation. This is different from tenancy, which separates whole databases. |
| **Client billing** | 🆕 | P2 | The most-covered 3PL feature: rate cards per client for storage (per pallet position, cube or square foot, per period), handling (receive, pick, pack, per line or per unit), accessorials and minimums, with charges captured automatically from activity and an invoice export. |
| **Client portal** | 🆕 | P3 | Clients see only their inventory, orders, receipts and invoices, and can submit orders and ASNs (RBAC + owner scoping). |

## H. Analytics and reporting

Built: `roadmaps/group-h-analytics-reporting.md` (2026-12-24; design.md §22).

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Standard warehouse KPIs** | ✅ | P2 | The dashboard shows counts. Add the standard measures: dock-to-stock time, order cycle time, on-time shipment, pick rate, order and inventory accuracy (from counts), and fill rate, with trends over time per warehouse. |
| **Report builder and exports** | ✅ | P3 | CSV exists for some reports. Add scheduled reports by email, and a read-only reporting database or view for BI tools. |

## I. Hardware and automation

Planned: `roadmaps/group-i-hardware-automation.md` (decisions made 2026-12-14; one PR for ZPL printing and scales; RFID and the automation interface planned but not scheduled).

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Label printers (ZPL)** | 🟡 | P2 | Labels print from the browser. Thermal printers (Zebra) need ZPL sent to a network printer; add printer setup per warehouse/station and ZPL templates. |
| **Scales and dimensioners** | 🆕 | P3 | Read weight at the pack station. |
| **RFID** | 🆕 | P3 | Read RFID tags at doors or with handhelds as an alternative to barcodes (myWMS lists barcode and RFID). |
| **Automation / robotics (WES)** | 🆕 | P3 | Manhattan builds in a warehouse execution system for conveyors, sorters and AMRs. Only relevant for automated sites; an integration interface (task hand-off to a robot controller) would come first. |

## J. Platform carry-overs (from known-issues)

Planned: `roadmaps/group-j-platform.md` (decisions made 2026-12-14; one PR).

These come from the open items left by Phases 2–3 rather than from other systems:
- Postgres port (KI-60; plan in design.md §15.10). 🟡 Groundwork only (J7, design.md §24.7).
- Webhook retries with backoff (KI-56). ✅ (A6, design.md §17.5); retention remains, in Group J's J1.
- ID token signature check through JWKS (KI-53). ✅ (Group J, design.md §24).
- Real mobile push through FCM/APNs (KI-45). ✅ (Group J, design.md §24).
- History and delivery retention (KI-48, KI-56). ✅ (Group J, design.md §24).
- A tenant admin API (KI-54). ✅ (Group J, design.md §24).
- Immediate role revocation (KI-55). ✅ (Group J, design.md §24).
- Moving the remaining pages to generated types and React Query (KI-59). ✅ (Group J, design.md §24).

## K. End-to-end testing

Done (#57): `roadmaps/group-k-e2e-testing.md` (decisions made 2026-12-23; K1 + K2 in one PR, then one PR per step). Browser tests of the real Docker image against a fresh seeded database, through whole warehouse journeys, modelled on Neutrino's Playwright suite.

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **E2E harness, smoke suite and CI** | ✅ | P1 | K1, K2: Playwright in `e2e/`, one isolated stack per run with its logs, traces and database kept, a test password for the demo users, an on-demand rules run, and a required CI job. The API and component tests don't catch wiring between screens, the production bundle, cookies and CORS, or startup on an empty database. |
| **Journey, module, role and tenant specs** | ✅ | P2 | K3–K5: inbound, outbound, inventory, returns, slotting and labor journeys; per-page specs; roles, tenant isolation, error states and an accessibility smoke. Cross-module flows are only checked by hand today. |
| **Handheld E2E** | ✅ | P3 | K6: Flutter `integration_test` against the same stack, for the floor work done on the handheld. |

## M. Storybook and common UI components

Built (not yet merged): `roadmaps/group-m-ui-components.md` (decisions made 2026-12-23; what differs from the plan is in its section 8). Storybook for the web client and a shared component set in `client/frontend/src/ui/`, modelled on Neutrino's `@neutrino/ui`. The rules the components carry are in [ui-ux-standards.md](ui-ux-standards.md).

| Feature | Status | Pri | What other systems do / what to build |
|---|---|---|---|
| **Storybook and foundations** | ✅ | P1 | M1, M2: Storybook with theme, mode and density toolbars and the a11y addon, stories run as tests; status and chart tokens; no hex colours outside the theme. |
| **Common components** | ✅ | P1 | M3–M5: dialogs and feedback, `DataTable` and display components, inputs (scan, pickers, dates in the warehouse zone). Today 89 tables, 46 dialogs and 43 status chips are built by hand, page by page. |
| **Page migration and guard rails** | ✅ | P2 | M6, M7: every page on `ui/`, old components deleted, guard tests in place of ESLint rules (KI-122), design.md §9 rewritten. |

## Suggested grouping into phases

If this list is accepted, it could become `features-suggested.md` Phases 4–6:

- **Phase 4: Outbound and inventory control (all P1).**
  - Customer orders.
  - Wave/batch picking.
  - Mobile pick and confirm.
  - Packing station.
  - Moves and transfers.
  - Replenishment.
  - Adjustments with reasons. ✅ (B3, design.md §16.3)
  - Holds/QC. ✅ (B4, design.md §16.4)
  - Units of measure.
  - RMA and returns.
  - Dock appointments.
  - Unified task management.
- **Phase 5: Efficiency and visibility (P2).**
  - Parcel rate shopping and labels.
  - Cross-docking.
  - Serials and LPNs.
  - Recalls.
  - Yard management.
  - ABC analysis and slotting.
  - Labor productivity.
  - Warehouse KPIs.
  - ZPL printing.
  - The platform carry-overs.
- **Phase 6: Markets and automation (P3).**
  - 3PL owners, billing and portal. (Not planned.)
  - Kitting.
  - Lot costing.
  - ~~Labor planning~~ (done). (Gamification is not planned.)
  - Scales, RFID and the automation interface.

## Sources

- Zoho Inventory Academy — [Essential WMS features](https://www.zoho.com/inventory/academy/warehouse-management/essential-wms-features.html)
- Umbrex — [WMS capabilities and modules](https://umbrex.com/resources/warehouse-management-system-playbook/wms-capabilities-and-modules/)
- SelectHub — [WMS features and requirements](https://www.selecthub.com/research/warehouse-management-software-features-requirements/)
- IFS — [What is a WMS](https://www.ifs.com/nl/glossary/what-is-a-warehouse-management-system)
- NetSuite — [Warehouse order picking](https://www.netsuite.com/portal/resource/articles/ecommerce/warehouse-order-picking-tips.shtml)
- Logistics Management — [WMS: are you overlooking these 5 functionalities](https://www.logisticsmgmt.com/article/wms_are_you_overlooking_these_5_functionalities/Capgemini)
- Miami University Nexus — [Top WMS features](https://sites.miamioh.edu/nexus/?p=26)
- Manhattan Associates — [Manhattan Active Warehouse Management](https://www.manh.com/en-in/products/manhattan-active-warehouse-management), [brochure](https://vbqtin.files.cmp.optimizely.com/download/assets/MAWM_Brochure.pdf/c9e992b0979911ef9b922a2f1b2681d8)
- Odoo — [Inventory features](https://www.odoo.com/app/inventory-features), [Putaway rules (18.0)](https://www.odoo.com/documentation/18.0/applications/inventory_and_mrp/inventory/shipping_receiving/daily_operations/putaway.html)
- ERPNext — [Inventory](https://frappe.io/erpnext/domains/inventory); OpenBoxes — [Benefits](https://docs.openboxes.com/en/latest/about/benefits/); [Open-source WMS roundup](https://theretailexec.com/tools/best-open-source-warehouse-management-system/)
- Oracle WMS Cloud — [documentation](https://docs.oracle.com/en/cloud/saas/warehouse-management/24a/owmol/toc.htm); Infor WMS — [documentation](https://docs.infor.com/wms/2025.x/en-us/wmsolh/default.html); IBM — [WMS Concepts Guide](https://public.dhe.ibm.com/software/commerce/doc/ssfs/91/WMS_Concepts_Guide.pdf)
- Acumatica — [Warehouse Management data sheet](https://www.acumatica.com/media/2021/10/Warehouse_Management-DS-DST.pdf); ShipStation — [WMS features](https://www.shipstation.com/blog/shipstation-warehouse-management-features.md); Freightpop — [WMS](https://www.freightpop.com/warehouse-management-system); Shopify — [What is a WMS](https://shopify.com/ph/enterprise/warehouse-management-system)
- 3PL: Extensiv — [Billing per client](https://www.extensiv.com/blog/billing-per-client-in-3pl-wms-complete-guide); Datex — [3PL billing](https://datexcorp.com/billing/); Deposco — [3PL WMS](https://deposco.com/blog/3pl-wms/); Zenventory — [3PL buyer's guide](https://www.zenventory.com/blog/3pl-wms-buyers-guide-6-features-that-actually-matter); SphereWMS — [3PL billing](https://spherewms.com/features/3pl-billing)
