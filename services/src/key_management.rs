//! Key lifecycle orchestration around an HSM-backed provider.
//!
//! This module stores only opaque HSM handles and key metadata. Production
//! deployments must supply durable repository and audit implementations.

use argon2::{Algorithm, Argon2, Params, Version};
use rand::{rngs::OsRng, RngCore};
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use thiserror::Error;
use zeroize::Zeroizing;

const KEY_ID_MAX_LENGTH: usize = 128;
const PASSWORD_SALT_LENGTH: usize = 16;
const DERIVED_KEY_LENGTH: usize = 32;

#[derive(Debug, Error)]
pub enum KeyManagementError {
    #[error("invalid key-management input: {0}")]
    InvalidInput(&'static str),
    #[error("key-management provider error: {0}")]
    Provider(String),
    #[error("key metadata repository error: {0}")]
    Repository(String),
    #[error("key audit sink error: {0}")]
    Audit(String),
    #[error("key-management operation lock is poisoned")]
    LockPoisoned,
    #[error("key version counter overflow")]
    VersionOverflow,
    #[error("system clock is before the Unix epoch")]
    ClockError,
    #[error("secure random number generation failed: {0}")]
    Random(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStatus {
    Active,
    Retired,
    Compromised,
}

/// Metadata for a key held by an HSM. The handle is never key material.
#[derive(Clone)]
pub struct KeyRecord {
    pub key_id: String,
    pub version: u32,
    pub hsm_handle: String,
    pub created_at: u64,
    pub expires_at: u64,
    pub status: KeyStatus,
}

impl std::fmt::Debug for KeyRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("KeyRecord")
            .field("key_id", &self.key_id)
            .field("version", &self.version)
            .field("hsm_handle", &"[REDACTED]")
            .field("created_at", &self.created_at)
            .field("expires_at", &self.expires_at)
            .field("status", &self.status)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyOperation {
    Created,
    Rotated,
    Retired,
    CompromiseDetected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditOutcome {
    Succeeded,
    Failed,
}

/// Audit events intentionally contain no password, key material, or HSM handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyAuditEvent {
    pub key_id: String,
    pub version: u32,
    pub operation: KeyOperation,
    pub outcome: AuditOutcome,
    pub timestamp: u64,
}

/// Provider implementations should use non-exportable keys and retain retired
/// keys for any required historical decrypt/verification operations.
pub trait HsmKeyProvider: Send + Sync {
    fn generate_key(&self, key_id: &str, version: u32) -> Result<String, String>;
    fn retire_key(&self, hsm_handle: &str) -> Result<(), String>;
    fn quarantine_key(&self, hsm_handle: &str) -> Result<(), String>;
}

/// Production implementations should persist all versions durably and enforce
/// unique versions/active keys across concurrent service instances.
pub trait KeyRepository: Send + Sync {
    fn list(&self, key_id: &str) -> Result<Vec<KeyRecord>, String>;
    fn list_all(&self) -> Result<Vec<KeyRecord>, String>;
    fn store(&self, record: KeyRecord) -> Result<(), String>;
    /// Atomically store the new active version and retire the prior version.
    fn commit_rotation(
        &self,
        new_record: KeyRecord,
        retired_record: Option<KeyRecord>,
    ) -> Result<(), String>;
}

/// Production implementations should durably append events and alert on failure.
pub trait KeyAuditSink: Send + Sync {
    fn record(&self, event: KeyAuditEvent) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy)]
pub struct KeyRotationPolicy {
    pub interval: Duration,
}

impl Default for KeyRotationPolicy {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(90 * 24 * 60 * 60),
        }
    }
}

pub struct KeyManager {
    hsm: Arc<dyn HsmKeyProvider>,
    repository: Arc<dyn KeyRepository>,
    audit: Arc<dyn KeyAuditSink>,
    policy: KeyRotationPolicy,
    operation_lock: Mutex<()>,
}

impl KeyManager {
    pub fn new(
        hsm: Arc<dyn HsmKeyProvider>,
        repository: Arc<dyn KeyRepository>,
        audit: Arc<dyn KeyAuditSink>,
        policy: KeyRotationPolicy,
    ) -> Result<Self, KeyManagementError> {
        if policy.interval.is_zero() || policy.interval.as_secs() == 0 {
            return Err(KeyManagementError::InvalidInput(
                "rotation interval must be at least one second",
            ));
        }

        Ok(Self {
            hsm,
            repository,
            audit,
            policy,
            operation_lock: Mutex::new(()),
        })
    }

