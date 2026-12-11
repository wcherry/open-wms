# ---------- Frontend (React + Vite) ----------
FROM node:26-slim AS frontend
WORKDIR /app/client/frontend
RUN npm install -g yarn@1.22.22
# Install dependencies first so this layer is cached until package.json/yarn.lock change
COPY client/frontend/package.json client/frontend/yarn.lock ./
RUN yarn install --frozen-lockfile
COPY client/frontend/ ./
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
COPY src ./src
# Use the checked-in .sqlx query data instead of a live database
ENV SQLX_OFFLINE=true
RUN cargo build --release --bin open-wms

# ---------- Runtime ----------
# Must match the builder's Debian release (cargo-chef rust images are trixie) for glibc
FROM debian:trixie-slim AS runtime
WORKDIR /app
RUN apt-get update -y \
    && apt-get install -y --no-install-recommends openssl ca-certificates \
    && apt-get autoremove -y \
    && apt-get clean -y \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/open-wms open-wms
COPY --from=frontend /app/client/frontend/build ./client/frontend/build
ENV APP_ENVIRONMENT=production
ENV CLIENT_PATH=/app/client/frontend/build
EXPOSE 8080
ENTRYPOINT ["./open-wms"]
