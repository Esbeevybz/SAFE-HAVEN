use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Configuration hierarchy: defaults > environment > tenant > runtime overrides.
#[derive(Debug, Clone, Default)]
pub struct ConfigLayer {
    pub defaults: HashMap<String, serde_json::Value>,
    pub environment: HashMap<String, serde_json::Value>,
    pub tenant: HashMap<String, HashMap<String, serde_json::Value>>,
    pub runtime: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct ConfigSnapshot {
    pub version: u64,
    pub timestamp: u64,
    pub layer: ConfigLayer,
}

#[derive(Debug, Clone)]
pub struct FeatureFlag {
    pub name: String,
    pub enabled: bool,
    pub tenant_overrides: HashMap<String, bool>,
}

#[derive(Debug, Clone)]
pub struct ConfigAuditEntry {
    pub version: u64,
    pub timestamp: u64,
    pub actor: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub enum ConfigError {
    ValidationFailed(String),
    VersionNotFound(u64),
}

pub type ConfigWatcher = Arc<dyn Fn(&ConfigSnapshot) + Send + Sync>;

/// Centralized configuration service with versioning, hot reload,
/// feature flags with tenant overrides, validation/rollback, and audit trail.
pub struct ConfigService {
    current: RwLock<Arc<ConfigSnapshot>>,
    history: RwLock<Vec<ConfigSnapshot>>,
    flags: RwLock<HashMap<String, FeatureFlag>>,
    audit: RwLock<Vec<ConfigAuditEntry>>,
    watchers: RwLock<Vec<ConfigWatcher>>,
    validator: Option<Arc<dyn Fn(&ConfigLayer) -> Result<(), String> + Send + Sync>>,
}

impl ConfigService {
    pub fn new(initial: ConfigLayer) -> Self {
        let snapshot = ConfigSnapshot {
            version: 1,
            timestamp: now(),
            layer: initial,
        };
        Self {
            current: RwLock::new(Arc::new(snapshot.clone())),
            history: RwLock::new(vec![snapshot]),
            flags: RwLock::new(HashMap::new()),
            audit: RwLock::new(Vec::new()),
            watchers: RwLock::new(Vec::new()),
            validator: None,
        }
    }

    pub fn with_validator(
        mut self,
        validator: Arc<dyn Fn(&ConfigLayer) -> Result<(), String> + Send + Sync>,
    ) -> Self {
        self.validator = Some(validator);
        self
    }

    /// Register a watcher invoked on every successful hot reload.
    pub fn watch(&self, watcher: ConfigWatcher) {
        self.watchers.write().unwrap().push(watcher);
    }

    /// Apply a new configuration layer. Validates first; on failure the
    /// previous snapshot is retained (rollback) and an error is returned.
    pub fn apply(&self, layer: ConfigLayer, actor: &str, description: &str) -> Result<u64, ConfigError> {
        if let Some(validator) = &self.validator {
            if let Err(err) = validator(&layer) {
                return Err(ConfigError::ValidationFailed(err));
            }
        }

        let mut current = self.current.write().unwrap();
        let next_version = current.version + 1;
        let snapshot = Arc::new(ConfigSnapshot {
            version: next_version,
            timestamp: now(),
            layer,
        });

        *current = snapshot.clone();
        self.history.write().unwrap().push((*snapshot).clone());
        self.audit.write().unwrap().push(ConfigAuditEntry {
            version: next_version,
            timestamp: snapshot.timestamp,
            actor: actor.to_string(),
            description: description.to_string(),
        });
        drop(current);

        for watcher in self.watchers.read().unwrap().iter() {
            watcher(&snapshot);
        }

        Ok(next_version)
    }

    /// Roll back to a previously stored version.
    pub fn rollback(&self, version: u64, actor: &str) -> Result<u64, ConfigError> {
        let target = self
            .history
            .read()
            .unwrap()
            .iter()
            .find(|s| s.version == version)
            .cloned()
            .ok_or(ConfigError::VersionNotFound(version))?;

        self.apply(target.layer, actor, &format!("rollback to version {}", version))
    }

    pub fn current(&self) -> Arc<ConfigSnapshot> {
        self.current.read().unwrap().clone()
    }

    pub fn history(&self) -> Vec<ConfigSnapshot> {
        self.history.read().unwrap().clone()
    }

    pub fn audit_trail(&self) -> Vec<ConfigAuditEntry> {
        self.audit.read().unwrap().clone()
    }

    /// Resolve a config value using hierarchy:
    /// defaults > environment > tenant > runtime overrides.
    pub fn resolve(&self, key: &str, tenant: Option<&str>) -> Option<serde_json::Value> {
        let snapshot = self.current();
        let layer = &snapshot.layer;

        if let Some(value) = layer.runtime.get(key) {
            return Some(value.clone());
        }
        if let Some(tenant_id) = tenant {
            if let Some(tenant_cfg) = layer.tenant.get(tenant_id) {
                if let Some(value) = tenant_cfg.get(key) {
                    return Some(value.clone());
                }
            }
        }
        if let Some(value) = layer.environment.get(key) {
            return Some(value.clone());
        }
        layer.defaults.get(key).cloned()
    }

    pub fn set_flag(&self, flag: FeatureFlag) {
        self.flags.write().unwrap().insert(flag.name.clone(), flag);
    }

    /// Evaluate a feature flag, honoring tenant-specific overrides.
    pub fn is_enabled(&self, name: &str, tenant: Option<&str>) -> bool {
        let flags = self.flags.read().unwrap();
        match flags.get(name) {
            Some(flag) => {
                if let Some(tenant_id) = tenant {
                    if let Some(override_val) = flag.tenant_overrides.get(tenant_id) {
                        return *override_val;
                    }
                }
                flag.enabled
            }
            None => false,
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
