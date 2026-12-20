//! Configuration validation and rollback support for the centralized
//! configuration management system (issue #1167).
//!
//! Provides JSON Schema based validation of configuration snapshots and a
//! versioned store that keeps the last known-good snapshot so invalid
//! changes can be rolled back without restarting services.

use std::collections::HashMap;
use std::sync::Arc;

/// A single versioned configuration snapshot.
#[derive(Debug, Clone)]
pub struct ConfigSnapshot {
    pub version: u64,
    pub payload: serde_json::Value,
    pub schema: Option<serde_json::Value>,
    pub author: String,
    pub timestamp: u64,
}

/// Errors produced while validating or applying configuration changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// The payload failed JSON Schema validation.
    Invalid(String),
    /// The requested version does not exist.
    NotFound(u64),
    /// The payload could not be parsed as JSON.
    Parse(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Invalid(msg) => write!(f, "invalid configuration: {msg}"),
            ConfigError::NotFound(v) => write!(f, "configuration version {v} not found"),
            ConfigError::Parse(msg) => write!(f, "failed to parse configuration: {msg}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Validate a configuration payload against an optional JSON Schema.
///
/// When no schema is supplied the payload is accepted as-is. When a schema is
/// present it must be a valid JSON Schema document and the payload must
/// conform to it.
pub fn validate_config(
    payload: &serde_json::Value,
    schema: Option<&serde_json::Value>,
) -> Result<(), ConfigError> {
    let Some(schema) = schema else {
        return Ok(());
    };

    let validator = jsonschema::validator_for(schema)
        .map_err(|e| ConfigError::Invalid(format!("invalid schema: {e}")))?;

    if let Err(errors) = validator.validate(payload) {
        let messages: Vec<String> = errors.map(|e| e.to_string()).collect();
        return Err(ConfigError::Invalid(messages.join("; ")));
    }

    Ok(())
}

/// Versioned configuration store with validation, rollback and an audit trail.
///
/// The store keeps every accepted snapshot keyed by version, tracks the
/// current (active) version, and records an audit entry for every change
/// attempt — including rejected ones — so operators can trace what happened.
#[derive(Debug, Default)]
pub struct ConfigStore {
    snapshots: HashMap<u64, ConfigSnapshot>,
    current: Option<u64>,
    audit: Vec<AuditEntry>,
    next_version: u64,
}

/// An entry in the configuration audit trail.
#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub version: u64,
    pub author: String,
    pub timestamp: u64,
    pub accepted: bool,
    pub detail: String,
}

impl ConfigStore {
    pub fn new() -> Self {
        Self {
            next_version: 1,
            ..Default::default()
        }
    }

    /// Apply a new configuration payload. The payload is validated against
    /// `schema` (if provided); on failure the current configuration is left
    /// untouched and the rejection is recorded in the audit trail.
    pub fn apply(
        &mut self,
        payload: serde_json::Value,
        schema: Option<serde_json::Value>,
        author: impl Into<String>,
        timestamp: u64,
    ) -> Result<u64, ConfigError> {
        let author = author.into();
        let version = self.next_version;

        if let Err(err) = validate_config(&payload, schema.as_ref()) {
            self.audit.push(AuditEntry {
                version,
                author,
                timestamp,
                accepted: false,
                detail: err.to_string(),
            });
            return Err(err);
        }

        self.snapshots.insert(
            version,
            ConfigSnapshot {
                version,
                payload,
                schema,
                author: author.clone(),
                timestamp,
            },
        );
        self.current = Some(version);
        self.next_version += 1;

        self.audit.push(AuditEntry {
            version,
            author,
            timestamp,
            accepted: true,
            detail: "applied".to_string(),
        });

        Ok(version)
    }

    /// Roll back to a previously accepted version. The rollback itself is
    /// recorded in the audit trail.
    pub fn rollback(
        &mut self,
        version: u64,
        author: impl Into<String>,
        timestamp: u64,
    ) -> Result<(), ConfigError> {
        if !self.snapshots.contains_key(&version) {
            return Err(ConfigError::NotFound(version));
        }
        self.current = Some(version);
        self.audit.push(AuditEntry {
            version,
            author: author.into(),
            timestamp,
            accepted: true,
            detail: "rollback".to_string(),
        });
        Ok(())
    }

    /// Return the currently active snapshot, if any.
    pub fn current(&self) -> Option<&ConfigSnapshot> {
        self.current.and_then(|v| self.snapshots.get(&v))
    }

    /// Return a specific snapshot by version.
    pub fn get(&self, version: u64) -> Option<&ConfigSnapshot> {
        self.snapshots.get(&version)
    }

    /// Return the full audit trail of configuration changes.
    pub fn audit_trail(&self) -> &[AuditEntry] {
        &self.audit
    }
}

/// Shared handle to a configuration store, suitable for hot-reload watchers.
pub type SharedConfigStore = Arc<std::sync::RwLock<ConfigStore>>;
