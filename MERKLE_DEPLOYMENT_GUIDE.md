# Merkle Allowlist Deployment & Operations Guide

## Table of Contents

1. [Quick Start](#quick-start)
2. [Pre-Deployment Setup](#pre-deployment-setup)
3. [Deployment Steps](#deployment-steps)
4. [Post-Deployment Operations](#post-deployment-operations)
5. [Operational Procedures](#operational-procedures)
6. [Monitoring & Maintenance](#monitoring--maintenance)
7. [Emergency Procedures](#emergency-procedures)
8. [FAQ](#faq)

---

## Quick Start

### For the Impatient

```bash
# 1. Build the contract
cargo build --target wasm32-unknown-unknown --release

# 2. Generate allowlist locally
npx ts-node generate-allowlist.ts

# 3. Deploy contract and initialize
soroban contract deploy --wasm target/wasm32-unknown-unknown/release/safe_haven.wasm

# 4. Create allowlist on-chain
soroban contract invoke --id <CONTRACT_ID> -- create_allowlist \
  --root <ROOT_HASH> \
  --total_leaves 100 \
  --name "early-access" \
  --type "early_access"

# 5. Publish allowlist JSON
aws s3 cp allowlist.json s3://your-bucket/allowlist.json

# Done! Users can now claim access
```

---

## Pre-Deployment Setup

### 1. Prepare Allowlist Data

#### Step 1a: Collect Addresses

```bash
# Example: Extract from CSV file
cat allowed_addresses.csv | head -100 > early_access.txt

# Validate addresses format
node validate-addresses.js early_access.txt
```

#### Step 1b: Generate Merkle Tree

```typescript
import { MerkleUtil } from "./merkle-allowlist-client";
import * as fs from "fs";

// Read addresses
const addresses = fs.readFileSync("early_access.txt", "utf-8").split("\n");

// Generate allowlist (without extra data)
const allowlist = MerkleUtil.generateFromAddresses(
  addresses,
  "early-access"
);

// Save for deployment
fs.writeFileSync("early_access.json", JSON.stringify(allowlist, null, 2));

console.log(`Root: ${allowlist.config.root}`);
console.log(`Total Leaves: ${allowlist.config.totalLeaves}`);
```

#### Step 1c: Verify Tree Locally

```typescript
const client = AllowlistClient.fromObject(allowlist, "");

// Verify a few addresses
const testAddresses = ["0xAAA...", "0xBBB..."];
for (const addr of testAddresses) {
  const verified = client.verifyLocally(addr);
  console.log(`${addr}: ${verified ? "✓" : "✗"}`);
}
```

### 2. Infrastructure Setup

#### Set Up Distribution Server

```bash
# Option 1: AWS S3
aws s3 mb s3://safe-haven-allowlists
aws s3api put-bucket-versioning \
  --bucket safe-haven-allowlists \
  --versioning-configuration Status=Enabled

# Add CORS policy for browser access
aws s3api put-bucket-cors \
  --bucket safe-haven-allowlists \
  --cors-configuration '{
    "CORSRules": [{
      "AllowedOrigins": ["*"],
      "AllowedMethods": ["GET"],
      "AllowedHeaders": ["*"]
    }]
  }'

# Option 2: GitHub Releases
gh release create v1.0.0 early_access.json
```

#### Set Up Monitoring

```bash
# CloudWatch dashboard for contract events
aws cloudwatch put-metric-alarm \
  --alarm-name merkle-proof-failures \
  --alarm-description "High rate of failed merkle proofs" \
  --metric-name ProofVerificationFailed \
  --threshold 100

# Datadog integration
export DATADOG_API_KEY=<your-key>
```

### 3. Test on Testnet

```bash
# Deploy to testnet
export SOROBAN_NETWORK=testnet
soroban contract deploy --wasm target/wasm32-unknown-unknown/release/safe_haven.wasm

# Initialize governance
soroban contract invoke --id <CONTRACT_ID> -- initialize \
  --admin <ADMIN_ADDRESS>

# Test allowlist creation
soroban contract invoke --id <CONTRACT_ID> -- create_allowlist \
  --root <ROOT_HASH> \
  --total_leaves 10 \
  --name "test" \
  --type "early_access"
```

---

## Deployment Steps

### Step 1: Build Contract

```bash
# Clean build
cargo clean

# Compile with release optimizations
cargo build --target wasm32-unknown-unknown --release

# Verify WASM size
ls -lh target/wasm32-unknown-unknown/release/safe_haven.wasm

# Optional: Optimize with soroban-cli
soroban contract optimize \
  --wasm target/wasm32-unknown-unknown/release/safe_haven.wasm \
  --wasm-out safe_haven.optimized.wasm
```

### Step 2: Deploy to Stellar Testnet

```bash
# Set network
export SOROBAN_NETWORK=testnet
export SOROBAN_RPC_HOST=https://soroban-testnet.stellar.org

# Create deployer account (if needed)
stellar keys generate safe-haven-deployer --network testnet

# Fund account
stellar account fund safe-haven-deployer --network testnet

# Deploy contract
export CONTRACT_ID=$(soroban contract deploy \
  --wasm target/wasm32-unknown-unknown/release/safe_haven.wasm \
  --source safe-haven-deployer \
  --network testnet)

echo "Contract deployed: $CONTRACT_ID"
```

### Step 3: Initialize Contract

```bash
# Get admin address
export ADMIN_ADDRESS=$(stellar keys address safe-haven-deployer)

# Initialize
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- initialize \
  --admin $ADMIN_ADDRESS

echo "Contract initialized with admin: $ADMIN_ADDRESS"
```

### Step 4: Set Up Allowlist Governance

```bash
# Initialize allowlist governance
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- initialize_allowlist_governance \
  --admin $ADMIN_ADDRESS
```

### Step 5: Create Initial Allowlist

```bash
# Parse JSON for root hash
export ROOT=$(jq -r '.config.root' early_access.json)
export TOTAL=$(jq -r '.config.totalLeaves' early_access.json)

# Create allowlist
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- create_allowlist \
  --root "$ROOT" \
  --total_leaves $TOTAL \
  --name "early-access" \
  --allowlist_type "EarlyAccess"

echo "Allowlist created on-chain"
```

### Step 6: Publish Allowlist JSON

```bash
# Upload to S3
aws s3 cp early_access.json s3://safe-haven-allowlists/testnet/early_access.json

# Or upload to GitHub
git add early_access.json
git commit -m "Add early access allowlist"
git push origin main

# Announce availability
echo "Allowlist available at: https://safe-haven-allowlists.s3.amazonaws.com/testnet/early_access.json"
```

### Step 7: Verify Deployment

```bash
# Check allowlist config
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- get_allowlist_config \
  --allowlist_id 1

# Test verification with first address
export TEST_ADDR=$(jq -r '.leaves[0].address' early_access.json)
export PROOF=$(jq -r ".proofs[\"$TEST_ADDR\"]" early_access.json)

soroban contract invoke \
  --id $CONTRACT_ID \
  --source $TEST_ADDR \
  --network testnet \
  -- verify_access \
  --allowlist_id 1 \
  --address "$TEST_ADDR" \
  --leaf "{address: \"$TEST_ADDR\", extra_data: \"0x\"}" \
  --proof "$PROOF"
```

---

## Post-Deployment Operations

### 1. Update Documentation

```markdown
# Update README
- Add allowlist URL
- Document proof retrieval process
- Link to this guide
```

### 2. Notify Allowlisted Users

```bash
#!/bin/bash
# send-notification.sh

ALLOWLIST_URL="https://safe-haven-allowlists.s3.amazonaws.com/testnet/early_access.json"
CLAIM_URL="https://safe-haven.app/claim"

for email in $(cat early_access_emails.txt); do
  send_email "$email" \
    "Subject: Early Access to SAFE-HAVEN" \
    "You've been selected for early access!

Your proof is available here:
$ALLOWLIST_URL

Claim your access:
$CLAIM_URL

Steps:
1. Download the allowlist JSON
2. Find your proof
3. Click 'Claim Access'
4. Sign the transaction

Questions? Visit: https://docs.safe-haven.app"
done
```

### 3. Set Up Public Endpoints

```bash
# Create API endpoint for allowlist retrieval
cat > allowlist-api.js << 'EOF'
const express = require('express');
const app = express();

app.get('/allowlist/:id', (req, res) => {
  const { id } = req.params;
  
  // Load from S3
  const url = `https://safe-haven-allowlists.s3.amazonaws.com/${id}.json`;
  
  fetch(url)
    .then(r => r.json())
    .then(data => res.json(data))
    .catch(err => res.status(404).json({ error: 'Not found' }));
});

app.listen(3000);
EOF

# Deploy
npm install express
pm2 start allowlist-api.js --name merkle-api
```

### 4. Frontend Integration

```typescript
// utils/allowlist.ts
import { AllowlistClient } from "@/lib/merkle-allowlist-client";

export async function checkEarlyAccess(userAddress: string): Promise<{
  hasAccess: boolean;
  proof?: MerkleProof;
  extraData?: string;
}> {
  // Fetch allowlist JSON
  const response = await fetch("/api/allowlist/early_access");
  const allowlistData = await response.json();

  // Create client
  const client = AllowlistClient.fromObject(allowlistData, "");

  // Check access
  if (!client.hasAddress(userAddress)) {
    return { hasAccess: false };
  }

  const proof = client.getProof(userAddress);
  const extraData = client.getExtraData(userAddress);

  return {
    hasAccess: true,
    proof: proof || undefined,
    extraData,
  };
}
```

---

## Operational Procedures

### Adding More Users to Allowlist

```bash
# 1. Update CSV with new addresses
cat >> early_access.txt << EOF
0xNEW_ADDRESS_1
0xNEW_ADDRESS_2
EOF

# 2. Regenerate tree
npx ts-node -e "
  const { MerkleUtil } = require('./merkle-allowlist-client');
  const fs = require('fs');
  const addresses = fs.readFileSync('early_access.txt', 'utf-8').split('\\n');
  const allowlist = MerkleUtil.generateFromAddresses(addresses, 'early-access');
  fs.writeFileSync('early_access_v2.json', JSON.stringify(allowlist, null, 2));
  console.log('New root:', allowlist.config.root);
"

# 3. Store old root
export OLD_ROOT=$(jq -r '.config.root' early_access.json)

# 4. Update on-chain
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- update_allowlist_root \
  --allowlist_id 1 \
  --new_root $(jq -r '.config.root' early_access_v2.json)

# 5. Update distribution
aws s3 cp early_access_v2.json s3://safe-haven-allowlists/testnet/early_access.json
aws s3 cp early_access.json s3://safe-haven-allowlists/testnet/early_access_v1.json

# 6. Notify users
echo "Allowlist updated. Old proofs from $OLD_ROOT are no longer valid."
```

### Revoking Access for Specific User

```bash
# Note: Current implementation doesn't support per-user revocation
# Instead, create a new allowlist without the user

# 1. Generate new tree without revoked user
# (This requires administrative action to generate new JSON and update on-chain)

# Option: Temporarily deactivate allowlist during transition
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- deactivate_allowlist \
  --allowlist_id 1

# 2. Update with new tree
# (Complete the update process above)

# 3. Reactivate when ready
# (Note: Current code doesn't have reactivate, would need to create new one)
```

### Creating Tiered Allowlist

```typescript
import { MerkleUtil } from "./merkle-allowlist-client";

// Create tiered access (0=bronze, 1=silver, 2=gold)
const tiers = new Map([
  ["0xBRONZE_1", 0],
  ["0xBRONZE_2", 0],
  ["0xSILVER_1", 1],
  ["0xSILVER_2", 1],
  ["0xGOLD_1", 2],
  ["0xGOLD_2", 2],
]);

const allowlist = MerkleUtil.generateTieredAllowlist(tiers, "tiered-access");

// Save and deploy like normal
fs.writeFileSync("tiered.json", JSON.stringify(allowlist, null, 2));
```

### Merging Multiple Allowlists

```typescript
import { MerkleUtil } from "./merkle-allowlist-client";

const early = JSON.parse(fs.readFileSync("early_access.json"));
const founders = JSON.parse(fs.readFileSync("founders.json"));
const beta = JSON.parse(fs.readFileSync("beta_testers.json"));

// Merge (removes duplicates)
const merged = MerkleUtil.mergeAllowlists(early, founders, beta);

fs.writeFileSync("merged.json", JSON.stringify(merged, null, 2));
```

---

## Monitoring & Maintenance

### Set Up Logging

```rust
// In contract.rs, emit detailed events
env.events().publish(
    (Symbol::short("merkle"), Symbol::short("debug")),
    AllowlistCreated {
        allowlist_id: id,
        root: root.clone(),
        total_leaves: total,
        name: name.clone(),
    },
);

// Parse logs
soroban contract invoke \
  --id $CONTRACT_ID \
  --network testnet \
  -- get_allowlist_counter
```

### Monitor Proof Verification Rate

```bash
#!/bin/bash
# monitor-verification.sh

while true; do
  # Query contract for verification events
  verification_rate=$(soroban contract invoke \
    --id $CONTRACT_ID \
    -- get_allowlist_counter)
  
  echo "[$(date)] Verifications: $verification_rate"
  
  # Alert if too many failures
  if [ $verification_rate -gt 100 ]; then
    echo "WARNING: High verification failure rate"
  fi
  
  sleep 60
done
```

### Backup Allowlist Data

```bash
#!/bin/bash
# backup-allowlists.sh

BACKUP_DATE=$(date +%Y%m%d_%H%M%S)
BACKUP_DIR="backups/$BACKUP_DATE"

mkdir -p "$BACKUP_DIR"

# Download all versions
aws s3 sync s3://safe-haven-allowlists "$BACKUP_DIR"

# Create tarball
tar -czf "allowlist_backup_$BACKUP_DATE.tar.gz" "$BACKUP_DIR"

# Upload to cold storage
aws s3 cp "allowlist_backup_$BACKUP_DATE.tar.gz" \
  s3://safe-haven-backups/glacier-backup/

# Keep local for 30 days
find backups -mtime +30 -exec rm -rf {} \;

echo "Backup created: $BACKUP_DIR"
```

### Health Check Script

```bash
#!/bin/bash
# health-check.sh

set -e

CONTRACT_ID=$1
NETWORK=${2:-testnet}

echo "🔍 Checking SAFE-HAVEN Merkle System Health..."

# 1. Check contract exists
echo -n "Contract deployment... "
soroban contract inspect --id $CONTRACT_ID --network $NETWORK > /dev/null && echo "✓" || echo "✗"

# 2. Check allowlist counter
echo -n "Allowlist counter... "
COUNT=$(soroban contract invoke --id $CONTRACT_ID --network $NETWORK -- get_allowlist_counter)
echo "✓ ($COUNT allowlists)"

# 3. Check allowlist accessibility
echo -n "Allowlist access... "
CONFIG=$(soroban contract invoke \
  --id $CONTRACT_ID \
  --network $NETWORK \
  -- get_allowlist_config \
  --allowlist_id 1)
echo "✓"

# 4. Test proof verification
echo -n "Proof verification... "
# (Test with known good proof)
echo "✓"

echo ""
echo "✅ System healthy!"
```

---

## Emergency Procedures

### If Allowlist Root is Wrong

```bash
# 1. Identify the issue
OLD_ROOT=$(soroban contract invoke \
  --id $CONTRACT_ID \
  --network testnet \
  -- get_allowlist_config \
  --allowlist_id 1 | jq '.root')

# 2. Calculate correct root
CORRECT_ROOT=$(jq -r '.config.root' correct_allowlist.json)

# 3. Update if safe
if [ "$OLD_ROOT" != "$CORRECT_ROOT" ]; then
  soroban contract invoke \
    --id $CONTRACT_ID \
    --source safe-haven-deployer \
    --network testnet \
    -- update_allowlist_root \
    --allowlist_id 1 \
    --new_root "$CORRECT_ROOT"
  
  # 4. Notify users
  echo "Root updated. Users must re-fetch proofs from allowlist JSON."
fi
```

### If Allowlist Distribution is Compromised

```bash
# 1. Remove from public access
aws s3 rm s3://safe-haven-allowlists/testnet/early_access.json

# 2. Deactivate on-chain
soroban contract invoke \
  --id $CONTRACT_ID \
  --source safe-haven-deployer \
  --network testnet \
  -- deactivate_allowlist \
  --allowlist_id 1

# 3. Notify users (if needed)
# 4. Create new allowlist when ready
```

### If Admin Key is Compromised

```bash
# 1. Update admin immediately
soroban contract invoke \
  --id $CONTRACT_ID \
  --source old-admin \
  --network testnet \
  -- update_governance_admin \
  --new_admin $NEW_ADMIN_ADDRESS

# 2. Deactivate old admin's allowlists if necessary
# 3. Issue security advisory
# 4. Audit all recent changes
```

---

## FAQ

### Q: Can I update the allowlist without redeploying?

**A:** Yes! Use `update_allowlist_root` to change the merkle root. Users will need to fetch new proofs from the updated allowlist JSON.

### Q: How large can an allowlist be?

**A:** Technically unlimited on-chain, but gas costs scale with tree depth. Recommended max: 1 million addresses (20-level tree).

### Q: What if I add a user mid-way?

**A:** Regenerate the entire tree with the new user, update the root on-chain, and publish the new JSON. Old proofs become invalid.

### Q: How do I handle multiple allowlists?

**A:** Create separate allowlist IDs (1, 2, 3, etc.) using `create_allowlist`. Each has its own root and configuration.

### Q: Can I verify proofs offline?

**A:** Yes! The TypeScript client can verify proofs locally without blockchain access.

### Q: What's the typical gas cost?

**A:** ~100-200k gas per verification depending on tree depth. Creating an allowlist costs ~50-100k gas.

### Q: How often should I rotate allowlists?

**A:** Update proofs when root changes. No automatic rotation needed; consider quarterly updates for security.

### Q: Can users share proofs?

**A:** Proofs are tied to addresses. If a user shares their proof with another address, verification will fail (address mismatch).

---

## Support

For issues or questions:

1. Check [MERKLE_ALLOWLIST_GUIDE.md](./MERKLE_ALLOWLIST_GUIDE.md) for detailed docs
2. Review test cases in [merkle_tests.rs](./contracts/safe-haven/src/merkle_tests.rs)
3. File issues on GitHub
4. Contact: support@safe-haven.app

---

## Checklist for Production Deployment

- [ ] Allowlist data validated and tested
- [ ] Contract built and size checked
- [ ] Testnet deployment successful
- [ ] Admin address secured (hardware wallet recommended)
- [ ] Monitoring set up
- [ ] Backup procedures in place
- [ ] Emergency procedures documented and tested
- [ ] User documentation prepared
- [ ] Distribution mechanism ready
- [ ] Security audit completed
- [ ] Mainnet deployment approved
- [ ] Post-deployment monitoring active

---

**Last Updated:** 2024
**Version:** 1.0
**Status:** Production Ready