    /// Create the initial version for a new logical key.
    pub fn create_key(&self, key_id: &str, now: u64) -> Result<KeyRecord, KeyManagementError> {
        validate_key_id(key_id)?;
        let _guard = self
            .operation_lock
            .lock()
            .map_err(|_| KeyManagementError::LockPoisoned)?;
        if !self.list_records(key_id)?.is_empty() {
            return Err(KeyManagementError::InvalidInput(
                "key already exists; use rotate_key",
            ));
        }

        self.create_version(key_id, 1, now, KeyOperation::Created)
    }

    /// Create a new active version and retire the previous active version.
    pub fn rotate_key(&self, key_id: &str, now: u64) -> Result<KeyRecord, KeyManagementError> {
        validate_key_id(key_id)?;
        let _guard = self
            .operation_lock
            .lock()
            .map_err(|_| KeyManagementError::LockPoisoned)?;
        self.rotate_key_locked(key_id, now)
    }

    /// Rotate all active keys whose configured expiry has passed.
    pub fn rotate_due(&self, now: u64) -> Result<Vec<KeyRecord>, KeyManagementError> {
        let _guard = self
            .operation_lock
            .lock()
            .map_err(|_| KeyManagementError::LockPoisoned)?;

        let mut due_key_ids = BTreeSet::new();
        for record in self.list_all_records()? {
            if record.status == KeyStatus::Active && record.expires_at <= now {
                due_key_ids.insert(record.key_id);
            }
        }

        let mut rotated = Vec::with_capacity(due_key_ids.len());
        for key_id in due_key_ids {
            rotated.push(self.rotate_key_locked(&key_id, now)?);
        }
        Ok(rotated)
    }

    /// Quarantine a reported compromised version and ensure an active version
    /// exists before returning successfully.
    pub fn report_compromise(
        &self,
        key_id: &str,
        version: u32,
        now: u64,
    ) -> Result<(), KeyManagementError> {
        validate_key_id(key_id)?;
        let _guard = self
            .operation_lock
            .lock()
            .map_err(|_| KeyManagementError::LockPoisoned)?;

        let mut records = self.list_records(key_id)?;
        let index = records
            .iter()
            .position(|record| record.version == version)
            .ok_or(KeyManagementError::InvalidInput("key version does not exist"))?;
        if records[index].status == KeyStatus::Compromised {
            return Ok(());
        }

        if let Err(error) = self.hsm.quarantine_key(&records[index].hsm_handle) {
            return Err(self.failed_operation(
                key_id,
                version,
                KeyOperation::CompromiseDetected,
                now,
                KeyManagementError::Provider(error),
            ));
        }

        records[index].status = KeyStatus::Compromised;
        if let Err(error) = self.store_record(records[index].clone()) {
            return Err(self.failed_operation(
                key_id,
                version,
                KeyOperation::CompromiseDetected,
                now,
                error,
            ));
        }
        let compromise_audit = self.record_audit(KeyAuditEvent {
            key_id: key_id.to_string(),
            version,
            operation: KeyOperation::CompromiseDetected,
            outcome: AuditOutcome::Succeeded,
            timestamp: now,
        });

        let has_active_version = records
            .iter()
            .any(|record| record.status == KeyStatus::Active);
        if !has_active_version {
            let next_version = next_version(&records)?;
            self.create_version(key_id, next_version, now, KeyOperation::Rotated)?;
        }
        compromise_audit?;
        Ok(())
    }

