# Provider-neutral operations groundwork

This document records the portable foundations for issues #1158, #1161, #1160,
and #1159. The repository has no selected cloud, billing feed, KMS, or real
database driver. The code here therefore supplies reusable service-level
building blocks, not production cloud integrations or a claim of multi-cloud
readiness.

## Secret rotation (#1158)

`services/src/key_management.rs` contains lifecycle orchestration and a
periodic `run_rotation_scheduler`. It defaults to a 90-day key lifetime and
rotates expired keys. Production still requires a non-exportable HSM/KMS
provider, a durable repository with cross-instance atomic rotation, and an
append-only audit sink. The service executable does not start the scheduler
until those deployment-owned adapters and operator authorization exist.

Run the focused checks with:

```sh
cargo test -p safe-haven-backend key_management
```

## Cost and budget tracking (#1161)

`services/src/budget_tracking.rs` tracks observed costs in millionths of a
currency unit for one `YYYY-MM` period. It deduplicates retried events,
rejects conflicting event IDs and mismatched periods, detects threshold
crossings, and reports remaining budget. The tracker is in-memory and does
not estimate prices or pull cloud billing data. A production deployment must
persist accepted events and connect a trusted billing exporter before treating
these figures as authoritative.

Run the focused checks with:

```sh
cargo test -p safe-haven-backend budget_tracking
```

## Database sharding and replication (#1160)

`services/src/sharding.rs` maps a stable record key to a primary using
rendezvous hashing and exposes the configured replica identifiers. This is a
deterministic routing primitive only: it does not provision databases, copy
records, manage migrations, elect primaries, or promise replica freshness.

Before deploying it, the application must choose a stable partition key and
define migration/resharding behavior. Writes must go to the primary. Reads
from replicas are only safe for code paths whose consistency requirements
permit replica lag. Durable high availability requires a database-specific
replication and failover implementation, backups, and tested recovery. Every
service instance must use the same versioned shard map; changing membership
can remap records and requires an explicit data migration.

Run the focused checks with:

```sh
cargo test -p safe-haven-backend sharding
```

## Multi-region and multi-cloud deployment (#1159)

The backend service is currently stateful in places (for example, rate limits
and monitoring history are held in process memory). A portable deployment
must externalize shared state before placing multiple instances behind a
regional load balancer. The following deployment contract is the baseline:

- Package the service as an OCI image and configure listeners/health checks
  through environment variables; never bake credentials into the image.
- Deploy at least one independently health-checked service instance per
  region. Use a provider-neutral DNS/global traffic manager for regional
  health-based routing.
- Keep secrets in each provider's managed secret store, with least-privilege
  identities and rotation/audit adapters wired into `KeyManager`.
- Keep durable data in an explicitly selected database topology. Define write
  ownership, replication lag limits, backup retention, and failover authority
  before enabling cross-region writes.
- Export usage records to the budget tracker from the selected billing
  provider. Alert on budget thresholds and missing/stale billing data.
- Exercise regional isolation, failover, recovery, and cost alarms in
  non-production before routing production traffic across regions.

No cloud-specific manifests or deployment pipeline are added until a provider
and database are selected. The service-level sharding and budget primitives do
not replace these operational integrations.
