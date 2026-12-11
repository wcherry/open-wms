# OpenWMS Frontend

React 19 + TypeScript + MUI, built with [Vite](https://vite.dev/).

Requires Node 22.12+ (see `.nvmrc`; run `nvm use`).

## Scripts

- `yarn start` – dev server on http://localhost:3000, proxying `/api` to the backend on port 8080.
- `yarn build` – type-checks and builds into `build/`, which the Rust backend serves (`CLIENT_PATH`).
- `yarn preview` – serves the production build locally.
- `yarn test` – runs tests with Vitest.