    fn rotate_key_locked(
        &self,
        key_id: &str,
        now: u64,
    ) -> Result<KeyRecord, KeyManagementError> {
        let records = self.list_records(key_id)?;
        if records.is_empty() {
            return Err(KeyManagementError::InvalidInput("key does not exist"));
        }
        let version = next_version(&records)?;
        let previous_active = records
            .iter()
            .find(|record| record.status == KeyStatus::Active)
            .cloned();
        let new_record = match self.generate_record(key_id, version, now) {
            Ok(record) => record,
            Err(error) => {
                return Err(self.failed_operation(
                    key_id,
                    version,
                    KeyOperation::Rotated,
                    now,
                    error,
                ));
            }
        };
        let retired_record = previous_active.map(|mut previous| {
            previous.status = KeyStatus::Retired;
            previous
        });
        if let Err(error) = self.repository.commit_rotation(
            new_record.clone(),
            retired_record.clone(),
        ) {
            if self.hsm.quarantine_key(&new_record.hsm_handle).is_err() {
                tracing::error!("Could not quarantine an HSM key after rotation persistence failed");
            }
            return Err(self.failed_operation(
                key_id,
                version,
                KeyOperation::Rotated,
                now,
                KeyManagementError::Repository(error),
            ));
        }

        let retirement_result = retired_record
            .as_ref()
            .map(|previous| self.hsm.retire_key(&previous.hsm_handle));
        let rotation_audit = self.record_audit(KeyAuditEvent {
            key_id: key_id.to_string(),
            version,
            operation: KeyOperation::Rotated,
            outcome: AuditOutcome::Succeeded,
            timestamp: now,
        });
        let retirement_audit = retired_record.as_ref().map(|previous| {
            self.record_audit(KeyAuditEvent {
                key_id: key_id.to_string(),
                version: previous.version,
                operation: KeyOperation::Retired,
                outcome: if matches!(retirement_result.as_ref(), Some(Ok(()))) {
                    AuditOutcome::Succeeded
                } else {
                    AuditOutcome::Failed
                },
                timestamp: now,
            })
        });
        rotation_audit?;
        if let Some(Err(error)) = retirement_result {
            if let Some(retirement_audit) = retirement_audit {
                retirement_audit?;
            }
            return Err(KeyManagementError::Provider(error));
        }
        if let Some(retirement_audit) = retirement_audit {
            retirement_audit?;
        }
        Ok(new_record)
    }

    fn create_version(
        &self,
        key_id: &str,
        version: u32,
        now: u64,
        operation: KeyOperation,
    ) -> Result<KeyRecord, KeyManagementError> {
        let record = match self.generate_record(key_id, version, now) {
            Ok(record) => record,
            Err(error) => {
                return Err(self.failed_operation(key_id, version, operation, now, error));
            }
        };
        if let Err(error) = self.store_record(record.clone()) {
            if self.hsm.quarantine_key(&record.hsm_handle).is_err() {
                tracing::error!("Could not quarantine an HSM key after metadata persistence failed");
            }
            return Err(self.failed_operation(key_id, version, operation, now, error));
        }
        self.record_audit(KeyAuditEvent {
            key_id: key_id.to_string(),
            version,
            operation,
            outcome: AuditOutcome::Succeeded,
            timestamp: now,
        })?;
        Ok(record)
    }

    fn generate_record(
        &self,
        key_id: &str,
        version: u32,
        now: u64,
    ) -> Result<KeyRecord, KeyManagementError> {
        let expires_at = now
            .checked_add(self.policy.interval.as_secs())
            .ok_or(KeyManagementError::InvalidInput("key expiry timestamp overflow"))?;
        let hsm_handle = self
            .hsm
            .generate_key(key_id, version)
            .map_err(KeyManagementError::Provider)?;
        Ok(KeyRecord {
            key_id: key_id.to_string(),
            version,
            hsm_handle,
            created_at: now,
            expires_at,
            status: KeyStatus::Active,
        })
    }

    fn list_records(&self, key_id: &str) -> Result<Vec<KeyRecord>, KeyManagementError> {
        self.repository
            .list(key_id)
            .map_err(KeyManagementError::Repository)
    }

    fn list_all_records(&self) -> Result<Vec<KeyRecord>, KeyManagementError> {
        self.repository
            .list_all()
            .map_err(KeyManagementError::Repository)
    }

    fn store_record(&self, record: KeyRecord) -> Result<(), KeyManagementError> {
        self.repository
            .store(record)
            .map_err(KeyManagementError::Repository)
    }

    fn record_audit(&self, event: KeyAuditEvent) -> Result<(), KeyManagementError> {
        self.audit.record(event).map_err(|error| {
            tracing::error!("Failed to persist key-management audit event");
            KeyManagementError::Audit(error)
        })
    }

    fn failed_operation(
        &self,
        key_id: &str,
        version: u32,
        operation: KeyOperation,
        timestamp: u64,
        original_error: KeyManagementError,
    ) -> KeyManagementError {
        if self
            .record_audit(KeyAuditEvent {
                key_id: key_id.to_string(),
                version,
                operation,
                outcome: AuditOutcome::Failed,
                timestamp,
            })
            .is_err()
        {
            tracing::error!(
                ?operation,
                key_id,
                version,
                "Failed key operation could not be written to the audit sink"
            );
            return KeyManagementError::Audit(format!(
                "{original_error}; failure audit could not be persisted"
            ));
        }
        original_error
    }
}

