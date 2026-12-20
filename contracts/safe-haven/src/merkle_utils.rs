// ============================================================
//  Merkle Tree Utilities for Off-Chain Generation
//  Helper functions for client-side proof generation and
//  tree management
// ============================================================

extern crate alloc;

use crate::merkle::{generate_proof, build_tree, MerkleLeaf, MerkleProof};
use soroban_sdk::{Address, Bytes, Env, Vec as SorobanVec};

/// Result structure for merkle tree generation
#[derive(Clone, Debug)]
pub struct MerkleTreeGenerationResult {
    /// The root hash
    pub root_hash: Vec<u8>,
    /// All leaves in the tree
    pub leaves: Vec<MerkleLeaf>,
    /// Proofs for each leaf (optional, for client caching)
    pub proofs: Vec<Option<Vec<u8>>>,
}

/// Generate proofs for all addresses in a list
/// This is typically done off-chain and results are stored in a JSON format
/// that clients can download and use
pub fn generate_all_proofs(env: &Env, leaves: &SorobanVec<MerkleLeaf>) -> SorobanVec<MerkleProof> {
    let mut proofs: SorobanVec<MerkleProof> = SorobanVec::new(env);

    for idx in 0..leaves.len() {
        if let Some(proof) = generate_proof(env, leaves, idx) {
            proofs.push_back(proof);
        }
    }

    proofs
}

/// Verify that all leaves in a list produce valid proofs
pub fn verify_all_proofs(
    env: &Env,
    leaves: &SorobanVec<MerkleLeaf>,
    root: &crate::merkle::Hash256,
) -> bool {
    let proofs = generate_all_proofs(env, leaves);

    for idx in 0..leaves.len() {
        if let Some(proof) = proofs.get(idx) {
            let leaf = leaves.get(idx).unwrap();
            let leaf_hash = crate::merkle::hash_leaf(env, &leaf);

            if !crate::merkle::verify_proof(env, &leaf_hash, &proof, root) {
                return false;
            }
        } else {
            return false;
        }
    }

    true
}

/// Find the index of an address in the leaves list
pub fn find_address_index(
    env: &Env,
    leaves: &SorobanVec<MerkleLeaf>,
    target_address: &Address,
) -> Option<u32> {
    for idx in 0..leaves.len() {
        if let Some(leaf) = leaves.get(idx) {
            if leaf.address == *target_address {
                return Some(idx);
            }
        }
    }
    None
}

/// Get proof for a specific address
pub fn get_proof_for_address(
    env: &Env,
    leaves: &SorobanVec<MerkleLeaf>,
    address: &Address,
) -> Option<MerkleProof> {
    if let Some(idx) = find_address_index(env, leaves, address) {
        generate_proof(env, leaves, idx)
    } else {
        None
    }
}

/// Check if an address exists in the allowlist
pub fn address_exists_in_allowlist(
    env: &Env,
    leaves: &SorobanVec<MerkleLeaf>,
    address: &Address,
) -> bool {
    find_address_index(env, leaves, address).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as AddressTestUtils;
    use soroban_sdk::Bytes;

    #[test]
    fn test_find_address_index() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        let addr1 = Address::generate(&env);
        let addr2 = Address::generate(&env);
        let addr3 = Address::generate(&env);

        leaves.push_back(MerkleLeaf {
            address: addr1.clone(),
            extra_data: Bytes::new(&env),
        });
        leaves.push_back(MerkleLeaf {
            address: addr2.clone(),
            extra_data: Bytes::new(&env),
        });
        leaves.push_back(MerkleLeaf {
            address: addr3.clone(),
            extra_data: Bytes::new(&env),
        });

        assert_eq!(find_address_index(&env, &leaves, &addr1), Some(0));
        assert_eq!(find_address_index(&env, &leaves, &addr2), Some(1));
        assert_eq!(find_address_index(&env, &leaves, &addr3), Some(2));

        let unknown = Address::generate(&env);
        assert_eq!(find_address_index(&env, &leaves, &unknown), None);
    }

    #[test]
    fn test_address_exists_in_allowlist() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        let addr1 = Address::generate(&env);
        let addr2 = Address::generate(&env);

        leaves.push_back(MerkleLeaf {
            address: addr1.clone(),
            extra_data: Bytes::new(&env),
        });

        assert!(address_exists_in_allowlist(&env, &leaves, &addr1));
        assert!(!address_exists_in_allowlist(&env, &leaves, &addr2));
    }

    #[test]
    fn test_get_proof_for_address() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        let addr1 = Address::generate(&env);
        let addr2 = Address::generate(&env);

        leaves.push_back(MerkleLeaf {
            address: addr1.clone(),
            extra_data: Bytes::new(&env),
        });
        leaves.push_back(MerkleLeaf {
            address: addr2.clone(),
            extra_data: Bytes::new(&env),
        });

        let proof1 = get_proof_for_address(&env, &leaves, &addr1);
        let proof2 = get_proof_for_address(&env, &leaves, &addr2);
        let unknown = Address::generate(&env);
        let proof_unknown = get_proof_for_address(&env, &leaves, &unknown);

        assert!(proof1.is_some());
        assert!(proof2.is_some());
        assert!(proof_unknown.is_none());
    }

    #[test]
    fn test_verify_all_proofs() {
        let env = Env::default();
        let mut leaves: SorobanVec<MerkleLeaf> = SorobanVec::new(&env);

        for _ in 0..8 {
            let address = Address::generate(&env);
            leaves.push_back(MerkleLeaf {
                address,
                extra_data: Bytes::new(&env),
            });
        }

        let (root, _) = build_tree(&env, &leaves);
        assert!(verify_all_proofs(&env, &leaves, &root));
    }
}
