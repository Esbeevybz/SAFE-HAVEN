# Architecture

This document defines the service boundaries, inter-service communication protocol,
shared library, service discovery mechanism, and migration path for the
microservices refactor (issue #963), plus the multi-tenancy architecture
(issue #1170).

## Service Boundaries

Services are split along domain boundaries. Each service owns its data and is
deployed independently.

| Service | Domain | Responsibilities | Scaling profile |
| --- | --- | --- | --- |
| `api-gateway` | Edge | Request routing, auth, rate limiting, metrics | Horizontal, high throughput |
| `core-api` | Core | Primary business logic and resource CRUD | Horizontal, moderate |
| `metrics-service` | Observability and analytics | Business-event ingestion, aggregate metrics, activity forecasts, live dashboard updates | Independent, event-driven |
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
- **Asynchronous updates:** the metrics service streams dashboard snapshots to
  subscribed clients over Server-Sent Events. Event ingestion remains HTTP/JSON;
  message queues are out of scope.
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

## Data Consistency Patterns (Eventual Consistency)

Services replicate data asynchronously, so reads may observe stale state. The
following patterns make consistency semantics explicit and bounded (issue #1169).

### Consistency Contracts

Every API declares its consistency contract in its OpenAPI/API documentation:

| Contract | Meaning | Typical use |
| --- | --- | --- |
| `strong` | Read reflects all prior writes (single owner, no replication lag) | Auth, config |
| `read-your-writes` | A client always observes its own prior writes | User profile, resource CRUD |
| `monotonic-reads` | A client never observes older data than it already saw | Feeds, listings |
| `eventual` | Reads converge within the SLA window | Metrics, aggregates |

Contracts are declared per endpoint and enforced by the owning service.

### Read-Your-Write Consistency

- Write responses return a **version vector** (or monotonic version token) for
the written entity in a response header (`X-Consistency-Version`).
- Clients echo the token on subsequent reads (`X-Consistency-Version`); the
  service either serves a replica that has caught up to that version or routes
  the read to the primary/leader until it has.
- Session affinity is not required: the token carries the causality information.

### Causality Tracking and Ordering

- **Version vectors** track causality per entity across services: each service
  increments its own counter on write, producing `{ service: counter }` maps.
- **Vector clocks** order concurrent updates: if vector A dominates B, A is
  newer; otherwise the writes are concurrent and require conflict resolution.
- **CRDTs** are used where merge semantics are naturally commutative
  (counters, sets, last-write-wins registers) to avoid coordination.

### Conflict Resolution

- **Last-write-wins (LWW):** default for simple scalar fields, ordered by
  hybrid logical clock timestamp with service id as deterministic tie-breaker.
- **Application-specific resolution:** for domains where LWW loses data
  (e.g. carts, permissions), services define merge functions or surface
  conflicts to the client for explicit resolution.
- Concurrent writes detected via version vectors are logged with both versions
  for auditability.

### Stale Data Detection and Handling

- Reads compare the replica's version vector against the requested version;
  if the replica is behind, the service retries against a fresher replica or
  the primary, bounded by the SLA timeout.
- Responses that may be stale include `X-Data-Stale: true` and the observed
  version so clients can decide whether to retry.
- When staleness cannot be resolved within the SLA, the API returns `503` with
  error code `CONSISTENCY_SLA_EXCEEDED` rather than silently serving stale data
  for `strong`/`read-your-writes` contracts.

### Eventual Consistency SLA

- Each `eventual` contract declares a propagation target: **P99 propagation
  time ≤ 5s** within a region (configurable per service).
- Replication lag is measured and exported as a metric; alerts fire when P99
  exceeds the target.
- SLA breaches are tracked per service and reported in the consistency
  dashboard.

### User Communication

- Clients receiving `X-Data-Stale: true` may show a "data may be out of date"
  indicator and offer refresh.
- `CONSISTENCY_SLA_EXCEEDED` errors include a `retry_after` hint so clients can
  retry after propagation completes.
- Write responses include the version token so clients can immediately read
  their own writes without waiting for full propagation.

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

1. Run the independent `metrics-service` while the monolith continues to serve
   all other routes.
2. Send approved, aggregate business events to the service; keep a fallback to
   the monolith for unrelated routes.
3. Repeat extraction per boundary in the table above.
4. Decommission monolith routes once each service is verified.

## Multi-Tenancy Architecture

Multi-tenancy is a foundational requirement for platform scaling. Tenants are
isolated logically while sharing infrastructure, with quotas, configuration,
and billing tracked per tenant.

### Tenant Context Propagation

- The tenant identifier is carried as a `tenant_id` claim in the JWT issued at
  authentication time.
- The `api-gateway` validates the claim and forwards it to downstream services
  via the `X-Tenant-Id` header alongside `X-Request-Id` and `Authorization`.
- Services extract the tenant context into a request-scoped context object and
  propagate it through all internal service calls and async work.
- Requests without a valid tenant claim are rejected with `401`/`403`; there is
  no implicit default tenant.

### Data Isolation

- **Schema strategy:** shared schema with a mandatory `tenant_id` column on
  every tenant-owned table. This keeps migrations and operations simple while
  supporting isolation.
- **Enforcement:** database row-level security (RLS) policies filter rows by the
  session's `tenant_id`, set from the request context on each connection/query.
  Application queries must also scope by `tenant_id` as defense in depth.
- Cross-tenant access attempts fail at the database layer and are logged as
  security events.
- Tenant-owned tables use composite indexes/keys prefixed by `tenant_id` to
  preserve query performance.

### Resource Quotas

- Quotas are defined per tenant (e.g. storage, request volume, concurrent jobs)
  and stored in the `config` service.
- **API level:** the gateway and services enforce per-tenant rate limits and
  reject over-quota requests with `429` and a quota error code.
- **Database level:** row counts and storage usage are checked against tenant
  quotas before writes; violations are rejected transactionally.
- Quota usage is tracked continuously and surfaced to tenant admins.

### Tenant Configuration and Feature Access

- Each tenant has a configuration record (settings, rate limits, feature flags)
  resolved by the `config` service and cached per request.
- Feature flags gate access to tenant-specific capabilities; disabled features
  return `403` with a clear error code.
- Rate limits are tenant-specific and override global defaults.

### Billing and Usage Tracking

- Each tenant maps to a billing entity with its own plan and payment details.
- Usage events (requests, storage, compute) are emitted with `tenant_id` and
  aggregated per billing period.
- Billing reports are generated per tenant and reconciled against tracked usage.

### Audit Log Segregation

- Audit records include `tenant_id` and are partitioned/queried per tenant.
- Tenants can only read their own audit logs; platform admins have audited
  cross-tenant access.

### Admin Dashboard

- A tenant management surface allows platform admins to create/suspend tenants,
  configure quotas and feature flags, and view usage and billing.
- Tenant admins can view their own usage, quotas, and audit logs.

### Testing

- Verify data isolation between tenants (reads and writes).
- Verify cross-tenant access attempts fail at API and database layers.
- Verify resource quota enforcement at API and database levels.
- Validate tenant billing accuracy against tracked usage.

## Acceptance Criteria Mapping

- Service boundaries: see **Service Boundaries**.
- Communication protocol: see **Inter-Service Communication**.
- Independent deployment: each service has its own build/deploy unit.
- Service discovery: see **Service Discovery**.
- First service extracted: `metrics-service` (step 1 of the migration path).

See [docs/ANALYTICS_METRICS.md](docs/ANALYTICS_METRICS.md) for its API, data
retention, prediction method, and deployment instructions.
- First service extracted: `metrics` (step 1 of the migration path).
- Multi-tenancy: see **Multi-Tenancy Architecture** (context propagation, data
  isolation, quotas, configuration/feature flags, billing, audit segregation,
  admin dashboard, and testing).
- Distributed transactions: see **Distributed Transactions (Saga Pattern)**.
- Data consistency patterns: see **Data Consistency Patterns (Eventual Consistency)**.
