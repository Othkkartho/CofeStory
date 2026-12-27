# Stage 1: Build WASM frontend and Axum server binary
FROM rust:1-bookworm AS builder

WORKDIR /app

RUN apt-get update && \
    apt-get install -y --no-install-recommends pkg-config libssl-dev && \
    rm -rf /var/lib/apt/lists/* && \
    rustup target add wasm32-unknown-unknown && \
    cargo install trunk --locked

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

# Build Leptos CSR WASM assets (web mode) so rust-embed bundles them into cofestory-server
RUN cd crates/cofestory-ui && trunk build --release --no-default-features --features web

# Build cofestory-server release binary
RUN cargo build --release -p cofestory-server

# Stage 2: Minimal runtime image
FROM debian:bookworm-slim AS runtime

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl && \
    rm -rf /var/lib/apt/lists/* && \
    useradd --system --create-home --home-dir /data --shell /usr/sbin/nologin cofestory

WORKDIR /data
COPY --from=builder /app/target/release/cofestory-server /usr/local/bin/cofestory-server
RUN chown -R cofestory:cofestory /data

USER cofestory

ENV COFESTORY_BIND=0.0.0.0:3000
ENV COFESTORY_DB_PATH=/data/cofestory.db
# web: Web UI + REST API (browser & app clients)
# api (alias: app): API-only headless server for native desktop/mobile apps
ENV COFESTORY_SERVER_MODE=web

EXPOSE 3000
VOLUME ["/data"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -fsS http://127.0.0.1:3000/api/health || exit 1

CMD ["cofestory-server"]
