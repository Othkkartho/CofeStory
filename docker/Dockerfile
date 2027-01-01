# Stage 1: Build WASM frontend and fully static musl Axum server binary
FROM rust:1-alpine AS builder

WORKDIR /app

RUN apk add --no-cache musl-dev build-base && \
    rustup target add wasm32-unknown-unknown && \
    cargo install trunk --locked

COPY .cargo ./.cargo
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

# Build Leptos CSR WASM assets (web mode) so rust-embed bundles them into cofestory-server
RUN cd crates/cofestory-ui && trunk build --release --no-default-features --features web

# Build static cofestory-server release binary (musl, no glibc dependency)
RUN RUSTFLAGS="-C target-feature=+crt-static" cargo build --release -p cofestory-server

# Stage 2: Minimal Alpine runtime image
FROM alpine:3 AS runtime

RUN apk add --no-cache ca-certificates curl && \
    addgroup -S cofestory && \
    adduser -S -D -H -h /data -G cofestory cofestory && \
    mkdir -p /data && \
    chown -R cofestory:cofestory /data

WORKDIR /data
COPY --from=builder /app/target/release/cofestory-server /usr/local/bin/cofestory-server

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
