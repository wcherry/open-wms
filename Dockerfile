# ---------- Frontend (React + Vite) ----------
FROM node:26-slim AS frontend
WORKDIR /app/client/frontend
# Yarn is the version package.json's packageManager names, fetched by corepack. Corepack left
# Node's own image at Node 25, so install it first.
RUN npm install -g corepack@0.31.0 && corepack enable
# Install dependencies first so this layer is cached until package.json/yarn.lock change
COPY client/frontend/package.json client/frontend/yarn.lock client/frontend/.yarnrc.yml ./
RUN yarn install --immutable
COPY client/frontend/ ./
# Stamp the image's identity into version.txt, which vite.config.ts inlines into the bundle for the
# side menu's footer (design.md §15.1). Generated here, never committed: outside an image build there
# is no version to report. Both are optional: an unstamped build shows no version rather than
# failing, and this stage has no .git to fall back to. The publish workflow passes them.
ARG APP_VERSION=""
ARG BUILD_COMMIT=""
RUN node scripts/write-version.mjs
RUN yarn build

# ---------- Backend (Rust) ----------
FROM lukemathwalker/cargo-chef:latest-rust-1.100.1 AS chef
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends lld clang \
    && rm -rf /var/lib/apt/lists/*

FROM chef AS planner
COPY Cargo.toml Cargo.lock rust-toolchain.toml build.rs ./
COPY src ./src
# Compute a lock-like file for our project
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
# Build our project dependencies, not our application!
RUN cargo chef cook --release --recipe-path recipe.json
COPY Cargo.toml Cargo.lock rust-toolchain.toml build.rs ./
COPY .sqlx ./.sqlx
# Migrations are embedded into the binary by sqlx::migrate!()
COPY migrations ./migrations
COPY migrations_control ./migrations_control
COPY src ./src
# Use the checked-in .sqlx query data instead of a live database
ENV SQLX_OFFLINE=true
RUN cargo build --release --bin open-wms

# ---------- Runtime ----------
# Must match the builder's Debian release (cargo-chef rust images are trixie) for glibc
FROM debian:trixie-slim AS runtime
WORKDIR /app
# curl is for the HEALTHCHECK only
RUN apt-get update -y \
    && apt-get install -y --no-install-recommends openssl ca-certificates curl \
    && apt-get autoremove -y \
    && apt-get clean -y \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app openwms \
    && mkdir -p /data && chown openwms /data
COPY --from=builder /app/target/release/open-wms open-wms
COPY --from=frontend /app/client/frontend/build ./client/frontend/build
ARG APP_VERSION=""
LABEL org.opencontainers.image.title="OpenWMS" org.opencontainers.image.version="${APP_VERSION}"
ENV APP_ENVIRONMENT=production
ENV CLIENT_PATH=/app/client/frontend/build
# The SQLite databases live on a volume. JWT_SECRET has no default: pass it at run time.
ENV DATABASE_URL=sqlite:///data/open_wms.db
ENV PORT=8080
VOLUME ["/data"]
USER openwms
EXPOSE 8080
# /healthcheck answers 200 when the database answers (design.md §15.1)
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl -fsS http://127.0.0.1:${PORT}/healthcheck || exit 1
ENTRYPOINT ["./open-wms"]