/// Periodically check policy expiries and rotate overdue keys. Call this from a
/// monitored application task after configuring a production HSM and storage.
pub async fn run_rotation_scheduler(
    manager: Arc<KeyManager>,
    check_interval: Duration,
) -> Result<(), KeyManagementError> {
    if check_interval.is_zero() {
        return Err(KeyManagementError::InvalidInput(
            "rotation scheduler interval must not be zero",
        ));
    }

    let mut ticker = tokio::time::interval(check_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| KeyManagementError::ClockError)?
            .as_secs();
        match manager.rotate_due(now) {
            Ok(rotated) if !rotated.is_empty() => {
                tracing::info!(count = rotated.len(), "Rotated due encryption keys");
            }
            Ok(_) => {}
            Err(error) => tracing::error!(%error, "Key rotation cycle failed"),
        }
    }
}

fn validate_key_id(key_id: &str) -> Result<(), KeyManagementError> {
    if key_id.is_empty()
        || key_id.len() > KEY_ID_MAX_LENGTH
        || !key_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(KeyManagementError::InvalidInput(
            "key ID must be 1-128 ASCII letters, digits, hyphens, or underscores",
        ));
    }
    Ok(())
}

fn next_version(records: &[KeyRecord]) -> Result<u32, KeyManagementError> {
    records
        .iter()
        .map(|record| record.version)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(KeyManagementError::VersionOverflow)
}

/// Generate a fresh 128-bit random salt for Argon2id password derivation.
pub fn generate_password_salt() -> Result<[u8; PASSWORD_SALT_LENGTH], KeyManagementError> {
    let mut salt = [0; PASSWORD_SALT_LENGTH];
    OsRng
        .try_fill_bytes(&mut salt)
        .map_err(|error| KeyManagementError::Random(error.to_string()))?;
    Ok(salt)
}

