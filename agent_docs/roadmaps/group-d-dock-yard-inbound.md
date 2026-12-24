# Roadmap: Group D — Dock, yard and inbound planning

This roadmap covers the four Group D features of [features-proposed.md](../features-proposed.md#d-dock-yard-and-inbound-planning):
- Dock appointment scheduling (P1)
- Yard management (P2)
- Inbound receipt with discrepancies (P2)
- Receiving labels on arrival (P3)

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It follows the [Group A](group-a-outbound.md), [Group B](group-b-inventory-control.md) and [Group C](group-c-returns.md) roadmaps.

**Status (2026-12-18):** D1 built (design.md §19.1); D2 built (2026-12-18, design.md §19.2; 281 vendor return added with Group C, 2026-12-23); D3 built (2026-12-18, design.md §19.3; KI-107, KI-108); D4 built (2026-12-20, design.md §19.4; KI-109). Group D is complete. **Decisions (2026-12-14):** Every decision in section 6 is made:
- **D1:** carriers book through their own **carrier accounts**, scoped to their company's loads.
- **D2:** an appointment decides its loads' dock and time; loads without one keep the automatic assignment.
- **D3:** trailers get their own table, linked to gate visits (taken as recommended).
- **D4:** damaged stock is received onto a DAMAGE hold **and raises an exception**.
- **D5:** discrepancy reports go to the ERP by webhook **and are emailed to the vendor**, with a printable and CSV copy.
- **D6:** all of Group D ships in **one PR**.

## 1. Where we start

What exists today (design.md §7, §13.1, §13.2, §13.4, §15.6, §15.7, §16.7):

- **Docks are assigned automatically, not booked.**
  - When a load is saved, `compute_dock_for_load` picks the first active dock with no overlapping load.
  - A load holds its dock from `expected_delivery` for its dock time: pallets × `pallet_unload_time_min` (or the load time), capped at the `max_load_*_time_min` setting.
  - When no dock is free, the load is saved without one and raises exception 3, NO_DOCK_AVAILABLE.
  - Docks have a name and a map position. They have no direction (inbound or outbound), no opening hours and no slots.
- **Lateness is per load.** Exception 2, LOAD_OVERDUE, fires when a load passes its expected time. Exception 9, DOCK_IDLE, fires when a load waits AT_DOCK too long. Exception 8, DOCK_OVER_CAPACITY, fires when two loads are at one dock.
- **The gate knows the truck, not the yard** (§15.7).
  - A gate visit (`container_details`) records the plate, driver, trailer, seal and carrier, and links to loads by id or by reference number. It answers with each load's dock.
  - Visits are CHECKED_IN or CHECKED_OUT. There are no yard spots, no trailer state, no record of a trailer left behind when the driver goes, and no yard moves.
- **Receiving takes whole pallets as expected.**
  - `PUT /loads/{id}/receive/{palletId}` sets every INCOMING lot on the pallet to RECEIVED at its expected quantity, with RECEIVE ledger rows.
  - The receiver can't enter a different count or mark damage. A pallet that isn't on the load can't be received.
  - The only correction afterwards is an adjustment (§16.3), which doesn't link back to the ASN or the vendor.
  - ASN import (`POST /loads/asn`) makes a receiving load with SSCC pallet codes and lot codes.
- **Labels print from the browser.** Pallet labels (Code 128) for a load, location labels and worker badges. LPNs are SSCC-18 (§16.7), but there is no LPN label and no way to label an unlabelled pallet at receipt (KI-83).
- **Work tasks** (`work_tasks`) carry picks, moves and replenishment, with priorities and a claim queue on the handheld.

## 2. Design principles

1. **Carriers are users scoped to their company.** A carrier user belongs to one carrier company and sees only that company's loads and appointments, through a separate set of carrier endpoints. The same company-scoped user is the base for Group G's client portal.
2. **An appointment is a time slot at a dock for one or more loads.** Loads stay the unit of work. An appointment reserves a dock and a window for them, and when a load has an appointment, the appointment decides its dock and expected time. Loads without one keep the automatic assignment, which now treats booked appointments as taken time.
3. **The gate matches the truck to its appointment.** Check-in finds the appointment by reference, carrier or plate, records arrival against the window (early, on time or late), and sends the truck to its door or to a yard spot.
4. **A trailer is tracked apart from the driver's visit.** A drop trailer stays in the yard after the driver leaves, so trailers get their own record, linked to the visits that brought and took them.
5. **Receive what is there, and say how it differs.** The receiver records the counted quantity, damage, and anything that wasn't expected. The difference from the ASN is kept, not just corrected, so it can be reported to the vendor.
6. **Damaged stock goes through holds, and someone is told.** Damaged units received go on a DAMAGE hold (§16.4) and raise an exception, so a supervisor decides whether to release, return to the vendor (Group C, C3) or scrap them.
7. **Yard moves are work tasks.** A move of a trailer from a spot to a door is a `work_tasks` row, claimed on the handheld like any other task.
8. **One PR for the group** (D6), built and tested step by step in the order D1 → D2 → D3 → D4.

## 3. Dependency order

```
D1 Dock appointments ──► D3 Yard management
D2 Receipt discrepancies (independent; uses B4 holds, C3 for vendor returns)
D4 Receiving labels (B7 LPNs; ZPL printing from Group I if built first)
```

| Step | Feature | Depends on | Size* |
|---|---|---|---|
| D1 | Dock appointment scheduling, with carrier accounts | §7 dock assignment, §15.7 gate | L |
| D2 | Inbound receipt with discrepancies | B4 holds; C3 for returning damage to the vendor (optional) | M |
| D3 | Yard management | D1, §15.7 gate, `work_tasks` | M |
| D4 | Receiving labels on arrival | B7 LPNs; Group I's ZPL printing (optional) | S |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** D1 → D2 → D3 → D4, delivered as **one PR** (D6). D2 doesn't depend on D1, so within the PR it can be built first if that is easier.

**Numbers** (assuming Group C lands first; renumber otherwise): exception codes **26–29**, a new role **carrier** and permission **BOOK_APPOINTMENTS**, migrations **`0030`–`0033`**, design.md **§19** "Dock, yard and inbound (Group D)", known issues after Group C's.

## 4. Milestones

### D1. Dock appointment scheduling

**Goal:** carriers and staff book a time at a dock, the warehouse sees its day ahead, and arrivals are measured against what was booked.

- **Schema** (migration `0030_dock_appointments.sql`):
  - `docks.direction`: INBOUND, OUTBOUND or BOTH (default BOTH, so existing docks are unchanged).
  - `dock_hours`: per dock and weekday, opening and closing times. A dock with no rows is open around the clock, as today.
  - `dock_closures`: a dock (or 0 for every dock in the warehouse), a start and an end, and a reason, for holidays and repairs.
  - `dock_appointments`:
    - `id`, `warehouse_id`, `dock_id`, `direction`, `starts_at`, `ends_at` (computed from the loads' dock time, or set by hand).
    - `carrier_id`, `vendor_id` or `customer_id`, `reference` (PO, BOL or ASN), `contact_email`, `note`.
    - `status`: BOOKED → ARRIVED → AT_DOCK → DONE, or NO_SHOW / CANCELLED.
    - `arrived_at`, `arrival_minutes` (negative early, positive late), `booked_by` (a staff or carrier user), `created_at`.
  - `appointment_loads`: the loads an appointment covers (one or more).
  - `users.company_id` (optional): the company a user belongs to. Only users with the **carrier** role have one, and it must be a company with `is_carrier`.
  - `user_invitations`: `user_id`, a single-use token (stored hashed), `expires_at` (72 hours), `used_at`.
  - Settings: `appointment_slot_min` (30), `appointment_grace_min` (15), `appointment_no_show_min` (120), `appointment_booking_days` (14, how far ahead carriers may book), `appointment_min_notice_hours` (2, the latest a carrier may book or change before the start), `max_inbound_appointments_per_slot` (0 for no limit, per warehouse).
- **Slots and capacity:**
  - `GET /docks/availability?warehouseId&date&direction&minutes` gives the free slots per dock for a day, on the slot grid, inside opening hours, outside closures, and not overlapping another appointment or an appointment-less load.
  - A booking must fit one dock for its whole length, in a dock of the right direction. The warehouse limit per slot applies on top.
  - The dock's direction now also applies to automatic assignment, so a shipping load isn't given an inbound-only dock.
- **Booking by staff** (MANAGE_OPERATIONS):
  - `POST /dock-appointments {warehouseId, loadIds, startsAt, dockId?, …}`. Without a dock, the first free dock that fits is chosen.
  - `PUT /dock-appointments/{id}` reschedules or changes the dock; `PUT /dock-appointments/{id}/cancel`.
  - In the same transaction, the loads' `dock_id` and `expected_delivery` are set from the appointment, and their LOAD_OVERDUE and NO_DOCK_AVAILABLE exceptions are closed.
- **Carrier accounts** (decision D1):
  - A new role, **carrier**, with one permission, **BOOK_APPOINTMENTS**, and no other.
  - Staff with MANAGE_USERS invite a carrier user from the carrier company's page (`POST /companies/{id}/users {email, name}`). The invitation email has a one-time link to set a password; SSO isn't offered to carrier users.
  - A carrier user is scoped to their company: every carrier endpoint filters by `users.company_id`, and the carrier can't call any other endpoint (403). Loads are theirs when `loads.carrier_company_id` is their company.
  - Deactivating the company, or the user, ends access at once (the scope is checked on every request, not only at login).
- **Booking by carriers** (BOOK_APPOINTMENTS):
  - `GET /carrier/loads?status` lists the company's open loads, with whether each has an appointment.
  - `GET /carrier/availability?loadIds&from&to` gives free slots up to `appointment_booking_days` ahead.
  - `POST /carrier/appointments`, `PUT /carrier/appointments/{id}` and `PUT /carrier/appointments/{id}/cancel` book, reschedule and cancel, no later than `appointment_min_notice_hours` before the start (409 after that: call the warehouse).
  - `GET /carrier/appointments` lists theirs, past and future, with arrival status.
  - Only their loads can be booked (404 for any other), and only loads in a warehouse that allows carrier booking (`carrier_booking_enabled`, default true).
- **Arrival:**
  - Gate check-in (§15.7) finds the appointment by the loads given, the reference or the carrier and date. It sets ARRIVED, `arrived_at` and `arrival_minutes`, and answers with the dock and whether the truck is early, on time or late.
  - A truck with no appointment is checked in as now. It is given the first free dock, or none, and the answer says it is unscheduled.
  - Moving a load AT_DOCK sets its appointment AT_DOCK; completing all its loads sets DONE.
- **Exception 26, `APPOINTMENT_NO_SHOW`** (entity APPOINTMENT, level 1): BOOKED and not arrived `appointment_no_show_min` after its start. For a load with an appointment, it replaces LOAD_OVERDUE.
  - Action 260 frees the slot (status NO_SHOW; the loads keep their dock but lose the booking).
  - Action 261 emails the carrier's users to rebook.
- **Events and notifications:** `appointment.booked`, `appointment.changed`, `appointment.cancelled`, `appointment.arrived`. An email confirmation to the carrier's users when an appointment is booked, changed or cancelled by either side, and a notification to warehouse subscribers when a carrier books or changes one.
- **Reports:** on-time arrival by carrier, vendor and week (early, on time within the grace period, late, no-show), with CSV. Dock utilization: booked hours ÷ open hours, per dock and day.
- **Web:**
  - Ship & Receive → Dock schedule (`/docks/schedule`): a day grid of docks against time, with appointments as blocks. Drag to move, click to edit, and a "Book" dialog for unscheduled loads.
  - The carrier company page gets a Users tab: invite, deactivate.
  - Dock settings: direction, opening hours and closures, on the Warehouses page.
  - The gate page shows the matched appointment and the arrival status.
  - **Carrier portal:** a carrier user who logs in sees a separate, minimal shell (`/carrier`) with only My loads, Book and My appointments. The staff navigation is never rendered for them.
- **Mobile:** none.
- **Tests:**
  - Availability respects hours, closures, direction, other appointments, appointment-less loads and the per-slot limit.
  - Booking sets the loads' dock and time; a booking that doesn't fit is a 409 with the reason.
  - Automatic assignment avoids booked time and respects direction.
  - A carrier user sees and books only their company's loads (404 for another's), can't call any staff endpoint (403), and loses access as soon as the user or company is deactivated.
  - The booking window and minimum notice are enforced.
  - Check-in matches the appointment and computes early or late correctly.
  - The no-show exception replaces LOAD_OVERDUE, and both actions work.
  - The on-time report totals are correct.
- **Done when:** a carrier user can log in and book a door, the dock schedule shows the day, and every arrival is recorded as early, on time, late or a no-show.

### D2. Inbound receipt with discrepancies

**Goal:** receive what actually arrived, and report how it differed from what was expected.

- **Schema** (migration `0031_receipt_discrepancies.sql`):
  - `receipt_lines`: one row per expected lot as received: `load_id`, `pallet_id`, `lot_id`, `sku`, `qty_expected`, `qty_received`, `qty_damaged`, `damage_reason`, `note`, `photo`, `received_by`, `received_at`.
  - `receipt_extras`: stock that arrived but wasn't expected: `load_id`, the pallet (a new one), `sku`, `qty`, `lot_code`, `best_by`, `note`, `photo`.
  - `receipt_reports`: one per completed receiving load, with totals, `status` (OPEN, SENT, ACKNOWLEDGED), `sent_at` and `sent_to`.
  - `loads.vendor_company_id` and `companies.receiving_report_email` (both optional).
  - Settings: `receipt_tolerance_pct` (0) and `receipt_tolerance_units` (0); a difference within both is not a discrepancy.
- **Receiving with counts:**
  - `PUT /loads/{id}/receive/{palletId}` takes an optional `lots: [{lotId, qtyReceived, qtyDamaged?, damageReason?, note?}]`. Without it, everything is received as expected, as now.
  - A lot received short is received at the counted quantity: the RECEIVE ledger row is the counted quantity, and the lot quantity is set to it.
  - Damaged units are split off as their own lot on the same pallet, on a DAMAGE hold, with a RECEIVE row. They count as received, not as stock to sell.
  - Each damaged lot raises **exception 28, `DAMAGED_ON_RECEIPT`** (entity LOT, level 1), with the reason and photo. Its actions (MANAGE_QUALITY):
    - 280 releases the hold (the damage was cosmetic: sell it);
    - 281 opens a vendor return for it (Group C, C3);
    - 282 scraps it with a QUALITY_REJECT adjustment (§16.3), which may wait for approval.
  - A lot over its expected quantity is received at the counted quantity when within `receipt_over_pct` (default 0); beyond it, a 400 tells the receiver to record the extra separately.
  - FULL serial items need serials for the counted units only.
  - A photo can be added per pallet (`PUT /loads/{id}/receive/{palletId}/photo`), reusing maintenance photo storage.
- **Unexpected stock:** `POST /loads/{id}/extras {sku, qty, lotCode?, bestBy?, palletScanCode?, note}` (floor work) receives stock that wasn't on the ASN onto a new pallet, with RECEIVE rows and reason UNEXPECTED. An unknown SKU is a 400: the item has to exist first.
- **On completion of a receiving load:**
  - Pallets never received are recorded as short (their lots become REMOVED, with no ledger row, since they were never on hand).
  - The receipt report is built: per SKU and lot, expected, received, damaged, short and over, with the photos.
  - If any line is outside tolerance, **exception 27, `RECEIPT_DISCREPANCY`** (entity LOAD, level 1) is raised. Action 270 resends the report to the vendor; action 271 marks it acknowledged.
  - Event `receipt.completed`, with the report at `schemaVersion: 1`, for the ERP to adjust the purchase order and the vendor invoice.
  - **Email to the vendor** (D5): the report goes to the vendor company's `contact_email`, or to `companies.receiving_report_email` when set (a new column, for a vendor's returns or claims desk). The email has the report as an HTML table, the CSV attached and the photos linked, from the warehouse's address.
    - Setting `receipt_report_email`: DISCREPANCY_ONLY (default), ALWAYS or NEVER, per warehouse.
    - The vendor is the load's vendor: a new optional `loads.vendor_company_id`, set from the ASN (`vendorCompanyId`) or on the load. With no vendor or no address, nothing is sent and the report says so.
    - Sending is recorded on the report (`sent_at`, `sent_to`) and goes through the outbox with retries, like webhooks; it needs `SMTP_URL`.
