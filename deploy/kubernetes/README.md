# SAFE-HAVEN Kubernetes Operations

This deployment provides Istio ingress and service-to-service mTLS, blue/green API
releases, daily contract-state snapshots to encrypted S3 storage, and centralized
container logs in Loki. It is a deployment template: set the real API hostname,
registry image tags, contract/network details, storage class, and credentials for
the target cluster before applying it.

## Prerequisites

- Kubernetes 1.27 or newer with a default `StorageClass`.
- Istio installed with an ingress gateway. The `safe-haven` namespace enables
  automatic sidecar injection.
- A DNS record for the API hostname and a TLS certificate.
- A private S3 bucket with versioning enabled and a least-privilege writer role
  or credentials. Apply `s3-lifecycle.json` to the bucket.
- Docker, `kubectl`, and a registry to which the cluster can pull images.

The Loki manifest is a single-replica, filesystem-backed starter suitable for a
small cluster. It is not highly available; use a supported object store and
multiple Loki components for production scale or multi-zone recovery.

## Build and apply

Build and push immutable tags for the API and backup utility:

```bash
docker build -f deploy/kubernetes/backend.Dockerfile \
  -t ghcr.io/omotolani27-byte/safe-haven-backend:1.0.0 .
docker push ghcr.io/omotolani27-byte/safe-haven-backend:1.0.0
docker build -f deploy/kubernetes/backup.Dockerfile \
  -t ghcr.io/omotolani27-byte/safe-haven-backup:1.0.0 .
docker push ghcr.io/omotolani27-byte/safe-haven-backup:1.0.0
```

Update the two image references in `app.yaml` and `backup.yaml` to the image
tags available to the cluster. In `istio.yaml`, replace
`api.safe-haven.example.com` with the actual DNS name. Configure the backup
ConfigMap values in `backup.yaml`; the sample values point at testnet and are not
production defaults. Create the TLS secret in the ingress-gateway workload's
namespace (normally `istio-system`) under the name `safe-haven-api-tls`.

Create the backup credentials outside Git, preferably from a protected file
injected by your secret manager. The env file must define these keys:

```text
contract-id=C...
stellar-source=S...
aws-access-key-id=...
aws-secret-access-key=...
```

Create/update the Kubernetes Secret without putting values in shell history:

```bash
kubectl -n safe-haven create secret generic safe-haven-backup \
  --from-env-file=/secure/path/safe-haven-backup.env \
  --dry-run=client -o yaml | kubectl apply -f -
```

Apply namespaces first so Istio sidecar injection is active before the
application pods are admitted, then apply the rest:

```bash
kubectl apply -f deploy/kubernetes/namespaces.yaml
kubectl apply -k deploy/kubernetes
kubectl -n safe-haven get deployments,services,pods
kubectl -n logging get pods,pvc
```

Apply the S3 object-retention policy after substituting the configured bucket:

```bash
aws s3api put-bucket-lifecycle-configuration \
  --bucket "$S3_BUCKET" \
  --lifecycle-configuration file://deploy/kubernetes/s3-lifecycle.json
```

`safe-haven-blue` starts with two replicas and receives all ingress traffic;
`safe-haven-green` starts scaled to zero. The public route is HTTPS-only and
strict Istio mTLS is required for in-mesh service traffic.

## Blue/green release and rollback

Build and push the candidate API image, then promote the inactive slot:

```bash
scripts/promote_blue_green.sh green ghcr.io/omotolani27-byte/safe-haven-backend:1.1.0
```

The script updates the target slot, scales it to two replicas, waits for its
readiness probes and Deployment rollout, then switches the Istio VirtualService
to that slot. It does not scale down the previous slot; this preserves an
immediate rollback target. Roll back by promoting the previous slot with its
known-good immutable image:

```bash
scripts/promote_blue_green.sh blue ghcr.io/omotolani27-byte/safe-haven-backend:1.0.0
```

Do not promote until the new release has passed application-level checks.
The deployment readiness probe checks `/health`; it does not replace functional
or contract integration tests.

## Disaster recovery and backup operations

The CronJob runs at 02:15 UTC every day. It calls
`scripts/backup_contract.sh`, uploads a JSON logical-state snapshot and SHA-256
sidecar, and uses SSE-S3 encryption by default. Sundays also upload to `weekly/`;
the first UTC day of each month also uploads to `monthly/`. Configure S3
versioning and apply the provided lifecycle policy to keep 30 daily, 12 weekly,
and 12 monthly snapshots. Restrict the backup identity to the configured bucket
prefix. Use a separate, minimally funded read-only Stellar identity for export.

Test a backup after setup and on the first business day monthly:

```bash
job="backup-manual-$(date -u +%Y%m%d%H%M%S)"
kubectl -n safe-haven create job --from=cronjob/safe-haven-contract-backup "$job"
kubectl -n safe-haven wait --for=condition=complete "job/$job" --timeout=60m
kubectl -n safe-haven logs "job/$job"
```

Download a snapshot and its checksum from S3 and run `sha256sum -c` before
relying on it. Record the snapshot key, checksum, contract ID, network, export
ledger/time, restore-drill duration, and result in the incident record. Alert
on failed CronJobs and on the absence of a successful daily backup for 26 hours.
`backup-alerts.yaml` provides Prometheus Operator rules for these conditions;
apply it after installing kube-prometheus-stack and adjust its namespace/label
selectors to match the cluster's Prometheus configuration.

**Recovery limitation:** Soroban ledger history is authoritative. SAFE-HAVEN
contracts do not expose an arbitrary state restore/import entry point, so these
snapshots cannot restore an on-chain contract or move depositor funds. The
snapshot is for reconciliation and incident evidence. Recovery from a contract
failure requires containment, a reviewed replacement deployment when needed,
and user-signed migration through supported contract calls. Target RPO is 24
hours for the snapshot/reconciliation artifact; the under-one-hour RTO target
applies to recovery coordination and replacement-service readiness, not to
automatic on-chain state restoration. Follow [DISASTER_RECOVERY.md](../../DISASTER_RECOVERY.md).

## Logs

Fluent Bit runs as a DaemonSet, reads Kubernetes container logs, enriches them
with namespace/container metadata, and sends them to the in-cluster Loki
service. Loki retains logs for seven days on a 20 GiB PVC. Query Loki at
`http://loki.logging.svc.cluster.local:3100` from inside the cluster. Restrict
access to this endpoint to trusted cluster workloads; authentication is disabled
in this single-tenant internal-only configuration. Back up or replace the Loki
filesystem/PVC according to your cluster's storage recovery policy.
