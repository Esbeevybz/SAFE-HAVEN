# Architecture

This document defines the service boundaries, inter-service communication protocol,
shared library, service discovery mechanism, and migration path for the
microservices refactor (issue #963).

## Service Boundaries

Services are split along domain boundaries. Each service owns its data and is
deployed independently.

| Service | Domain | Responsibilities | Scaling profile |
| --- | --- | --- | --- |
| `api-gateway` | Edge | Request routing, auth, rate limiting, metrics | Horizontal, high throughput |
| `core-api` | Core | Primary business logic and resource CRUD | Horizontal, moderate |
| `metrics` | Observability | Metrics collection and aggregation | Low, periodic |
| `config` | Platform | Configuration distribution | Low, static |

Boundaries follow existing module layout (`src/api`, `src/config`, `src/api/metrics`)
so extraction is incremental rather than a rewrite.

## API Gateway

The `api-gateway` is the single edge entry point for external clients. It owns
request routing and cross-cutting edge concerns, and forwards requests to the
appropriate backend service.

### Request Routing

- **Route table:** the gateway maps incoming path prefixes to backend services
  by service name, e.g. `/v1/metrics/*` → `metrics`, `/v1/*` → `core-api`.
  Routes are matched by longest prefix first so more specific routes win.
- **Resolution:** the target service name is resolved to a live instance via
  service discovery (see **Service Discovery**); the gateway does not hardcode
  instance addresses.
- **Forwarding:** the matched prefix is preserved when forwarding to the
  backend's versioned base path (`/v1/...`). Method, query string, and body are
  passed through unchanged.
- **Header propagation:** the gateway forwards `X-Request-Id` (generating one if
  absent) and `Authorization` to the backend, and returns the backend's status
  code and body to the client.
- **Fallback:** during migration, routes not yet mapped to an extracted service
  fall back to the monolith (see **Migration Path**).
- **Errors:** unknown routes return `404`; unavailable backends return `502`,
  using the standard error shape `{ "error": { "code", "message" } }`.

### Edge Concerns

- **Auth:** validates `Authorization` before forwarding; identity is passed to
  backends via the same header.
- **Rate limiting:** applied per client at the edge before routing.
- **Metrics:** request counts and latencies are recorded per route and backend.

## Inter-Service Communication

- **Synchronous:** HTTP/JSON over the internal network for request/response calls.
  - Requests carry `X-Request-Id` for tracing and `Authorization` for identity.
  - Responses use standard status codes; errors return `{ "error": { "code", "message" } }`.
- **Asynchronous:** message queues are explicitly out of scope for this issue.
- **Contract:** each service exposes a versioned base path (`/v1/...`). Breaking
  changes require a new version prefix.

## Distributed Transactions (Saga Pattern)

Multi-service transactions use the saga pattern (issue #1168) to maintain data
consistency without distributed locks. Both orchestration and choreography are
supported.

### Saga Definitions

- A saga is an ordered list of **steps**. Each step names the target service,
  the forward operation, and a **compensation** action that undoes it.
- Steps declare a **timeout**; the saga as a whole also declares a timeout.
- Every step operation carries an **idempotency key** derived from the saga id
  and step index, so retries never double-apply.

### Orchestration Engine

- An orchestration service drives the saga: it invokes each step in order,
  records the outcome, and on failure runs the compensation chain in reverse
  order for all completed steps.
- Choreography is supported by emitting step events that services subscribe to
  and react to, with the same compensation semantics.

### State Machine and Persistence

- Saga lifecycle: `pending` → `running` → (`completed` | `compensating` →
  `compensated` | `failed`).
- Saga state (current step, step results, idempotency keys) is persisted after
  every transition so a crashed orchestrator can resume from the last
  committed state on restart.
- Timeouts transition a saga to `compensating`, triggering rollback.

### Logging

- Every step start, completion, failure, compensation, and state transition is
  logged with the saga id and step index for traceability.

## Shared Library

Common functionality (config loading, error types, tracing/metrics helpers,
HTTP client) lives in a shared crate consumed by all services. This avoids
duplicated logic while keeping services independently deployable.

## Service Discovery

- Services register their instance address and health status on startup.
- Consumers resolve instances by service name through the discovery registry.
- Health checks (`/healthz`) drive registration/deregistration.
- Orchestration (Kubernetes, etc.) is out of scope; discovery is registry-based.

## Migration Path

1. Extract the first service (`metrics`) behind the gateway while the monolith
   continues to serve all other routes.
2. Route traffic to the extracted service; keep a fallback to the monolith.
3. Repeat extraction per boundary in the table above.
4. Decommission monolith routes once each service is verified.

## Acceptance Criteria Mapping

- Service boundaries: see **Service Boundaries**.
- Communication protocol: see **Inter-Service Communication**.
- Independent deployment: each service has its own build/deploy unit.
- Service discovery: see **Service Discovery**.
- First service extracted: `metrics` (step 1 of the migration path).
- Distributed transactions: see **Distributed Transactions (Saga Pattern)**.
