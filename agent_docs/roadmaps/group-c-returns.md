# Roadmap: Group C — Returns (reverse logistics)

This roadmap covers the three Group C features of [features-proposed.md](../features-proposed.md#c-returns-reverse-logistics):
- RMA and returns receiving (P1)
- Return to vendor (P2)
- Recalls (P2)

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It follows the [Group A](group-a-outbound.md) and [Group B](group-b-inventory-control.md) roadmaps, which are both complete. Group C is built almost entirely from their parts: the ledger, holds and QC, adjustments, serials, transfers, freight documents and lot costing.

**Status (2026-12-23): Group C done**: C1–C4 built in one PR (design.md §18; known issues KI-124 to KI-128). See [As built](#as-built) for where it differs. **Decisions (2026-12-14):** every decision in section 6 is made:
- **D1:** returns are received directly against the RMA, or on a receiving load linked to it for bulk returns.
- **D2:** an RMA is required. A return without one can still arrive at the dock, but it raises an exception, and the operator either refuses it or makes the RMA there and then.
- **D3:** graded returns are re-SKU'd to a separate graded item.
- **D4:** recalls by date use a new SKU_DATE_RANGE hold scope.
- **D5:** the ERP issues credits.
- **D6:** all of Group C ships in one PR.

## 1. Where we start

What exists today (design.md §16, §17):

- **Stock only flows outward from a customer's point of view.**
  - An order ships on a load. When the shipping load is COMPLETED, its lots leave inventory with SHIP ledger rows, and the order is SHIPPED or PARTIALLY_SHIPPED (§17.5).
  - There is no way back in except receiving a new lot on a RECEIVING load, or a FOUND adjustment. Neither links to the order, the customer or the original lot.
- **We know what shipped, to whom.**
  - Picks link a lot to an order line and a load.
  - The shipment notice (`GET /loads/{id}/shipment-notice`) lists each order's lines with the lots shipped and the cartons.
  - Serials (§16.8) record the order and load once PICKED, and become SHIPPED. Their statuses RETURNED and SCRAPPED are reserved but unused.
- **Holds already do most of a recall's work** (§16.4).
  - The `SKU_LOT_CODE` hold covers every lot of an item with a lot code, in one warehouse or all (`warehouse_id` 0).
  - Holds are computed through `lot_holds_v`, so a lot that arrives later with that code is held at once.
  - Held stock can't be allocated, picked, cross-docked, shipped, or moved anywhere but a QUARANTINE location. Pending picks on newly held stock raise exception 19.
- **Inspection exists for receipts.**
  - QC rules give a checklist and a sample; an inspection passes or fails a lot.
  - A failure can reject through a QUALITY_REJECT adjustment (§16.3), which may need approval.
- **Stock can leave for somewhere other than a customer.**
  - Transfers (§16.5) ship on a SHIPPING load with no order and write TRANSFER_OUT rows.
  - Freight documents (§17.7) print a BOL and packing list for any shipping load.
- **Cost follows the lot** (§16.10).
  - Under FIFO a lot carries its own `unit_cost`. Under AVERAGE a receipt updates the running average.
  - Cost of goods shipped reads SHIP rows.
- **Companies** carry `is_customer`, `is_vendor` and `is_carrier`. Items have a preferred vendor (`items.prefered_vendor_id`).

## 2. Design principles

1. **A return is a receipt with a past.** A returned unit comes back as a new lot, but it keeps its history: the SKU, lot code, best-by date and cost of the lot it shipped from, and the order and customer it came back from. So a recall hold on lot code X also covers returned units of lot X, and costing stays specific identification.
2. **Nothing returned is available until someone decides.** Every return receipt is placed on a hold (reason RETURN_PENDING) in the same transaction. Only a disposition releases it, keeps it held, or removes it. This reuses the hold machinery instead of a new "returned" lot status.
3. **Dispositions go through existing paths:**
   - RESTOCK releases the hold.
   - QUARANTINE keeps the stock held under a new reason.
   - DISPOSE posts an adjustment, which may need approval like any other.
   - RETURN_TO_VENDOR keeps the stock held and queues it for C3.
   - REFURBISH holds the stock and makes a move task to a refurbish location.
4. **Held stock may leave only on a vendor return.** RTV is the one path where held stock is picked and shipped. The exception is narrow: a load tied to a vendor return, and only the lots named on it.
5. **The WMS records what came back, and the ERP issues credits.** Credits and refunds stay in the ERP. The WMS sends what was received and its disposition through webhooks with a versioned payload, as the shipment notice does.
6. **New ledger types keep reports honest.**
   - Customer returns write RETURN rows (positive).
   - Vendor returns write RTV rows (negative), not SHIP rows, so cost of goods shipped doesn't count them.
7. **Each step is one PR:** migration, API, web, mobile, tests and docs together. New code uses the generated types, React Query and the `src/sql.rs` helpers.

## 3. Dependency order

```
C1 RMA & returns receiving ──► C2 Inspection & disposition ─┬─► C3 Return to vendor
                                                            └─► C4 Recalls (recovery tracking)
Holds (B4) ─────────────────────────────────────────────────────► C4 Recalls (hold & trace)
```

| Step | Feature | Depends on | Size* |
|---|---|---|---|
| C1 | Return authorizations (RMA) and returns receiving | A1, A6, B4, B8, B10 | M |
| C2 | Returns inspection and disposition | C1, B3 | M |
| C3 | Return to vendor | C2, B2's transfer pattern, A7 | M |
| C4 | Recalls: hold, trace, recover | B4; C1 and C2 for recovery; C3 for sending recalled stock back | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** C1 → C2 → C3 → C4, delivered as **one PR** (D6). Within it, build and test each step before starting the next, so each one lands on a working base. C1 needs C2 to be useful: without dispositions, returned stock stays on hold with no way out but a manual release.

**Exception codes:** Group C uses **22–25**. **Migrations:** `0026`–`0029`. **Known issues:** new deferred items from **KI-88**. **Design:** design.md **§18** "Returns (Group C)", one subsection per step.

## 4. Milestones

### C1. Return authorizations (RMA) and returns receiving

**Goal:** know what a customer is sending back, take it in against that, and link every returned unit to the order it shipped on.

- **Schema** (migration `0026_returns.sql`):
  - `rmas`:
    - `id`, `warehouse_id`, `rma_number` (unique per warehouse), `customer_id` (a company with `is_customer`), `order_id` (optional), `rma_type` (CUSTOMER or RECALL; C4 sets RECALL and `recall_id`), `unauthorized` (made at the dock for a return that arrived without one).
    - `status`: OPEN → PARTIALLY_RECEIVED → RECEIVED → CLOSED, or CANCELLED / EXPIRED.
    - `expires_at` (from `rma_valid_days`, default 30), `customer_reference`, `note`, `created_by`, `created_at`.
  - `rma_lines`:
    - `rma_id`, `line_number`, `sku`, `qty_authorized` (base units; entered with `uom` or `gtin` as elsewhere), `order_line_id` (optional), `return_reason`, `expected_lot_code` (optional), `serials` (optional, for tracked items).
    - Seeded return reasons: DAMAGED_IN_TRANSIT, DEFECTIVE, WRONG_ITEM, NOT_NEEDED, EXPIRED, RECALL, OTHER. They are edited like adjustment reasons (an upsert, and the ones in use can't be retired).
  - `rma_receipts`: one row per unit group received: `rma_line_id`, `lot_id` (the new lot), `qty`, `condition` as the receiver saw it (SEALED, OPENED, DAMAGED), `received_by`, `received_at`, an optional photo.
  - Ledger: new type **RETURN**, ref type RMA. Hold reason **RETURN_PENDING**. A new location `space_type` **RETURNS** (a returns staging area; held returns may go there as well as to QUARANTINE).
  - `loads.rma_id`, like `loads.transfer_id`, for bulk returns that arrive on a truck.
  - `return_arrivals`: a return that came without an RMA: `warehouse_id`, `customer_id` (optional), `order_number`, `tracking_number`, `note`, `photo`, `decision` (REFUSED or RMA_CREATED), `rma_id`, `recorded_by`, `recorded_at`.
- **Authorizing:**
  - `POST /rmas` (MANAGE_RETURNS).
  - When a line names an order line, its quantity can't exceed what shipped less what other open RMAs already authorize (400 with the figure). The SKU must match.
  - With no order, any SKU of the warehouse is allowed: returns from other channels, or orders older than the data.
  - `PUT /rmas/{id}/status`: CANCELLED (nothing received) or CLOSED (stops further receipts). EXPIRED is set by the rule in section 5.
- **Receiving** (`POST /rmas/{id}/receipts`, floor work), with lines `[{rmaLineId, qty, uom?, condition, lotCode?, serials?, toStorageScanCode?}]`:
  - **Over-receipt:** each line can't take more than it authorized, unless `returns_allow_over_receipt` is set; the extra is then recorded and flagged.
  - **New lot:** each receipt makes a new lot of the SKU on a new pallet `RMA-{id}-{n}`, status RECEIVED, or STORED when a destination is scanned.
  - **Where the lot's history comes from:** the lot the units shipped from.
    - It is found through the order line's picks. When several lots shipped, the receiver chooses one, or a scanned lot code picks it.
    - The new lot copies its `scan_code`, best-by date and `unit_cost`.
    - With no original lot, the lot code is `RMA{id}` and the cost is the item's.
  - **In the same transaction:** a RETURN ledger row (quantity in, cost as above) and a RETURN_PENDING hold on the lot.
  - **Serials (FULL or OUTBOUND items):**
    - One serial per unit, which must be SHIPPED. It becomes **RETURNED**, with a RETURNED serial event.
    - A serial that shipped to another customer is a 400 unless the user has MANAGE_RETURNS (then it is noted).
    - An unknown serial is registered as RETURNED with a note.
  - **Average costing:** under AVERAGE, a return updates the average like a receipt, at the cost it shipped at.
  - **RMA status:** it follows the lines, PARTIALLY_RECEIVED then RECEIVED.
- **Bulk returns on a load (D1):** a planner can attach an RMA to a RECEIVING load (`PUT /rmas/{id}/load {loadId}`, MANAGE_RETURNS), for a retailer's truck of returns. It then uses the dock, the gate check-in and the load lifecycle as usual. Its pallets are received with the same receipt call, and the load completes when the RMA is RECEIVED or CLOSED. Parcels and walk-ins don't need a load.
- **Returns that arrive without an RMA (D2):** an RMA is always required, but the dock doesn't turn the parcel away unseen.
  - The receiver records the arrival with `POST /returns/unauthorized {customerId?, orderNumber?, trackingNumber?, note, photo?, decision}` (floor work). It raises **exception 22, `UNAUTHORIZED_RETURN`** (entity RMA or ARRIVAL, level 1), so a supervisor sees every one.
  - **`decision: REFUSE`:** nothing is received. The arrival is kept (`return_arrivals`, status REFUSED) with the note and photo, for the carrier to take back and for the customer service record.
  - **`decision: CREATE_RMA`** with lines: an RMA flagged `unauthorized` is made on the spot, against the order when one is found, and received at once through the normal receipt path. The receiver can do this; the exception records who did.
  - Exception 22's one action, 220 "Reviewed", resolves it (MANAGE_RETURNS). A supervisor who disagrees with an RMA made at the dock cancels it while nothing is received, or dispositions its stock in C2.
- **API:**
  - `GET /rmas?warehouseId&status&customerId&orderId&page` and `GET /rmas/{id}`, which returns the lines with authorized, received and (after C2) dispositioned quantities, and the receipts.
  - `GET /rmas/lookup?code=` finds an RMA by number, order number or customer PO. The handheld uses it.
  - `GET /orders/{id}/returnable` gives what shipped less what is already authorized, by line and lot.
- **Permission:** a new **MANAGE_RETURNS**, for admin and supervisor. Receiving is floor work.
- **Events:** `return.authorized` and `return.received`. The second carries the RMA, the lines and the receipts with lot, quantity, condition and serials, at `schemaVersion: 1`, for ERP credit workflows.
- **Web:**
  - Orders → Returns (`/returns`, in the Orders section of the nav): a list with status and filters, plus a Create RMA dialog. The dialog either starts from an order (it picks lines from what is returnable) or has free lines.
  - The order detail gets a Returns tab and a "Create return" button.
  - An Unauthorized arrivals tab lists returns that came without an RMA, refused or made into one, and links to exception 22.
  - The RMA detail has "Attach to receiving load" for bulk returns.
  - The RMA detail shows the lines, receipts, a printable RMA label (the RMA number as a barcode, for the customer to put on the box) and the history.
- **Mobile:** Receive return (`/returnReceive`): scan the RMA label (or search), choose the line, then quantity, condition and serials, optionally a lot code and a photo, then optionally scan the destination. It goes through `sendOrQueue` (offline replay).
  - A **No RMA** button records an unauthorized arrival: the customer or order if known, a note and a photo, then Refuse or Create RMA (choose the lines, then receive as above).
- **Tests:**
  - Authorizing against an order caps the quantity at shipped less authorized, and a second RMA sees the first.
  - Receiving makes a lot with the original lot's code, best-by and cost; it writes a RETURN row and places the RETURN_PENDING hold.
  - Over-receipt is refused, or flagged when allowed.
  - Serials go SHIPPED → RETURNED, and a serial from another customer is refused.
  - Under AVERAGE costing the average updates on a return.
  - The ledger balance check holds after ship → return.
  - The returned lot can't be allocated (it is held).
  - A return without an RMA raises exception 22 whether it is refused or an RMA is made at the dock; a refused one receives nothing.
  - An RMA attached to a receiving load is received through the load, and the load completes with the RMA.
  - Offline replay works, and the permission checks hold.
- **Done when:** a customer service user can authorize a return from an order, and a receiver can take it in on the handheld. The units are traceable to the original lot, held, and counted at the right cost.

### C2. Returns inspection and disposition

**Goal:** decide what happens to each returned unit, and tell the ERP.

- **Schema** (migration `0027_return_dispositions.sql`):
  - `return_dispositions`: `rma_receipt_id`, `lot_id`, `qty`, `disposition` (RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR, DISPOSE), `graded_sku` (when restocked as a graded item, D3), `checklist_result` (JSON, when a rule applies), `note`, `photo`, `decided_by`, `decided_at`, plus `adjustment_id` and `move_task_id` where one was made.
  - `qc_rules` gets a `context` column: RECEIPT (the default, today's rules) or RETURN. Return inspection reuses the rule editor, the checklist and the "most specific rule wins" lookup.
  - New hold reasons: **RTV_PENDING** and **REFURBISH**.
  - New space type **REFURBISH** (optional; a warehouse without one does refurbish work in place).
  - `items.graded_from_sku`: marks an item as the graded version of another; one original may have several grades.
  - Ledger type **RETURN_REGRADE**.
  - New adjustment reason **RETURN_SCRAP** (−, approval per the usual thresholds).
- **Dispositions** (`POST /returns/dispositions {lotId, lines:[{qty, disposition, grade?, note?}], checklist?}`, floor work):
  - The quantities on a lot may be split across dispositions. They must add up to no more than the lot's undecided quantity.
  - The part kept separate is split off as its own lot, with the move split rules from §16.5.
  - What each disposition does:

    | Disposition | What it does |
    |---|---|
    | RESTOCK | Releases the RETURN_PENDING hold. A pick face or reserve location is suggested with the putaway fit. Optionally a grade-down (D3): the stock is re-SKU'd to the item's graded SKU (an item with `graded_from_sku` set, e.g. `SKU-B`) through a pair of RETURN_REGRADE ledger rows, one out and one in, at the same cost. |
    | QUARANTINE | Swaps the hold to DAMAGE or INVESTIGATION. The stock stays until a holds user releases it (§16.4). |
    | REFURBISH | Swaps the hold to REFURBISH, and makes a MOVE task to the warehouse's REFURBISH location if it has one. `PUT /returns/refurbish/{lotId}/complete {outcome: RESTOCK \| DISPOSE \| RETURN_TO_VENDOR}` finishes it. |
    | RETURN_TO_VENDOR | Swaps the hold to RTV_PENDING and records the vendor: the item's preferred vendor, or one chosen. C3 picks it up from there. |
    | DISPOSE | Posts a RETURN_SCRAP adjustment for the quantity, which may wait for approval (§16.3). Serials become SCRAPPED when it posts. |

  - Serials follow their lot: RESTOCK makes them IN_STOCK, DISPOSE makes them SCRAPPED, and the others keep RETURNED.
  - When every received unit on an RMA has a disposition, the RMA is CLOSED. With `returns_auto_close` set to false, a user closes it instead.
- **Queue:** `GET /returns/pending?warehouseId` lists lots still on RETURN_PENDING, oldest first. Each entry has its RMA, condition, reason, the matching rule's checklist and whether it is overdue.
- **Exception 23, `RETURN_NOT_DISPOSITIONED`** (entity LOT): a RETURN_PENDING hold older than `return_disposition_overdue_hours` (default 48). Disposing of the lot closes it. Action 230 restocks the whole lot as-is (MANAGE_RETURNS).
- **Events:** `return.dispositioned`, with the RMA, lot, quantities by disposition, grade, and the value at the lot's cost. The ERP uses it to post credits and write-offs.
- **Reports:** a returns report by reason, disposition, customer, SKU and period, in units and value, with the return rate (returned ÷ shipped for the same SKU and period) and CSV. Cost of goods shipped gets a "returned" column from RETURN rows.
- **Web:**
  - A Disposition queue tab on `/returns`, and a disposition dialog: the checklist, quantity per disposition, grade and photo.
  - The return-context rules go in the existing QC rules editor.
  - The report goes on the Reports page.
- **Mobile:** Disposition (`/returnDisposition`): scan the pallet, answer the checklist, split the quantity across dispositions, take a photo, record. It then shows the putaway or move task suggestion.
- **Tests:**
  - Each disposition does what the table says, with the ledger, holds and serials checked.
  - A split across dispositions splits the lot.
  - DISPOSE over the threshold waits for approval and leaves stock unchanged until approved.
  - REFURBISH completes into each outcome.
  - A grade-down re-SKUs the stock with balanced ledger rows.
  - The overdue exception and action 230 work.
  - The RMA auto-closes.
  - The report totals and the return rate are correct.
- **Done when:** every returned unit leaves the RETURN_PENDING hold through a recorded decision, and the ERP receives enough to credit the customer.

### C3. Return to vendor

**Goal:** pick, document and ship rejected, refurbish-failed or recalled stock back to a supplier.

- **Schema** (migration `0028_vendor_returns.sql`):
  - `vendor_returns`:
    - `id`, `warehouse_id`, `rtv_number`, `vendor_id` (a company with `is_vendor`), `vendor_rma_number` (the vendor's authorization, often required), `carrier_id`, `ship_date`.
    - `status`: DRAFT → PICKING → SHIPPED → CLOSED, or CANCELLED. CLOSED means the vendor credit was confirmed.
    - `credit_amount` (optional, entered on close), `note`.
  - `vendor_return_lines`: `lot_id` (always a named lot: vendor returns are about specific stock), `qty`, `reason` (RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED, OTHER), `source_ref` (the RMA, QC inspection or recall).
  - `loads.vendor_return_id`, like `loads.transfer_id`.
  - Ledger type **RTV**, ref type VENDOR_RETURN.
- **Building one:**
  - `POST /vendor-returns` (MANAGE_RETURNS) with lots chosen from `GET /vendor-returns/candidates?warehouseId&vendorId`. The candidates are stock held under RTV_PENDING, QC_FAILED, DAMAGE or RECALL whose item's vendor matches (or any vendor), with quantity, location and cost.
  - A lot already on another open vendor return is refused (409).
  - Stock that isn't held may be added too (overstock returns), with a note.
- **Shipping**, reusing the transfer pattern (§16.5):
  - **PICKING** makes a SHIPPING load `RTV-{id}` and PICK tasks for exactly the named lots, with no FEFO and no substitution.
    - **The held-stock exception (principle 4):** allocation, pick confirmation and load completion allow held stock only when the load's `vendor_return_id` names that lot, for the quantity named.
    - Every other path still refuses held stock, and a test guards each one.
  - Picks confirm as usual, with the handheld's pick screen and serials when tracked.
  - **SHIPPED** completes the load:
    - Each lot leaves with RTV ledger rows (not SHIP) at its cost.
    - Its holds close with a RELEASE row whose note is "shipped to vendor".
    - Serials become a new status, **RETURNED_TO_VENDOR**.
    - Event `vendor_return.shipped`, with the lines, lots, serials, values and the vendor RMA number.
  - **CLOSED** (`{creditAmount?}`) records the credit; the WMS posts nothing for it.
  - **CANCELLED** releases the picks. The holds stay.
- **Documents:** a vendor return packing list and a BOL, from the freight documents (§17.7), with the vendor's RMA number on both.
- **Exception 24, `RTV_PENDING_STALE`** (entity LOT): stock on an RTV_PENDING hold for more than `rtv_pending_days` (default 14) and not on any vendor return. Action 240 disposes of it instead (a RETURN_SCRAP adjustment).
- **Reports:** vendor returns by vendor, reason and period, with value shipped and credit received. They show stock waiting for an RTV and its value.
- **Web:** Ship & Receive → Vendor returns (`/vendor-returns`): candidates, create, start picking, ship (print the documents), close with credit, cancel.
- **Mobile:** none new; the picks come through the existing pick screen.
- **Tests:**
  - Only named lots are picked; held stock ships on an RTV load and is still refused on an ordinary load, a transfer, a cross-dock and a move.
  - SHIPPED writes RTV rows, not SHIP rows, so cost of goods shipped is unchanged.
  - Holds close on ship; serials become RETURNED_TO_VENDOR.
  - Cancel leaves the holds in place.
  - A lot can't be on two open vendor returns.
  - The stale exception and action 240 work.
  - The documents carry the vendor RMA number.
- **Done when:** stock rejected at receipt or on return can be sent back to its vendor with a document, and the value sent and credited is reported.

### C4. Recalls

**Goal:** when a supplier or regulator recalls an item and lot range, stop it everywhere at once, find all of it (in stock, in transit, inside kits, and shipped to customers) and track how much is recovered.

- **Schema** (migration `0029_recalls.sql`):
  - `recalls`:
    - `id`, `recall_number`, `sku`, `warehouse_id` (0 for all), `source` (VENDOR, REGULATOR, INTERNAL), `severity` (CLASS_I, CLASS_II, CLASS_III, or WITHDRAWAL), `reason`.
    - `status`: DRAFT → ACTIVE → RECOVERING → CLOSED.
    - `opened_by`, `opened_at`, `closed_by`, `closed_at`, `note`.
  - `recall_scopes`, one or more per recall:
    - lot codes (a list), or
    - a best-by range, or
    - a receipt date range, or
    - serial numbers.
  - `recall_customers` (computed on activation, then tracked): `customer_id`, `order_id`, `qty_shipped`, `qty_recovered`, `notified_at`, `status` (TO_NOTIFY, NOTIFIED, RECOVERED, WRITTEN_OFF).
  - Hold scope **SKU_DATE_RANGE** (best-by or receipt date), for recalls that name dates, not lot codes. *Decision D4.*
- **Activating** (`PUT /recalls/{id}/status {status: ACTIVE}`, MANAGE_QUALITY):
  - One RECALL hold is placed per scope: SKU_LOT_CODE for lot codes, SKU_DATE_RANGE for dates, and LOT holds for the lots holding named serials.
  - These go through the normal hold path, so the HOLD ledger rows, exception 19 on pending picks and the hold events all happen.
  - Because holds are computed, a lot that arrives later (a transfer in transit, a return, an ASN) under a recalled code is held on receipt.
  - **Kits:** lots made by KIT_BUILD from a recalled component lot (found through the ledger rows of the work order) are held too, with the recall named in the note.
  - **Recall RMAs:** when `recall_auto_rma` is set, an RMA of type RECALL is opened per affected customer and order line, for the shipped quantity.
  - Event `recall.activated`.
- **Trace** (`GET /recalls/{id}/trace`), with a CSV export:
  - On hand: by warehouse, location, pallet and lot, quantity and value.
  - In transit: transfers, and loads not yet received.
  - Inside kits: kit lots on hand, and kit lots shipped.
  - Shipped: by customer, order, load, ship date, lot, quantity and serials, from picks and the shipment notices.
  - Already handled: returned (RMAs), sent to the vendor (C3) and disposed.
- **Recovery:**
  - Units come back as RECALL RMAs (C1). Their dispositions (C2) default to QUARANTINE, RETURN_TO_VENDOR or DISPOSE, as the recall says, never RESTOCK.
  - `recall_customers` updates from the receipts. A user records notifications (`PUT /recalls/{id}/customers/{cid} {notified, writtenOff?}`).
  - The recall shows its progress: units affected, on hand held, recovered, sent back or destroyed, and still out with customers.
  - The recall is RECOVERING once activation has finished.
- **Closing:**
  - A recall can close when nothing is left on hand, or once each remaining lot has been dispositioned (sent to the vendor or disposed).
  - Every customer line must be RECOVERED or WRITTEN_OFF; closing anyway needs MANAGE_QUALITY and a note.
  - Closing never releases the holds automatically: stock that was cleared is released by hand, with a note.
- **Exception 25, `RECALL_STOCK_MOVED`** (entity LOT, level 0): a recalled lot was moved anywhere other than a QUARANTINE location, or picked onto an RTV that isn't for this recall. This should never happen and acts as a guard.
- **Notifications:** activation notifies every subscriber of the affected warehouses at level 0 (error), whatever their subscriptions.
- **API:**
  - `POST /recalls` and `PUT /recalls/{id}` (DRAFT only), `PUT /recalls/{id}/status`.
  - `GET /recalls?status&sku`, `GET /recalls/{id}`, `GET /recalls/{id}/trace?format=csv`.
  - `GET /recalls/preview` (a draft's trace, before activating).
- **Web:** Inventory → Recalls (`/recalls`):
  - a list with progress bars;
  - a draft editor with a live preview of what it would hold;
  - activate;
  - the trace in tabs (on hand, in transit, kits, customers);
  - a customer checklist and close.
  - A recall banner shows on the item and lot views and on the dashboard while a recall is ACTIVE.
- **Mobile:** recalled lots show "RECALL: take to quarantine" on any scan (pallet, lot, location), the same as the QC hold message. No new screen.
- **Tests:**
  - Each scope type holds the right lots, across warehouses.
  - A lot that arrives later under a recalled code is held.
  - Kits built from a recalled lot are held.
  - Pending picks raise exception 19.
  - The trace finds stock on hand, in transit, in kits and shipped, and its quantities match the ledger.
  - Recall RMAs are made per customer, and their dispositions can't be RESTOCK.
  - Recovery counts update from receipts.
  - The rules for closing hold, and holds stay after closing.
  - The guard exception works.
  - The CSV export is correct.
- **Done when:** activating a recall holds all matching stock in under a second on the demo data. The trace accounts for every unit the ledger says was received under the recalled lots, and recovery can be followed to closure.

## 5. Cross-cutting work

Each step includes its share of these:
- **Permissions:**
  - New **MANAGE_RETURNS** (C1), for admin and supervisor. Add it to `Permission::ALL`, `rbac.rs` and the role descriptions.
  - Recalls use MANAGE_QUALITY.
  - Returns receiving, disposition and RTV picking are floor work.
  - Return and RTV value reports need VIEW_FINANCIALS.
- **Settings** (global, overridable per warehouse):
  - `rma_valid_days` (30), `returns_allow_over_receipt` (false), `returns_auto_close` (true).
  - `return_disposition_overdue_hours` (48), `rtv_pending_days` (14), `recall_auto_rma` (false).
- **RMA expiry:** a rules-engine pass sets OPEN RMAs past `expires_at` with nothing received to EXPIRED. No exception is raised; it is housekeeping.
- **Exception codes:**
  - 22 `UNAUTHORIZED_RETURN` (action 220).
  - 23 `RETURN_NOT_DISPOSITIONED` (action 230).
  - 24 `RTV_PENDING_STALE` (action 240).
  - 25 `RECALL_STOCK_MOVED`.
  - Add each to `ExceptionCode`, the codes endpoint and §14.1's table.
- **Ledger:** types RETURN, RETURN_REGRADE and RTV; ref types RMA, VENDOR_RETURN and RECALL. Update `txn_type::ALL`, the transactions endpoint's description and the balance check (RETURN adds to a lot; RTV takes from it).
- **Serials:** RETURNED and SCRAPPED come into use (C1, C2). RETURNED_TO_VENDOR is new (C3). Each gets a serial event.
- **Routes and docs:**
  - New routes go in `swagger.rs` and the expected route list in `src/tests/cleanup.rs`.
  - Run `cargo run -- --generate-clients` after each DTO change.
  - Per step:
    - design.md §18.x;
    - `feature-index.md` (endpoints, pages, screens, tables);
    - `architecture.md`, a paragraph on returns;
    - `known-issues.md` (anything deferred, from KI-88);
    - `features-proposed.md` (mark the row done);
    - `ERD.md`.
- **Navigation:** Returns goes in the Orders section, Vendor returns in Ship & Receive, Recalls in Inventory (`SECTIONS` in `NavBar.tsx`).
- **Demo data:** a new seed `9007_demo_returns.sql`:
  - a returns location and a refurbish location;
  - return-context QC rules;
  - an RMA against a shipped demo order, part received;
  - a vendor return draft;
  - a draft recall on a demo lot code.

  Never edit an applied seed.
- **Webhooks:** `return.authorized`, `return.received`, `return.dispositioned`, `vendor_return.shipped`, `recall.activated` and `recall.closed`, all with `schemaVersion: 1`.
- **Dashboard:** returns awaiting disposition (count and value), stock waiting for an RTV, active recalls with units still at customers.
- **Concurrency:** dispositions and RTV lines take quantities from a lot. Use the conditional-update rule (`… WHERE` the quantity is still undecided, checking the rows affected), so two inspectors can't decide the same units.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | How returns arrive | **Both.** Received directly against the RMA by default (most returns are parcels, and a load per parcel is heavy). A bulk return can be attached to a RECEIVING load, which uses the dock, gate and load lifecycle. |
| D2 | Returns that arrive without an RMA | **An RMA is required.** A return without one is still recorded at the dock and raises exception 22. The operator either refuses it (nothing is received) or makes the RMA there and then and receives it. No setting turns this off. |
| D3 | Graded returns (open box, B-grade) | **Re-SKU to a separate graded item** (`items.graded_from_sku`) on RESTOCK, with RETURN_REGRADE ledger rows. Lots get no grade attribute, so allocation and reports are unchanged. |
| D4 | Recalls by date range | **A new SKU_DATE_RANGE hold scope**, so stock in the range that arrives later is held too. |
| D5 | Customer credits | **The ERP issues them** from `return.received` and `return.dispositioned`. Return shipping labels through the parcel integration (A9) are later work, recorded as a known issue. |
| D6 | Delivery | **One PR** for all of Group C, built and tested step by step in the order C1 → C2 → C3 → C4. |

## 7. Risks

- **The held-stock exception for vendor returns (C3).** This is the one place held stock may be picked and shipped. A wrong condition would let held stock ship on ordinary loads. Keep it to one function that checks the load's `vendor_return_id` and the named lot, and add a test per outbound path proving held stock is still refused elsewhere.
- **Tracing back to the original lot.** Old orders, orders shipped before the ledger (B1), and orders without a linked pick won't have an original lot. The fallback (`RMA{id}` lot code, item cost) keeps the return working, but a recall by lot code won't cover those units. Show it on the RMA ("origin unknown"), and count it in the recall trace as a gap.
- **Recall performance.** Activation walks lots, kits and shipments across warehouses. Index `lots(sku, scan_code)`, `inventory_transactions(ref_type, ref_id)` (already there) and picks by lot. Time activation on a large generated data set before release.
- **Ledger balance.** RETURN and RTV are new ways in and out. Add both to the balance check and to every report that sums the ledger by type (valuation, cost of goods shipped, adjustments), and test a full ship → return → RTV loop.
- **Mobile scope.** C1 and C2 add two handheld screens, and C4 adds a scan message. Each needs MockClient widget tests and offline replay tests; test on a device before release.

## As built

Built 2026-12-23 in the order C1 → C4, in one PR (D6). design.md §18 describes it; this section lists where it differs from the plan above.

- **Numbers:** migrations `0037_returns.sql`, `0038_return_dispositions.sql`, `0039_vendor_returns.sql`, `0040_recalls.sql`; demo data `9012_demo_returns.sql`. Exceptions 22–25 as planned, but the recall notification is **33 RECALL_ACTIVATED** (26–32 were taken by Groups D, E and F). Permission **MANAGE_RETURNS** (supervisor). Actions 220, 230, 240, and 281 (Group D's waiting vendor return, KI-104).
- **Holds** are rebuilt once, in 0037, with every Group C reason (RETURN_PENDING, REFURBISH, RTV_PENDING) and the SKU_DATE_RANGE scope, so later migrations don't copy the table again.
- **Splits keep holds:** `moves::split_lot` copies a lot's LOT holds to the new lot. Without that, splitting a returned lot across dispositions (or any partial move) escaped the hold.
- **Recall preview** is a POST (`/recalls/preview`) that runs the activation's matching in a rolled-back transaction, so the preview and the activation can't disagree.
- **Recall notification** is exception 33 at Error level, one per warehouse reached, so every subscriber hears whatever level they chose; it resolves when the recall closes. Exception 25 is written inside the move's transaction and doesn't notify (KI-125).
- **RTV holds** are released when the vendor return ships, not at picking; held stock may be picked only for its own RTV load, and an RTV load can't be allocated or completed directly.
- **Returns areas:** putaway never suggests RETURNS or REFURBISH spaces; receiving a return into one skips the fit and temperature checks (KI-126).
- **Not built:** a dashboard tile (KI-128) and a ZPL RMA label (KI-127). The RMA label prints from the web.
- **Tests:** `src/tests/returns.rs` (7 flows), the damaged-receipt test now covers 281; web `returns.test.tsx`; handheld `returns_test.dart` (widgets and offline replay); e2e `journeys/returns.spec.ts`.
