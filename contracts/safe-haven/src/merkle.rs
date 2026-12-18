// ============================================================
//  Merkle Tree Allowlist System
//  Efficient proof verification for staged rollouts and
//  exclusive features with governance-controlled updates
// ============================================================

extern crate alloc;

use alloc::vec::Vec;
use soroban_sdk::{contracttype, Address, Bytes, BytesN, Env, Symbol, Vec as SorobanVec};

/// Keccak-256 hash size in bytes
pub const HASH_SIZE: usize = 32;

/// Maximum leaf data size (can include data beyond just addresses)
pub const MAX_LEAF_DATA_SIZE: u32 = 64;

/// Type alias for a 256-bit hash
pub type Hash256 = BytesN<32>;

/// Represents a merkle proof for verification
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerkleProof {
    /// Path of hashes from leaf to root (excluding root)
    pub path: SorobanVec<Hash256>,
    /// Leaf index in the tree (for multi-leaf scenarios)
    pub leaf_index: u32,
}

/// Represents leaf data in the merkle tree
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerkleLeaf {
    /// Address of the allowlisted account
    pub address: Address,
    /// Optional extra data (nonce, tier, metadata, etc.)
    pub extra_data: Bytes,
}

/// Represents an allowlist configuration
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowlistConfig {
    /// Root hash of the merkle tree
    pub root: Hash256,
    /// Total number of leaves in the tree
    pub total_leaves: u32,
    /// Name/identifier for this allowlist
    pub name: Symbol,
    /// Whether this allowlist is currently active
    pub active: bool,
}

/// Event emitted when an allowlist is created
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowlistCreated {
    pub allowlist_id: u32,
    pub root: Hash256,
    pub total_leaves: u32,
    pub name: Symbol,
}

/// Event emitted when merkle root is updated
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllowlistRootUpdated {
    pub allowlist_id: u32,
    pub old_root: Hash256,
    pub new_root: Hash256,
}

/// Event emitted on proof verification
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProofVerified {
    pub allowlist_id: u32,
    pub address: Address,
    pub valid: bool,
}

/// Compute keccak256 hash of data
/// Uses Soroban's built-in cryptographic functions
pub fn keccak256(env: &Env, data: &Bytes) -> Hash256 {
    let hash = env.crypto().keccak256(data);
    Hash256::from_array(env, &hash.clone().into_array())
}

/// Hash a leaf (address + extra_data)
pub fn hash_leaf(env: &Env, leaf: &MerkleLeaf) -> Hash256 {
    let mut data = Vec::with_capacity(32 + 64); // Address (20) + extra_data (up to 64)

    // Encode address as 32 bytes (Soroban Address encoding)
    let addr_bytes = leaf.address.to_xdr(env);
    for byte in addr_bytes.iter() {
        data.push(*byte);
    }

    // Append extra data
    for byte in leaf.extra_data.iter() {
        data.push(*byte);
    }

    let leaf_bytes = Bytes::from_slice(env, &data);
    keccak256(env, &leaf_bytes)
}

/// Hash pair of hashes (node1 + node2)
/// Orders the hashes to ensure consistent tree structure
fn hash_pair(env: &Env, left: &Hash256, right: &Hash256) -> Hash256 {
    // Order the hashes for consistent tree construction
    let (smaller, larger) = if left.to_array() < right.to_array() {
        (left, right)
    } else {
        (right, left)
    };

    let mut data = Vec::with_capacity(64);
    for byte in smaller.to_array().iter() {
        data.push(*byte);
    }
    for byte in larger.to_array().iter() {
        data.push(*byte);
    }

    let pair_bytes = Bytes::from_slice(env, &data);
    keccak256(env, &pair_bytes)
}

