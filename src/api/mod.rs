use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Per-endpoint rate limit configuration.
#[derive(Clone, Copy, Debug)]
pub struct RateLimit {
    /// Maximum number of requests allowed within the window.
    pub max_requests: u32,
    /// Length of the sliding window.
    pub window: Duration,
}

impl RateLimit {
    pub const fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            max_requests,
            window,
        }
    }
}

/// Rate limits for each endpoint, configurable per environment.
#[derive(Clone, Debug)]
pub struct RateLimitConfig {
    pub default: RateLimit,
    pub endpoints: HashMap<String, RateLimit>,
    /// Clients whose requests bypass rate limiting entirely.
    pub trusted_clients: Vec<String>,
}

impl RateLimitConfig {
    /// Build a configuration appropriate for the given environment name.
    pub fn for_environment(env: &str) -> Self {
        let (default, endpoints) = match env {
            "production" => (
                RateLimit::new(100, Duration::from_secs(60)),
                HashMap::from([
                    ("login".to_string(), RateLimit::new(5, Duration::from_secs(60))),
                    ("register".to_string(), RateLimit::new(3, Duration::from_secs(60))),
                    ("search".to_string(), RateLimit::new(30, Duration::from_secs(60))),
                ]),
            ),
            "staging" => (
                RateLimit::new(500, Duration::from_secs(60)),
                HashMap::from([
                    ("login".to_string(), RateLimit::new(20, Duration::from_secs(60))),
                    ("register".to_string(), RateLimit::new(10, Duration::from_secs(60))),
                    ("search".to_string(), RateLimit::new(100, Duration::from_secs(60))),
                ]),
            ),
            // Development / test: generous limits to avoid friction.
            _ => (
                RateLimit::new(10_000, Duration::from_secs(60)),
                HashMap::from([
                    ("login".to_string(), RateLimit::new(1_000, Duration::from_secs(60))),
                    ("register".to_string(), RateLimit::new(1_000, Duration::from_secs(60))),
                    ("search".to_string(), RateLimit::new(5_000, Duration::from_secs(60))),
                ]),
            ),
        };

        Self {
            default,
            endpoints,
            trusted_clients: Vec::new(),
        }
    }

    /// Resolve the limit that applies to a given endpoint.
    pub fn limit_for(&self, endpoint: &str) -> RateLimit {
        self.endpoints
            .get(endpoint)
            .copied()
            .unwrap_or(self.default)
    }

    /// Whether the given client identifier is trusted to bypass limits.
    pub fn is_trusted(&self, client_id: &str) -> bool {
        self.trusted_clients.iter().any(|c| c == client_id)
    }
}

/// Result of a rate limit check, carrying the headers to emit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimitOutcome {
    pub allowed: bool,
    pub limit: u32,
    pub remaining: u32,
    /// Seconds until the window resets.
    pub reset: u64,
}

impl RateLimitOutcome {
    /// Headers to attach to the response.
    pub fn headers(&self) -> Vec<(String, String)> {
        vec![
            ("X-RateLimit-Limit".to_string(), self.limit.to_string()),
            ("X-RateLimit-Remaining".to_string(), self.remaining.to_string()),
            ("X-RateLimit-Reset".to_string(), self.reset.to_string()),
        ]
    }
}

struct WindowState {
    window_start: Instant,
    count: u32,
}

/// Tracks request counts per (client, endpoint) pair.
pub struct RateLimiter {
    config: RateLimitConfig,
    state: Mutex<HashMap<(String, String), WindowState>>,
    /// Total number of requests rejected by the limiter.
    violations: Mutex<u64>,
}

impl RateLimiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            state: Mutex::new(HashMap::new()),
            violations: Mutex::new(0),
        }
    }

    /// Check and record a request for the given client and endpoint.
    pub fn check(&self, client_id: &str, endpoint: &str) -> RateLimitOutcome {
        let limit = self.config.limit_for(endpoint);

        // Trusted clients bypass rate limiting.
        if self.config.is_trusted(client_id) {
            return RateLimitOutcome {
                allowed: true,
                limit: limit.max_requests,
                remaining: limit.max_requests,
                reset: limit.window.as_secs(),
            };
        }

        let now = Instant::now();
        let key = (client_id.to_string(), endpoint.to_string());
        let mut state = self.state.lock().unwrap();
        let entry = state.entry(key).or_insert(WindowState {
            window_start: now,
            count: 0,
        });

        // Reset the window if it has elapsed.
        if now.duration_since(entry.window_start) >= limit.window {
            entry.window_start = now;
            entry.count = 0;
        }

        let reset = limit
            .window
            .saturating_sub(now.duration_since(entry.window_start))
            .as_secs();

        if entry.count >= limit.max_requests {
            drop(state);
            *self.violations.lock().unwrap() += 1;
            return RateLimitOutcome {
                allowed: false,
                limit: limit.max_requests,
                remaining: 0,
                reset,
            };
        }

        entry.count += 1;
        let remaining = limit.max_requests.saturating_sub(entry.count);

        RateLimitOutcome {
            allowed: true,
            limit: limit.max_requests,
            remaining,
            reset,
        }
    }

    /// Number of requests rejected so far (for monitoring/metrics).
    pub fn violation_count(&self) -> u64 {
        *self.violations.lock().unwrap()
    }
}

