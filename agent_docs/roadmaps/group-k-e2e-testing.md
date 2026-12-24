# Roadmap: Group K — End-to-end testing

This roadmap adds **end-to-end (E2E) tests**: a browser drives the real web app, served by the real Docker image, against a fresh seeded database, through whole warehouse journeys (receive → put away → pick → pack → ship). It is a platform group like [Group J](group-j-platform.md), with no warehouse feature of its own.

It is modelled on the Playwright suite in the Neutrino repo (`neutrino/e2e/`). The parts worth copying and the parts that don't fit are listed in section 2. It sets the build order, what each step adds, how it runs locally and in CI, and what "done" means. It follows the Group [A](group-a-outbound.md) to [E](group-e-slotting-space.md) roadmaps.

**Status (2026-12-23):** K1–K6 done. 110 Playwright tests (smoke, auth, 5 journeys, 4 module files, roles, tenants, axe) and 2 handheld tests pass locally against the image; both pass in CI (`handheld` on a Linux desktop build). Merged in #57. What differs from the plan is in section 7. **Decisions (2026-12-23):** every recommendation in section 6 is accepted:
- **D1:** Playwright in `e2e/`, TypeScript, Chromium only.
- **D2:** tests log in with a **`DEMO_PASSWORD`** setting, applied only when the demo seed loads.
- **D3:** background work runs on demand through **`POST /api/rules/run`**, also a "Run now" button.
- **D4:** handheld steps go through the handheld API in K3, then Flutter `integration_test` in K6.
- **D5:** the suite runs on **every PR, required**, while it stays under ~10 minutes.
- **D6:** axe on top-level pages in K5, failing on serious and critical issues only.
- **D7:** no performance suite and no screenshot comparison.
- **D8:** K1 + K2 in one PR, then one PR per step.

## 1. Where we start

What exists today:

- **Backend tests** (`src/tests/`, 344 tests): each test builds the app on its own in-memory SQLite database, from `migrations/` plus the demo seed, and calls the real routes through `actix_web::test`. They cover the API thoroughly, but no browser, no built bundle, no cookie or CORS handling as a browser sees it, and no Docker image.
- **Web tests** (Vitest + Testing Library, 143 tests in 32 files): components render against a mocked `globalThis.fetch`. They prove that a page renders and sends the right request, not that the server accepts it or that the next page shows the result.
- **Mobile tests** (`flutter test`, 43 tests): widget and unit tests, with no server.
- **CI** (`.github/workflows/ci.yml`): backend, web and mobile jobs, then a `docker` job that builds the image and throws it away.
- **The Docker image** serves the API and the web build on one port, runs the migrations at startup, loads the demo seed when `SEED_DEMO_DATA=true` and the database has no users, and answers `/healthcheck`.
- **Manual browser checks** are the only place the pieces meet, and they are awkward. The demo users' password isn't written down, so each check inserts an invitation row by hand to set one. The Vite dev server needs `ALLOWED_ORIGINS`. Chrome's password manager gets in the way of the login field.
- **Background work** runs on a timer: the rules engine every `POLLING_INTERVAL_MIN` minutes, and the daily jobs (velocity, space) at set hours. Velocity and space have their own "run now" routes; the rules pass has none.

What the existing tests miss, and E2E would catch:
- Wiring between screens: a button that posts the right body to a route whose response the next screen can't read.
- Generated-client drift that type-checks but means something different (KI-114 was one).
- The production bundle and static serving, cookies, CORS and the CSP as a browser sees them.
- Migrations and seed on an empty database inside the real image.
- Multi-step flows that cross modules, where each step works alone and the chain breaks.

## 2. Design principles

What carries over from Neutrino, and what changes for OpenWMS:

