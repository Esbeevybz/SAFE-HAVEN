# Merkle Allowlist System - Quick Reference Card

## 🚀 Quick Start (5 minutes)

### Generate Allowlist (Off-Chain)
```typescript
import { MerkleUtil } from "./merkle-allowlist-client";
import * as fs from "fs";

const addresses = ["0xAAA...", "0xBBB...", ...];
const allowlist = MerkleUtil.generateFromAddresses(addresses, "early-access");
fs.writeFileSync("allowlist.json", JSON.stringify(allowlist, null, 2));
// Get root: allowlist.config.root
```

### Create on-Chain
```bash
soroban contract invoke --id $CONTRACT_ID -- create_allowlist \
  --root <ROOT_HASH> \
  --total_leaves 100 \
  --name "early-access" \
  --allowlist_type "EarlyAccess"
```

### Verify Access
```rust
let verified = verify_access(env, allowlist_id, &user, &leaf, &proof)?;
```

---

## 📋 Core API

### Merkle Core (merkle.rs)
```rust
// Hash a leaf
let hash = hash_leaf(&env, &leaf);

// Verify proof
verify_proof(&env, &leaf_hash, &proof, &root) -> bool

// Generate proof
generate_proof(&env, &leaves, index) -> Option<MerkleProof>

// Build tree
build_tree(&env, &leaves) -> (Hash256, Vec<Hash256>)
```

### Allowlist Management (allowlist.rs)
```rust
// Create allowlist
create_allowlist(&env, admin, root, total, name, type) -> Result<u32>

// Update root
update_allowlist_root(&env, admin, id, new_root) -> Result<()>

// Verify access
verify_access(&env, id, addr, leaf, proof) -> Result<bool>

// Check cached
is_address_verified(&env, id, addr) -> Result<bool>

// Get config
get_allowlist_config(&env, id) -> Result<AllowlistConfig>
```

---

## 🏗️ Data Structures

```rust
struct MerkleLeaf {
    address: Address,           // User's address
    extra_data: Bytes,          // 0-64 bytes (tier, nonce, etc)
}

struct MerkleProof {
    path: Vec<Hash256>,         // Hash path from leaf to root
    leaf_index: u32,            // Position in tree
}

struct AllowlistConfig {
    root: Hash256,              // Merkle root
    total_leaves: u32,          // Number of leaves
    name: Symbol,               // Allowlist name
    active: bool,               // Is active?
}
```

---

## ⚙️ Complexity

| Operation | Complexity | Gas Cost |
|-----------|-----------|----------|
| Verify Proof | O(log n) | 100-200k |
| Generate Proof | O(log n) | - |
| Build Tree | O(n log n) | - |
| Create Allowlist | O(1) | 50-100k |
| Update Root | O(1) | 50-100k |

**Tree Depths:**
- 100 addresses ≈ 7 levels → ~100k gas
- 1,000 addresses ≈ 10 levels → ~120k gas
- 10,000 addresses ≈ 14 levels → ~150k gas
- 1,000,000 addresses ≈ 20 levels → ~200k gas

---

## 🎯 Allowlist Types

```rust
enum AllowlistType {
    EarlyAccess,        // Symbol: "early"
    StagedRollout,      // Symbol: "staged"
    ExclusiveFeatures,  // Symbol: "exclusive"
    Custom(Symbol),     // Custom name
}

// Get by type
let id = get_allowlist_by_type(&env, Symbol::short("early"))?;
```

---

## 🔐 Error Codes

| Code | Error | Cause |
|------|-------|-------|
| 40 | AllowlistNotFound | Invalid allowlist ID |
| 41 | AllowlistInactive | Allowlist deactivated |
| 42 | ProofVerificationFailed | Invalid proof |
| 43 | ProofMismatch | Address doesn't match leaf |
| 44 | NotAdmin | Caller lacks permission |

---

## 📊 Storage Keys

```rust
AllowlistConfig(id)              // Stores config
AddressVerified(id, addr)        // Cache flag
AllowlistCounter                 // Total created
AllowlistByType(name)            // Type -> ID mapping
GovernanceAdmin                  // Admin address
```

---

## 🎁 Extra Data Examples

### Tier Levels
```rust
let leaf = MerkleLeaf {
    address: user,
    extra_data: Bytes::from_slice(&env, &[tier_level]),  // 0-2
};
```

### Nonce
```rust
let nonce = 0u32;
let nonce_bytes = nonce.to_le_bytes();
let leaf = MerkleLeaf {
    address: user,
    extra_data: Bytes::from_slice(&env, &nonce_bytes),
};
```

### Timestamp
```rust
let timestamp = 1704067200u32; // Unix time
let ts_bytes = timestamp.to_le_bytes();
let leaf = MerkleLeaf {
    address: user,
    extra_data: Bytes::from_slice(&env, &ts_bytes),
};
```

---

## 📡 Events

```rust
// Allowlist created
AllowlistCreated {
    allowlist_id: u32,
    root: Hash256,
    total_leaves: u32,
    name: Symbol,
}

// Root updated
AllowlistRootUpdated {
    allowlist_id: u32,
    old_root: Hash256,
    new_root: Hash256,
}

// Proof verified
ProofVerified {
    allowlist_id: u32,
    address: Address,
    valid: bool,
}
```

