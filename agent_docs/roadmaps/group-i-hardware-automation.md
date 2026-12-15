# Roadmap: Group I — Hardware and automation

This roadmap covers the four Group I features of [features-proposed.md](../features-proposed.md#i-hardware-and-automation):
- Label printers (ZPL) (P2)
- Scales and dimensioners (P3)
- RFID (P3)
- Automation / robotics interface (WES) (P3)

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It follows the Group [A](group-a-outbound.md) to [H](group-h-analytics-reporting.md) roadmaps. Group G (3PL) is not planned.

**Status and decisions (2026-12-14):** not started. Every decision in section 6 is made:
- **D1:** printing is **browser only**. The server builds the ZPL; the browser at a station prints it through Zebra Browser Print. The server never connects to a printer.
- **D2:** scales (and dimensioners) connect **through the browser** (WebHID, Web Serial).
- **D3:** RFID scope is EPC encoding, scan fields that accept EPCs, and a read-event API. No reader SDKs.
- **D4:** the automation interface is a generic REST task API with webhooks.
- **D5:** **I1 and I2 are scheduled; I3 (RFID) and I4 (automation) are planned but not scheduled** until a site needs them.
- **D6:** I1 and I2 ship in **one PR**.

## 1. Where we start

What exists today (design.md §14.5, §16.7, §17.4, §17.9; Groups D and F as planned):

- **Every label prints from the browser.** The web app draws pallet labels (Code 128), location labels and worker badges (QR) from existing endpoints and prints the page's `.print-area`. Carton labels (`GET /cartons/{id}/label`, SSCC-18) and freight documents print the same way.
- **Parcel labels are PDFs** from EasyPost (§17.9), stored and opened to print. EasyPost can also return them as ZPL.
- **Group D (D4) plans GS1 receiving labels** and LPN labels, printed from the browser, "or to a ZPL printer when Group I exists".
- **There is no printer setup**: no list of printers, no stations, no server-side printing.
- **Weights are typed in.** The packing station asks for the carton's weight (`PUT /cartons/{id}/close {weight}`) and checks it against the items within `pack_weight_tolerance_pct`. Item weights and sizes are entered by hand, and many are missing (Groups E and H depend on them).
- **Everything is scanned by barcode** (`mobile_scanner` on the handheld, keyboard-wedge scanners on the web). SSCC-18 LPNs and cartons, GTINs (§16.2) and lot codes are the identifiers. Nothing reads RFID.
- **Tasks** (Group F) are one stored queue of floor work, claimed by users through the API. Nothing hands tasks to machines.
- **Integrations:** API keys with a role (§15.5), webhooks with retries (§17.5).
- **Deployment:** the server often runs on site (the home-server Docker compose), but may run in the cloud, away from the warehouse's network.

## 2. Design principles

1. **Templates on the server, printing in the browser** (decision D1). Label content (ZPL) is built on the server from one template per label kind. Only a browser at a station talks to the printer, through Zebra Browser Print, so printing works the same whether the server is on site or in the cloud. A handheld prints by queuing a job for a station.
2. **Every printed label can still print from the browser.** ZPL is an option per station, never the only way, so a warehouse without thermal printers loses nothing.
3. **Devices are optional inputs, never required ones.** A scale fills the weight field; typing still works. An RFID read is another way to scan; barcodes still work.
4. **Standards, not vendors.** ZPL for printers, USB HID scale class for scales, GS1 EPC (SGTIN-96, SSCC-96) for RFID, and a plain REST task API with webhooks for automation. No vendor SDK in the core.
5. **Machines are users of the task queue.** An automation controller claims and completes tasks through the API like a handheld does, so every task stays visible on the board and in the ledger.
6. **One PR for what is scheduled** (D6): I1 and I2.

## 3. Dependency order

```
I1 ZPL printers  (uses B7 LPNs, A5 cartons, A9 parcel labels, Group D's receiving labels)
I2 Scales & dimensioners  (A5 packing; item master)
I3 RFID  (B7 LPNs, B5 GTINs)
I4 Automation interface  (Group F's unified tasks)
```

The four are independent of each other.

| Step | Feature | Depends on | Size* |
|---|---|---|---|
| I1 | Label printers (ZPL), stations and templates | A5, A9, B7; Group D's D4 | M |
| I2 | Scales and dimensioners | A5 packing | S |
| I3 | RFID: tag encoding, read events, handheld reads (not scheduled) | B5, B7 | M |
| I4 | Automation interface, task hand-off to a controller (not scheduled) | Group F's F1 | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** I1 → I2, delivered as **one PR** (D6). I3 and I4 are planned but not scheduled (D5); when a site needs one, it gets its own PR.

**Numbers** (assuming Groups C to H land first; renumber otherwise): exception codes **34–35**, migrations **`0043`–`0044`** (I3 and I4 take the next free numbers when scheduled), design.md **§23** "Hardware and automation (Group I)".

## 4. Milestones

### I1. Label printers (ZPL)

**Goal:** print labels to thermal printers from the station or handheld that needs them, with one template per label kind, without the server ever connecting to a printer.

- **How a label reaches a printer (D1):**
  - The printer is attached to a PC at a station (USB or network). **Zebra Browser Print**, Zebra's free local service, runs on that PC; the web app talks to it from the browser.
  - The server builds the ZPL; the browser sends it to Browser Print, which sends it to the printer.
  - Where Browser Print isn't installed, the browser prints the HTML label as today. Every label kind keeps its HTML version.
- **Schema** (migration `0043_printing.sql`):
  - `stations`: `warehouse_id`, `name` (e.g. "Pack 1", "Dock 3"), `kind` (PACK, RECEIVE, SHIP, OFFICE), and per label kind the printer name to use (as Browser Print names it), `dpi` (203 or 300) and label size.
  - `label_templates`: `kind` (PALLET, LPN, LOCATION, CARTON, RECEIVING_GS1, BADGE, PARCEL), `name`, `size`, `zpl` (with `{{field}}` placeholders), `is_default`, `warehouse_id` (0 for all). Default templates ship with the app; a warehouse may copy and edit one.
  - `print_jobs`: `station_id`, `template_id`, `kind`, the record printed, `copies`, `zpl`, `status` (QUEUED, PRINTING, PRINTED, FAILED), `error`, `requested_by`, `requested_at`, `printed_at`.
- **Printing from the web** (`POST /print {kind, recordIds, stationId, copies?}`, floor work):
  - The server fills the template from each record (from one function per kind, shared with the HTML labels) and returns the ZPL with a job id.
  - The browser sends it to the station's printer through Browser Print and reports the result (`PUT /print-jobs/{id}/result {status, error?}`).
  - Parcel labels are bought as ZPL from EasyPost when the station has a ZPL printer for PARCEL labels, and as PDF otherwise.
- **Printing from a handheld:** the handheld has no browser printing, so it queues the job for a station (`POST /print {…, stationId}` with `queue: true`).
  - A browser at that station with **Print station mode** turned on polls `GET /print-jobs?stationId&status=QUEUED` every 3 seconds, claims each job (`PUT /print-jobs/{id}/claim`, a conditional update so two browsers don't print it twice), prints it and reports the result.
  - The handheld shows "Sent to Dock 3" and, after the result, "Printed" or the error.
  - A station with no browser in print mode for `print_station_stale_seconds` (60) is shown as offline to the handheld, which offers another station.
- **Where printing appears:** pallet and load labels, LPNs (B7), location labels, carton labels at close (A5), receiving labels (Group D), parcel labels (A9) and badges. Each has a Print button that uses the current station, with a station chooser.
- **Stations:** the web remembers the user's station on the device (local storage); the handheld chooses a station in its settings.
- **Health:** Browser Print reports the printer's status (paper out, head open, paused) before each job; the browser shows it and includes it in a failed result. **Exception 34, `PRINTER_FAILING`** (entity STATION, level 1): three failed jobs in a row at a station, or queued jobs waiting longer than `print_queue_stale_minutes` (5). It closes on the next printed job.
- **Web:**
  - Admin → Printing: stations, templates (edit the ZPL with a preview, optionally rendered through the Labelary API from the browser), test print, job history.
  - Print station mode: a toggle in the user menu on a station PC, showing the queue and recent jobs.
- **Mobile:** the station setting, and Print buttons on the receive, build pallet and LPN screens that queue jobs.
- **Tests:**
  - Each template's fields filled from its record; data escaped for ZPL (`^` and `~`).
  - The web flow with a stubbed Browser Print: job created, result recorded; the HTML fallback when Browser Print is missing.
  - Handheld jobs queue, are claimed once by one of two station browsers, and report back; a stale station is shown offline.
  - The failing-printer exception.
  - Parcel labels in ZPL when the station prints ZPL.
- **Done when:** a packer closes a carton and its SSCC and parcel labels come out of the thermal printer at their station, and a receiver's handheld can print an LPN label at the dock's station.

### I2. Scales and dimensioners

**Goal:** read a carton's weight at the pack station, and measure items to fill in missing weights and sizes.

- **Scales (decision D2):**
  - The web pack station connects to a USB scale through the browser: WebHID for scales of the USB HID POS scale class (most shipping scales), Web Serial for serial scales with a configured protocol (Mettler Toledo, CAS and a generic "weight in the text" pattern).
  - The connected scale is remembered per station on the device. When a carton is closed, the weight field fills with the stable reading (stable for 1 s), in the station's unit, converted to the items' unit.
  - The reading is sent as `weightSource: SCALE` with the close, and kept on the carton, so a typed weight and a read one can be told apart in audits.
  - Chrome and Edge support WebHID and Web Serial; other browsers keep typing the weight.
- **Dimensioners:** a dimensioner with a serial or USB connection (e.g. Cubiscan) is read through Web Serial at the measuring station, like a scale, with its protocol configured. Network-only dimensioners need the server on site, so they aren't supported (recorded as a known issue).
- **Item master capture:**
  - Items → "Measure": scan an item (or a case for a unit of measure), read the scale or dimensioner, save its weight and size. Missing data is listed (items without weight or size, by velocity when Group E exists), so the most-picked items are measured first.
  - The packing station suggests measuring an item that has no weight when it is packed.
- **Schema** (migration `0044_devices.sql`): `station_devices` (station, kind SCALE or DIMENSIONER, protocol, unit) so a station's device settings follow it to any PC; the browser remembers which USB device it paired. `cartons.weight_source`.
- **Tests:** parsing each scale and dimensioner protocol from recorded readings (in the web tests, with a stubbed WebHID and Web Serial); the stable-reading rule; unit conversion; item measurements saved to the item and its units.
- **Done when:** the pack station's weight comes from the scale, and items without a weight or size can be measured and saved in one scan.

### I3. RFID (planned, not scheduled)

**Goal:** read RFID tags as another way to identify pallets, cases and items, at doors and with handhelds.

- **Encoding (GS1 EPC):**
  - LPNs (SSCC-18) encode as **SSCC-96**; items with a GTIN and a serial (§16.8) as **SGTIN-96**. `GET /rfid/encode?lpn=` and `?gtin=&serial=` return the EPC hex, and LPN and carton label templates (I1) can include RFID encoding commands (`^RFW`) for RFID printers.
  - Decoding an EPC gives back the LPN or the GTIN and serial, so every scan field accepts an EPC.
- **Handheld reads (decision D3):** RFID sleds and handhelds that act as keyboard wedges (they type the EPC) work without new code once scan fields accept EPCs. Native SDK support for specific readers is left to a later step.
- **Read events from fixed readers:**
  - `POST /rfid/reads {readerId, antenna?, reads: [{epc, rssi?, at}]}` (an API key with the new RFID permission), sent by the reader's middleware.
  - `rfid_readers` (migration at the next free number): `warehouse_id`, `name`, `location_kind` (DOCK, DOOR, ZONE), `dock_id` or `storage_id`, `api_key_id`, `debounce_seconds` (30).
  - A read at a dock reader of an LPN on a load at that dock confirms it: for a receiving load, the pallet is received (as `PUT /loads/{id}/receive/{pallet}`, without counts); for a shipping load, the pallet is marked loaded (a new `pallets.loaded_at`). Reads of unknown or unexpected tags are kept for review.
  - **Exception 35, `RFID_UNEXPECTED_READ`** (entity READER, level 1): a tag read at a dock that doesn't belong to the load there (wrong load, or stock leaving without a shipping load). Manual resolution.
- **Web:** Admin → RFID readers (setup, recent reads, unknown tags); the load dialog shows pallets read at the dock.
- **Tests:** SSCC-96 and SGTIN-96 encode and decode against the GS1 examples; scan fields accept EPCs; reads are debounced; a dock read receives or marks loaded the right pallet; unexpected reads raise the exception; an RFID key can only post reads.
- **Done when:** pallets tagged with their LPN are received and loaded by passing a dock reader, and RFID handhelds work wherever a barcode scan does.

### I4. Automation interface (WES) (planned, not scheduled)

**Goal:** hand tasks to an automation controller (AMRs, a shuttle system, a conveyor sorter) and track them like any other task.

- **Model:**
  - An **automation agent** is a user of a new kind, AGENT, with an API key, a warehouse and the task kinds and zones it handles (Group F's `worker_task_kinds` and `worker_zones`).
  - Storage regions get `automated` (migration at the next free number): tasks starting or ending in an automated region go only to agents that cover it; tasks elsewhere never go to an agent.
- **Hand-off (decision D4):**
  - Push: the `task.available` webhook (with the task) to the agent's controller when a task it can do is created; the controller claims it with `PUT /tasks/{id}/claim`.
  - Pull: `GET /tasks/next` as the agent, the same queue as a handheld.
  - Progress: `PUT /tasks/{id}/start`, `/confirm` (with the same body a handheld sends: scans become the controller's reported locations and LPNs), `/fail {reason}`.
  - A failed task is recorded as a task event and shown on the board. It returns to the queue for a person, or for the agent again after `automation_retry_minutes`. Three failures in a row raise exception 31, TASK_STALLED (Group F).
- **Robot locations:** an agent may report positions of its own (a robot's id, its location) with `PUT /agents/{id}/status`, shown on the task board's workers panel as a "machine" row.
- **Web:** Admin → Automation: agents, their kinds and zones, recent tasks, failures; automated regions on the Warehouses page.
- **Tests:** tasks in automated regions go only to agents; the webhook, claim and confirm path; failure returns the task to the queue; an agent key can only touch tasks.
- **Done when:** a controller can receive, claim and complete tasks for its zone through the API, and supervisors see them on the same task board.

## 5. Cross-cutting work

- **Permissions:** stations, templates, station devices, readers and agents need MANAGE_SETTINGS. Printing and measuring are floor work. A new **RFID** permission for reader keys; AGENT users get only task endpoints.
- **Network reach:** the server never connects to a device (D1, D2): printers, scales and dimensioners are reached from the station's browser, and fixed RFID readers (I3) post to the server over HTTPS. The same setup works on site and in the cloud. Station PCs need Zebra Browser Print installed for ZPL; document it in the hardware guide.
- **Exception codes:** 34 `PRINTER_FAILING`; 35 `RFID_UNEXPECTED_READ` when I3 is scheduled.
- **Security:** the browser talks to Browser Print on the station PC only (localhost); the server holds no printer addresses. Print jobs carry label data, so the queue is readable only by floor work users of that warehouse. Reader and agent API keys are scoped to their purpose.
- **Routes and docs:** new routes in `swagger.rs` and `src/tests/cleanup.rs`; regenerate the clients; per step a design.md §23.x, `feature-index.md`, `architecture.md` (devices and agents), `known-issues.md`, `features-proposed.md`, `ERD.md`, and a hardware setup guide in `agent_docs/` (supported printers, scales, readers).
- **Demo data:** a pack station and a dock station, default templates, a demo scale protocol.
- **Testing without hardware:** a stubbed Browser Print, stubbed WebHID and Web Serial with recorded readings, and (for I3) a reader simulator script, all in the test suites, so CI needs no devices.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | How print jobs reach printers | **Browser only**, through Zebra Browser Print on the station PC, with the HTML label as a fallback. Handhelds queue jobs for a station, printed by a browser in print station mode. |
| D2 | How scales connect | **Through the browser (WebHID, Web Serial)**, and serial or USB dimensioners the same way. Chrome and Edge only; others type. |
| D3 | How far RFID goes | **EPC encoding, scan fields that accept EPCs, and a read-event API for fixed readers' middleware.** No reader SDKs or LLRP in the core. |
| D4 | The automation interface | **A generic REST task API with webhooks**, using Group F's queue. |
| D5 | Whether I3 and I4 are done now | **Planned, not scheduled.** I1 and I2 are built now; I3 and I4 wait until a site needs them. |
| D6 | Delivery | **One PR** for I1 and I2, built in that order. |

## 7. Risks

- **Hardware variety.** Printers, scales and readers differ in firmware and protocol. Support a short, documented list well (Zebra ZPL printers; HID POS scales; one serial protocol family) rather than many badly.
- **Testing needs devices.** Fakes cover CI; a real printer, scale and reader test before release is still needed, and the hardware guide should record what was tested.
- **Printing depends on a browser being open.** Handheld jobs wait until a station browser in print mode picks them up. The stale-station warning and exception 34 make a closed browser visible; the hardware guide recommends a station PC that stays on.
- **Zebra Browser Print is a third-party install** on each station PC, and only for Zebra printers. Other brands print the HTML label through the system print dialog.
- **Browser device APIs** (WebHID, Web Serial) need HTTPS and a user gesture to connect, and aren't in Safari or Firefox. The packing station keeps manual entry for those.
- **Automation tasks are fast and many.** A controller can claim hundreds of tasks a minute; the claim and confirm paths need the same conditional updates and indexes as the handheld queue, under load.
