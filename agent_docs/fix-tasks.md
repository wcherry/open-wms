# Fix Task List

An ordered list of work to fix the problems in [known-issues.md](known-issues.md). The `KI-n` numbers refer to that document. Work top to bottom: later tasks depend on earlier ones. Tick the box when a task's **Done when** condition is met.

**Why this order:**
1. **Foundation first.** A schema that rebuilds from scratch, plus a test harness, means every later fix can be checked by a test instead of by hand.
2. **Broken user flows next.** They are the core value of the app.
3. **Security before anyone deploys it.**
4. **Data correctness, then robustness, then cleanup.**

---

## Phase 1: Foundation

- [x] **T1. Make the SQLite schema rebuild from scratch** (KI-36)
  - Port `sql/sqlite/0001_schema.sql` to valid SQLite. Remove `UNSIGNED`, `CREATE TABLE … SELECT`, `ALTER … FIRST` and `default(uuid())`. Rewrite the `pallets_history` triggers in SQLite syntax or drop them.
  - Make it match the columns in `temp.db`.
  - **Done when:** `sqlite3 new.db < schema.sql && sqlite3 new.db < 9000_data.sql` runs without errors.

- [x] **T2. Adopt `sqlx migrate`** (KI-37)
  - Move the schema and seed scripts into `migrations/`. Run them at startup or through `sqlx migrate run`.
  - **Done when:** a fresh checkout can create the DB with one command, and the README says so.

- [x] **T3. Add a backend test harness** (KI-41)
  - Write `#[actix_web::test]` tests against an in-memory SQLite pool, built from the migrations and seeded.
  - Add a helper that logs in as `admin` and as a regular user.
  - **Done when:** `cargo test` runs one passing smoke test (for example `GET /api/warehouses`).

- [x] **T4. Add a failing smoke test for each broken endpoint**
  - Cover every endpoint marked ❌ or 🔌 in [feature-index.md](feature-index.md).
  - **Done when:** the tests exist and fail. Phase 2 makes them pass.
  - They live in `src/tests/broken_endpoints.rs`, each `#[ignore]`d with its task, so `cargo test` stays green. Run them with `cargo test -- --ignored`.

- [x] **T5. Commit sqlx offline data and fix the Docker build** (KI-37)
  - Run `cargo sqlx prepare` and commit `.sqlx/`.
  - **Done when:** `docker build .` succeeds without a live DB.

## Phase 2: Fix broken user flows (P1)

Most tasks here have a known-failing test in `src/tests/broken_endpoints.rs` (its `#[ignore]` reason names the task). A task is done when that test passes: delete its `#[ignore]` line in the same change.

