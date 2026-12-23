# End-to-end tests

Browser tests (Playwright, Chromium) and handheld tests (Flutter `integration_test`) against the
real Docker image, with its migrations, demo data, built web app and API on one port. The plan and
its decisions are in `agent_docs/roadmaps/group-k-e2e-testing.md`.

## Running

You need Docker, Node 22 with corepack (Yarn 4), and for the handheld tests Flutter with a desktop
toolchain (Xcode on macOS; clang, cmake, ninja and GTK 3 on Linux).

```
cd e2e
corepack enable && yarn install
yarn playwright install chromium

./scripts/run-tests.sh                       # build the image, run everything
./scripts/run-tests.sh --skip-build          # reuse open-wms:e2e
./scripts/run-tests.sh --skip-build tests/journeys/outbound.spec.ts
./scripts/run-tests.sh --skip-build --report # open the HTML report afterwards

./scripts/run-handheld.sh --skip-build       # the Flutter app's floor flows (macOS or Linux)
```

Each run gets a folder, `${E2E_BASE_DIR:-/tmp/open-wms-e2e}/<run id>`, with its own password and
JWT secret (made by the script, never written to the repo) and the evidence:

| Path | What |
|---|---|
| `playwright-report/` | HTML report: `yarn playwright show-report <run dir>/playwright-report` |
| `playwright-artifacts/` | Per test: trace, video and screenshot of a failure |
| `browser-logs/` | Per test: the console and every API response the page saw |
| `service-logs/` | The server's, Mailpit's and the webhook catcher's logs |
| `databases/` | The SQLite files as the run left them, for `sqlite3` |
| `auth/` | Each role's signed-in browser state and token |

### Against a stack you started

```
export RUN_DIR=/tmp/e2e-dev E2E_PASSWORD=e2e-dev-pass E2E_JWT_SECRET=$(openssl rand -hex 32)
mkdir -p $RUN_DIR/data && chmod 777 $RUN_DIR/data
docker compose -f docker-compose-e2e.yml up -d --wait
BASE_URL=http://localhost:9080 yarn playwright test tests/journeys
```

With `BASE_URL` set, the suite leaves the stack alone: no start, no teardown. Data from earlier
runs stays, so a spec must not depend on a clean database (see the rules below). Restart with
`down -v` and an empty data folder for the state CI sees.

## The stack

`docker-compose-e2e.yml`, project `open-wms-e2e`:

- **open-wms** on 9080: the image, the default tenant and `beta`, demo data, `DEMO_PASSWORD` and
  `INITIAL_ADMIN_PASSWORD` set to the run password, email to Mailpit, `ALLOWED_ORIGINS` the stack
  itself (emailed links point there), the rules timer slowed down (`POST /api/rules/run` runs them).
- **mailpit** on 9025: catches email; `fixtures/mail.ts` reads it.
- **webhooks** on 9091 (inside: `http://webhooks:8080`): `doubles/webhook-catcher.mjs` records POSTs;
  `GET /requests` lists them.

Parcel shipping and SSO are off.

## Layout

| Folder | What |
|---|---|
| `tests/smoke/` | Every menu page opens without errors; version and health |
| `tests/auth/` | Login, wrong password, badge login, sign out |
| `tests/journeys/` | Cross-module flows: inbound, outbound, inventory control, slotting, labor |
| `tests/modules/` | One area each: catalog, admin, email, integrations |
| `tests/access/` | Roles, tenant isolation, axe accessibility |
| `fixtures/` | The `test` to import (`base.ts`), API client, factories, menu reader, helpers |

The handheld tests are in `client/mobile/integration_test/`.

## Writing a test

- Import `test` and `expect` from `fixtures/base`. A test runs as admin; `test.use({ role: 'picker' })`
  for another role, `role: null` signed out, `tenant: 'beta'` for the other organization.
- **Make your own data** with `fixtures/factories.ts` (items, locations, stock, loads, orders) and
  `unique()` names. Never rely on what another spec left, and never write to the database files.
  The demo data is shared: read it, and change it only where a spec owns that part (the slotting
  journey owns the Bakersfield aisle).
- **Find things the way a user does:** by role and accessible name (`getByRole`, `getByLabel`). If
  a control has no name, give it an `aria-label` in the app rather than a test id.
- **API calls** go through `api` (admin) or `await apiAs('user')`. They start without the page's
  cookie, which the server would prefer over the token. A raw `request.newContext` inside a test
  inherits the signed-in cookie: pass `storageState: { cookies: [], origins: [] }`.
- Floor steps the web app doesn't do (putaway, picking) go through the handheld API in the web
  journeys, and through the app in `client/mobile/integration_test/`.
- A console error, a page error or a 5xx answer fails the test. Expected ones go in
  `test.use({ allowedErrors: [/…/] })`.
- Background work: `api.runRules()` runs the rules now; velocity and space have their own run routes.
- New menu pages are covered by the smoke, roles and axe specs without changes: they read the
  menu from `NavBar.tsx`.
