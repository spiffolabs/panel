# syntax=docker/dockerfile:1.7
# Spiffo Panel API - multi-stage Rust build.
#
# The dependency layer is cached separately: a dummy main.rs is compiled first,
# then the real sources are copied and only the crate itself is rebuilt. The
# final binary name is auto-detected, or set BIN_NAME at build time.

FROM rust:1.100.1-bookworm AS builder

SHELL ["/bin/bash", "-o", "pipefail", "-c"]
WORKDIR /build

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        pkg-config \
        libssl-dev \
        libsqlite3-dev \
        cmake \
    && rm -rf /var/lib/apt/lists/*

# Manifest first for dependency caching.
COPY Cargo.toml Cargo.lock* ./

RUN mkdir -p src \
    && printf 'pub fn placeholder() {}\n' > src/lib.rs \
    && printf 'fn main() {}\n' > src/main.rs \
    && (if [ -f Cargo.lock ]; then cargo build --release --locked; else cargo build --release; fi || true) \
    && rm -rf src

# Everything else (src, migrations, embedded assets, lockfile).
COPY . .

RUN if [ -f Cargo.lock ]; then cargo build --release --locked; else cargo build --release; fi \
    && mkdir -p /out \
    && if [ -n "${BIN_NAME:-}" ]; then \
         install -Dm755 "target/release/${BIN_NAME}" /out/spiffo-api; \
       else \
         bin="$(find target/release -maxdepth 1 -type f -perm -111 \
                  ! -name '*.so' ! -name '*.d' ! -name 'xtask' \
                  -printf '%T@ %p\n' | sort -nr | head -n 1 | cut -d' ' -f2-)"; \
         test -n "$bin"; \
         install -Dm755 "$bin" /out/spiffo-api; \
       fi

FROM debian:bookworm-slim AS runtime

LABEL org.opencontainers.image.title="spiffo-api" \
      org.opencontainers.image.description="Spiffo Panel API"

# curl is the healthcheck; tar/zstd/gzip support real backup archives.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        tini \
        tar \
        zstd \
        gzip \
        libsqlite3-0 \
        libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 spiffo \
    && useradd --uid 10001 --gid 10001 --no-create-home \
         --home-dir /home/spiffo --shell /usr/sbin/nologin spiffo \
    && mkdir -p /data/backups /home/spiffo \
    && chown -R 10001:10001 /data /home/spiffo \
    && chmod 700 /data /data/backups

COPY --from=builder /out/spiffo-api /usr/local/bin/spiffo-api

WORKDIR /app
USER 10001:10001

ENV HOME=/home/spiffo \
    SPIFFO_BIND=0.0.0.0:8080 \
    SPIFFO_DATA_DIR=/data \
    RUST_LOG=info

EXPOSE 8080
VOLUME ["/data"]

HEALTHCHECK --interval=15s --timeout=5s --start-period=30s --retries=5 \
    CMD curl -fsS --max-time 4 http://127.0.0.1:8080/api/v1/health || exit 1

ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/spiffo-api"]

# Development stage used by deploy/dev.override.yml (cargo watch + bind mount).
FROM rust:1.100.1-bookworm AS dev

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        pkg-config \
        libssl-dev \
        libsqlite3-dev \
        cmake \
    && rm -rf /var/lib/apt/lists/* \
    && cargo install cargo-watch --locked

COPY Cargo.toml Cargo.lock* ./
COPY . .

RUN if [ -f Cargo.lock ]; then cargo build --locked; else cargo build; fi

EXPOSE 8080
CMD ["cargo", "watch", "-x", "run"]