# Roadmap: Group H — Analytics and reporting

This roadmap covers the two Group H features of [features-proposed.md](../features-proposed.md#h-analytics-and-reporting):
- Standard warehouse KPIs (P2)
- Report builder and exports (P3), split here into scheduled reports (H2) and access for BI tools (H3)

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It follows the Group [A](group-a-outbound.md) to [F](group-f-labor-tasks.md) roadmaps. Group G (3PL) is not planned.

**Status (2026-12-24): Group H done**: H1–H3 built in one PR (design.md §22; known issues KI-129 to KI-133). See [As built](#as-built) for where it differs. **Decisions (2026-12-14):** every decision in section 6 is made:
- **D1:** KPI definitions as proposed in H1.
- **D2:** KPIs are **computed live** from the records on every request; nothing is stored per day.
- **D3:** the report builder is **saved views** of registered reports.
- **D4:** scheduled reports go to **users of the tenant only**.
- **D5:** BI tools read through a **read-only API key over documented `rpt_` views**; direct database access waits for the Postgres port.
- **D6:** all of Group H ships in **one PR**.

## 1. Where we start

What exists today (design.md §14.4, §14.5, §15.5, §15.9, §16.3, §16.10):

- **The dashboard shows counts for now**, not measures over time (`GET /dashboard`): open exceptions, today's loads (completed, open, late), docks in use, stock and expiry, low stock, putaway backlog, workers on shift and clocked in, counts due, upcoming loads. It refreshes every minute.
- **Reports** are separate endpoints, each with its own CSV: inventory valuation, cost of goods shipped, adjustments, timesheets, and the ledger export. Groups C to F add returns, vendor returns, receipt accuracy, on-time arrival, ABC, space and labor reports. There is no common shape, no saving of filters and no scheduling.
- **The data for the standard KPIs is already recorded:**
  - load arrival (`actual_delivery`, gate check-in) and putaway (PUTAWAY ledger rows), for dock-to-stock time;
  - order creation, requested ship date and ship confirmation (`orders`, `orders_history`, SHIP rows), for order cycle time and on-time shipment;
  - picks with task times (§17.3, and Group F's events), for pick rate;
  - counts and their variances (§14.6), for inventory accuracy;
  - ordered against shipped quantities per line, for fill rate;
  - short picks, adjustments and, after Group C, returns with reason WRONG_ITEM, for order accuracy.
- **Time zones:** warehouses have a time zone (§15.9), but some "today" logic still uses the UTC date (KI-43). Daily measures must use the warehouse's day.
- **Integrations** can read the API with API keys (§15.5), each with a role. There is no read-only reporting scope, and no stable views meant for BI tools.
- **Email** is sent through SMTP (`lettre`) for notifications; Group D adds emails with attachments (receipt reports to vendors).
- **Group E adds a daily job helper** in the rules engine loop (`job_runs`), used by its nightly ABC run and space snapshots.

## 2. Design principles

1. **One definition per KPI, in code, shown to users.** Each KPI has a name, a formula, a unit, a direction (higher or lower is better) and the records it is computed from. The UI shows the definition next to the number, so people agree on what it means.
2. **KPIs are computed live from the records** (decision D2), for any range and grain, with day boundaries in the warehouse's time zone, not UTC. Nothing is stored per day, so a value always reflects the records as they are now: a corrected record changes past values.
3. **Every number can be drilled into.** A KPI value links to the records behind it (the late orders, the counts with variances).
4. **Reports share one shape.** A report is a registered definition: parameters, columns, a query and a permission. Then any report can be exported, saved with filters and scheduled the same way, including the ones Groups C to F add.
5. **Data leaving the system is deliberate.** Scheduled emails go to users of the tenant only; BI access uses read-only keys over documented views.
6. **One PR for the group** (D6), built and tested step by step.

## 3. Dependency order

```
H1 KPIs ──► H2 Scheduled reports & saved views ──► H3 BI access
              (reports registry)                     (reporting views)
```

| Step | Feature | Depends on | Size* |
|---|---|---|---|
| H1 | Standard warehouse KPIs with trends and targets | A6, B1, §14.6 counts; F1/F2 for pick rate | M |
| H2 | Report registry, saved views and scheduled reports by email | H1; Group D's email with attachments | M |
| H3 | Reporting views and read-only access for BI tools | H2's registry | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** H1 → H2 → H3, delivered as **one PR** (D6).

**Numbers** (assuming Groups C to F land first; renumber otherwise): exception code **33**, migrations **`0040`–`0042`**, design.md **§22** "Analytics and reporting (Group H)".

## 4. Milestones

### H1. Standard warehouse KPIs

**Goal:** the standard measures of a warehouse's performance, per warehouse and day, with trends, targets and drill-down.

- **The KPIs** (decision D1 for the exact definitions):

  | KPI | Definition | From |
  |---|---|---|
  | Dock-to-stock time | Median hours from a receiving load's arrival to the putaway of each pallet on it | `actual_delivery`, PUTAWAY rows |
  | Receipt accuracy | Lines received as expected ÷ lines received | Group D's receipt lines |
  | Order cycle time | Median hours from order creation to ship confirmation | `orders`, SHIP rows |
  | On-time shipment | Orders shipped on or before the requested ship date ÷ orders shipped | orders, loads |
  | Fill rate (line) | Order lines shipped complete on the first shipment ÷ order lines shipped | order lines, picks |
  | Fill rate (unit) | Units shipped on the first shipment ÷ units ordered | order lines |
  | Order accuracy | Orders shipped with no short pick, no mispick and no WRONG_ITEM return ÷ orders shipped | tasks, Group C |
  | Pick rate | Lines (and units) picked per direct labor hour | Group F's task times |
  | Inventory accuracy (locations) | Counted locations with no variance ÷ counted locations | cycle counts |
  | Inventory accuracy (units) | 1 − absolute unit variance ÷ units counted | cycle count lines |
  | Appointment on-time | Arrivals within the grace period ÷ arrivals | Group D |
  | Space utilization | Positions used ÷ capacity at the day's snapshot | Group E |

  A KPI whose source isn't built yet (Groups C to F) is listed as unavailable, not zero.
- **Schema** (migration `0040_kpis.sql`): `kpi_targets` only: per warehouse (0 for all) and KPI, a target and a warning threshold. Plus the indexes the KPI queries need (below).
- **Calculation (D2: live):**
  - Each KPI is one query over its source records for a warehouse, a range and a grain (day, week or month), grouped by the warehouse's local day.
  - It returns the numerator and the denominator per bucket, so a week or a month is computed from its records, never by averaging days. Medians are computed over the bucket's records.
  - A range is limited to 13 months per request. Answers are cached in memory for `kpi_cache_seconds` (60) per warehouse, range and grain, so the dashboard's refresh doesn't recompute them every minute; the cache is not a store and is lost on restart.
  - Indexes: loads by (warehouse, `actual_delivery`), orders by (warehouse, shipped time), ledger PUTAWAY and SHIP rows by (warehouse, `created_at`) (already there), counts by (warehouse, submitted time).
- **Exception 33, `KPI_BELOW_TARGET`** (entity KPI, level 1): once a day, after the warehouse's day ends, the rules engine computes the day just ended for each KPI with a target, and raises this when it is worse than the warning threshold. Once per KPI and day; manual resolution only; off unless a target is set.
- **API:**
  - `GET /kpis?warehouseId&from&to&grain=day|week|month` gives each KPI's values and targets.
  - `GET /kpis/{kpi}/definition`, and `GET /kpis/{kpi}/records?warehouseId&day` (the drill-down: the records behind the value).
  - `GET/PUT /kpis/targets` (MANAGE_SETTINGS).
- **Web:**
  - Reports → KPIs (`/kpis`): a tile per KPI (today, last 7 days, against target, a sparkline), a trend chart with day, week or month, and the definition. Clicking a value opens the drill-down.
  - The dashboard gets a KPI row (the KPIs the warehouse has set targets for).
- **Tests:**
  - Each KPI from a known set of records, including empty days (no value, not zero) and the warehouse's day boundary in a zone far from UTC.
  - Weekly and monthly values from numerators and denominators.
  - The drill-down's records add up to the value.
  - Correcting a record changes the past value (live, D2); the cache expires.
  - A range over 13 months is refused (400).
  - The target exception fires once per day.
- **Done when:** a manager can see each standard KPI for any warehouse and period, against a target, and click through to the records behind it.

### H2. Report registry, saved views and scheduled reports

**Goal:** every report can be filtered, saved, exported and sent by email on a schedule.

- **Report registry** (code, not a table): each report is registered with its id, name, permission, parameters (warehouse, date range, others), columns (name, type, format) and a query that returns rows.
  - The existing reports (valuation, cost of goods shipped, adjustments, timesheets, the ledger) and those from Groups C to F and H1 move into it. Their current endpoints stay and call the registry.
  - `GET /reports` lists the reports the caller may run. `GET /reports/{id}/run?params&format=json|csv|xlsx` runs one.
- **Saved views** (decision D3: not a free-form report builder):
  - `report_views` (migration `0041_report_views.sql`): a report, chosen parameters, chosen and ordered columns, sorting, a name, the owner, and whether it is shared with the tenant.
  - `GET/POST/PUT/DELETE /report-views`. A shared view can be run by anyone with the report's permission.
- **Schedules:**
  - `report_schedules`: a view, a format (CSV or XLSX), a frequency (daily, weekly on a weekday, monthly on a day) and a time in the warehouse's time zone, recipients, `active`, last run and its result.
  - Recipients are users of the tenant (decision D4). Each recipient must have the report's permission when it runs; the report runs with the schedule owner's permission and is sent only to recipients who may see it.
  - The daily job helper runs due schedules; each run is recorded (`report_runs`: when, rows, recipients, status, error).
  - The email carries the file as an attachment (up to `report_attachment_max_mb`, 10; larger reports send a link to download it once, valid for 7 days).
- **Web:** Reports becomes a list of reports and saved views. Each report page has filters, column choice, Save view, Export and Schedule. My schedules lists the caller's schedules with their last run.
- **Tests:**
  - Every registered report runs with its parameters and matches its old endpoint's output.
  - Saved views keep columns and filters; shared views respect permissions.
  - A due schedule runs once, in the warehouse's time zone; recipients without permission are skipped and the run says so; failures are recorded and retried once.
  - Large reports send a download link that expires.
- **Done when:** any report can be saved with its filters and emailed on a schedule to the people who may see it.

### H3. Access for BI tools

**Goal:** let a BI tool (Power BI, Tableau, Metabase, a spreadsheet) read warehouse data without reaching into the application tables.

- **Reporting views** (migration `0042_reporting_views.sql`): documented SQL views with stable names and columns, prefixed `rpt_`:
  - `rpt_inventory` (lots on hand with item, location, status, holds, cost), `rpt_ledger` (the ledger with names), `rpt_orders` and `rpt_order_lines`, `rpt_shipments`, `rpt_receipts`, `rpt_tasks` (from Group F), `rpt_items`, `rpt_locations`.
  - KPIs aren't a view (they are computed live, D2): a REPORTING key can also call `GET /reporting/kpis?warehouseId&from&to&grain`, which returns the same values as H1.
  - Each view's columns are listed in a new `agent_docs/reporting-views.md`; a test fails when a view's columns change without updating it. Columns may be added, never renamed or removed without a new view name.
- **Read access** (decision D5):
  - A new API key scope, **REPORTING**: the key can read `GET /reporting/{view}?filters&since&page&format=json|csv` and nothing else. MANAGE_INTEGRATIONS creates it.
  - Incremental reads: views with an `updated_at` or `created_at` accept `since`, so a BI tool pulls only what changed.
  - Large pages are streamed; a limit per page (10,000 rows) and per key and minute protects the warehouse's database.
  - An OData-style metadata endpoint (`GET /reporting/$metadata`) lists views and columns, so tools can discover them.
- **Direct database access** comes after the Postgres port (KI-60, Group J): a read-only database role over the same `rpt_` views, or a read replica. It isn't offered on SQLite, where a reader would lock the database the app writes to.
- **Web:** Admin → Integrations gets Reporting keys (create, revoke, last used) and a link to the view documentation.
- **Tests:**
  - Every view returns rows on the demo data with the documented columns.
  - A REPORTING key reads views and is refused (403) everywhere else; other keys can't read `/reporting`.
  - `since` returns only changed rows; paging and limits work.
- **Done when:** a BI tool can be pointed at OpenWMS with a read-only key and build dashboards from documented views.

## 5. Cross-cutting work

- **Permissions:** KPIs are visible to any login (values in money need VIEW_FINANCIALS). Targets need MANAGE_SETTINGS. Each report keeps its own permission in the registry. Reporting keys need MANAGE_INTEGRATIONS.
- **Exception codes:** 33 `KPI_BELOW_TARGET`.
- **Daily jobs:** H1's target check and H2's schedules use the daily job helper from Group E. If H is built before E, H builds the helper.
- **Time zones:** every daily boundary uses the warehouse's time zone (§15.9). Fix the remaining UTC "today" logic (KI-43) as part of H1, since KPIs depend on it.
- **Routes and docs:** new routes in `swagger.rs` and `src/tests/cleanup.rs`; regenerate the clients; per step a design.md §22.x, `feature-index.md`, `architecture.md` (the report registry and the reporting views), `known-issues.md`, `features-proposed.md`, and the new `reporting-views.md`.
- **Charts:** KPI tiles and trends follow one chart style in light and dark modes (the Floor Ready theme's tokens).
- **Demo data:** enough history (from Group E's and F's seeds, or a new one) for 90 days of KPIs.
- **Performance:** every KPI is computed live (D2), so each KPI query must run in under 200 ms for a year of a busy warehouse's data. Time them on a large generated data set and add indexes before release.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | KPI definitions | **As in the H1 table:** on-time against the requested ship date, medians for times, fill rate on the first shipment. Warehouses set targets, not formulas. |
| D2 | How KPIs are computed | **Live from the records on each request**, with a short in-memory cache. No daily table; past values follow corrections to the records. |
| D3 | How far the "report builder" goes | **Saved views of registered reports** (filters, columns, sorting), not a free-form query builder. |
| D4 | Who scheduled reports can go to | **Users of the tenant only**, checked against the report's permission at each run. |
| D5 | How BI tools read data | **A read-only REPORTING API key over documented `rpt_` views, plus live KPIs**; direct database access after the Postgres port. |
| D6 | Delivery | **One PR** for all of Group H, built and tested step by step in the order H1 → H2 → H3. |

## 7. Risks

- **Disagreement about definitions** makes KPIs worthless. Show each definition in the UI and keep it in one place in code; record changes in the design doc. Because values are live, a changed definition changes history too: note the date of each change on the KPI page.
- **Live queries get slower as history grows.** Long ranges over a busy warehouse's ledger can be slow on SQLite. The 13-month limit, the cache and the indexes keep it in bounds; if not, stored daily values can be added later without changing the API.
- **Sources built later.** Several KPIs depend on Groups C to F. Show them as unavailable until their data exists, never as zero.
- **Data leaving by email.** A schedule can keep sending after someone changes role. Check permission at each run, not when the schedule is made.
- **BI load on SQLite.** A BI tool polling large views can slow the app. Paging, per-key limits and `since` keep reads small; direct access waits for Postgres.
- **View stability.** BI dashboards break when columns change. The documentation test and the "add, never rename" rule protect them.

## As built

Built 2026-12-24 in the order H1 → H3, in one PR (D6). design.md §22 describes it; this section lists where it differs from the plan above.

- **Numbers:** migrations `0041_kpis.sql` (targets, indexes, `kpi_cache_seconds`), `0042_report_views.sql` (views, schedules, runs, downloads, `report_attachment_max_mb`), `0043_reporting_views.sql` (the nine `rpt_` views, `reporting_requests_per_minute`). Exception **34 KPI_BELOW_TARGET** (33 was taken by Group C's recall notice). Role **reporting**, for API keys only.
- **KPIs:** 13, with receipt accuracy and appointment on-time added to the plan's list, and fill rate and inventory accuracy each by lines/locations and by units. Order accuracy is short picks and WRONG_ITEM returns (KI-132). The cache is in memory per process (KI-130).
- **Relative dates** in report parameters (`today-N`, `month_start`, …) were added so a saved view can be scheduled.
- **XLSX** through the `rust_xlsxwriter` crate (no default features).
- **Recipients** are picked from `GET /report-schedules/recipients`, which gives names and whether each may see the report, never email addresses, so the schedule dialog works without MANAGE_USERS.
- **Not built:** streaming of reporting pages (KI-129); a 90-day KPI demo seed (KI-131).
- **Charts:** `TrendChart` takes a unit, a maximum and a target line, for hours and rates as well as percentages.
- **Tests:** `src/tests/kpis.rs` (every KPI from fixed records, days and weeks, the time zone, targets and exception 34), `src/tests/report_library.rs` (every report runs and exports; views, schedules, skipped recipients, downloads, due runs, the retry), `src/tests/reporting.rs` (the key's reach, other keys, the rate limit, and the views against `reporting-views.md`); web `analytics.test.tsx`; e2e `journeys/analytics.spec.ts` (a target set on the KPI page, a library report saved, scheduled and emailed through Mailpit, a reporting key's reach).
- **Reports page:** the report library is now its first tab, so a link to a tab the user may not open lands there.

