# syntax=docker/dockerfile:1

FROM rust:1.88-bookworm AS builder
WORKDIR /build

COPY Cargo.toml Cargo.lock* ./
COPY src ./src

RUN cargo build --release --locked || cargo build --release

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN groupadd --gid 10001 appgroup \
    && useradd --uid 10001 --gid 10001 --shell /usr/sbin/nologin --no-create-home appuser

COPY --from=builder /build/target/release/rust-massivedecks /usr/local/bin/rust-massivedecks
COPY static ./static
COPY data ./data

RUN chown -R 10001:10001 /app

USER 10001:10001

ENV HOST=0.0.0.0 \
    PORT=8080 \
    DATA_DIR=/app/data/decks \
    STATIC_DIR=/app/static \
    RUST_LOG=info

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/rust-massivedecks", "--healthcheck"]

ENTRYPOINT ["/usr/local/bin/rust-massivedecks"]
