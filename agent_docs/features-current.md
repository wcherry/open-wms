# Current Features

This is a functional description of what Open-WMS does today, grouped by business domain. For the endpoint and file lookup, see [feature-index.md](feature-index.md). For defects, see [known-issues.md](known-issues.md).

**Maturity scale:** **Working**: usable end to end. **Partial**: the read side works, or the write side is incomplete. **Scaffolded**: the schema, endpoints or UI exist, but the feature doesn't work. **Planned**: only schema or TODO comments exist.

## Summary

| Domain | Backend | Web UI | Mobile | Maturity |
|---|---|---|---|---|
| Authentication (password) | ✅ | ✅ | – | Working |
| Authentication (badge + PIN) | handler written, not routed | badge PIN modal | ✅ UI | Scaffolded |
| User management | register, list | placeholder | – | Partial |
| Warehouses | list, detail, create | list, detail, create | – | Working |
| Storage locations | CRUD | list + modal | – | Partial |
| Companies (carriers, vendors, customers) | list | list with type filter | – | Partial (read-only) |
| Item catalog | create, bulk sync | – | – | Partial |
| Inventory visibility | summary, lots by SKU | list + lot drill-down | – | Working |
| Inbound/outbound loads | create, list, pallets, scan | receiving/shipping boards | – | Partial |
| Automatic dock assignment | on load create | dock column | – | Working (basic) |
| Pallet receiving | endpoint broken | – | – | Scaffolded |
| Putaway location suggestion | algorithm partly written | – | – | Planned |
| Exceptions (alerts) | rules, list, resolve | list, filter, resolve | – | Working |
| Worker management | list, create | list, create, badge modal | – | Partial |
| Worker scheduling | list schedules | weekly grid | shift list | Partial (read-only) |
| Load labor scheduling | algorithm stub | – | – | Planned |
| Time clock / timesheets | queries are MySQL-only | timesheet page | clock in/out UI | Scaffolded |
| Maintenance issues | list works, writes broken | placeholder | – | Scaffolded |
| Settings | read-only | read-only list | hostname/theme | Partial |
| Reports & printables | – | placeholder, barcode/QR components | – | Planned |
| API docs (Swagger) | ✅ (incomplete list) | – | – | Working |

## 1. Authentication & access

- **Username/password login.** Passwords are hashed with Argon2id. Login issues a JWT that lasts 12 hours, stored in a `token` cookie and also returned in the body. The web app keeps the user object in `localStorage` and sends any 401 back to `/login`.
- **Logout** expires the cookie.
- **Roles.** `admin` can create and modify data: warehouses, storage, workers, loads, items and exception resolution. Everyone else has read-only access.
- **Badge login for the floor.** The mobile app scans a QR badge, takes a 4-digit PIN and sends a device id. The backend checks the user against `user_devices`. The backend route isn't registered yet, so the flow doesn't work end to end.

## 2. Warehouse & facility setup

- List warehouses with a flattened address summary. Open a warehouse to see its details and full address.
- Create a warehouse by name. Addresses, docks and layouts are entered in the DB only; there is no API for them.
- Storage spaces (shelves/bins) for each warehouse have a name, type, scan code, dimensions and temperature. They can be listed, viewed, created and updated through the API. The web storage page lists them, but its modal currently saves to the wrong endpoint.
- Docks exist in the schema and the seed data, and load scheduling uses them. They have no API or UI.

## 3. Partners (companies)

- List companies, filtered by type: carrier, vendor, customer or all. Each company comes with its address embedded. The data is read-only.

## 4. Item catalog & inventory

- **Items** (SKU master data) have UOM, dimensions, weight, temperature range, safety stock and reorder quantity, and preferred warehouse, vendor and storage region. Single create works. There is a bulk sync endpoint (`PATCH /items/`) meant for ERP integration, but it has a matching bug.
- **Inventory summary** shows, for each SKU, the total quantity, the number of lots and the earliest best-by date. It can be filtered by warehouse.
- **Lot drill-down** lists every lot for a SKU, with quantity, best-by date, pallet and storage location.

## 5. Shipping & receiving

- **Create a load** (admin, API only): load header, pallets and lots go into one transaction. The load type is RECEIVING, SHIPPING or TRANSFER, with an expected delivery time and a reference number. `samples/CreateLoad.json` has an example.
- **Automatic dock assignment** picks the first dock in the warehouse whose time window doesn't overlap another load. The estimated window is based on the number of pallets (10 minutes per pallet by default, at most 240 minutes). If every dock is busy, the system raises a "No dock available" exception.
- **Receiving/shipping board** (web): two side-by-side tables of incoming and outgoing loads showing date, time, dock, pallet count and reference. They refresh every 30 seconds. Clicking a load opens a modal that lists its pallets and lots.
- **Pallet scan:** look up a pallet on a load by scan code. The intended next step, "receive pallet" (mark its lots RECEIVED), currently fails.

## 6. Exceptions (operational alerts)

- A background rules engine runs every `POLLING_INTERVAL_MIN` minutes and raises de-duplicated exceptions for:
  - **Expired** lots (error) and lots **close to expiry** (warning, within `best_by_date_warning_days`).
  - **Overdue loads:** an inbound load still in transit, or an outbound load still at the dock, after its expected time.
  - **No dock available** when a load is created.
- **Exceptions page:** filter by warehouse, timeframe (not applied on the server yet) and status. Results are paged. Opening an exception shows its resolve actions. The only action today is "Manually resolved", with an optional note. Resolving records who resolved it, the action and the note.

## 7. Workforce

- **Workers** are users with a phone number, address, default warehouse, default shift (morning, swing or overnight) and skills. Admins can create a worker from any user who isn't one yet. The workers page lists them by warehouse with their badge information.
- **Badge/PIN management:** a modal shows a worker's badge QR code and sets a PIN. The backend update targets the wrong table, so setting the PIN fails.
- **Schedules:** a weekly grid shows which worker is on which shift each day, for one warehouse or all of them. Schedules are read-only; there is no create/edit UI or API.
- **Time clock:**
  - Mobile: clock in and out against the worker's current or next shift, with a configurable early-clock-in tolerance. This is currently broken.
  - Web timesheets: for each worker, each day's punches, with normal and overtime minutes (8 hours a day counts as normal) and total hours. The SQL is MySQL-only, so this fails on the SQLite branch.

## 8. Maintenance

- The schema supports facility issues with type, priority and status (OPEN, ASSIGNED, RESOLVED), plus assignment and resolution tracking. Listing works through the API. Create, assign and resolve have SQL errors. The web page is a placeholder.

## 9. Settings & configuration

- Per-warehouse key/value settings with a global fallback, readable through the API and shown on the Settings page. They can't be edited through the app.
- Mobile: the user can set the server hostname and theme. The values aren't persisted.

## 10. Developer experience

- Swagger UI at `/swagger-ui/` (partial coverage).
- A seed dataset (`migrations/seed/9000_demo_data.sql`, loaded when `SEED_DEMO_DATA=true`) with admin and demo users. All of them share the same development password hash.
- Agent-OS standards and commands, set up to support AI-assisted development.