1. **Test the image that ships.** The stack is the production `Dockerfile` image, built once per run, with the database on a bind mount in a per-run folder. No `cargo run` and no Vite dev server, so the bundle, the static serving and the startup migrations are tested too. *(As in Neutrino.)*
2. **One isolated stack per run, and every run leaves evidence.** A run gets an id and a folder (`/tmp/open-wms-e2e/<run-id>/`, which `E2E_BASE_DIR` can override) holding the database and its snapshot at teardown, the server log, browser console and network logs per test, and Playwright's traces, screenshots and HTML report. A failure can be diagnosed after the stack is gone. *(As in Neutrino.)*
3. **Set up through the API, never behind the server's back.** Tests create what they need through the same routes the app uses. **Nothing writes to the stack's SQLite file from the host.** Neutrino learned this the hard way: SQLite locks don't cross a Docker bind mount reliably on macOS, and one host-side `UPDATE` corrupted the database for the rest of the run. Reading the file after teardown is fine. Anything the API can't do yet gets a supported route or setting (K1), not a shortcut.
4. **Known starting point, unique test data.** Every run starts from migrations plus the demo seed. A test may read seeded reference data (warehouses, regions, docks), but whatever it changes it creates itself, with a unique suffix (`E2E-<run>-<n>`). So tests don't depend on their order and can be run one at a time.
5. **Drive the UI only for what is under test.** A spec that tests picking creates its order through the API and drives the pick in the browser. Long chains through the UI are kept for the few journey specs whose point is the chain (K3).
6. **Find elements the way a user does.** Use `getByRole`, `getByLabel` and visible text, and add `data-testid` only where there is no accessible name. That also keeps the accessibility of forms honest.
7. **No waiting on timers.** Background work is triggered on demand (K1), never waited for with a sleep.
8. **No flaky tests.** One retry on CI. A test that only passes on retry is fixed or quarantined with a KI number, the same rule as `#[ignore = "<task>: <reason>"]` in the Rust tests.
9. **Secrets stay out of git.** The run script generates `JWT_SECRET` and the test password per run. `e2e/.gitignore` covers `.env`, `secrets/`, `node_modules/`, `test-results/` and reports.

What doesn't carry over:
- **One service, not several.** OpenWMS is one binary, so there's no per-service image matrix, GHCR pull fallback or nginx proxy. The compose file has one app service, plus test doubles (section 5).
- **Yarn, not pnpm.** `e2e/` uses Yarn via corepack, like `client/frontend`. It has its own `package.json` and lockfile; there is no workspace to join.
- **No performance suite.** Neutrino's `perf/` project is out of scope (section 6, D7).
- **Tenancy is a feature here, so the stack runs two tenants** (`TENANTS=`), and K5 proves they stay apart.
- **Handhelds are a second client.** Neutrino has only the web app. Floor work here happens on the Flutter app, so the mobile half needs a plan of its own (K6, D4).

## 3. Dependency order

```
K1 Harness and test hooks ──► K2 Smoke suite + CI ──┬─► K3 Journey specs
                                                   ├─► K4 Module specs
                                                   ├─► K5 Roles, tenants, failure states
                                                   └─► K6 Handheld (mobile) E2E
```

| Step | What | Depends on | Size* |
|---|---|---|---|
| K1 | `e2e/` harness: compose file, run script, global setup and teardown, fixtures, a test-password setting, an on-demand rules run, test doubles | – | M |
| K2 | Smoke suite (login, every top-level page loads without console errors or 5xx) and the CI job | K1 | S |
| K3 | Journey specs: inbound, outbound, inventory control, returns | K2 | L |
| K4 | Module specs: one file per page group, for what the journeys don't reach | K2 | L |
| K5 | Roles and permissions, tenant isolation, error and empty states, CSV downloads | K2 | M |
| K6 | Handheld E2E against the same stack | K2, D4 | M |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

K3, K4 and K5 can be built in parallel once K2 is merged. The suggested order is **K1 → K2 → K3 → K5 → K4 → K6**: the journeys find the most bugs per test, and K4 then fills in around them.

## 4. Milestones

### K1. Harness and test hooks

**Layout** (repo root):

```
e2e/
├── package.json            # @playwright/test, typescript; scripts: test, test:skip-build, report
├── playwright.config.ts    # baseURL http://localhost:9080, workers 1, trace on, screenshots on failure
├── docker-compose-e2e.yml  # open-wms:e2e (+ mailpit), port 9080, RUN_DIR bind mounts
├── global-setup.ts         # start the stack, wait for /healthcheck, log in once per role → storageState
├── global-teardown.ts      # save the server log, snapshot the databases, stop the stack
├── scripts/run-tests.sh    # run id, RUN_DIR tree, secrets, build (or --skip-build), playwright, summary
├── fixtures/
│   ├── base.ts             # test/expect with console + network capture; fails on console errors and 5xx
│   ├── api.ts              # an APIRequestContext logged in as a role, with X-Tenant
│   ├── factories.ts        # unique items, locations, orders, receipts... through the API
│   └── roles.ts            # admin, supervisor, receiver, picker, user, carrier: storageState files
├── tests/                  # specs by area (K2–K5)
└── README.md
```