/// Verify a merkle proof against a root hash
///
/// # Arguments
/// * `env` - The Soroban environment
/// * `leaf_hash` - The hash of the leaf to verify
/// * `proof` - The merkle proof path
/// * `root` - The expected merkle root
///
/// # Returns
/// `true` if the proof is valid, `false` otherwise
pub fn verify_proof(env: &Env, leaf_hash: &Hash256, proof: &MerkleProof, root: &Hash256) -> bool {
    if proof.path.len() == 0 && leaf_hash == root {
        // Single-leaf tree
        return true;
    }

    let mut current_hash = leaf_hash.clone();
    let mut leaf_index = proof.leaf_index;

    // Traverse the proof path from leaf to root
    for i in 0..proof.path.len() {
        let sibling = proof.path.get(i).unwrap();

        // Determine whether current hash is left or right child
        let is_left = leaf_index % 2 == 0;

        current_hash = if is_left {
            hash_pair(env, &current_hash, &sibling)
        } else {
            hash_pair(env, &sibling, &current_hash)
        };

        // Move to parent level
        leaf_index = leaf_index / 2;
    }

    &current_hash == root
}

/// Build a complete merkle tree from a vector of leaves
/// Returns the root hash
///
/// # Note
/// This is primarily for testing and off-chain tree generation.
/// On-chain operations should use pre-computed roots.
pub fn build_tree(env: &Env, leaves: &SorobanVec<MerkleLeaf>) -> (Hash256, SorobanVec<Hash256>) {
    let mut current_level: SorobanVec<Hash256> = SorobanVec::new(env);

    // Hash all leaves
    for i in 0..leaves.len() {
        let leaf = leaves.get(i).unwrap();
        let leaf_hash = hash_leaf(env, &leaf);
        current_level.push_back(leaf_hash);
    }

    // Build tree bottom-up
    while current_level.len() > 1 {
        let mut next_level: SorobanVec<Hash256> = SorobanVec::new(env);

        for i in (0..current_level.len()).step_by(2) {
            let left = current_level.get(i).unwrap();
            let right = if i + 1 < current_level.len() {
                current_level.get(i + 1).unwrap()
            } else {
                // Odd number of nodes: duplicate the last node
                left.clone()
            };

            let parent = hash_pair(env, &left, &right);
            next_level.push_back(parent);
        }

        current_level = next_level;
    }

    let root = if current_level.len() > 0 {
        current_level.get(0).unwrap()
    } else {
        // Empty tree: hash of empty data
        keccak256(env, &Bytes::new(env))
    };

    (root, current_level)
}

