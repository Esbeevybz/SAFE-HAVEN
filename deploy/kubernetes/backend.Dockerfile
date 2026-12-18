FROM rust:1.89-slim-bookworm AS builder

WORKDIR /app

COPY services/Cargo.toml Cargo.toml
COPY services/Cargo.lock Cargo.lock
COPY services/src ./src

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 app \
    && useradd --system --uid 10001 --gid app --home-dir /app app

COPY --from=builder /app/target/release/safe-haven-backend /usr/local/bin/safe-haven-backend

USER 10001:10001
ENV PORT=8080 \
    RUST_LOG=info

EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/safe-haven-backend"]