/// Derive a 256-bit Argon2id key using RFC 9106's second recommended profile
/// (t=3, m=64 MiB, p=4). Callers must store the supplied salt with the result.
pub fn derive_password_key(
    password: &[u8],
    salt: &[u8],
) -> Result<Zeroizing<[u8; DERIVED_KEY_LENGTH]>, KeyManagementError> {
    if password.is_empty() {
        return Err(KeyManagementError::InvalidInput("password must not be empty"));
    }
    if salt.len() < PASSWORD_SALT_LENGTH {
        return Err(KeyManagementError::InvalidInput(
            "password salt must be at least 16 bytes",
        ));
    }

    let params = Params::new(64 * 1024, 3, 4, Some(DERIVED_KEY_LENGTH))
        .map_err(|_| KeyManagementError::InvalidInput("invalid Argon2 parameters"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut derived_key = Zeroizing::new([0; DERIVED_KEY_LENGTH]);
    argon2
        .hash_password_into(password, salt, &mut derived_key[..])
        .map_err(|_| KeyManagementError::InvalidInput("Argon2id derivation failed"))?;
    Ok(derived_key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashMap,
        sync::Mutex,
        time::Instant,
    };

    #[derive(Default)]
    struct TestHsm {
        generated: Mutex<Vec<String>>,
        retired: Mutex<Vec<String>>,
        quarantined: Mutex<Vec<String>>,
    }

    impl HsmKeyProvider for TestHsm {
        fn generate_key(&self, key_id: &str, version: u32) -> Result<String, String> {
            let handle = format!("{key_id}:{version}");
            self.generated.lock().unwrap().push(handle.clone());
            Ok(handle)
        }

        fn retire_key(&self, hsm_handle: &str) -> Result<(), String> {
            self.retired.lock().unwrap().push(hsm_handle.to_string());
            Ok(())
        }

        fn quarantine_key(&self, hsm_handle: &str) -> Result<(), String> {
            self.quarantined
                .lock()
                .unwrap()
                .push(hsm_handle.to_string());
            Ok(())
        }
    }

    #[derive(Default)]
    struct TestRepository {
        records: Mutex<HashMap<(String, u32), KeyRecord>>,
    }

    impl KeyRepository for TestRepository {
        fn list(&self, key_id: &str) -> Result<Vec<KeyRecord>, String> {
            let records = self.records.lock().unwrap();
            Ok(records
                .iter()
                .filter(|((id, _), _)| id == key_id)
                .map(|(_, record)| record.clone())
                .collect())
        }

        fn list_all(&self) -> Result<Vec<KeyRecord>, String> {
            Ok(self.records.lock().unwrap().values().cloned().collect())
        }

        fn store(&self, record: KeyRecord) -> Result<(), String> {
            self.records
                .lock()
                .unwrap()
                .insert((record.key_id.clone(), record.version), record);
            Ok(())
        }

        fn commit_rotation(
            &self,
            new_record: KeyRecord,
            retired_record: Option<KeyRecord>,
        ) -> Result<(), String> {
            let mut records = self.records.lock().unwrap();
            if let Some(retired) = retired_record {
                records.insert(
                    (retired.key_id.clone(), retired.version),
                    retired,
                );
            }
            records.insert(
                (new_record.key_id.clone(), new_record.version),
                new_record,
            );
            Ok(())
        }
    }

    #[derive(Default)]
    struct TestAudit {
        events: Mutex<Vec<KeyAuditEvent>>,
    }

    impl KeyAuditSink for TestAudit {
        fn record(&self, event: KeyAuditEvent) -> Result<(), String> {
            self.events.lock().unwrap().push(event);
            Ok(())
        }
    }

    fn manager(
        interval: Duration,
    ) -> (
        KeyManager,
        Arc<TestHsm>,
        Arc<TestRepository>,
        Arc<TestAudit>,
    ) {
        let hsm = Arc::new(TestHsm::default());
        let repository = Arc::new(TestRepository::default());
        let audit = Arc::new(TestAudit::default());
        let manager = KeyManager::new(
            hsm.clone(),
            repository.clone(),
            audit.clone(),
            KeyRotationPolicy { interval },
        )
        .unwrap();
        (manager, hsm, repository, audit)
    }

    #[test]
    fn creates_key_and_rotates_due_versions_with_audit_history() {
        let (manager, hsm, repository, audit) = manager(Duration::from_secs(90));
        let first = manager.create_key("service_encryption", 100).unwrap();
        assert_eq!(first.version, 1);
        assert_eq!(first.expires_at, 190);
        assert!(manager.rotate_due(189).unwrap().is_empty());

        let rotated = manager.rotate_due(190).unwrap();
        assert_eq!(rotated.len(), 1);
        assert_eq!(rotated[0].version, 2);

        let records = repository.list("service_encryption").unwrap();
        assert_eq!(records.len(), 2);
        assert!(records.iter().any(|record| record.status == KeyStatus::Retired));
        assert!(records.iter().any(|record| record.status == KeyStatus::Active));
        assert_eq!(
            hsm.retired.lock().unwrap()[0],
            "service_encryption:1"
        );
        assert!(audit.events.lock().unwrap().iter().any(|event| {
            event.operation == KeyOperation::Retired && event.version == 1
        }));
    }

    #[test]
    fn compromise_quarantines_old_version_and_creates_replacement() {
        let (manager, hsm, repository, audit) = manager(Duration::from_secs(90));
        manager.create_key("signing_key", 10).unwrap();
        manager.report_compromise("signing_key", 1, 20).unwrap();

        let records = repository.list("signing_key").unwrap();
        assert!(records
            .iter()
            .any(|record| record.version == 1 && record.status == KeyStatus::Compromised));
        assert!(records
            .iter()
            .any(|record| record.version == 2 && record.status == KeyStatus::Active));
        assert_eq!(hsm.quarantined.lock().unwrap()[0], "signing_key:1");
        assert!(audit.events.lock().unwrap().iter().any(|event| {
            event.operation == KeyOperation::CompromiseDetected
                && event.outcome == AuditOutcome::Succeeded
        }));
    }

    #[test]
    fn derives_deterministic_keys_and_rejects_weak_salts() {
        let salt = [7; PASSWORD_SALT_LENGTH];
        let key = derive_password_key(b"correct horse battery staple", &salt).unwrap();
        assert_eq!(
            key.as_slice(),
            derive_password_key(b"correct horse battery staple", &salt)
                .unwrap()
                .as_slice()
        );
        assert_ne!(
            key.as_slice(),
            derive_password_key(b"correct horse battery staple", &[8; 16])
                .unwrap()
                .as_slice()
        );
        assert!(derive_password_key(b"password", &[0; 8]).is_err());
        assert!(derive_password_key(b"", &salt).is_err());
    }

    #[test]
    fn derivation_completes_within_expected_service_budget() {
        let started = Instant::now();
        derive_password_key(b"performance sample", &[9; PASSWORD_SALT_LENGTH]).unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "Argon2id derivation exceeded the generous 10 second regression budget"
        );
    }
}
