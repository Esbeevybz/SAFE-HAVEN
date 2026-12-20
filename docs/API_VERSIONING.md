# API Versioning Strategy

This document defines how the API is versioned, how multiple versions are supported
simultaneously, and how versions are deprecated and sunset.

## 1. Version in the URL Path

Every API endpoint is namespaced by a major version in the URL path:

```
GET /v1/services
GET /v2/services
```

- The version segment is mandatory for all public endpoints.
- Requests without a version segment are rejected with `400 Bad Request`
  (see fallback rules in section 4).
- The version in the path is the primary source of truth for routing and
  serialization.

## 2. Semantic Versioning for APIs

API versions follow `MAJOR.MINOR.PATCH` semantics, exposed via the
`X-API-Version` response header:

| Change type | Version bump | Example |
|-------------|--------------|---------|
| Breaking change (removed/renamed field, changed type, changed semantics) | MAJOR | `1.4.2` -> `2.0.0` |
| Backward-compatible addition (new optional field, new endpoint) | MINOR | `1.4.2` -> `1.5.0` |
| Bug fix / no contract change | PATCH | `1.4.2` -> `1.4.3` |

Only the MAJOR version appears in the URL path. MINOR and PATCH are
communicated through the `X-API-Version` header and the changelog below.

## 3. Version Support Lifecycle

Each MAJOR version moves through the following lifecycle:

| Stage | Description | Duration |
|-------|-------------|----------|
| **Current** | Actively developed; new features land here. | — |
| **Supported** | Receives bug and security fixes only. | At least 12 months after the next MAJOR is released |
| **Deprecated** | Still functional; responses include deprecation headers. | At least 6 months |
| **Sunset** | Removed; requests return `410 Gone`. | — |

At most two MAJOR versions are supported simultaneously (current + previous).

## 4. Version Negotiation and Fallback

Version resolution order:

1. **URL path** (`/v2/...`) — highest priority.
2. **`Accept-Version` request header** (e.g. `Accept-Version: 2.0`) — used only
   when the path has no version segment.
3. **Fallback** — if neither is present, the request is routed to the current
   MAJOR version and the response includes `X-API-Version` so clients can
   detect the version they were served.

If a requested version does not exist, the API returns `400 Bad Request` with
an error body listing the supported versions. If a requested version has been
sunset, the API returns `410 Gone` with the `Sunset` header.

## 5. Request/Response Versioning and Field Mapping

Each MAJOR version has its own request/response serializers. A version adapter
maps between the internal canonical model and the version-specific wire format:

- **Upgrade (older request -> canonical):** missing fields are filled with
  documented defaults; renamed fields are mapped to their canonical names.
- **Downgrade (canonical -> older response):** fields introduced after the
  requested version are omitted; renamed fields are emitted under their legacy
  names.

Field mapping rules are additive: a field is never silently repurposed across
versions. Any rename is recorded in the breaking-changes table below.

## 6. Deprecation Warnings in Response Headers

Deprecated versions include the following headers on every response:

```
Deprecation: true
Sunset: Sat, 31 Dec 2026 23:59:59 GMT
Link: <https://docs.example.com/api/v1>; rel="deprecation"
Warning: 299 - "API v1 is deprecated and will be removed on 2026-12-31"
```

- `Deprecation` is present for the entire Deprecated stage.
- `Sunset` indicates the planned removal date (RFC 7231 HTTP-date).
- `Link` points to migration documentation.
- `Warning` provides a human-readable message.

## 7. Breaking Changes by Version

### v2 (current)

- `GET /v2/services` returns `items` instead of `services`.
- `Service.status` is now an enum (`running`, `stopped`, `failed`) instead of a
  free-form string.
- `created_at` is now RFC 3339 with timezone offset (was Unix epoch seconds).
- Removed deprecated `GET /v1/services/:id/health`; use `GET /v2/services/:id`.

### v1 (deprecated)

- Initial public version. No breaking changes within the v1 line.

## 8. Testing Requirements

- **Per-version format validation:** request/response payloads validate against
  the schema for the requested version.
- **Backward compatibility:** v1 clients continue to receive v1-shaped
  responses while v2 is current.
- **Deprecation accuracy:** deprecated versions emit `Deprecation`, `Sunset`,
  `Link`, and `Warning` headers; current versions do not.
- **Version transitions:** upgrading a client from v1 to v2 and downgrading a
  v2 request to v1 produce the documented field mappings.
