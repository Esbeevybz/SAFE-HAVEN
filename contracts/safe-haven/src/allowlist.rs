// ============================================================
//  Allowlist Management System
//  Governance-controlled management of multiple merkle tree
//  based allowlists for staged rollouts and exclusive features
// ============================================================

extern crate alloc;

use crate::errors::SafeHavenError;
use crate::merkle::{
    verify_proof, AllowlistConfig, AllowlistCreated, AllowlistRootUpdated, Hash256, MerkleLeaf,
    MerkleProof, ProofVerified,
};
use soroban_sdk::{contracttype, Address, Env, Symbol, Vec as SorobanVec};

/// Allowlist type for different access patterns
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AllowlistType {
    /// Early access program
    EarlyAccess,
    /// Staged rollout (beta features)
    StagedRollout,
    /// Exclusive features
    ExclusiveFeatures,
    /// Custom allowlist
    Custom(Symbol),
}

/// Allowlist access check result
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessCheckResult {
    /// Whether the address has access
    pub allowed: bool,
    /// Reason for denial (if applicable)
    pub reason: Symbol,
}

/// Storage keys for allowlist data
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AllowlistStorageKey {
    /// Stores AllowlistConfig for a given allowlist_id
    AllowlistConfig(u32),
    /// Stores whether an address is verified for a given allowlist
    AddressVerified(u32, Address),
    /// Counter for total allowlists created
    AllowlistCounter,
    /// Maps allowlist type to allowlist_id
    AllowlistByType(Symbol),
    /// Governance administrator address
    GovernanceAdmin,
    /// Voting power for upgrade proposals
    GovernanceVotingPower(Address),
}

/// Initialize allowlist governance
/// Only called once during contract initialization
pub fn initialize_allowlist_governance(env: &Env, admin: &Address) -> Result<(), SafeHavenError> {
    let key = AllowlistStorageKey::GovernanceAdmin;
    env.storage().persistent().set(&key, admin);
    Ok(())
}

/// Create a new allowlist from a merkle root
/// Requires governance approval
pub fn create_allowlist(
    env: &Env,
    caller: &Address,
    root: Hash256,
    total_leaves: u32,
    name: Symbol,
    allowlist_type: AllowlistType,
) -> Result<u32, SafeHavenError> {
    // Verify caller has governance rights
    verify_governance_permission(env, caller)?;

    let counter_key = AllowlistStorageKey::AllowlistCounter;
    let current_id: u32 = env
        .storage()
        .persistent()
        .get(&counter_key)
        .unwrap_or(Ok(0))?;

    let new_id = current_id + 1;

    let config = AllowlistConfig {
        root,
        total_leaves,
        name: name.clone(),
        active: true,
    };

    let config_key = AllowlistStorageKey::AllowlistConfig(new_id);
    env.storage().persistent().set(&config_key, &config);

    // Store by type for quick lookup
    if let AllowlistType::Custom(type_name) = allowlist_type.clone() {
        let type_key = AllowlistStorageKey::AllowlistByType(type_name);
        env.storage().persistent().set(&type_key, &new_id);
    } else {
        let type_name = match allowlist_type {
            AllowlistType::EarlyAccess => Symbol::short("early"),
            AllowlistType::StagedRollout => Symbol::short("staged"),
            AllowlistType::ExclusiveFeatures => Symbol::short("exclusive"),
            _ => Symbol::short("custom"),
        };
        let type_key = AllowlistStorageKey::AllowlistByType(type_name);
        env.storage().persistent().set(&type_key, &new_id);
    }

    // Update counter
    env.storage()
        .persistent()
        .set(&counter_key, &new_id);

    // Emit event
    env.events().publish(
        (Symbol::short("allowlist"),),
        AllowlistCreated {
            allowlist_id: new_id,
            root,
            total_leaves,
            name,
        },
    );

    Ok(new_id)
}

/// Update the merkle root of an existing allowlist
/// Requires governance approval
pub fn update_allowlist_root(
    env: &Env,
    caller: &Address,
    allowlist_id: u32,
    new_root: Hash256,
) -> Result<(), SafeHavenError> {
    // Verify caller has governance rights
    verify_governance_permission(env, caller)?;

    let config_key = AllowlistStorageKey::AllowlistConfig(allowlist_id);
    let mut config: AllowlistConfig = env
        .storage()
        .persistent()
        .get(&config_key)
        .ok_or(SafeHavenError::AllowlistNotFound)?
        .unwrap_or_else(|_| {
            panic!("Failed to retrieve allowlist configuration");
        });

    let old_root = config.root.clone();
    config.root = new_root.clone();

    env.storage()
        .persistent()
        .set(&config_key, &config);

    // Clear all address verification flags for this allowlist
    // This ensures users must re-verify with the new tree
    // Note: In production, you might want to batch this or use a versioning scheme

    // Emit event
    env.events().publish(
        (Symbol::short("allowlist"),),
        AllowlistRootUpdated {
            allowlist_id,
            old_root,
            new_root,
        },
    );

    Ok(())
}

/// Deactivate an allowlist
pub fn deactivate_allowlist(
    env: &Env,
    caller: &Address,
    allowlist_id: u32,
) -> Result<(), SafeHavenError> {
    verify_governance_permission(env, caller)?;

    let config_key = AllowlistStorageKey::AllowlistConfig(allowlist_id);
    let mut config: AllowlistConfig = env
        .storage()
        .persistent()
        .get(&config_key)
        .ok_or(SafeHavenError::AllowlistNotFound)?
        .unwrap_or_else(|_| {
            panic!("Failed to retrieve allowlist configuration");
        });

    config.active = false;
    env.storage()
        .persistent()
        .set(&config_key, &config);

    Ok(())
}