/// Generate a merkle proof for a specific leaf index
/// Used for client-side proof generation
///
/// # Arguments
/// * `env` - The Soroban environment
/// * `leaves` - Vector of all leaves
/// * `leaf_index` - Index of the leaf to generate proof for
///
/// # Returns
/// A MerkleProof if the index is valid, otherwise None
pub fn generate_proof(
    env: &Env,
    leaves: &SorobanVec<MerkleLeaf>,
    leaf_index: u32,
) -> Option<MerkleProof> {
    if leaf_index >= leaves.len() {
        return None;
    }

    let mut proof_path: SorobanVec<Hash256> = SorobanVec::new(env);
    let mut current_level: SorobanVec<Hash256> = SorobanVec::new(env);

    // Hash all leaves
    for i in 0..leaves.len() {
        let leaf = leaves.get(i).unwrap();
        let leaf_hash = hash_leaf(env, &leaf);
        current_level.push_back(leaf_hash);
    }

    let mut current_index = leaf_index;

    // Traverse from leaf to root, collecting sibling hashes
    while current_level.len() > 1 {
        let sibling_index = if current_index % 2 == 0 {
            current_index + 1
        } else {
            current_index - 1
        };

        if sibling_index < current_level.len() {
            let sibling = current_level.get(sibling_index).unwrap();
            proof_path.push_back(sibling);
        } else if current_index % 2 == 0 {
            // No right sibling: duplicate left (which is current)
            let leaf = current_level.get(current_index).unwrap();
            proof_path.push_back(leaf);
        }

        // Build next level
        let mut next_level: SorobanVec<Hash256> = SorobanVec::new(env);
        for i in (0..current_level.len()).step_by(2) {
            let left = current_level.get(i).unwrap();
            let right = if i + 1 < current_level.len() {
                current_level.get(i + 1).unwrap()
            } else {
                left.clone()
            };

            let parent = hash_pair(env, &left, &right);
            next_level.push_back(parent);
        }

        current_level = next_level;
        current_index = current_index / 2;
    }

    Some(MerkleProof {
        path: proof_path,
        leaf_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as AddressTestUtils;
    use soroban_sdk::{Address, Bytes, Symbol};

    #[test]
    fn test_hash_leaf() {
        let env = Env::default();
        let address = Address::generate(&env);
        let extra_data = Bytes::new(&env);

        let leaf = MerkleLeaf {
            address: address.clone(),
            extra_data,
        };

        let hash = hash_leaf(&env, &leaf);
        assert!(!hash.to_array().is_empty());
    }

    #[test]
    fn test_verify_single_leaf_proof() {
        let env = Env::default();
        let address = Address::generate(&env);
        let extra_data = Bytes::new(&env);

        let leaf = MerkleLeaf {
            address,
            extra_data,
        };

        let leaf_hash = hash_leaf(&env, &leaf);
        let proof = MerkleProof {
            path: SorobanVec::new(&env),
            leaf_index: 0,
        };

        assert!(verify_proof(&env, &leaf_hash, &proof, &leaf_hash));
    }

    #[test]
    fn test_build_tree_and_verify() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        // Create 4 test leaves
        for i in 0..4 {
            let address = Address::generate(&env);
            let leaf = MerkleLeaf {
                address,
                extra_data: Bytes::new(&env),
            };
            leaves.push_back(leaf);
        }

        let (root, _tree) = build_tree(&env, &leaves);

        // Verify first leaf
        let first_leaf = leaves.get(0).unwrap();
        let first_leaf_hash = hash_leaf(&env, &first_leaf);
        let proof = generate_proof(&env, &leaves, 0).unwrap();

        assert!(verify_proof(&env, &first_leaf_hash, &proof, &root));
    }

    #[test]
    fn test_proof_verification_rejection() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        for i in 0..4 {
            let address = Address::generate(&env);
            let leaf = MerkleLeaf {
                address,
                extra_data: Bytes::new(&env),
            };
            leaves.push_back(leaf);
        }

        let (root, _tree) = build_tree(&env, &leaves);

        // Create a fake proof with wrong leaf
        let fake_address = Address::generate(&env);
        let fake_leaf = MerkleLeaf {
            address: fake_address,
            extra_data: Bytes::new(&env),
        };
        let fake_hash = hash_leaf(&env, &fake_leaf);

        let proof = MerkleProof {
            path: SorobanVec::new(&env),
            leaf_index: 0,
        };

        // This should fail because fake_hash doesn't match the tree
        assert!(!verify_proof(&env, &fake_hash, &proof, &root));
    }

    #[test]
    fn test_large_allowlist() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        // Create 256 test leaves
        for _ in 0..256 {
            let address = Address::generate(&env);
            let leaf = MerkleLeaf {
                address,
                extra_data: Bytes::new(&env),
            };
            leaves.push_back(leaf);
        }

        let (root, _tree) = build_tree(&env, &leaves);

        // Verify multiple leaves at different positions
        for indices in [0, 128, 255].iter() {
            let leaf = leaves.get(*indices).unwrap();
            let leaf_hash = hash_leaf(&env, &leaf);
            let proof = generate_proof(&env, &leaves, *indices).unwrap();

            assert!(verify_proof(&env, &leaf_hash, &proof, &root));
        }
    }

    #[test]
    fn test_proof_with_extra_data() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        // Create leaves with extra data (e.g., nonce, tier)
        for i in 0..4 {
            let address = Address::generate(&env);
            let mut extra_bytes = Vec::new();
            extra_bytes.push(i as u8); // Tier/nonce as extra data
            let extra_data = Bytes::from_slice(&env, &extra_bytes);

            let leaf = MerkleLeaf {
                address,
                extra_data,
            };
            leaves.push_back(leaf);
        }

        let (root, _tree) = build_tree(&env, &leaves);

        for idx in 0..4 {
            let leaf = leaves.get(idx).unwrap();
            let leaf_hash = hash_leaf(&env, &leaf);
            let proof = generate_proof(&env, &leaves, idx).unwrap();

            assert!(verify_proof(&env, &leaf_hash, &proof, &root));
        }
    }
}