- **API:** `GET /loads/{id}/receipt-report` (JSON, CSV, or printable), `PUT /loads/{id}/receipt-report {status, note}` (MANAGE_OPERATIONS), `GET /receipt-reports?warehouseId&vendorId&from&to&discrepancyOnly`.
- **Reports:** vendor accuracy: shipments, lines and units received as expected, short, over and damaged, by vendor and month.
- **Web:**
  - The load dialog's receive action asks for the counts when "Quantity differs" is ticked.
  - A Receipt report tab on completed receiving loads, printable, with Send and Acknowledge.
  - Vendor accuracy on the Reports page.
- **Mobile:** the receive screen gets "Quantity differs": the expected quantity per lot, the counted and damaged quantities, a damage reason and a photo. An "Unexpected item" button records extras. Both go through `sendOrQueue`.
- **Tests:**
  - Receiving without counts is unchanged.
  - Short, over (inside and outside the allowance) and damaged receipts give the right lots, holds and ledger rows; the ledger balance check holds.
  - Extras are received on a new pallet.
  - Pallets never received are recorded as short on completion.
  - The report totals, tolerance and exception 27 work.
  - A damaged receipt raises exception 28, and each of its actions works.
  - The email goes to the right address per setting, is skipped without a vendor or address, and is retried on failure.
  - Offline replay of a counted receipt.