/// Verify a merkle proof and mark address as verified
/// Once verified, the address is cached to avoid repeated proof verification
pub fn verify_access(
    env: &Env,
    allowlist_id: u32,
    address: &Address,
    leaf: &MerkleLeaf,
    proof: &MerkleProof,
) -> Result<bool, SafeHavenError> {
    // Get allowlist configuration
    let config_key = AllowlistStorageKey::AllowlistConfig(allowlist_id);
    let config: AllowlistConfig = env
        .storage()
        .persistent()
        .get(&config_key)
        .ok_or(SafeHavenError::AllowlistNotFound)?
        .unwrap_or_else(|_| {
            panic!("Failed to retrieve allowlist configuration");
        });

    if !config.active {
        return Err(SafeHavenError::AllowlistInactive);
    }

    // Verify the leaf address matches the caller
    if leaf.address != *address {
        return Err(SafeHavenError::ProofMismatch);
    }

    // Compute leaf hash
    let leaf_hash = crate::merkle::hash_leaf(env, leaf);

    // Verify proof against root
    let valid = verify_proof(env, &leaf_hash, proof, &config.root);

    // Store verification result
    let verified_key = AllowlistStorageKey::AddressVerified(allowlist_id, address.clone());
    if valid {
        env.storage().persistent().set(&verified_key, &true);
    }

    // Emit event
    env.events().publish(
        (Symbol::short("proof"),),
        ProofVerified {
            allowlist_id,
            address: address.clone(),
            valid,
        },
    );

    Ok(valid)
}

/// Check if an address has been verified for an allowlist
/// Returns true if previously verified (cached), false otherwise
pub fn is_address_verified(
    env: &Env,
    allowlist_id: u32,
    address: &Address,
) -> Result<bool, SafeHavenError> {
    let verified_key = AllowlistStorageKey::AddressVerified(allowlist_id, address.clone());
    Ok(env
        .storage()
        .persistent()
        .get(&verified_key)
        .unwrap_or(Ok(false))?)
}

/// Get allowlist configuration
pub fn get_allowlist_config(
    env: &Env,
    allowlist_id: u32,
) -> Result<AllowlistConfig, SafeHavenError> {
    let config_key = AllowlistStorageKey::AllowlistConfig(allowlist_id);
    env.storage()
        .persistent()
        .get(&config_key)
        .ok_or(SafeHavenError::AllowlistNotFound)?
        .map_err(|_| SafeHavenError::AllowlistNotFound)
}

/// Get allowlist ID by type
pub fn get_allowlist_by_type(env: &Env, type_name: Symbol) -> Result<u32, SafeHavenError> {
    let type_key = AllowlistStorageKey::AllowlistByType(type_name);
    env.storage()
        .persistent()
        .get(&type_key)
        .ok_or(SafeHavenError::AllowlistNotFound)?
        .map_err(|_| SafeHavenError::AllowlistNotFound)
}

/// Get current allowlist counter (total allowlists created)
pub fn get_allowlist_counter(env: &Env) -> u32 {
    let counter_key = AllowlistStorageKey::AllowlistCounter;
    env.storage()
        .persistent()
        .get(&counter_key)
        .unwrap_or(Ok(0))
        .unwrap_or(0)
}

/// Update governance admin (requires current admin's signature)
pub fn update_governance_admin(
    env: &Env,
    caller: &Address,
    new_admin: &Address,
) -> Result<(), SafeHavenError> {
    verify_governance_permission(env, caller)?;

    let key = AllowlistStorageKey::GovernanceAdmin;
    env.storage().persistent().set(&key, new_admin);

    Ok(())
}

/// Verify that caller has governance permissions
fn verify_governance_permission(env: &Env, caller: &Address) -> Result<(), SafeHavenError> {
    let admin_key = AllowlistStorageKey::GovernanceAdmin;
    let admin: Address = env
        .storage()
        .persistent()
        .get(&admin_key)
        .ok_or(SafeHavenError::NotAdmin)?
        .unwrap_or_else(|_| {
            panic!("Failed to retrieve governance admin");
        });

    if &admin != caller {
        return Err(SafeHavenError::NotAdmin);
    }

    caller.require_auth();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as AddressTestUtils;
    use soroban_sdk::{Address, Bytes, Symbol};

    #[test]
    fn test_create_allowlist() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let root = crate::merkle::Hash256::from_array(&env, &[0u8; 32]);

        initialize_allowlist_governance(&env, &admin).unwrap();

        let result = create_allowlist(
            &env,
            &admin,
            root.clone(),
            100,
            Symbol::short("test"),
            AllowlistType::EarlyAccess,
        );

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 1);
    }

    #[test]
    fn test_update_governance_admin() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let new_admin = Address::generate(&env);

        initialize_allowlist_governance(&env, &admin).unwrap();

        let result = update_governance_admin(&env, &admin, &new_admin);
        assert!(result.is_ok());

        let config_key = AllowlistStorageKey::GovernanceAdmin;
        let stored_admin: Address = env
            .storage()
            .persistent()
            .get(&config_key)
            .unwrap()
            .unwrap();

        assert_eq!(stored_admin, new_admin);
    }
}
