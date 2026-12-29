# Roadmap: Group J — Platform carry-overs

This roadmap covers the Group J items of [features-proposed.md](../features-proposed.md#j-platform-carry-overs-from-known-issues), which come from the open known issues of Phases 2–3 rather than from other systems:
- Postgres port (KI-60)
- Webhook retries with backoff (KI-56): **already done** in A6 (design.md §17.5); its retention part is in J1
- ID token signature check through JWKS (KI-53)
- Real mobile push through FCM/APNs (KI-45)
- History and delivery retention (KI-48, KI-56, and the ledger's KI-62)
- A tenant admin API (KI-54)
- Role revocation without waiting for the next login (KI-55)
- Moving the remaining pages to generated types and React Query (KI-59)

It adds one item found since: blocking webhooks to private addresses (KI-46), which matters once Group D's carrier users and Group H's reporting keys widen who can reach the system.

It sets the build order, what each step changes, how each is tested, and what "done" means. It follows the Group [A](group-a-outbound.md) to [I](group-i-hardware-automation.md) roadmaps. Group G (3PL) is not planned.

**Status (2026-12-24):** J1 to J6 done on `feat/platform`; J7 groundwork only (`RETURNING id`, the ratcheting SQL guard). Postgres migrations, the engine switch, the CI job and the copy tool remain (design.md §24.7).

**Decisions (2026-12-14):** every decision in section 6 is made:
- **D1:** Postgres runs **alongside SQLite**, chosen by `DATABASE_URL`; CI runs both.
- **D2:** the Postgres port comes **last**, with a guard against new SQLite-only SQL landing early.
- **D3:** role changes take effect through **short-lived access tokens with refresh tokens**.
- **D4:** archived rows go to **an archive database per tenant and year**.
- **D5:** mobile push through **FCM, optional** by configuration.
- **D6:** tenants are managed through **a control database and platform admins**.
- **D7:** all of Group J ships in **one PR**.

## 1. Where we start

What exists today (design.md §15.2–§15.10, §17.5; known-issues.md):

- **SQLite is the only database.** `src/sql.rs` holds the fragments that differ on Postgres, and new code uses them, but some SQLite-only SQL remains (`julianday`, `datetime('now', …)`, `last_insert_rowid()`), the migrations are SQLite DDL with SQLite triggers, and `DbPool` is a SQLite pool (KI-60). The §15.10 plan lists the steps of a port.
- **Tables grow without limit.** `lots_history`, `pallets_history` and `loads_history` keep every version (KI-48); `integration_deliveries` and `integration_outbox` keep every attempt (KI-56); the ledger keeps every row and must be archived, never deleted (KI-62). `pallets` writes two history rows per change (KI-84).
- **Single sign-on** checks the ID token's issuer, audience, expiry and nonce, but not its signature, and fetches the discovery document on every sign-in (KI-53).
- **Mobile notifications** are the in-app feed, polled every minute while the landing screen is open (KI-45). `user_devices` records each install's device id.
- **Tenants** are fixed at startup from `TENANTS`; adding one needs a restart, and nothing manages them (KI-54).
- **Roles live in the login token** for up to `JWT_EXPIRED_IN` (12 h), so a role change or removal takes effect at the next login (KI-55). Group D's carrier scope is checked per request, but other users' roles aren't.
- **Webhook URLs** may point at internal addresses (KI-46); only MANAGE_INTEGRATIONS can add them.
- **Web and mobile types:** older pages use hand-written `schema.ts` and `model.dart` and direct fetches; new code uses the generated `api-types.ts` and `api_models.dart` and React Query (KI-59).

## 2. Design principles

1. **No behaviour changes for users unless the item is about one.** Most of Group J is invisible: the same API, the same pages, on a stronger base. Each step lands behind the full test suite.
2. **Archive, don't delete, what is evidence.** History and the ledger are the audit trail. Retention moves old rows to an archive that can still be read; only delivery logs are deleted outright.
3. **Security changes default to safe.** Signature checks, revocation and address blocking are on by default; turning one off is an explicit setting with a warning in the log.
4. **One engine at a time in each deployment, both in CI** (decision D1). A deployment runs SQLite or Postgres; the test suite runs against both.
5. **One PR for the group** (D7), built and tested step by step in the order below, each step passing the full suite before the next starts.

## 3. Dependency order

```
J1 Retention & archiving ─────────────┐
J2 Access & refresh tokens            │
J3 SSO signature check & webhook SSRF ├─► J7 Postgres port (last: D2)
J4 Generated types & React Query      │
J5 Real mobile push                   │
J6 Tenant admin ──────────────────────┘
```

The steps are independent of each other except J7, which touches all SQL and is easiest when nothing else is moving.

| Step | Item | Known issues | Size* |
|---|---|---|---|
| J1 | Retention and archiving | KI-48, KI-56, KI-62, KI-84 | M |
| J2 | Short-lived access tokens with refresh tokens | KI-55 | M |
| J3 | SSO signature check, and webhook address blocking | KI-53, KI-46 | S |
| J4 | Remaining pages and screens on generated types and React Query | KI-59 | M |
| J5 | Real mobile push (FCM/APNs) | KI-45 | M |
| J6 | Tenant admin | KI-54 | M |
| J7 | Postgres port | KI-60 | L |

\*S ≈ one focused session, M ≈ a Phase-1-sized feature, L ≈ several features' worth.

**Build order:** J2 → J3 → J1 → J4 → J5 → J6 → J7, delivered as **one PR** (D7). The two security items first, then retention before the tables get large, and Postgres last (D2). The grep guard of J7's step 1 lands with J1, so no new SQLite-only SQL is added in the meantime.

**Numbers** (assuming Groups C to I land first; renumber otherwise): migrations from **`0045`**, design.md **§24** "Platform (Group J)". No exception codes.

## 4. Milestones

### J1. Retention and archiving

**Goal:** keep the database from growing without limit, without losing the audit trail.

- **What happens to each table:**

  | Table | After | What happens |
  |---|---|---|
  | `lots_history`, `pallets_history`, `loads_history`, `orders_history` | `history_retention_days` (730) | Archived |
  | `inventory_transactions` (the ledger) | `ledger_retention_days` (730) | Archived, never deleted (KI-62) |
  | `integration_deliveries` | `delivery_retention_days` (90) | Deleted |
  | `integration_outbox` (SENT or DEAD) | `outbox_retention_days` (30) | Deleted |
  | `mobile_requests` (replay records) | 7 days (as now) | Deleted |
  | `print_jobs` (Group I), `report_runs` (Group H) | 90 days | Deleted |

- **The archive** (decision D4): a separate SQLite file per tenant and year (`archive/<tenant>/<year>.db`), or an `archive` schema on Postgres, with the same columns. Rows are copied, checked (counts and a checksum per batch), then removed from the live table, in batches of 5,000, by the daily job helper (Group E) at `archive_run_hour`.
- **The ledger's balance check** (§16.1) must still hold: before archiving a lot's rows, an OPENING_BALANCE-style carry-forward row isn't needed, because rows are archived only for lots that are no longer on hand (SHIPPED, REMOVED, EXPIRED) and whose last row is older than the retention period. Lots on hand keep their full ledger.
- **Reading archived data:** `GET /history/...` and `GET /inventory/transactions` take `includeArchive=true` (admin, slower), which also reads the archive files for the range asked.
- **KI-84:** drop the duplicate `pallets` history triggers from migration 0007, keeping one set.
- **Tests:** each table's rule; the archive copy is verified before rows are removed; lots on hand keep their ledger; the balance check passes after archiving; reading with `includeArchive`; one history row per pallet change.
- **Done when:** a tenant's live database stays roughly the size of its retention window, and archived history and ledger rows can still be read.

### J2. Short-lived access tokens with refresh tokens

**Goal:** a role change, deactivation or "log out everywhere" takes effect within minutes, not at the next login (KI-55).

- **Mechanism (decision D3):**
  - The login token becomes a short-lived **access token** (a JWT as now, `access_token_minutes`, default 5), carrying the role and tenant.
  - A **refresh token** goes with it: a random value stored hashed in `refresh_tokens` (migration with J1's number range): `user_id`, `device_id`, `family_id`, `expires_at`, `last_used_at`, `revoked_at`. Web sessions last `refresh_web_hours` (12) from the last use; handhelds `refresh_mobile_days` (30).
  - `POST /auth/refresh` exchanges a refresh token for a new access token **and a new refresh token** (rotation); the old one is revoked. Presenting a revoked refresh token again revokes its whole family (a stolen token was used) and logs the device out.
  - The new access token reads the user's **current** role and active flag, so a change applies at the next refresh.
- **What revokes:** a role change, deactivation, a password or PIN change, removal of a carrier user's company (Group D), and `POST /users/{id}/logout-everywhere` (MANAGE_USERS, or the user for themselves) revoke the user's refresh tokens. Their access tokens stop working when they expire, within `access_token_minutes`. That is the bound on "immediate": a revoked user can keep working for at most that long.
- **Web:** both tokens are HttpOnly cookies; the refresh cookie is scoped to `/api/auth`. The app refreshes shortly before the access token expires and on a 401, then retries the request once; a failed refresh goes to the login page.
- **Mobile:** both tokens in secure storage (§15.8). The offline queue refreshes before replaying when it reconnects; a handheld offline longer than its refresh lifetime must log in again before its queue is sent (the queue is kept). Badge + PIN login issues the same pair.
- **SSO and API keys:** SSO sign-in issues the same pair. API keys are unchanged (checked on every request).
- **Tests:** refresh rotates and the old token is refused; reuse revokes the family; each revoking change stops refreshes; an expired access token is refused and refreshed by the web client; the handheld refreshes before replaying its queue; tokens of another tenant are refused.
- **Done when:** removing someone's access stops them within `access_token_minutes`, and a stolen refresh token is detected when it is reused.

### J3. SSO signature check, and webhook address blocking

**Goal:** close two security gaps: unsigned ID tokens (KI-53) and webhooks to internal addresses (KI-46).

- **SSO:**
  - The ID token's signature is checked against the provider's JWKS (`jwks_uri` from the discovery document), for RS256 and ES256. Keys are cached and refreshed when a token names an unknown key id (at most once a minute).
  - The discovery document is cached for `oidc_discovery_cache_minutes` (60).
  - A failed check refuses the sign-in with "The sign-in couldn't be verified". `OIDC_SKIP_SIGNATURE_CHECK=true` exists for broken providers, logs a warning at startup, and is never the default.
  - Single logout stays out of scope (recorded as a known issue).
- **Webhooks (and every outbound URL an admin enters):**
  - Resolve the host when the webhook is saved and at each delivery; refuse loopback, private (RFC 1918), link-local, unique-local IPv6 and metadata addresses (169.254.169.254), unless `ALLOW_PRIVATE_WEBHOOKS=true` (for on-site integrations, which home-server deployments may need; logged at startup).
  - Redirects stay off. Delivery connects to the address that was checked, so DNS can't change between the check and the request.
- **Tests:** a token signed by the provider's key passes; a tampered, unsigned (`alg: none`) or wrong-key token fails; key rotation refreshes the cache. Private, loopback and metadata URLs are refused on save and at delivery; DNS rebinding is refused; the setting allows them.
- **Done when:** a forged ID token can't sign anyone in, and webhooks can't be pointed at internal services unless a deployment allows it.

### J4. Generated types and React Query everywhere

**Goal:** every page and screen uses the generated API types, and every web page fetches through React Query (KI-59).

- **Web:** move each remaining page from `schema.ts` types and direct fetches to `api-types.ts` and React Query hooks (one hook module per area, as the newer pages do). Delete `schema.ts` when nothing imports it.
- **Mobile:** move each remaining screen from `model.dart` to `api_models.dart`; delete `model.dart`.
- **Guard:** a lint rule (web) and a test (mobile) that fail when the old files are imported again.
- **Tests:** the existing page and screen tests pass unchanged; add a test for each page that had none.
- **Done when:** `schema.ts` and `model.dart` are gone, and a DTO change shows up as a type error everywhere it matters.

### J5. Real mobile push

**Goal:** handhelds and phones get notifications when the app is closed (KI-45).

- **Provider (decision D5):** Firebase Cloud Messaging for Android and iOS (FCM delivers to iOS through APNs with the app's APNs key uploaded to Firebase), so the server talks to one service. Off unless `FCM_CREDENTIALS` (a service account file path) is set; without it, the in-app feed works as now.
- **Schema** (migration `0045_push.sql`): `user_devices.push_token`, `push_platform`, `push_updated_at`.
- **Registration:** the app asks for permission and sends its token on login and when it changes (`PUT /me/device {pushToken, platform}`); logout and revoking the device's refresh tokens (J2) clear it.
- **Sending:** when a notification is created for a user (§14.3, IN_APP channel), it is also sent to each of their devices with a token: title, a short body and the link, nothing more (no warehouse data in the push itself). Through the outbox (§17.5) for retries; an invalid token is removed.
- **What is pushed:** level 0 (error) exceptions the user subscribes to, tasks assigned to them by a supervisor (Group F), and their print jobs failing (Group I). Users choose in the app's settings.
- **Tests:** a fake FCM endpoint receives the right messages; invalid tokens are removed; nothing is sent without credentials; logout clears the token.
- **Done when:** a supervisor's phone shows an error exception within seconds with the app closed.

### J6. Tenant admin

**Goal:** add, suspend and inspect tenants without a restart (KI-54).

- **Control database (decision D6):** a small `control` database (SQLite file or Postgres database) holds `tenants` (code, name, database URL, status ACTIVE / SUSPENDED, created and updated) and `platform_admins`. `TENANTS` in the environment still works: at startup its entries are added to the control database if missing.
- **Platform admins:** a new kind of account, in the control database, not in any tenant. They sign in at `/platform` with a password and a required TOTP code, and can only manage tenants: they can't read tenant data.
- **API** (`/platform/*`, platform admins only):
  - `POST /platform/tenants {code, name, databaseUrl?, adminEmail}` creates the database (or uses one given), runs the migrations, creates the tenant's first admin and sends them an invitation; the tenant is live without a restart.
  - `PUT /platform/tenants/{code}/suspend` and `/resume`: a suspended tenant's requests are refused (503 "This organization is suspended") and its rules engine stops.
  - `GET /platform/tenants`: status, database size, users, last activity.
- **Pools:** a tenant's pool opens on first use and closes after `tenant_idle_minutes` (30) without requests, so many small tenants don't hold connections.
- **Web:** a separate, minimal platform console at `/platform`.
- **Tests:** create, suspend and resume without a restart; a suspended tenant is refused; platform admins can't call tenant APIs and tenant users can't call platform APIs; idle pools close and reopen.
- **Done when:** an operator can add a new organization in a minute, with no restart and no shell access.

### J7. Postgres port

**Goal:** run OpenWMS on Postgres as well as SQLite (KI-60), following the §15.10 plan.

- **Steps:**
  1. Move the remaining inline SQLite SQL (`julianday`, `datetime('now', …)`, `strftime`, `GROUP_CONCAT`, `INSERT OR IGNORE`) into `src/sql.rs` helpers; a test greps the source for them outside `sql.rs`.
  2. Replace `last_insert_rowid()` with `INSERT … RETURNING id` (SQLite supports it too, so this lands on SQLite first).
  3. Write the Postgres migrations, in `migrations/postgres/`, one per SQLite migration so the numbers match: `BIGSERIAL`, `TIMESTAMPTZ`, `BOOLEAN`, `NUMERIC`; history and ledger triggers in PL/pgSQL; views rewritten where SQLite functions differ. A test compares the two schemas (tables, columns, types by family, indexes).
  4. Choose the engine by `DATABASE_URL`'s scheme at startup, with `sqlx::Any` or a generic pool (decision D1). Placeholders become `$n` on Postgres (`sqlx` handles it with `Any`).
  5. Run the whole test suite against both engines in CI (Postgres as a service container).
- **Concurrency:** the conditional updates (`… WHERE status = ? …` and checking rows affected) already used for claims and stock behave the same on Postgres; run the concurrency tests with real parallel connections on Postgres, which SQLite never exercised.
- **Data migration:** `cargo run -- --copy-to <postgres-url>` copies a SQLite tenant into an empty Postgres database (every table, in dependency order, with sequences reset), and verifies row counts and the ledger balance check.
- **Docker:** the compose files gain an optional Postgres service; SQLite stays the default for a single site.
- **Tests:** the full suite on both engines; the schema comparison; the copy tool on the demo data; the concurrency tests on Postgres.
- **Done when:** a deployment can run on Postgres with every test passing, and an existing SQLite tenant can be moved to it.

## 5. Cross-cutting work

- **Docs:** per step a design.md §24.x; close the known issues (`known-issues.md`); `architecture.md` (archive, control database, engines); README (Postgres, FCM, platform console, the new environment variables).
- **Environment variables:** `OIDC_SKIP_SIGNATURE_CHECK`, `ALLOW_PRIVATE_WEBHOOKS`, `FCM_CREDENTIALS`, `CONTROL_DATABASE_URL`, and the engine from `DATABASE_URL`. Each is documented with its default and what it risks.
- **Settings:** the retention periods (J1), `access_token_minutes`, `refresh_web_hours` and `refresh_mobile_days` (J2), `tenant_idle_minutes` (J6).
- **CI:** J7 adds a Postgres job; J4 adds the lint and test guards.
- **Release notes:** J2 logs everyone out once (the old long-lived tokens are refused), and handhelds must log in again; J3 may refuse existing webhooks on private addresses. Both need a line in the release notes.

## 6. Decisions

All made on 2026-12-14.

| # | Decision | Chosen |
|---|---|---|
| D1 | Postgres alongside SQLite, or instead of it | **Both**, chosen by `DATABASE_URL`. CI runs both. |
| D2 | When to port to Postgres | **Last in Group J.** The guard against new SQLite-only SQL lands early, with J1. |
| D3 | How role changes take effect | **Short-lived access tokens (5 minutes) with rotating refresh tokens.** A change applies at the next refresh, so within `access_token_minutes`. |
| D4 | Where archived rows go | **A separate archive database per tenant and year**, readable on request. |
| D5 | Mobile push | **FCM for both platforms, optional** by configuration. |
| D6 | Tenant admin | **A control database and platform admins** (TOTP required) who manage tenants but can't read their data. |
| D7 | Delivery | **One PR** for all of Group J, built and tested step by step in the order J2 → J3 → J1 → J4 → J5 → J6 → J7. |

## 7. Risks

- **The Postgres port touches every query.** Do it in the five steps above, with the grep test and the schema comparison, and both engines in CI before switching any deployment.
- **Archiving the audit trail.** A bug could lose history. Copy, verify, then delete, in batches; keep the archive files in backups; test restoring one.
- **The token change logs everyone out once** and changes how the web and handheld keep a session. Announce it, and test long offline handheld sessions (a shift offline must not lose its queue).
- **One PR for the whole group is very large**, and J7 touches every query. Keep each step's commits separate within the PR, run the full suite (both engines once J7 starts) at every step, and review J7 on its own.
- **Blocking private webhooks** can break an on-site integration that worked. The setting allows them, with a warning, and the release note says so.
- **Platform admins are powerful.** They can create and suspend organizations. Separate accounts, required TOTP, no access to tenant data, and every action logged.
- **Push needs outside accounts** (Firebase, Apple). Keep it optional so open-source deployments run without them.
