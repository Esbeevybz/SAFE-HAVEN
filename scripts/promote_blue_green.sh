#!/usr/bin/env bash

set -euo pipefail

usage() {
    echo "Usage: $0 <blue|green> <immutable-image-reference>" >&2
    echo "Example: $0 green ghcr.io/omotolani27-byte/safe-haven-backend:1.2.3" >&2
}

if [[ $# -ne 2 ]]; then
    usage
    exit 2
fi

slot="$1"
image="$2"
namespace="${KUBE_NAMESPACE:-safe-haven}"

if [[ "$slot" != "blue" && "$slot" != "green" ]]; then
    usage
    exit 2
fi

if [[ -z "$image" || "$image" == *:latest ]]; then
    echo "ERROR: provide an immutable image tag or digest; 'latest' is not allowed." >&2
    exit 2
fi

command -v kubectl >/dev/null || {
    echo "ERROR: kubectl is required." >&2
    exit 1
}

deployment="safe-haven-${slot}"
container="safe-haven"
active_slot=$(kubectl -n "$namespace" get virtualservice safe-haven \
    -o jsonpath='{.spec.http[0].route[0].destination.subset}')

if [[ "$active_slot" != "blue" && "$active_slot" != "green" ]]; then
    echo "ERROR: could not determine the currently active slot (got '$active_slot')." >&2
    exit 1
fi

if [[ "$active_slot" == "$slot" ]]; then
    echo "ERROR: $slot is already active; promote the inactive slot instead." >&2
    exit 1
fi

echo "==> Updating inactive $slot deployment to $image"
kubectl -n "$namespace" set image "deployment/$deployment" "$container=$image"
kubectl -n "$namespace" scale "deployment/$deployment" --replicas=2
kubectl -n "$namespace" rollout status "deployment/$deployment" --timeout=5m

echo "==> Sending all ingress traffic to $slot"
patch=$(printf \
    '[{"op":"replace","path":"/spec/http/0/route","value":[{"destination":{"host":"safe-haven.%s.svc.cluster.local","subset":"%s"},"weight":100}]}]' \
    "$namespace" "$slot")
kubectl -n "$namespace" patch virtualservice safe-haven --type=json --patch "$patch"

echo "==> Promotion complete. The previous slot remains running for rollback."
echo "    Roll back by promoting the previous slot with its known-good image."