/// A minimal HTTP response produced by the API layer.
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// Rate limiting middleware: wraps a handler, enforcing limits and
/// attaching rate limit headers (or returning 429 when exceeded).
pub fn rate_limit_middleware<F>(
    limiter: &RateLimiter,
    client_id: &str,
    endpoint: &str,
    handler: F,
) -> Response
where
    F: FnOnce() -> Response,
{
    let outcome = limiter.check(client_id, endpoint);

    if !outcome.allowed {
        let mut headers = outcome.headers();
        headers.push(("Retry-After".to_string(), outcome.reset.to_string()));
        return Response {
            status: 429,
            headers,
            body: "Too Many Requests".to_string(),
        };
    }

    let mut response = handler();
    response.headers.extend(outcome.headers());
    response
}

// ---------------------------------------------------------------------------
// API versioning strategy (issue #1172)
// ---------------------------------------------------------------------------

/// A semantic API version. Only the major component appears in the URL path;
/// minor and patch releases are backward compatible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl ApiVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parse a path segment such as `v1` or `v2`.
    pub fn from_path_segment(segment: &str) -> Option<Self> {
        let rest = segment.strip_prefix('v')?;
        let major: u32 = rest.parse().ok()?;
        Some(Self::new(major, 0, 0))
    }

    /// Parse a full semantic version such as `1.2.3` or `v1.2.3`.
    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim().trim_start_matches('v');
        let mut parts = trimmed.split('.');
        let major: u32 = parts.next()?.parse().ok()?;
        let minor: u32 = parts.next().unwrap_or("0").parse().ok()?;
        let patch: u32 = parts.next().unwrap_or("0").parse().ok()?;
        Some(Self::new(major, minor, patch))
    }

    /// URL path prefix for this version, e.g. `/v1`.
    pub fn path_prefix(&self) -> String {
        format!("/v{}", self.major)
    }
}

/// Lifecycle state of a major API version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionStatus {
    /// Actively supported and recommended.
    Current,
    /// Still supported but scheduled for removal.
    Deprecated,
    /// No longer served.
    Sunset,
}

/// Lifecycle metadata for a single major version.
#[derive(Clone, Debug)]
pub struct VersionLifecycle {
    pub version: ApiVersion,
    pub status: VersionStatus,
    /// RFC 8594 `Sunset` date (HTTP-date) for deprecated versions.
    pub sunset: Option<String>,
    /// Link to the migration guide for deprecated versions.
    pub migration_guide: Option<String>,
}

/// Registry of supported API versions and their lifecycle.
#[derive(Clone, Debug)]
pub struct VersionRegistry {
    versions: Vec<VersionLifecycle>,
    /// Version used when a client does not specify one.
    pub default_version: ApiVersion,
}

impl VersionRegistry {
    /// Build the default registry: `v2` current, `v1` deprecated with a
    /// six-month sunset window.
    pub fn default_registry() -> Self {
        Self {
            versions: vec![
                VersionLifecycle {
                    version: ApiVersion::new(2, 0, 0),
                    status: VersionStatus::Current,
                    sunset: None,
                    migration_guide: None,
                },
                VersionLifecycle {
                    version: ApiVersion::new(1, 0, 0),
                    status: VersionStatus::Deprecated,
                    sunset: Some("Wed, 31 Dec 2025 23:59:59 GMT".to_string()),
                    migration_guide: Some("https://docs.example.com/api/migration/v1-to-v2".to_string()),
                },
            ],
            default_version: ApiVersion::new(2, 0, 0),
        }
    }

    /// Look up the lifecycle entry for a major version.
    pub fn lifecycle(&self, version: ApiVersion) -> Option<&VersionLifecycle> {
        self.versions.iter().find(|v| v.version.major == version.major)
    }

