//! API versioning strategy for backward compatibility.
//!
//! Provides URL-path versioning (`/v1/`, `/v2/`, ...), version negotiation with
//! fallback, request/response field mapping between versions, and deprecation
//! signalling via `Deprecation` / `Sunset` response headers.

use std::collections::HashMap;
use std::fmt;

/// A semantic API version, e.g. `v1`, `v2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ApiVersion {
    pub major: u32,
}

impl ApiVersion {
    pub const fn new(major: u32) -> Self {
        Self { major }
    }

    /// Parse a path segment such as `v1` or `v2`.
    pub fn parse(segment: &str) -> Option<Self> {
        let trimmed = segment.trim_start_matches('v').trim_start_matches('V');
        trimmed.parse::<u32>().ok().map(Self::new)
    }

    /// Path prefix for this version, e.g. `/v1`.
    pub fn path_prefix(&self) -> String {
        format!("/v{}", self.major)
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}", self.major)
    }
}

/// Lifecycle state of an API version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionStatus {
    /// Actively supported and recommended.
    Current,
    /// Still supported but deprecated; clients should migrate.
    Deprecated,
    /// No longer supported; requests are rejected.
    Sunset,
}

/// Support lifecycle metadata for a single version.
#[derive(Debug, Clone)]
pub struct VersionPolicy {
    pub version: ApiVersion,
    pub status: VersionStatus,
    /// RFC 8594 `Sunset` header value (HTTP-date) when the version will be removed.
    pub sunset: Option<String>,
    /// Human-readable migration guidance.
    pub deprecation_note: Option<String>,
}

/// Registry of supported versions and the negotiation policy.
#[derive(Debug, Clone)]
pub struct VersionRegistry {
    policies: HashMap<ApiVersion, VersionPolicy>,
    /// Version used when a client does not specify one.
    default_version: ApiVersion,
}

impl VersionRegistry {
    pub fn new(default_version: ApiVersion) -> Self {
        Self {
            policies: HashMap::new(),
            default_version,
        }
    }

    pub fn register(&mut self, policy: VersionPolicy) {
        self.policies.insert(policy.version, policy);
    }

    pub fn policy(&self, version: ApiVersion) -> Option<&VersionPolicy> {
        self.policies.get(&version)
    }

    /// Negotiate a version from an explicit path version and/or an
    /// `Accept-Version` header, falling back to the default version.
    ///
    /// Returns `None` if the resolved version is sunset or unknown.
    pub fn negotiate(
        &self,
        path_version: Option<ApiVersion>,
        accept_version: Option<&str>,
    ) -> Option<ApiVersion> {
        let requested = path_version
            .or_else(|| accept_version.and_then(ApiVersion::parse))
            .unwrap_or(self.default_version);

        match self.policies.get(&requested) {
            Some(p) if p.status != VersionStatus::Sunset => Some(requested),
            // Fallback to the default version when the requested one is unknown.
            None => match self.policies.get(&self.default_version) {
                Some(p) if p.status != VersionStatus::Sunset => Some(self.default_version),
                _ => None,
            },
            Some(_) => None,
        }
    }

    /// Build deprecation-related response headers for a resolved version.
    pub fn response_headers(&self, version: ApiVersion) -> Vec<(String, String)> {
        let mut headers = vec![("X-API-Version".to_string(), version.to_string())];
        if let Some(policy) = self.policies.get(&version) {
            if policy.status == VersionStatus::Deprecated {
                headers.push(("Deprecation".to_string(), "true".to_string()));
                if let Some(sunset) = &policy.sunset {
                    headers.push(("Sunset".to_string(), sunset.clone()));
                }
                if let Some(note) = &policy.deprecation_note {
                    headers.push(("Link".to_string(), note.clone()));
                }
            }
        }
        headers
    }
}

/// A field mapping between two API versions.
#[derive(Debug, Clone)]
pub struct FieldMapping {
    /// Field name in the source version.
    pub from: String,
    /// Field name in the target version.
    pub to: String,
}

