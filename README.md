# Open-WMS

## Installation

Requires Rust edition 2021 or later


### Build

1. Clone the project locally
2. Build the backend: run `cargo build --release`
3. Build the frontend: run `cd ./client/frontend`, then `yarn install` and `yarn build`. The frontend uses
   Yarn 4, at the version `packageManager` in its `package.json` names: run `corepack enable` once (Node
   25 and later: `npm install -g corepack` first) and `yarn` picks it up.

### Docker

Build with `docker build -t open-wms .`. The image compiles in sqlx offline mode using the
query data checked into `.sqlx/`. After adding or changing a `query!`/`query_as!` macro, regenerate
it against a local database with `cargo sqlx prepare` (sqlx-cli 0.9) and commit the result.

The image contains the backend binary and the built web frontend, served together on port 8080.
At runtime pass `DATABASE_URL` and `JWT_SECRET`, and mount a directory for the database.
Optional: `JWT_EXPIRED_IN` and `JWT_MAXAGE` (login lifetime, default `12h`), `ALLOWED_ORIGINS`
(other sites allowed to call the API from a browser), `PUBLIC_URL` (the web app's address for links in
emails; default the first `ALLOWED_ORIGINS` origin) and `COOKIE_SECURE` (default `true`; the
login cookie is then sent only over HTTPS, so serve the image behind TLS or set it to `false`). The database is created and migrated on first start, e.g.
`docker run -p 8080:8080 -v open-wms-data:/data -e JWT_SECRET=... open-wms` (the image keeps the
database on `/data` and has a health check on `/healthcheck`).

Every push to `main` publishes the image to GitHub Packages as `ghcr.io/wcherry/open-wms`, tagged
`latest`, `main`, `sha-<commit>` and its version (e.g. `0.3.42`), which the web app shows at the foot
of the side menu: `docker pull ghcr.io/wcherry/open-wms:latest`. The 5 newest images are kept.
The version is `BASE_VERSION.<run number - BASE_NUMBER>` from `.github/workflows/ghcr-publish.yml`;
to start a new minor, set `BASE_VERSION` and set `BASE_NUMBER` to the last run number. A local
build has no version and shows its commit instead.

With Compose: `cp .env.example .env`, set `JWT_SECRET` (e.g. `openssl rand -hex 32`), then
`docker compose up -d --build`. Multi-tenancy (`TENANTS`) and single sign-on (`OIDC_*`) are set in
`.env` too; see `.env.example` and `agent_docs/design.md` §15.

### Run

1. Create a `.env` file from `.env.example` (`cp .env.example .env`) and change `JWT_SECRET`.
2. Run `cargo run`. On startup the app creates the SQLite database at `DATABASE_URL` if it
   doesn't exist and applies any pending migrations. With `SEED_DEMO_DATA=true` (the default in
   `.env.example`) it also loads demo data into an empty database.

For production, run the release binary (`target/release/open-wms`) with `SEED_DEMO_DATA` unset.

#### Platform settings (Group J)

| Variable | What it does |
|---|---|
| `CONTROL_DATABASE_URL` | The control database listing tenants and platform admins (default `control.db` next to the main database). |
| `TENANT_DATA_DIR` | Where new tenants' SQLite files go (default: next to the main database). |
| `TENANT_IDLE_MINUTES` | Idle connections of non-default tenants close after this long (default 30). |
| `PLATFORM_ADMIN_PASSWORD` | The password for `open-wms --create-platform-admin <username>`, which prints a TOTP secret for an authenticator app. The console is at `/platform`. |
| `ARCHIVE_DIR` | Where archived history and ledger rows go (default an `archive` folder next to the database). |
| `FCM_CREDENTIALS` | Path to a Firebase service account JSON file; turns on mobile push. Never commit it. |
| `FCM_API_URL` | Overrides the FCM endpoint (tests). |
| `ALLOW_PRIVATE_WEBHOOKS` | `true` lets webhooks reach private and loopback addresses (on-premises installs). |
| `OIDC_SKIP_SIGNATURE_CHECK` | `true` skips the SSO ID token signature check, for a provider whose keys can't be read. |

Upgrading to this release signs everyone out once (access tokens now last 5 minutes and are
refreshed), and webhooks to private addresses stop until `ALLOW_PRIVATE_WEBHOOKS=true` is set.
`JWT_EXPIRED_IN` and `JWT_MAXAGE` are no longer used.

### Database