    /// Whether the given major version is currently served.
    pub fn is_supported(&self, version: ApiVersion) -> bool {
        matches!(
            self.lifecycle(version).map(|l| l.status),
            Some(VersionStatus::Current) | Some(VersionStatus::Deprecated)
        )
    }

    /// Headers to attach for a deprecated version (Deprecation, Sunset, Link).
    pub fn deprecation_headers(&self, version: ApiVersion) -> Vec<(String, String)> {
        let mut headers = Vec::new();
        if let Some(lifecycle) = self.lifecycle(version) {
            if lifecycle.status == VersionStatus::Deprecated {
                headers.push(("Deprecation".to_string(), "true".to_string()));
                if let Some(sunset) = &lifecycle.sunset {
                    headers.push(("Sunset".to_string(), sunset.clone()));
                }
                if let Some(guide) = &lifecycle.migration_guide {
                    headers.push((
                        "Link".to_string(),
                        format!("<{}>; rel=\"deprecation\"", guide),
                    ));
                }
            }
        }
        headers
    }
}

/// Outcome of negotiating a request's API version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionNegotiation {
    /// A supported version was selected.
    Resolved(ApiVersion),
    /// The requested version is not supported; fall back to the default.
    Fallback { requested: ApiVersion, resolved: ApiVersion },
    /// The requested version is unknown and no fallback is possible.
    Unsupported(ApiVersion),
}

/// Negotiate the API version from the URL path and an optional
/// `Accept-Version` header. The path version takes precedence; when the path
/// has no version the header is used, and when neither is present the
/// registry default is applied.
pub fn negotiate_version(
    registry: &VersionRegistry,
    path: &str,
    accept_version: Option<&str>,
) -> VersionNegotiation {
    let path_version = path
        .split('/')
        .find_map(ApiVersion::from_path_segment);

    let requested = path_version
        .or_else(|| accept_version.and_then(ApiVersion::parse))
        .unwrap_or(registry.default_version);

    if registry.is_supported(requested) {
        VersionNegotiation::Resolved(requested)
    } else if registry.is_supported(registry.default_version) {
        VersionNegotiation::Fallback {
            requested,
            resolved: registry.default_version,
        }
    } else {
        VersionNegotiation::Unsupported(requested)
    }
}

/// A version adapter maps a payload between two API versions, providing
/// backward-compatible field mapping (rename/add/remove).
#[derive(Clone, Debug, Default)]
pub struct VersionAdapter {
    /// Field renames applied when upgrading: `(old_name, new_name)`.
    pub renames: Vec<(String, String)>,
    /// Fields added when upgrading to the newer version.
    pub added: Vec<(String, String)>,
    /// Fields removed when upgrading to the newer version.
    pub removed: Vec<String>,
}

impl VersionAdapter {
    /// Upgrade a field map from an older version to a newer one.
    pub fn upgrade(&self, fields: &HashMap<String, String>) -> HashMap<String, String> {
        let mut out = fields.clone();
        for old in &self.removed {
            out.remove(old);
        }
        for (old, new) in &self.renames {
            if let Some(value) = out.remove(old) {
                out.insert(new.clone(), value);
            }
        }
        for (key, value) in &self.added {
            out.entry(key.clone()).or_insert_with(|| value.clone());
        }
        out
    }

    /// Downgrade a field map from a newer version to an older one.
    pub fn downgrade(&self, fields: &HashMap<String, String>) -> HashMap<String, String> {
        let mut out = fields.clone();
        for (key, _) in &self.added {
            out.remove(key);
        }
        for (old, new) in &self.renames {
            if let Some(value) = out.remove(new) {
                out.insert(old.clone(), value);
            }
        }
        out
    }
}

/// Versioning middleware: negotiates the version, rejects unsupported
/// versions with 400, and attaches deprecation headers for deprecated ones.
pub fn version_middleware<F>(
    registry: &VersionRegistry,
    path: &str,
    accept_version: Option<&str>,
    handler: F,
) -> Response
where
    F: FnOnce(ApiVersion) -> Response,
{
    let resolved = match negotiate_version(registry, path, accept_version) {
        VersionNegotiation::Resolved(v) => v,
        VersionNegotiation::Fallback { resolved, .. } => resolved,
        VersionNegotiation::Unsupported(requested) => {
            return Response {
                status: 400,
                headers: vec![("Content-Type".to_string(), "text/plain".to_string())],
                body: format!("Unsupported API version: v{}", requested.major),
            };
        }
    };

    let mut response = handler(resolved);
    response
        .headers
        .push(("X-API-Version".to_string(), format!("v{}", resolved.major)));
    response
        .headers
        .extend(registry.deprecation_headers(resolved));
    response
}
