FROM rust:1.85-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --package metrics-service

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 metrics
COPY --from=builder /app/target/release/metrics-service /usr/local/bin/metrics-service
USER metrics
EXPOSE 8180
ENV PORT=8180
ENTRYPOINT ["/usr/local/bin/metrics-service"]