- **Port 9080**, so a run never clashes with the dev server (8080) or Vite (3000).
- **Logs and data:** the server log goes to stdout, which teardown saves to `service-logs/open-wms.log`. The data folder is bind-mounted at `${RUN_DIR}/data`.
- **The `base.ts` fixture** records each test's console messages and network log to `browser-logs/<test>.json`, as Neutrino's does. Going further, it fails the test on any `console.error` or a 5xx response, unless the test says it expects one (`expectServerError()`). This turns every spec into a check that the page runs cleanly.
- **Logging in:** global setup logs in once per role through `POST /api/login`, saves Playwright `storageState` files, and specs start already logged in. One spec (K2) drives the real login form.

**Test hooks in the server.** These are small product changes, each useful outside the tests too:
- **A test password for the demo users.** A new setting, `DEMO_PASSWORD`: when the demo seed loads into an empty database, the seeded users get this password (hashed). It only applies with `SEED_DEMO_DATA=true`, so a production database never sees it. This also ends the invitation workaround for manual browser checks. (D2, accepted)
- **Run the rules now.** `POST /api/rules/run` (ManageSettings) runs one rules-engine pass and the daily jobs that are due, and returns what it did. It doubles as a "Run now" button on the Settings page. (D3, accepted)
- **Pin the clock?** Not in K1. Specs that need dates (expiry, overdue loads, appointment windows) create their data relative to today. If that proves too limiting, `E2E_NOW` becomes a later option (section 7).

**Done when:** `./e2e/scripts/run-tests.sh` builds the image, starts the stack, runs a placeholder spec, tears down, and leaves the run folder with the report, traces, logs and the database snapshot; `--skip-build` reuses the image; `BASE_URL=... yarn playwright test` runs against a stack that is already running.

### K2. Smoke suite and CI

- **`auth/login.spec.ts`:** the login form (good and bad password, logout, an expired session goes back to login), badge and PIN login, the SSO button hidden when OIDC is off.
- **`smoke/pages.spec.ts`:** for each route in the nav (taken from `NavBar.tsx` items, so a new page is covered automatically), open it as admin and check that it shows its heading, without console errors or 5xx. That's roughly 40 pages in under two minutes.
- **`smoke/version.spec.ts`:** the side menu shows the version stamped into the image.
- **CI:** a new `e2e` job in `ci.yml`, after `docker`. It loads the image that job built (`docker/build-push-action` with `load: true`, sharing the GHA cache), installs Chromium (cached), runs the suite, and uploads the run folder as an artifact when a test fails (report, traces, server log, database). (D5)

**Done when:** the job is required on PRs and green on main, and a failure's artifact can be opened with `yarn playwright show-report`.

### K3. Journey specs

Each journey is one spec file with a few long `test.step`s, and each step checks what the warehouse would check (quantities, statuses, the ledger), not just that a page opened.

| Spec | Journey | Covers (groups) |
|---|---|---|
| `journeys/inbound.spec.ts` | Book a dock appointment → check the truck in at the gate → yard spot → receive a PO with a short line and an over line → print labels → put away (tasks) → stock shows in the location; the discrepancy is listed | D1–D4, B1 |
| `journeys/outbound.spec.ts` | Create an order → allocate → wave → pick (tasks, with a short pick) → pack into a carton → ship confirm → load → stock and the ledger drop; the order shows shipped | A1–A9 |
| `journeys/inventory.spec.ts` | Cycle count with a variance → approve → adjustment in the ledger; quality hold blocks a pick; release; replenish a pick face below min | B1–B7 |
| `journeys/returns.spec.ts` | RMA → receive the return → inspect and grade → restock or scrap → credit noted | C |
| `journeys/slotting.spec.ts` | Run velocity → ABC report shows classes → slotting run → accept → move tasks done → pick face moved | E |
| `journeys/labor.spec.ts` | Shift and badges → tasks assigned → labor report shows the time | F |

Steps done on a handheld in real life (claiming and confirming tasks) go through the handheld API in K3, the same calls the Flutter app makes. K6 then drives them from the app itself.