/// Version adapter translating request/response payloads between versions.
#[derive(Debug, Clone, Default)]
pub struct VersionAdapter {
    mappings: Vec<FieldMapping>,
}

impl VersionAdapter {
    pub fn new(mappings: Vec<FieldMapping>) -> Self {
        Self { mappings }
    }

    /// Upgrade a payload from an older version to a newer one.
    pub fn upgrade(&self, payload: HashMap<String, String>) -> HashMap<String, String> {
        self.remap(payload, true)
    }

    /// Downgrade a payload from a newer version to an older one.
    pub fn downgrade(&self, payload: HashMap<String, String>) -> HashMap<String, String> {
        self.remap(payload, false)
    }

    fn remap(&self, payload: HashMap<String, String>, forward: bool) -> HashMap<String, String> {
        let mut out = HashMap::with_capacity(payload.len());
        for (key, value) in payload {
            let mapped = self
                .mappings
                .iter()
                .find(|m| if forward { m.from == key } else { m.to == key })
                .map(|m| if forward { m.to.clone() } else { m.from.clone() })
                .unwrap_or(key);
            out.insert(mapped, value);
        }
        out
    }
}

/// Extract the version segment from a request path such as `/v2/users`.
pub fn version_from_path(path: &str) -> Option<ApiVersion> {
    path.trim_start_matches('/')
        .split('/')
        .next()
        .and_then(ApiVersion::parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> VersionRegistry {
        let mut reg = VersionRegistry::new(ApiVersion::new(2));
        reg.register(VersionPolicy {
            version: ApiVersion::new(1),
            status: VersionStatus::Deprecated,
            sunset: Some("Wed, 31 Dec 2025 23:59:59 GMT".to_string()),
            deprecation_note: Some("<https://docs.example.com/migrate-v2>; rel=\"deprecation\"".to_string()),
        });
        reg.register(VersionPolicy {
            version: ApiVersion::new(2),
            status: VersionStatus::Current,
            sunset: None,
            deprecation_note: None,
        });
        reg
    }

    #[test]
    fn parses_version_from_path() {
        assert_eq!(version_from_path("/v1/users"), Some(ApiVersion::new(1)));
        assert_eq!(version_from_path("/v2"), Some(ApiVersion::new(2)));
        assert_eq!(version_from_path("/users"), None);
    }

    #[test]
    fn negotiates_and_falls_back() {
        let reg = registry();
        assert_eq!(reg.negotiate(Some(ApiVersion::new(1)), None), Some(ApiVersion::new(1)));
        assert_eq!(reg.negotiate(None, Some("v2")), Some(ApiVersion::new(2)));
        // Unknown version falls back to default.
        assert_eq!(reg.negotiate(Some(ApiVersion::new(9)), None), Some(ApiVersion::new(2)));
        // No version specified uses default.
        assert_eq!(reg.negotiate(None, None), Some(ApiVersion::new(2)));
    }

    #[test]
    fn emits_deprecation_headers() {
        let reg = registry();
        let headers = reg.response_headers(ApiVersion::new(1));
        assert!(headers.iter().any(|(k, v)| k == "Deprecation" && v == "true"));
        assert!(headers.iter().any(|(k, _)| k == "Sunset"));
        let current = reg.response_headers(ApiVersion::new(2));
        assert!(!current.iter().any(|(k, _)| k == "Deprecation"));
    }

    #[test]
    fn maps_fields_between_versions() {
        let adapter = VersionAdapter::new(vec![FieldMapping {
            from: "user_name".to_string(),
            to: "username".to_string(),
        }]);
        let mut payload = HashMap::new();
        payload.insert("user_name".to_string(), "alice".to_string());
        let upgraded = adapter.upgrade(payload.clone());
        assert_eq!(upgraded.get("username").map(String::as_str), Some("alice"));
        let downgraded = adapter.downgrade(upgraded);
        assert_eq!(downgraded.get("user_name").map(String::as_str), Some("alice"));
    }
}
