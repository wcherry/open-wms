# Roadmap: Group F — Labor and tasks

This roadmap covers the four Group F features of [features-proposed.md](../features-proposed.md#f-labor-and-tasks):
- Unified task management (P1)
- Labor productivity (P2)
- Gamification and feedback (P3): **not planned** (decision D4); workers keep personal progress on the handheld (F2)
- Labor planning (P3)

It sets the build order, what each step adds to the schema, API, web and mobile apps, how each is tested, and what "done" means. It follows the Group [A](group-a-outbound.md) to [E](group-e-slotting-space.md) roadmaps.

**Status (2026-12-18): Group F done**: F1, F2 and F3 (design.md §21.1–21.3), each shipped as its own PR at the user's request, ahead of Groups C, D and E. That changes D6, and the numbers: migrations **`0027`**, **`0028`** and **`0029`** (not 0037–0039); exceptions 31 and 32 keep their numbers (22–30 stay reserved for Group C); design.md §21 is "Labor and tasks". Not done yet (known-issues KI-93 to KI-100): yard moves (with Group D), Group E's travel cost and daily job, the nightly `labor_daily` table.

**Decisions (2026-12-14):** every decision in section 6 is made:
- **D1:** the next task is chosen by priority and lateness, then by proximity.
- **D2:** labor standards are historical by default, with engineered standards to override.
- **D3:** workers see their own numbers and supervisors their team's, and **idle workers raise an exception**.
- **D4:** **no gamification**: no leaderboards, goals or badges. Personal progress stays.
- **D5:** the old pick-task and move-task endpoints are **removed in the same PR**; the web and mobile apps move to the unified ones.
- **D6:** all of Group F ships in **one PR**.

## 1. Where we start

What exists today (design.md §12, §13.5, §15.8, §16.5, §16.6, §17.3, §17.6):

- **Some floor work is stored as tasks, some is worked out on the fly.**
  - `work_tasks` holds PICK tasks (one per pick, kept in step with picks by `sync_pick_tasks`), MOVE and REPLENISH tasks (§16.5, §16.6), and, once Group D lands, YARD_MOVE. Statuses OPEN → ASSIGNED → IN_PROGRESS → DONE, or SHORT / CANCELLED, with `assigned_to`, `priority`, `started_at` and `finished_at`.
  - RECEIVE, PUTAWAY and COUNT are **computed when asked for** (`mobile/work.rs::kind_sql`): pallets on docked receiving loads, received pallets not put away, and due counts. They have no id, no assignment and no times.
  - Move and replenish tasks have **their own queue** on the handheld, apart from "Get next task".
- **"Get next task"** (`GET /mobile/tasks/next`) takes kinds in a fixed order per role (receivers: receive, putaway, count, pick; pickers: pick first). A claimed pick is held for the user; other kinds aren't claimed, so two workers can be sent to the same pallet.
- **Supervisors can see and change picks only:** the Pick tasks tab (reassign, priority), the Moves page for move tasks. There is no one board of all work.
- **Counts are entered on the web.** The handheld has no count screen (KI-58).
- **Time is recorded twice, unconnected.** Punches (`timeclock`, linked to the shift assignment) say when someone was at work; task `started_at` and `finished_at` say when a pick or move was done. Nothing relates the two.
- **Workers** have a default warehouse, shift and job, and free-text `skills`. Schedules (§12, §13.5) assign workers to shifts 1–3 per day; the load schedule splits a shift's loads into units per worker.
- **There are no labor standards, productivity measures, goals or forecasts.**

## 2. Design principles

1. **Every piece of floor work is a stored task.** RECEIVE, PUTAWAY and COUNT join PICK, MOVE, REPLENISH and YARD_MOVE in `work_tasks`. Each is created and closed in the same transaction as the change that causes it, as picks already are. Then every task can be claimed, assigned, reprioritized and timed the same way.
2. **One queue, one claim.** The handheld asks for the next task and gets one claimed task of any kind it may do, chosen by one scoring function. Claiming is a conditional update, so no two workers get the same task.
3. **Measure work, not people's every move.** Productivity comes from task times and punches the system already has. No GPS, no keystroke tracking. Workers see their own numbers; supervisors see their team's, and are told when a worker on shift has been idle too long (decision D3).
4. **Standards are explicit and editable.** Each task kind has a standard time (a base plus per unit, per line, per distance). Productivity is earned standard time ÷ time worked, so different kinds of work compare fairly.
5. **Plans use the same standards.** Labor planning multiplies forecast work by the same standards, so the plan and the measure agree.
6. **One PR for the group** (D6), built and tested step by step.

## 3. Dependency order

```
F1 Unified tasks ──► F2 Labor productivity ──► F3 Labor planning ◄── Group D appointments, orders, E1 velocity
```

| Step | Feature | Depends on | Size* |
|---|---|---|---|
| F1 | Unified task management, with a mobile count screen | A3 `work_tasks`, B2 moves, B6 replenishment | L |
| F2 | Labor productivity | F1, §12 punches | M |
| F3 | Labor planning | F2; Group D appointments and E1 velocity improve it | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** F1 → F2 → F3, delivered as **one PR** (D6). F1 is P1 and the base of the rest.

**Numbers:** exception codes **31–32**, design.md **§21** "Labor and tasks (Group F)". Migrations: F1 **`0027_unified_tasks.sql`**, F2 **`0028_labor.sql`**, F3 **`0029_labor_plan.sql`** (they landed before Groups C, D and E).

## 4. Milestones

### F1. Unified task management

**Done (2026-12-17)**, as built: design.md §21.1. Differences from this plan: migration 0027; `GET /tasks/picks` and `GET /tasks/moves` keep the kind-specific lists for the Pick tasks tab and the Moves page; `PUT /tasks/workers/{id}` sets a worker's kinds and regions; a PUTAWAY task's suggested location is filled when the queue or the board is read; the event list adds HELD and RELEASED.

**Goal:** every piece of floor work is a task that supervisors can see, assign and reprioritize, handed out from one queue that interleaves work sensibly.

- **Schema** (migration `0037_unified_tasks.sql`):
  - `work_tasks` gets kinds **RECEIVE** (`pallet_id`, `load_id`), **PUTAWAY** (`pallet_id`, the suggested `to_storage_id`) and **COUNT** (`cycle_count_id`, `from_storage_id`).
  - `work_tasks.claimed_at`, `due_at` (from the load, order, wave cutoff or count date), `zone` (the storage region of its first location), `held` (a supervisor's pause).
  - `work_task_events`: `task_id`, `event` (CREATED, CLAIMED, STARTED, SKIPPED, PAUSED, RESUMED, REASSIGNED, REPRIORITIZED, DONE, SHORT, CANCELLED), `user_id`, `at`, `detail`. This is the time record F2 reads.
  - `worker_task_kinds`: per worker, the kinds they may be given (default: by role, as `order_for` does today), and `worker_zones`: the regions they work (none means all).
  - A backfill creates tasks for work already pending (docked pallets, received pallets, due counts) at migration time.
- **Task generation**, in the same transaction as the cause, like `sync_pick_tasks`:
  - RECEIVE: when a receiving load goes AT_DOCK or UNLOADING, one task per pallet with INCOMING lots; closed when the pallet is received.
  - PUTAWAY: when a pallet is received (not cross-docked or held for QC in a way that needs no move), one task with the suggested location; closed when it is put away.
  - COUNT: when a count is scheduled (by hand or by the rules engine); closed when it is submitted or cancelled.
  - Cancelling the cause cancels the task.
- **The queue** (`GET /mobile/tasks/next?warehouseId&kinds&zone`), for every kind:
  - Returns a task already claimed by the caller first; otherwise claims the best OPEN task the caller may do (their kinds and zones), with a conditional update.
  - **Scoring:** priority first; then lateness against `due_at`; then the role's kind order; then **interleaving**: distance from where the worker last finished a task to the task's start (Group E's travel cost when it exists, else same region before other regions). Decision D1.
  - A held task is never handed out. A skipped task goes back to OPEN for others, and the same worker doesn't get it again for `task_skip_minutes` (10).
  - Move tasks' separate queue (`/mobile/move-tasks/next`) is removed; the handheld asks this one with `kinds=MOVE,REPLENISH` (decision D5).
- **Supervisor control** (MANAGE_OPERATIONS):
  - `GET /tasks?warehouseId&kind&status&assignedTo&zone&due` lists live work in queue order, with age, due time and who has it.
  - `PUT /tasks/{id}/assign {userId | null}`, `/priority {priority}`, `/hold`, `/release`, and the same in bulk (`PUT /tasks/bulk {ids, action, …}`).
  - Kind-specific actions move under `/tasks`: `PUT /tasks/{id}/start`, `/confirm` (with the kind's body: a pick's scans and serials, a move's destination), `/short` (picks), `/cancel`, and `POST /tasks/moves` to ask for a move.
  - **The old endpoints are removed** (D5): `/pick-tasks/*`, `/inventory/move-tasks/*` and `/mobile/move-tasks/next`. The web pages and the handheld screens call the `/tasks` endpoints in the same PR.
  - `GET /tasks/workers?warehouseId` lists floor users on shift with their current task, how long they have been on it, and their queue.
- **Exception 31, `TASK_STALLED`** (entity TASK, level 1): a task IN_PROGRESS longer than `task_stalled_factor` (3) × its standard time (F2; until F2, `task_stalled_minutes`, 30). Actions 310 (return it to the queue) and 311 (reassign: offers the free workers).
- **Mobile:**
  - "Get next task" covers every kind: receive, putaway, pick, move, replenish, count, yard move, opening the existing screen for each.
  - A new **Count screen** (closes KI-58): scan the location, scan or choose each lot, enter the counted quantity (blind: the expected quantity is not shown), submit. Offline through `sendOrQueue`.
  - Start, Skip, Pause and Done are recorded as task events.
- **Web:** Operations → Tasks (`/tasks`): a board by kind and status (or a list), with filters, drag to reassign, priority and hold, the workers panel, and live updates (polling, as notifications do). The Pick tasks tab and the Moves page link to it.
- **Tests:**
  - Each cause creates and closes its task in the same transaction; the backfill creates the right tasks.
  - Two workers asking at once never get the same task.
  - Scoring: priority, lateness, role order and interleaving in that order; held, skipped and out-of-zone tasks are respected.
  - Bulk assign, priority and hold.
  - The count screen's submission matches the web's; offline replay.
  - The stalled exception and its actions.
- **Done when:** every kind of floor work appears on one task board, a supervisor can move any of it between workers, and the handheld hands out all of it from one button.

### F2. Labor productivity

**Done (2026-12-18)**, as built: design.md §21.2. Differences from this plan: migration 0028; no `labor_daily` table (measures are worked out on demand, KI-97); historical standards are a base time only (KI-98); `done_by`, `units`, `lines`, `distance_m` and `standard_id` on `work_tasks` besides the two times; team is the worker's default shift; no Performance tab on the worker's dialog (KI-99), My performance is on People → Labor; `GET /labor/me` for My day; the dashboard tiles and demo data from F1 came here.

**Goal:** know how productive each worker, team and kind of work is against a standard, and see who is doing what now.

- **Schema** (migration `0038_labor.sql`):
  - `labor_standards`: per warehouse (0 for all) and task kind: `base_seconds`, `per_unit_seconds`, `per_line_seconds`, `per_distance_seconds` (with Group E's travel cost), `source` (ENGINEERED or HISTORICAL), `effective_from`.
  - `work_tasks.standard_seconds` and `actual_seconds` (from its events, pauses excluded), set when it finishes.
  - `indirect_activities`: `user_id`, `activity` (from a list: MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK, OTHER), `started_at`, `ended_at`, `note`.
  - `labor_daily`: per worker and day (and warehouse, task kind): clocked seconds (from punches), direct seconds (task time), indirect seconds, tasks, units, lines, earned standard seconds. Built nightly by the daily job helper (Group E), and for today on demand.
- **Standards (decision D2):**
  - **Historical** standards are computed per kind from the median of the last `labor_history_days` (30) of finished tasks, refreshed weekly, as a starting point.
  - **Engineered** standards are entered by a manager and override them. Each change is dated, so past performance keeps the standard it was measured against.
- **Measures**, per worker, team (shift) and warehouse, by day, week and kind:
  - **Performance** = earned standard time ÷ direct time (100% means at standard).
  - **Utilization** = direct time ÷ clocked time; indirect and unaccounted time shown beside it.
  - Units, lines and tasks per hour; short picks and mispicks (refused scans) as a quality measure next to speed.
- **Live view:** who is clocked in, their current task or indirect activity, time on it against its standard, and time since their last task event.
- **Exception 32, `WORKER_IDLE`** (entity USER, level 1, decision D3): a worker clocked in, on shift, with no task in progress, no indirect activity and no task event for `worker_idle_minutes` (15, per warehouse; 0 turns it off). Breaks recorded as indirect activity don't count. One exception per idle spell; it closes itself when the worker starts a task or an activity.
  - Action 320 assigns them the top task they may do from the queue.
  - Action 321 records the time as an indirect activity (with the reason chosen).
- **API:** `GET /labor/live?warehouseId`, `GET /labor/performance?warehouseId&from&to&groupBy=worker|team|kind&userId`, `GET/PUT /labor/standards`, `POST /labor/indirect {activity}` and `PUT /labor/indirect/{id}/end` (floor work, for yourself), CSV on reports.
- **Permissions:** a worker sees only their own performance; MANAGE_WORKFORCE sees everyone's and edits standards.
- **Web:** People → Labor (`/labor`): the live view, performance tables and trends, standards editor. The worker's page gets a Performance tab.
- **Mobile:** an "Indirect work" button (choose an activity; it ends when the next task starts), and "My day": tasks, units, performance so far and a short end-of-shift summary. This personal feedback is what remains of gamification (D4).
- **Tests:**
  - Standard and actual seconds for each kind, with pauses excluded.
  - Historical standards from a known history; engineered override; past days keep their standard.
  - Daily totals reconcile: clocked = direct + indirect + unaccounted.
  - A worker can't read another's performance; a supervisor can.
  - The idle exception fires after the threshold, not during breaks or indirect activities, closes when work starts, and its actions work.
- **Done when:** a supervisor can see each worker's performance and utilization for any day, and who is doing what right now.

### F3. Labor planning

**Done (2026-12-18)**, as built: design.md §21.3. Differences from this plan: migration 0029 holds only settings (`labor_forecast_days`, `labor_plan_utilization`, `shift_break_minutes`); no `labor_forecasts` table, the plan is worked out on each request (KI-100); inbound from expected times until Group D's appointments, no replenishment forecast until Group E's velocity (the baseline covers both); packing not counted; the expected utilization is a setting with the last four weeks' actual shown beside it.

**Goal:** know how many hours of each kind of work a shift will need, against the hours scheduled, before the shift starts.

- **Schema** (migration `0039_labor_plan.sql`): `labor_forecasts`: warehouse, date, shift, task kind, forecast units, lines and tasks, required hours, scheduled hours, computed at.
- **Forecast work**, per shift for the next `labor_forecast_days` (7):
  - **Inbound:** pallets and lines on receiving loads expected in the shift (from Group D's appointments when booked, else expected delivery), with receive and putaway tasks.
  - **Outbound:** lines and units on orders due to ship in or after the shift (by requested ship date and wave cutoffs), with pick and pack work.
  - **Replenishment:** from Group E's velocity, the expected refills.
  - **Counts:** due counts.
  - **Baseline:** the same weekday's average over the last 4 weeks, for work not yet known (orders still to come), as a separate line.
- **Required hours** = forecast work × the standards (F2) ÷ the expected utilization (from F2's history, default 85%).
- **Scheduled hours** = the workers on each shift (§12) × the shift length, less breaks, by the kinds they can do (F1).
- **The plan view:** per day and shift, required against scheduled hours by kind, the gap in hours and in people, and a what-if (add or move workers, change utilization).
- **API:** `GET /labor/plan?warehouseId&from&to`, recomputed hourly and on demand.
- **Web:** People → Shift schedule gets a "needed vs scheduled" row per shift, and People → Labor a Plan tab.
- **Tests:** forecast from known loads, orders and history; required hours from standards; scheduled hours from assignments; the gap and the what-if.
- **Done when:** a supervisor can see, for each of the next seven days' shifts, how many people the work needs against how many are scheduled.

## 5. Cross-cutting work

- **Permissions:** the task board and reassigning need MANAGE_OPERATIONS. Standards, other workers' performance, idle exceptions and the plan need MANAGE_WORKFORCE. Indirect activities and one's own performance are floor work.
- **Exception codes:** 31 `TASK_STALLED` (actions 310, 311), 32 `WORKER_IDLE` (actions 320, 321).
- **Daily jobs:** F2's nightly totals and weekly historical standards use the daily job helper from Group E.
- **Compatibility (D5):** `/pick-tasks/*`, `/inventory/move-tasks/*` and `/mobile/move-tasks/next` are removed in this PR. Handhelds running an older app build will fail on picks and moves, so the server and the mobile app are released together, and a new `GET /api/version` gives the server's version and the oldest mobile app build it accepts. The app checks it at login and asks to be updated when it is too old.
- **Routes and docs:** new routes in `swagger.rs` and `src/tests/cleanup.rs`; regenerate the clients; per step a design.md §21.x, `feature-index.md`, `architecture.md` (tasks as the one model of floor work), `known-issues.md` (close KI-58), `features-proposed.md`, `ERD.md`.
- **Navigation:** Tasks in a new Operations section, or in Orders (decision for the nav, not the data); Labor in People.
- **Demo data:** standards per kind, two weeks of finished tasks and punches for the demo workers, and a week of forecast inputs.
- **Dashboard:** open tasks by kind and age, workers on shift, busy and idle, today's performance, tomorrow's staffing gap.
- **Performance:** scoring every OPEN task on each request is too slow for a large queue. Pre-filter by kind, zone and the top N by priority and due time, then score those.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | Interleaving | **Priority and lateness first, then proximity**, with the proximity weight as a setting (0 turns it off). |
| D2 | Where labor standards come from | **Historical by default, engineered to override.** |
| D3 | What productivity data is visible, and to whom | **Workers see their own; supervisors (MANAGE_WORKFORCE) see their team's; idle workers raise exception 32.** Check local labor rules before enabling individual tracking in some regions. |
| D4 | Gamification | **None**: no leaderboards, goals or badges. Workers keep their own progress and end-of-shift summary on the handheld. The features-proposed row is closed as not planned. |
| D5 | The old task endpoints | **Removed in the same PR**, with the web and mobile apps moved to `/tasks`, and an app version check at login. |
| D6 | Delivery | **One PR** for all of Group F, built and tested step by step in the order F1 → F2 → F3. |

## 7. Risks

- **Turning computed work into stored tasks** (RECEIVE, PUTAWAY, COUNT) touches receiving, putaway, QC, cross-docking and counts. A cause that doesn't create or close its task leaves ghost or missing work. Test every path, and add a consistency check (like the ledger balance check) that compares tasks with the work that should exist.
- **Measuring people.** Productivity numbers and idle alerts can be misused or break local labor law (some regions restrict individual performance monitoring). Keep visibility to the worker and their supervisor, let a warehouse turn idle alerts off, measure quality alongside speed, and document what is recorded.
- **Removing endpoints breaks older handhelds.** Release the server and app together, and rely on the version check at login.
- **Bad standards make bad numbers.** Historical medians bake in today's habits; a kind with few tasks gives noisy standards. Require a minimum number of tasks before a historical standard is used, and show its sample size.
- **Forecasts are only as good as the data.** Orders not yet received can't be counted; the baseline line makes that visible instead of hiding it.
- **Mobile scope.** F1 adds a count screen, changes "Get next task" for every kind and moves picks and moves to `/tasks`; F2 adds indirect work and My day. Each needs MockClient widget tests and offline replay where queued.