**Done when:** the six journeys pass on CI in under 10 minutes together. Each found bug gets a KI, or a fix in the same PR if it's small.

### K4. Module specs

One spec file per page group, for the forms, filters, dialogs and edge cases that the journeys pass by: items and units of measure, locations and the location dialog, the layout editor (draw, check, publish), companies, carriers and accounts, settings, notifications and subscriptions, exceptions (raise, act, resolve), reports (filters, the CSV download parsed and checked), integrations and webhooks (deliveries to the webhook catcher, section 5), API keys.

Rule of thumb: if a Vitest component test already proves a form's validation, K4 checks only the save and the reload.

### K5. Roles, tenants and failure states

- **Roles:** for each of the eight roles (`src/auth/rbac.rs`: admin, supervisor, receiver, picker, maintenance, hr, user, carrier), the nav shows only what it may open, a direct URL to a forbidden page shows the "no access" state, and a forbidden action's button is missing or disabled (and the API refuses it anyway, checked through the `api` fixture).
- **Tenants:** the stack runs a second tenant (`TENANTS=beta=sqlite:///data/beta.db`). A user of one tenant can't see the other's data through the UI or by changing `X-Tenant`.
- **Failure states:** the server answers 409 or 400 (a stale slotting run, a duplicate scan code) → the page shows the message and stays usable; the server is stopped mid-session → the page shows an error, not a blank screen, and works again when the server returns (the web app has no offline state today; this spec decides whether it needs one); empty lists show their empty states.
- **Accessibility smoke:** `@axe-core/playwright` on each top-level page, failing on serious and critical issues only. (D6)

### K6. Handheld E2E

Floor work (receiving, putaway, picking, counting, moves) is done on the Flutter app, so its E2E is planned separately from the web suite (D4). The recommendation is **Flutter `integration_test`** on a Linux desktop build in CI (macOS locally), pointed at the same stack on port 9080 with the K1 test password. A spec logs in with badge and PIN, claims a task, scans by typing the scan code (the scanner is behind an interface the test replaces), and confirms; the Playwright side then checks the result in the web app.

Driving the Flutter **web** build from Playwright was considered and is not recommended: Flutter renders to a canvas, so element lookup depends on the semantics tree and is fragile.

**Done when:** putaway and pick from K3 run from the handheld app in CI, in their own job.

## 5. Cross-cutting work

- **Test doubles in the compose file:**
  - **Mailpit** (SMTP on 1025, API on 8025): `SMTP_URL=smtp://mailpit:1025`, and specs read invitations and notification emails from its API.
  - **A webhook catcher**: a few lines of Node inside the e2e folder that records POSTs, for integrations and notification webhooks.
  - **Parcel shipping and OIDC stay off** by default (`PARCEL_API_KEY` and `OIDC_ISSUER` unset). Specs check that their UI is hidden or explains it's not set up. A mock OIDC server (`mock-oauth2-server`) and a parcel stub can come later if those flows need browser coverage. The Rust tests cover their logic today.
- **Docs:**
  - `e2e/README.md`: setup, running, reading the artifacts, adding a test, and the "never write to the database" rule.
  - `README.md` Testing section, and a new design.md section on E2E conventions.
  - feature-index.md: a row for the new rules route and the `DEMO_PASSWORD` setting.
  - agent_docs/README.md: its quick facts still say "The web app has no tests yet", which needs correcting.
  - The local-browser-check memory note gets simpler once `DEMO_PASSWORD` exists.
- **`.gitignore`:** check `e2e/.gitignore` and the root `.gitignore` in K1 (standing rule: `.env` and secrets stay out of git).
- **Selectors:** where a control has no accessible name (icon buttons, MUI selects without a label), add an `aria-label` rather than a test id. That's a small accessibility fix in passing.

## 6. Decisions

Each was proposed with a recommendation; all were accepted on 2026-12-23:

- **D1: Playwright, in `e2e/` at the repo root, TypeScript, Chromium only.** *Accepted*, as in Neutrino. Firefox and WebKit projects can be added later at little cost; warehouse offices are mostly Chrome or Edge.
- **D2: How tests log in.** (a) A `DEMO_PASSWORD` setting applied when the demo seed loads; (b) a test-only seed file with known hashes; (c) invitations accepted through the API. *Accepted: (a).* It is supported, can't touch production (it needs `SEED_DEMO_DATA`), and ends the manual workaround. (b) puts a known password in git; (c) needs a logged-in admin to start with.
- **D3: Background work on demand.** (a) `POST /api/rules/run` (ManageSettings), also a "Run now" button; (b) a test-only route behind an `E2E_HOOKS` setting; (c) a short `POLLING_INTERVAL_MIN` and waiting. *Accepted: (a).* It's useful to admins too, and (c) makes tests slow and flaky.
- **D4: Handheld E2E.** (a) Flutter `integration_test` against the stack (K6); (b) the handheld API only, from Playwright; (c) Flutter web driven by Playwright. *Accepted: (b) in K3, then (a) in K6.*
- **D5: When CI runs it.** (a) Every PR, required; (b) nightly plus on demand; (c) a smoke subset on PRs, everything nightly. *Accepted: (a)* while the whole suite stays under ~10 minutes, then (c) if it grows past that.
- **D6: Accessibility checks.** *Accepted:* axe on top-level pages in K5, failing only on serious and critical issues, with existing issues logged as KIs rather than blocking K5.
- **D7: Performance and visual comparison.** *Accepted: out of scope.* Neutrino's perf suite exists because document editing is latency-sensitive; OpenWMS pages are forms and tables. Screenshot comparison is brittle across font rendering and themes; the `screenshot: only-on-failure` artifacts are enough.
- **D8: Delivery.** *Accepted:* K1 + K2 in one PR (the harness has no value without CI), then one PR per remaining step.

## 7. Risks

- **Run time.** The image build is the slowest part (Rust release build). Mitigation: CI reuses the `docker` job's image and the cargo-chef layer cache; locally, `--skip-build`.
- **Shared state between specs.** One database for the whole run, with workers set to 1. Mitigation: unique data per test (principle 4). Later, a tenant per worker would allow parallel workers, since tenancy already gives each tenant its own database.
- **Dates and time zones.** Expiry, appointments and overdue rules depend on "now". Mitigation: data relative to today, and the container's `TZ` pinned to UTC. If that's not enough, an `E2E_NOW` clock override is a later step.
- **Seed drift.** Specs that read seeded data break when the seed changes. Mitigation: read seeded reference data by code through the API (the warehouse named Fresno, not id 1), and create everything else.
- **macOS bind mounts.** Covered by principle 3: never write to the database from the host.
- **Flakiness from animations and loading.** Mitigation: Playwright's auto-waiting with web-first assertions (`toBeVisible`, `toHaveText`), never fixed sleeps, and `reducedMotion: 'reduce'` in the config.

## 7. As built (2026-12-23)

Where the build differs from the plan above:

- **`INITIAL_ADMIN_PASSWORD`** was added beside `DEMO_PASSWORD`: the `beta` tenant has no demo data and so no users, and the tenant specs need an admin there. It creates `admin` only in a database with no users.
- **Returns journey added with Group C** (`journeys/returns.spec.ts`): ship, authorize, receive on the handheld API, restock from the queue, then a recall that holds the stock. The journeys are inbound, outbound, inventory control, slotting (Group E), labor (Group F) and returns (Group C).
- **The rules run** reloads the settings and runs one rules pass. Velocity and space keep their own run routes, which the slotting journey uses.
- **Clocking in** isn't in the labor journey: it needs a shift that starts near the test's time, which the demo schedule doesn't have. The backend tests cover it.
- **Handheld sign-in:** the badge login needs the camera (KI-116), so the Flutter tests sign in with the same service call the login screen makes, then drive the screens with typed scans, as a wedge scanner does. They run on macOS locally and on a Linux desktop build in CI (`e2e/scripts/run-handheld.sh`).
- **Cookie precedence:** the server reads the `token` cookie before the `Authorization` header, and Playwright request contexts inherit the test's signed-in cookie. The API fixture starts every client with no cookies (design.md §26).
- **Fixes the suites forced**, all in this change: the Stock page 500 on items without best-by dates; timesheets open to every role; `/packing` and three report tabs open to roles the server refuses; `POST /api/waves` "database is locked" (KI-115 has the wider issue); the macOS app had no network-client entitlement, so it couldn't reach a server; and the axe findings listed in known-issues.md.
