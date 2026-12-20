//! Deterministic shard ownership mapping for provider-neutral data layers.
//!
//! This module maps a stable record key to a shard and lists configured
//! replicas. It does not copy data, elect primaries, or guarantee replica
//! consistency; those responsibilities belong to the database adapter.

use std::collections::HashSet;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shard {
    /// Writable primary endpoint or logical database identifier.
    pub primary: String,
    /// Read replicas for this shard; their consistency is deployment-defined.
    pub replicas: Vec<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ShardMapError {
    #[error("at least one shard is required")]
    Empty,
    #[error("shard primary identifiers must be non-empty and unique")]
    InvalidPrimary,
    #[error("replica identifiers must be non-empty, unique, and differ from the primary")]
    InvalidReplica,
}

/// Stable rendezvous-hash mapping from record keys to shard primaries.
#[derive(Debug, Clone)]
pub struct ShardMap {
    shards: Vec<Shard>,
}

impl ShardMap {
    pub fn new(mut shards: Vec<Shard>) -> Result<Self, ShardMapError> {
        if shards.is_empty() {
            return Err(ShardMapError::Empty);
        }

        let mut primaries = HashSet::new();
        for shard in &shards {
            if shard.primary.trim().is_empty() || !primaries.insert(shard.primary.clone()) {
                return Err(ShardMapError::InvalidPrimary);
            }
            let mut replicas = HashSet::new();
            for replica in &shard.replicas {
                if replica.trim().is_empty()
                    || replica == &shard.primary
                    || !replicas.insert(replica.as_str())
                {
                    return Err(ShardMapError::InvalidReplica);
                }
            }
        }

        shards.sort_by(|left, right| left.primary.cmp(&right.primary));
        Ok(Self { shards })
    }

    /// Return the stable owner for a key. Callers must use the primary for writes.
    pub fn shard_for(&self, key: &str) -> &Shard {
        self.shards
            .iter()
            .max_by_key(|shard| rendezvous_score(key, &shard.primary))
            .expect("ShardMap is non-empty by construction")
    }

    pub fn shards(&self) -> &[Shard] {
        &self.shards
    }
}

fn rendezvous_score(key: &str, primary: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in key.bytes().chain([0]).chain(primary.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shard(primary: &str, replicas: &[&str]) -> Shard {
        Shard {
            primary: primary.to_string(),
            replicas: replicas.iter().map(|replica| replica.to_string()).collect(),
        }
    }

    #[test]
    fn routing_is_deterministic_and_exposes_configured_replicas() {
        let map = ShardMap::new(vec![
            shard("db-a", &["db-a-replica"]),
            shard("db-b", &[]),
        ])
        .unwrap();
        let owner = map.shard_for("account-42");
        assert_eq!(owner, map.shard_for("account-42"));
        assert!(owner.primary == "db-a" || owner.primary == "db-b");
        assert_eq!(map.shards()[0].replicas[0], "db-a-replica");
    }

    #[test]
    fn rejects_empty_or_ambiguous_topologies() {
        assert_eq!(ShardMap::new(vec![]).unwrap_err(), ShardMapError::Empty);
        assert_eq!(
            ShardMap::new(vec![shard("db-a", &[]), shard("db-a", &[])]).unwrap_err(),
            ShardMapError::InvalidPrimary
        );
        assert_eq!(
            ShardMap::new(vec![shard("db-a", &["db-a", "db-a"])]).unwrap_err(),
            ShardMapError::InvalidReplica
        );
    }
}