- [x] **T6. Decide on one punch model and one schedule model** (KI-20). *This is a decision; record it in `design.md`.*
  - Punches: use `timeclock`, or use `shift_workers` with nullable clock columns.
  - Schedules: use `shifts` + `shift_workers`, or use `schedules`.
  - T8 to T10 depend on this decision.
  - **Decided** ([design.md §12](design.md#12-decision-one-punch-model-and-one-schedule-model-t6-ki-20)): punches in `timeclock`, linked to their assignment by a nullable `shift_worker_id`; schedules in `shifts` + `shift_workers`, and `schedules` is dropped; clock-in requires a shift.

- [x] **T7. Register the badge login route** (KI-1)
  - File: `src/auth/mod.rs` `configure()`. Add `.service(pin_login_handler)`.
  - **Done when:** `POST /api/pin/login` with seeded badge data returns a token.

- [x] **T8. Fix the mobile worker queries** (KI-2, KI-5)
  - First apply the T6 model in one change (design.md §12): add migration `migrations/0003_*.sql` with the target schema, and move `GET /api/schedules` (`warehouses/service.rs`) onto `shifts` + `shift_workers`, keeping its JSON shape. Read clock state from `timeclock`, and make `clock_in`/`clock_out` write `timeclock` instead of `shift_workers`. Then run `cargo sqlx prepare`, because the `query!` macros change.
  - File: `src/mobile/service.rs`.
  - Change `worker_shifts` to `shift_workers`.
  - Select the current or next shift, not just the first one in the list.
  - Change `date('now - 8 hours')` to `datetime('now','-8 hours')`.
  - **Done when:** `GET /mobile/worker` and `GET /mobile/worker/shifts` return seeded data.

- [x] **T9. Fix the clock in/out logic** (KI-3)
  - The early clock-in check is backwards. Change it to `now >= shift_start - max_early_clock_in_min`.
  - Use `max_early_clock_out_min` for clock-out.
  - Apply the clock-in/out rules in design.md §12: require a shift, refuse a second open punch, and link each punch to its `shift_worker_id`.
  - **Done when:** tests pass for on time, too early and late, for both IN and OUT.

- [x] **T10. Finish the mobile timecard** (KI-4)
  - Register `get_worker_timecard`.
  - Implement `map_timeclocks_to_punch`.
  - **Done when:** a worker's punches for the week come back grouped by day.

- [x] **T11. Fix the timesheets query** (KI-6)
  - File: `src/workers/service.rs`.
  - Replace `TIMESTAMPDIFF` with a `julianday` calculation in minutes.
  - **Done when:** the web `/timesheets` page shows the seeded punches with normal and overtime totals.

- [ ] **T12. Fix setting a badge PIN** (KI-9)
  - File: `src/warehouses/service.rs` `update_pin`.
  - Upsert into `user_devices` by `user_id`, storing the PIN hashed with `auth::service::hash_secret` (T21: PINs are Argon2 hashes).
  - **Done when:** the PIN set in the web Workers modal works for the T7 login.

- [ ] **T13. Fix receiving a pallet** (KI-8)
  - File: `src/loads/service.rs`. Change `SET lots.updated_by` to `SET updated_by`.
  - **Done when:** `PUT /load/{id}/receive/{palletId}` marks the pallet's lots `RECEIVED`.

- [ ] **T14. Fix the maintenance queries** (KI-7)
  - File: `src/maintenance/service.rs`.
  - Rewrite create, assign and resolve, preferably with `query!` so they are checked at compile time.
  - Return `rows_affected`.
  - **Done when:** an issue can go OPEN → ASSIGNED → RESOLVED through the API.

- [ ] **T15. Make the storage modal save to the storage endpoint** (KI-10)
  - File: `client/frontend/src/StorageDetailsModal.tsx`.
  - POST for a new location, PUT for an edit, to `/api/warehouse/{id}/storage[/{sid}]`.
  - **Done when:** creating and editing a storage location works from the UI.

- [ ] **T16. Fix the health check** (KI-11)
  - File: `src/main.rs`. Remove the unused path parameter and run `SELECT 1` against the DB.
  - **Done when:** `GET /healthcheck` returns 200, or 503 when the DB is down.

## Phase 3: Security

- [x] **T17. Restrict CORS** (KI-21)
  - Allow only origins listed in a new `ALLOWED_ORIGINS` environment variable.
  - **Done when:** a request from an origin not in the list is rejected.

- [x] **T18. Harden the login cookie and the token lifetime** (KI-22, KI-26)
  - Set the cookie `HttpOnly`, `Secure` (configurable for local dev) and `SameSite=Lax`.
  - Use `JWT_EXPIRED_IN` and `JWT_MAXAGE` instead of the hard-coded values.
  - Parse the `Authorization` header safely.
  - Stop storing the token in the web client.

- [x] **T19. Fix login error handling** (KI-23)
  - Return a generic "invalid credentials" message for both an unknown user and a wrong password.
  - Users without a password should be rejected without crashing the server.

- [x] **T20. Add missing role checks** (KI-24)
  - Require admin for `/register`.
  - Add role checks to the maintenance writes and to pallet receive and scan.
  - **Done when:** tests show a non-admin user gets 403 on each of these.
  - **Decided:** receive, scan and creating a maintenance issue are allowed for admins and for users with a worker record; assigning and resolving issues and `/register` are admin-only. Every admin check now returns 403.

- [x] **T21. Protect badge PIN login** (KI-25)
  - Rate-limit attempts and lock out after repeated failures.
  - Write login events to `auth_events`.
  - Hash PINs, or at least store them as their own column type.

- [ ] **Standing rule:** `.env` and any secrets stay out of git. Check `.gitignore` in every task that touches configuration.

## Phase 4: Data correctness

- [x] **T22. Fix the pallet count** (KI-12)
  - Count pallets from `pallets.load_id`, and drop the unused `load_pallets` table (or fill it).
  - **Done when:** `/loads` shows real pallet counts, and dock time windows use them.

- [x] **T23. Fix the bulk item sync** (KI-13)
  - File: `inventory::sync_items`. Build a proper `IN` list, or use one query per SKU.
  - **Done when:** syncing a mix of new and existing SKUs creates and updates the right rows, with no duplicates.

- [x] **T24. Fix storage updates** (KI-14)
  - Return the real id after an update.
  - Save `storage_region` on both create and update.

- [x] **T25. Fix dock assignment** (KI-15)
  - Run it inside the load's transaction.
  - Fix the overlap check so it is symmetric.
  - Write the "no dock available" exception after the transaction commits.
  - Add tests for adjacent and overlapping loads.

- [x] **T26. Fix the companies crash** (KI-19)
  - Handle companies with no address and an empty id list without panicking.

- [x] **T27. Fix the exception list and codes** (KI-18)
  - Return a real total count in `x-total_count`.
  - Apply the `timeframeId` filter.
  - Add an exception-code enum and give "no dock" its own code.
  - Set `created_by` on new exceptions.
  - Deduplicate with a targeted query instead of fetching every NEW exception.

- [x] **T28. Guard the unfinished scheduling and putaway code** (KI-16, KI-17)
  - Point `build_schedule_for_loads` at `shifts` + `shift_workers` (it queries a `schedule` table, and `schedules` is gone after T8). `ScheduleLoad.schedule_id` becomes a `shift_worker_id`.
  - Prevent division by zero when there are no workers.
  - Replace `todo!()` with an error until putaway is implemented.

## Phase 5: Robustness

- [ ] **T29. Return 400 for bad query parameters** (KI-28). Replace each `.expect()` on request input with a 400 response.
- [ ] **T30. Fix the polling interval setting** (KI-29). Use the same environment variable name in `.env` and `config.rs`, and add it to `.env.example`.
- [ ] **T31. Allow settings to reload** (KI-30). Wrap the settings cache in `RwLock`, and add an admin reload endpoint or refresh on a timer.
- [ ] **T32. Fix page refresh in the web app** (KI-31). Serve `index.html` for unknown non-`/api` paths.

## Phase 6: Cleanup & consistency

- [ ] **T33. Remove the duplicate storage code** (KI-32). Delete the storage handlers, services and struct from `warehouses/`.
- [ ] **T34. Complete the Swagger docs** (KI-33). Register every handler in `swagger.rs` and fix the wrong paths and descriptions.
- [ ] **T35. Use one error format** (KI-34). Use `{status, message, code}` for all errors, including auth failures and plain-string responses.
- [ ] **T36. Make route names plural** (KI-35). Add the plural routes, keep the singular ones as deprecated aliases, and update the clients.
- [ ] **T37. Finish moving the frontend to MUI v5** (KI-38). Remove `@material-ui/*` and fix `NavItem` active styling. This overlaps with GitHub issue #1.
- [ ] **T38. Remove hard-coded values from the mobile app** (KI-39). Persist the server hostname, and use a real device id from the platform.
- [ ] **T39. Clean up the repo** (KI-40). Do this after T2 and T5, so builds no longer need `temp.db`.
  - Stop tracking `client.tar` and `temp.db` (`git rm --cached`).
  - Add `.DS_Store`, `*.db` and `client/mobile/build/` to `.gitignore`.
  - Keep `.env` ignored.

---

## Progress

| Phase | Tasks | Done |
|---|---|---|
| 1 Foundation | T1–T5 | 5 / 5 |
| 2 Broken flows | T6–T16 | 6 / 11 |
| 3 Security | T17–T21 | 5 / 5 |
| 4 Data correctness | T22–T28 | 7 / 7 |
| 5 Robustness | T29–T32 | 0 / 4 |
| 6 Cleanup | T33–T39 | 0 / 7 |
| **Total** | | **23 / 39** |