The schema is managed with [sqlx migrations](https://docs.rs/sqlx/latest/sqlx/macro.migrate.html),
which are embedded in the binary and applied automatically at startup:

- `migrations/0001_schema.sql`: the SQLite schema.
- `migrations/0002_bootstrap.sql`: settings the app needs to run.
- `migrations/seed/9000_demo_data.sql`: demo data for development. Applied only when
  `SEED_DEMO_DATA=true` and the database has no users yet.

To change the schema, add a new numbered file to `migrations/` (for example
`0003_add_widgets.sql`); never edit a migration that has already been applied. You can also manage
the database with sqlx-cli 0.9 instead of starting the app:

- `sqlx database setup`: create the database and apply the migrations.
- `sqlx migrate run --source migrations/seed --ignore-missing`: load the demo data.

### Development

Run `cargo run` to run the backend -or-
Use `docker compose up` (docker-compose.yaml) to run the application in a container.

The web and mobile API types (`client/frontend/src/api-types.ts`, `client/mobile/lib/api_models.dart`)
are generated from the OpenAPI document. After changing a DTO run `cargo run -- --generate-clients`;
`cargo test` fails until they are current.

### Testing

Backend tests live in `src/tests/`. Each test gets its own in-memory SQLite database, built from
`migrations/` plus the demo data, and calls the real routes:

- `cargo test`: run the test suite (CI also runs it, with the web and mobile tests: `.github/workflows/ci.yml`). No tests are ignored; a known bug gets a failing test marked
  `#[ignore = "<task>: <reason>"]` until its fix lands (run those with `cargo test -- --ignored`).

`query!` macros are checked against the committed `.sqlx/` data (`.cargo/config.toml` sets
`SQLX_OFFLINE=true`), so building needs no database. After adding or changing a `query!`,
regenerate it against a migrated database and commit `.sqlx/`:

```
sqlx database create && sqlx migrate run --source migrations   # with DATABASE_URL set
cargo sqlx prepare
```

Use the helpers in `src/tests/harness.rs` for new tests: `test_state()` and `test_app()` build the
app, `login_admin()` / `login_user()` log in through `POST /api/login`, `bearer()` builds the auth
header, and `expect_status()` checks a response and includes the body in the failure message.

The web app's tests are Vitest with Testing Library (`cd client/frontend && yarn test run`), and the
mobile app's are `flutter test` in `client/mobile`. The web app's shared components are in
`client/frontend/src/ui/`, with stories in Storybook: `yarn storybook` opens it on port 6006, and
`yarn build-storybook` builds it into `storybook-static/` (CI keeps it as the `storybook` artifact).

**End-to-end tests** run the built Docker image with its demo data, and drive it from a browser
(Playwright) and from the Flutter app (`integration_test`):

```
cd e2e && corepack enable && yarn install && yarn playwright install chromium
./scripts/run-tests.sh            # build the image and run the browser suite
./scripts/run-handheld.sh         # the handheld app's floor flows
```

See `e2e/README.md` for the stack, the run folder each run leaves, and how to write a test.

#### Modifying and Contributing Code

The backend is located in the src directory, it is written in Rust and currently uses the Actix web framework, the Diesel ORM framework, and Serde for JSON parsing.
The backend currently only works with a MySQL/MariaDB database.

The frontend code is meant as an example of how to access the backend and has two parts.

1. client/frontend is written in React/Typescript and is used to create users, roles, and permissions.
2. client/usages is a collection of frontend and backend examples of usages <TBD>

# Modules
* mod - contains all of the API endpoints
  * GET: get_xxx() or get_all_xxx()
  * PUT: put_xxx()
  * POST: post_xxx()
* service - all service methods
  * find_xxx() -> -> Result<u64, DbError>- find a single record
  * find_all_xxx() - finds a collection of records
  * save_xxx(r: xxxDto) -> Result<u64, DbError> saves a record returning its id
  * update_xxx(id: i64, d: xxxDto) -> Result<u64, DbError> updates a record returning number of records update


# HTTP Handler param order

1. Path variables: `path: web::Path<(u64,u64)>,`
2. Query variables: `web::Query(query): web::Query<HashMap<String, String>>,`
3. Request body: `web::Json(body): web::Json<Storage>,`
4. Req Headers: `date: web::Header<header::Date>,`
5. Auth User: `auth: jwt_auth::AuthenticatedUser,`
6. Data(AppState) `app_state: web::Data<AppState>,`

