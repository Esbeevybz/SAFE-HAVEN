# Business Metrics Service

`metrics-service` is an independently deployable Rust service for aggregate
business metrics and activity forecasts. It accepts a small allow-list of
business events, exposes dashboard snapshots, and publishes live snapshots to
subscribers through Server-Sent Events (SSE).

## Run and test

From the repository root:

```sh
cargo run -p metrics-service
cargo test -p metrics-service
```

The service listens on port `8180` by default. Set `PORT` to change it and
`CORS_ORIGIN` to the exact frontend origin (default `http://localhost:5173`).
The local Docker Compose environment starts this service with the frontend.

## API

All API routes are versioned under `/v1`.

| Method and path | Purpose |
| --- | --- |
| `GET /healthz` | Liveness check |
| `POST /v1/events` | Ingest an event and return the updated dashboard snapshot |
| `GET /v1/dashboard` | Read aggregate metrics, event totals, cohorts, and recent activity |
| `GET /v1/predictions` | Read next-week aggregate cohort activity projections |
| `GET /v1/stream` | Receive an initial snapshot and subsequent snapshots over SSE |

Example ingestion:

```sh
curl -X POST http://localhost:8180/v1/events \
  -H 'Content-Type: application/json' \
  -d '{"id":"6f9d1c00-b7f2-4c12-9ce6-51b9c612a54c","event_type":"wallet_connected","cohort":"new_user"}'
```

`event_type` is one of `wallet_connected`, `deposit_created`, or
`withdrawal_completed`; `cohort` is `new_user`, `returning_user`, or `unknown`.
The UUID `id` makes retries idempotent while the event remains in the retained
window. Reusing an ID returns `409 duplicate_event`; a successful ingestion
returns `202 Accepted`.

## Data and forecasting

Events include only the ID, allow-listed event type, cohort label, and
server-assigned timestamp. Unknown request fields are rejected, so personal
identifiers and arbitrary event payloads are not accepted. The service retains
up to 100,000 recent events in memory; data resets when the process restarts.
Use durable event storage before relying on this service for historical
reporting.

The dashboard reports retained event totals, a connection-to-deposit rate, a
seven-day activity series, and aggregate cohort counts. Forecasts linearly
extrapolate each cohort's daily event counts over the previous seven calendar
days into the next seven. They are directional aggregate estimates, not
individual user predictions; low-volume data should not be treated as
statistically reliable.

The frontend dashboard is visible to contract admins and reads only the
metrics service. Event producers should send events after business operations
have succeeded; this service does not infer events from the blockchain.
