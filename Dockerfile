FROM lukemathwalker/cargo-chef:latest-rust-1.100.1 AS chef
WORKDIR /app
RUN apt update --allow-insecure-repositories
RUN apt install lld clang -y

FROM chef AS planner
COPY . .
# Compute a lock-like file for our project
RUN cargo chef prepare  --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
# Build our project dependencies, not our application!
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
# Use the checked-in .sqlx query data instead of a live database
ENV SQLX_OFFLINE=true
# Build our project
RUN cargo build --release --bin open-wms

# Must match the builder's Debian release (cargo-chef rust images are trixie) for glibc
FROM debian:trixie-slim AS runtime
WORKDIR /app
RUN apt-get update -y --allow-insecure-repositories\
    && apt-get install -y --no-install-recommends openssl ca-certificates \
    # Clean up
    && apt-get autoremove -y \
    && apt-get clean -y \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/open-wms open-wms
# COPY configuration configuration
ENV APP_ENVIRONMENT=production
ENTRYPOINT ["./open-wms"]