- **Done when:** a receiver can record exactly what arrived, damage is put on hold and flagged, and the vendor (by email) and the ERP (by webhook) get a report of every difference.

### D3. Yard management

**Goal:** know which trailers are in the yard, where, whether they are loaded, and how long they have waited; move them to doors as tasks.

- **Schema** (migration `0032_yard.sql`):
  - `yard_spots`: `warehouse_id`, `name`, `spot_type` (PARKING, STAGING, DROP), map position (as storage spaces), `active`.
  - `yard_trailers`:
    - `warehouse_id`, `trailer_number`, `carrier_id`, `seal_number`.
    - `state`: EMPTY, LOADED, PARTIAL. `location`: a yard spot or a dock (`yard_spot_id` or `dock_id`, never both).
    - `arrived_visit_id` and `departed_visit_id` (the gate visits that brought and took it), `arrived_at`, `departed_at`, and the loads on it.
  - A carrier's free time before detention: `companies.detention_free_hours` (default 2).
  - `work_tasks` kind **YARD_MOVE**, with `trailer_id`, a from and a to (spot or dock).
- **Check-in and check-out:**
  - Check-in creates or finds the trailer, sets its state (LOADED for an inbound load, EMPTY when it comes to be loaded), and puts it at its appointment's dock when free, else in a suggested spot (STAGING first).
  - A **drop**: the driver checks out without the trailer (`PUT /gate/visits/{id}/check-out {dropTrailer: true}`). The trailer stays in the yard.
  - A **hook**: a check-in names a trailer already in the yard to take away. Check-out sets `departed_at`.
