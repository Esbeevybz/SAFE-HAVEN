//! Centralized configuration management with hot reload, versioning,
//! feature flags with tenant overrides, validation, rollback, and audit trail.
//!
//! Resolution hierarchy (highest precedence last):
//! defaults > environment > tenant > runtime overrides

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// A single configuration value.
pub type ConfigValue = serde_json::Value;

/// A versioned snapshot of the full configuration.
#[derive(Debug, Clone)]
pub struct ConfigSnapshot {
    pub version: u64,
    pub timestamp: u64,
    pub values: HashMap<String, ConfigValue>,
    pub feature_flags: HashMap<String, FeatureFlag>,
}

/// Feature flag with optional per-tenant overrides.
#[derive(Debug, Clone)]
pub struct FeatureFlag {
    pub enabled: bool,
    pub tenant_overrides: HashMap<String, bool>,
}

impl FeatureFlag {
    pub fn is_enabled_for(&self, tenant: Option<&str>) -> bool {
        if let Some(t) = tenant {
            if let Some(&override_val) = self.tenant_overrides.get(t) {
                return override_val;
            }
        }
        self.enabled
    }
}

/// Audit record for every configuration change.
#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub version: u64,
    pub timestamp: u64,
    pub actor: String,
    pub description: String,
    pub rolled_back: bool,
}

/// Validation error returned when a config change is rejected.
#[derive(Debug, Clone)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "config error: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

/// Validator for configuration snapshots (e.g. JSON Schema checks).
pub trait ConfigValidator: Send + Sync {
    fn validate(&self, snapshot: &ConfigSnapshot) -> Result<(), ConfigError>;
}

/// Default validator: ensures keys are non-empty and flags are well-formed.
pub struct DefaultValidator;

impl ConfigValidator for DefaultValidator {
    fn validate(&self, snapshot: &ConfigSnapshot) -> Result<(), ConfigError> {
        for key in snapshot.values.keys() {
            if key.is_empty() {
                return Err(ConfigError("empty config key".into()));
            }
        }
        for (name, flag) in &snapshot.feature_flags {
            if name.is_empty() {
                return Err(ConfigError("empty feature flag name".into()));
            }
            let _ = flag;
        }
        Ok(())
    }
}

/// Subscriber notified on every successful config change (change stream).
pub type ChangeListener = Arc<dyn Fn(&ConfigSnapshot) + Send + Sync>;

/// Centralized configuration service.
pub struct ConfigService {
    current: RwLock<Arc<ConfigSnapshot>>,
    history: RwLock<Vec<ConfigSnapshot>>,
    audit: RwLock<Vec<AuditEntry>>,
    listeners: RwLock<Vec<ChangeListener>>,
    validator: Box<dyn ConfigValidator>,
    /// Cached resolved values per (tenant, key) for fast reads.
    cache: RwLock<HashMap<(Option<String>, String), ConfigValue>>,
}

impl ConfigService {
    pub fn new(initial: ConfigSnapshot) -> Self {
        let history = vec![initial.clone()];
        Self {
            current: RwLock::new(Arc::new(initial)),
            history: RwLock::new(history),
            audit: RwLock::new(Vec::new()),
            listeners: RwLock::new(Vec::new()),
            validator: Box::new(DefaultValidator),
            cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn with_validator(mut self, validator: Box<dyn ConfigValidator>) -> Self {
        self.validator = validator;
        self
    }

    /// Register a change listener for hot reload notifications.
    pub fn subscribe(&self, listener: ChangeListener) {
        self.listeners.write().unwrap().push(listener);
    }

    /// Current snapshot (cheap Arc clone).
    pub fn snapshot(&self) -> Arc<ConfigSnapshot> {
        self.current.read().unwrap().clone()
    }

    /// Resolve a config value using hierarchy:
    /// defaults > environment > tenant > runtime overrides.
    /// The snapshot's `values` map holds the merged result; tenant-specific
    /// overrides are keyed as `tenant:<tenant>:<key>`.
    pub fn get(&self, key: &str, tenant: Option<&str>) -> Option<ConfigValue> {
        let cache_key = (tenant.map(|t| t.to_string()), key.to_string());
        if let Some(v) = self.cache.read().unwrap().get(&cache_key) {
            return Some(v.clone());
        }
        let snap = self.snapshot();
        let resolved = self.resolve(&snap, key, tenant);
        if let Some(ref v) = resolved {
            self.cache.write().unwrap().insert(cache_key, v.clone());
        }
        resolved
    }

    fn resolve(&self, snap: &ConfigSnapshot, key: &str, tenant: Option<&str>) -> Option<ConfigValue> {
        // Runtime override (highest precedence).
        if let Some(v) = snap.values.get(&format!("runtime:{}", key)) {
            return Some(v.clone());
        }
        // Tenant override.
        if let Some(t) = tenant {
            if let Some(v) = snap.values.get(&format!("tenant:{}:{}", t, key)) {
                return Some(v.clone());
            }
        }
        // Environment override.
        if let Some(v) = snap.values.get(&format!("env:{}", key)) {
            return Some(v.clone());
        }
        // Default.
        snap.values.get(key).cloned()
    }

    /// Check whether a feature flag is enabled for a tenant.
    pub fn is_feature_enabled(&self, flag: &str, tenant: Option<&str>) -> bool {
        self.snapshot()
            .feature_flags
            .get(flag)
            .map(|f| f.is_enabled_for(tenant))
            .unwrap_or(false)
    }

    /// Apply a new configuration with validation, versioning, audit, and
    /// hot reload. On validation failure the previous config is retained
    /// (rollback) and an error is returned.
    pub fn apply(&self, mut next: ConfigSnapshot, actor: &str, description: &str) -> Result<u64, ConfigError> {
        let prev = self.snapshot();
        next.version = prev.version + 1;
        next.timestamp = now();

        if let Err(e) = self.validator.validate(&next) {
            // Rollback: keep previous snapshot, record audit entry.
            self.audit.write().unwrap().push(AuditEntry {
                version: next.version,
                timestamp: next.timestamp,
                actor: actor.to_string(),
                description: format!("rejected: {}", e),
                rolled_back: true,
            });
            return Err(e);
        }

        let arc = Arc::new(next.clone());
        *self.current.write().unwrap() = arc.clone();
        self.history.write().unwrap().push(next);
        self.cache.write().unwrap().clear();
        self.audit.write().unwrap().push(AuditEntry {
            version: arc.version,
            timestamp: arc.timestamp,
            actor: actor.to_string(),
            description: description.to_string(),
            rolled_back: false,
        });

        // Hot reload: notify listeners without restarting services.
        for listener in self.listeners.read().unwrap().iter() {
            listener(&arc);
        }
        Ok(arc.version)
    }

    /// Roll back to a specific historical version.
    pub fn rollback(&self, version: u64, actor: &str) -> Result<u64, ConfigError> {
        let target = self
            .history
            .read()
            .unwrap()
            .iter()
            .find(|s| s.version == version)
            .cloned()
            .ok_or_else(|| ConfigError(format!("version {} not found", version)))?;
        self.apply(target, actor, &format!("rollback to version {}", version))
    }

    /// Full audit trail of configuration changes.
    pub fn audit_trail(&self) -> Vec<AuditEntry> {
        self.audit.read().unwrap().clone()
    }

    /// All stored versions.
    pub fn versions(&self) -> Vec<u64> {
        self.history.read().unwrap().iter().map(|s| s.version).collect()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
