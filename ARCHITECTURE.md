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
| `metrics` | Observability | Metrics collection and aggregation | Low, periodic |
| `config` | Platform | Configuration distribution | Low, static |

Boundaries follow existing module layout (`src/api`, `src/config`, `src/api/metrics`)
so extraction is incremental rather than a rewrite.

## Inter-Service Communication

- **Synchronous:** HTTP/JSON over the internal network for request/response calls.
  - Requests carry `X-Request-Id` for tracing and `Authorization` for identity.
  - Responses use standard status codes; errors return `{ "error": { "code", "message" } }`.
- **Asynchronous:** message queues are explicitly out of scope for this issue.
- **Contract:** each service exposes a versioned base path (`/v1/...`). Breaking
  changes require a new version prefix.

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
- First service extracted: `metrics` (step 1 of the migration path).
- Multi-tenancy: see **Multi-Tenancy Architecture** (context propagation, data
  isolation, quotas, configuration/feature flags, billing, audit segregation,
  admin dashboard, and testing).