- **Yard moves:**
  - `POST /yard/moves {trailerId, toSpotId | toDockId, priority?}` (MANAGE_OPERATIONS) makes a YARD_MOVE task. A dock with a trailer on it is a 409.
  - The handheld claims it (`GET /mobile/yard-moves/next`) and confirms by scanning the destination's code.
  - Arriving at a dock moves its loads AT_DOCK, and its appointment with them. A trailer can't leave a dock while one of its loads is UNLOADING or LOADING (409).
- **Dwell and detention:**
  - `GET /yard?warehouseId` lists trailers with their spot, state, loads, dwell time and detention clock (time past the carrier's free time).
  - **Exception 29, `TRAILER_DETENTION`** (entity TRAILER, level 1): a trailer past its carrier's free time with loads not completed. Action 290 makes a priority-1 yard move to the first free dock of the right direction.
- **Events:** `yard.trailer_arrived`, `yard.trailer_moved`, `yard.trailer_departed`.
- **Reports:** dwell time and detention hours by carrier and month.
- **Web:**
  - Ship & Receive → Yard (`/yard`): a list and a map layer (the floor map's SVG, with spots and trailers), with Move and drop/hook actions.
  - Yard spots are edited on the Warehouses page next to docks.
- **Mobile:** Yard moves (`/yardMoves`): claim, see the trailer and destination, scan the destination, Done. Online only (a trailer move must be seen by the dock at once).
- **Tests:**
  - Check-in places the trailer at its dock or a spot; drop and hook work.
  - A yard move to an occupied dock is refused; arriving at a dock updates the loads and appointment.
  - Dwell and detention are computed from the carrier's free time; the exception and action work.
- **Done when:** the yard page shows every trailer on site with its place and time, and the jockey's moves come from the handheld queue.

### D4. Receiving labels on arrival

**Goal:** label a pallet that arrived without a usable barcode, at the dock, as it is received.

- **No new tables** (migration `0033_receiving_labels.sql` adds only settings): `receiving_label_format` (GS1_128 or CODE128) and `receiving_label_printer` (per warehouse, used when Group I's printers exist).
- **Labelling an expected pallet:**
  - `POST /loads/{id}/pallets/{palletId}/label` (floor work) gives the pallet a new SSCC LPN (§16.7, extension digit 1) when it has none, or when the receiver chooses to replace a code that won't scan. The old code is kept in the pallet's history.
  - It returns the label data: SSCC, SKU and GTIN, quantity, lot code and best-by date. GS1-128 uses application identifiers 00, 02 or 01, 37, 10 and 15 or 17.
- **Labelling unexpected stock:** D2's extras get an LPN the same way.
- **Printing:**
  - The web prints the label (a 4×6 inch GS1 logistics label) through the browser, as other labels do.
  - When a ZPL printer is configured (Group I), the label is sent to it as ZPL from the server, and the handheld can print at the dock.
  - LPN labels for new empty containers (`POST /containers`) use the same template, closing the label part of KI-83.
- **Web:** a Label button per pallet in the load dialog, and a Print LPN labels action on Inventory → Containers.
- **Mobile:** the receive screen gets "No label? Label this pallet": choose the expected pallet (or Unexpected item), then print or show the new LPN.
- **Tests:**
  - The SSCC and its check digit; the GS1-128 data string for each combination of fields.
  - Relabelling keeps the old code in history and the new code scans.
  - Print data for an LPN container matches the receiving label.
- **Done when:** a pallet with no usable barcode can be labelled and received in one pass at the dock.

## 5. Cross-cutting work

- **Permissions:**
  - New role **carrier** with the new permission **BOOK_APPOINTMENTS** (D1). Admin and supervisor get BOOK_APPOINTMENTS too, so they can see the carrier view.
  - Inviting carrier users needs MANAGE_USERS.
  - Booking by staff, yard moves by planners and receipt reports need MANAGE_OPERATIONS. Damage actions need MANAGE_QUALITY.
  - Counting at receipt, extras, labelling and doing yard moves are floor work.
- **Outside users (D1):** carrier users are the first logins from outside the warehouse's company. Their scope is enforced on the server for every request: a separate `/carrier/*` route set, an extractor that refuses any carrier user on staff routes, and a test that walks every registered route as a carrier user and expects 403. Invitation links are single-use and expire. This needs its own security review before release.
- **Settings:** as listed per step; all global, overridable per warehouse.
- **Exception codes:** 26 `APPOINTMENT_NO_SHOW` (actions 260, 261), 27 `RECEIPT_DISCREPANCY` (actions 270, 271), 28 `DAMAGED_ON_RECEIPT` (actions 280–282), 29 `TRAILER_DETENTION` (action 290).
- **Ledger:** no new types. D2 uses RECEIVE with reasons SHORT, DAMAGED and UNEXPECTED on the rows, so reports can tell them apart.
- **Routes and docs:** new routes in `swagger.rs` and `src/tests/cleanup.rs`; regenerate the clients; per step a design.md §19.x, `feature-index.md`, `architecture.md` (appointments and the yard), `known-issues.md`, `features-proposed.md`, `ERD.md`.
- **Navigation:** Dock schedule and Yard in Ship & Receive; dock hours and yard spots on the Warehouses page; carrier users on the Companies page. Carrier users get their own shell, not `SECTIONS`.
- **Demo data:** a new seed: a demo carrier user, dock directions and hours, a week of appointments (some early, some late, one no-show), yard spots with trailers, and a receiving load with a short and a damaged line.
- **Webhooks:** `appointment.*`, `receipt.completed`, `yard.*`, all at `schemaVersion: 1`.
- **Dashboard:** today's appointments (arrived, due, late, no-show), trailers in the yard and in detention, open receipt discrepancies.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | How carriers book | **Carrier accounts.** Carrier users log in, scoped to their company's loads, and book, reschedule and cancel in a carrier portal. Staff can still book for them. |
| D2 | Appointments and automatic dock assignment | **An appointment decides its loads' dock and time.** Loads without one keep the automatic assignment, which avoids booked time. |
| D3 | How trailers are modelled | **A new `yard_trailers` table, linked to gate visits**, so a drop trailer can stay after the driver leaves. Taken as recommended. |
| D4 | Damaged stock at receipt | **Received onto a DAMAGE hold, and exception 28 is raised**, with actions to release, return to the vendor or scrap. |
| D5 | Sending the discrepancy report to vendors | **Emailed to the vendor** (on discrepancy by default), **and** sent to the ERP by webhook, with a printable and CSV copy. |
| D6 | Delivery | **One PR** for all of Group D, built and tested step by step in the order D1 → D2 → D3 → D4. |

## 7. Risks

- **Carrier users are outside users.** One missed scope check would show a carrier another company's loads, or any warehouse data. Mitigate with a separate route set, a guard that refuses carrier users on staff routes, the every-route test, and a security review.
- **Email to vendors** sends warehouse data outside. Send only the report for that vendor's own load, from a configured address, and record every send.
- **Two sources of dock assignment.** Appointments and the automatic assignment must never double-book a dock. Keep one function that answers "is this dock free from A to B", used by both, with tests for every combination.
- **Changing receive quantities** touches the ledger, serials, QC on receipt and cross-docking. Keep the no-counts path identical to today, and run the ledger balance check after every discrepancy test.
- **Time zones.** Appointments are shown in the warehouse's time zone (§15.9) to carriers who may be elsewhere. Show the zone on the booking page and in emails.
- **Mobile scope.** D2, D3 and D4 change or add handheld screens; each needs MockClient widget tests, and offline replay where queued.
