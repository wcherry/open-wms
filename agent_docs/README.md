# Open-WMS: Agent Docs

Reference documentation for Open-WMS, an open-source Warehouse Management System. It was written from an analysis of the code on branch `sql-lite_db` (commit `277ecf5`) and the GitHub repo `wcherry/open-wms`, on 2026-12-11.

| Document | What it covers |
|---|---|
| [architecture.md](architecture.md) | System components, runtime, request flow, module layout, data model, deployment |
| [design.md](design.md) | Conventions and patterns: layering, DTOs, errors, auth, settings, rules engine, frontend/mobile patterns |
| [features-current.md](features-current.md) | What the app does today, by domain, with a maturity rating for each feature |
| [feature-index.md](feature-index.md) | Lookup tables: every API endpoint, UI page, mobile screen, rule, setting and table, and where each lives in the code |
| [known-issues.md](known-issues.md) | Bugs and gaps found during the analysis, with file references |
| [fix-tasks.md](fix-tasks.md) | Ordered, checkable task list to fix the known issues |
| [features-suggested.md](features-suggested.md) | Suggested features and improvements, prioritized |
| [ui-ux-standards.md](ui-ux-standards.md) | UI/UX rules for every screen: writing, layout, colour and status tones, tables, forms, feedback, permissions, accessibility, dates, charts, the handheld |
| [history.md](history.md) | How the app evolved: commit timeline, branches, GitHub issues and PRs |

## Quick facts

- **Backend:** Rust (edition 2024), Actix-web 4, SQLx 0.6 (SQLite), JWT and Argon2, utoipa/Swagger. Crate `open-wms` version `0.3.0-demo`.
- **Web client:** React 19, TypeScript, Vite, MUI (`@mui/*` only). It lives in `client/frontend` and the backend serves its build.
- **Mobile client:** Flutter (Dart 3), `mobile_scanner` for barcode/QR, in `client/mobile`.
- **Database:** SQLite, created from `migrations/` (plus demo seed data) at startup. No database file is committed.
- **Tests:** backend tests in `src/tests/` (`cargo test`), web tests next to the pages (Vitest, `client/frontend/src/*.test.tsx`), Flutter tests in `client/mobile/test/`, and end-to-end tests against the Docker image in `e2e/` (Playwright) and `client/mobile/integration_test/` (see `e2e/README.md`).
- **Status:** an early-stage demo with many WIP commits. The core read paths work. Several write paths are stubs or broken (see [known-issues.md](known-issues.md)).

## Related existing material in the repo

- `README.md`: build/run instructions and handler/service naming conventions. Parts are out of date: it mentions Diesel and MySQL.
- `ERD.md`: Mermaid ER diagram of the schema (untracked).
- `agent-os/standards/**`: coding standards for the backend, database, frontend, mobile and testing (untracked). `index.yml` indexes them.
- `.claude/commands/agent-os/*`: agent-os slash commands (plan-product, shape-spec, and others).