---

## 🧪 Testing

```bash
# Run all tests
cargo test --features testutils merkle_tests

# Run specific test
cargo test --features testutils test_merkle_proof_four_leaves

# With output
cargo test --features testutils -- --nocapture
```

**Test Categories:**
- Basic Merkle proofs (4 tests)
- False positive/negative (5 tests)
- Large allowlists (3 tests)
- Leaf data (2 tests)
- Allowlist management (3 tests)
- Proof validity across updates (1 test)
- Gas efficiency (2 tests)

---

## 🛠️ Client Library (TypeScript)

```typescript
import { MerkleTree, AllowlistClient, MerkleUtil } from "./merkle-allowlist-client";

// Generate
const tree = new MerkleTree(leaves);
const proof = tree.getProof(address);
const root = tree.getRoot();

// Verify locally
const valid = tree.verifyProof(address, proof);

// Load from JSON
const client = AllowlistClient.fromObject(allowlistData, contractId);
const hasAccess = client.hasAddress(address);
const proof = client.getProof(address);

// Utilities
const allowlist = MerkleUtil.generateFromAddresses(addresses, "name");
const tiered = MerkleUtil.generateTieredAllowlist(tiers, "tiered");
const merged = MerkleUtil.mergeAllowlists(list1, list2, list3);
const depth = MerkleUtil.calculateTreeDepth(leafCount);
const gas = MerkleUtil.estimateVerificationGas(leafCount);
```

---

## 🔄 Workflow Examples

### Create Early Access Program

```
1. Collect addresses
2. Generate tree: root_hash = build_tree(addresses)
3. Create on-chain: create_allowlist(root_hash, len, "early")
4. Publish JSON: allowlist.json with all proofs
5. Users download JSON and submit proof
```

### Add More Users

```
1. Add to address list
2. Regenerate tree: new_root = build_tree(new_addresses)
3. Update on-chain: update_allowlist_root(allowlist_id, new_root)
4. Publish new JSON
5. Old proofs invalid; users need new JSON
```

### Tiered Access

```
1. Create tiers: {addr1: 0, addr2: 1, addr3: 2}
2. Build tree with extra_data
3. Create on-chain: create_allowlist(root_hash, ...)
4. In contract: check tier from extra_data
5. Grant features based on tier
```

---

## 🚨 Common Issues

| Issue | Solution |
|-------|----------|
| "ProofVerificationFailed" | Leaf data doesn't match; re-fetch proof |
| "AllowlistNotFound" | Wrong allowlist_id; use get_allowlist_counter() |
| "ProofMismatch" | Address in leaf ≠ caller; verify submission |
| Proof no longer valid | Root updated; get new proof from JSON |

---

## 📚 Documentation

| File | Purpose |
|------|---------|
| MERKLE_ALLOWLIST_GUIDE.md | Complete technical guide |
| MERKLE_DEPLOYMENT_GUIDE.md | Deployment and ops |
| MERKLE_QUICK_REFERENCE.md | This file - quick lookup |

---

## 🎓 Key Concepts

**Merkle Tree:** Binary tree of hashes; enables efficient membership proof

**Merkle Proof:** Path of hashes from leaf to root; proves inclusion in tree

**Root Hash:** Single hash representing entire tree; can't change without invalidating proofs

**Leaf Index:** Position in tree (0-based); used to reconstruct path

**Extra Data:** Optional metadata stored with each leaf (tier, nonce, etc)

**Verification Cache:** Store which addresses have been verified to avoid repeated checks

---

## 💡 Best Practices

1. **Sort addresses** before building tree for deterministic root
2. **Cache verification** to reduce gas costs
3. **Use Keccak-256** consistently (built-in to soroban_sdk)
4. **Store root hash** publicly so users can verify proofs
5. **Publish allowlist JSON** to public, versioned location
6. **Emit events** for all state changes
7. **Test on testnet** before mainnet deployment
8. **Backup allowlist JSON** with version history
9. **Use multi-sig** for admin functions in production
10. **Monitor verification** rates for anomalies

---

## 🚀 Integration Pattern

```rust
// In your contract function
#[contractfunction]
pub fn deposit_with_proof(
    env: &Env,
    caller: Address,
    leaf: MerkleLeaf,
    proof: MerkleProof,
) -> Result<DepositId, Error> {
    // 1. Get allowlist ID
    let allowlist_id = get_allowlist_by_type(env, Symbol::short("early"))?;
    
    // 2. Verify access
    verify_access(env, allowlist_id, &caller, &leaf, &proof)?;
    
    // 3. Proceed with deposit
    let deposit_id = perform_deposit(env, &caller, ...)?;
    
    Ok(deposit_id)
}
```

---

## 📞 Support

- **Docs:** See MERKLE_ALLOWLIST_GUIDE.md
- **Examples:** Check merkle_tests.rs
- **Issues:** Contact support@safe-haven.app
- **TypeScript:** See merkle-allowlist-client.ts

---

**Quick Reference v1.0 | SAFE-HAVEN Merkle Allowlist System**
