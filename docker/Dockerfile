# Stage 1: Build WASM frontend and Axum server binary
FROM rust:1.88-bookworm AS builder

WORKDIR /app

RUN rustup target add wasm32-unknown-unknown && \
    cargo install trunk --locked

COPY Cargo.toml ./
COPY crates ./crates

# Build Leptos CSR WASM assets first so rust-embed bundles them into the server binary
RUN cd crates/cofestory-ui && trunk build --release

# Build cofestory-server release binary
RUN cargo build --release -p cofestory-server

# Stage 2: Minimal runtime image
FROM debian:bookworm-slim AS runtime

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/* && \
    useradd --system --create-home --home-dir /data --shell /usr/sbin/nologin cofestory

WORKDIR /data
COPY --from=builder /app/target/release/cofestory-server /usr/local/bin/cofestory-server
RUN chown -R cofestory:cofestory /data

USER cofestory

ENV COFESTORY_BIND=0.0.0.0:3000
ENV COFESTORY_DB_PATH=/data/cofestory.db

EXPOSE 3000
VOLUME ["/data"]

CMD ["cofestory-server"]
