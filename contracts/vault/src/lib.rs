#![no_std]

use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, Vec};

/// Yield distribution protocol with per-share accrual, optional auto-compounding,
/// manual claims, and Merkle-proof batch distribution.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultConfig {
    pub fee_bps: u32,
    pub auto_compound_default: bool,
    pub distribution_interval: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserPosition {
    pub shares: i128,
    pub auto_compound: bool,
    pub last_claim_epoch: u64,
    pub pending_yield: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DistributionCheckpoint {
    pub epoch: u64,
    pub timestamp: u64,
    pub total_shares: i128,
    pub yield_per_share: i128,
    pub total_distributed: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerkleBatch {
    pub root: BytesN<32>,
    pub epoch: u64,
    pub total_amount: i128,
    pub claimed: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimProof {
    pub user: Address,
    pub amount: i128,
    pub epoch: u64,
    pub proof: Vec<BytesN<32>>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Config,
    TotalShares,
    TotalYield,
    YieldPerShare,
    CurrentEpoch,
    Position(Address),
    Checkpoint(u64),
    MerkleBatch(u64),
    MerkleClaimed(u64, Address),
}

#[contract]
pub struct VaultContract;

#[contractimpl]
impl VaultContract {
    pub fn initialize(env: Env, fee_bps: u32, auto_compound_default: bool, distribution_interval: u64) {
        if env.storage().instance().has(&DataKey::Config) {
            panic!("already initialized");
        }
        let config = VaultConfig {
            fee_bps,
            auto_compound_default,
            distribution_interval,
        };
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage().instance().set(&DataKey::TotalShares, &0i128);
        env.storage().instance().set(&DataKey::TotalYield, &0i128);
        env.storage().instance().set(&DataKey::YieldPerShare, &0i128);
        env.storage().instance().set(&DataKey::CurrentEpoch, &0u64);
    }

    pub fn get_config(env: Env) -> VaultConfig {
        env.storage().instance().get(&DataKey::Config).expect("not initialized")
    }

    pub fn get_position(env: Env, user: Address) -> UserPosition {
        env.storage()
            .persistent()
            .get(&DataKey::Position(user))
            .unwrap_or(UserPosition {
                shares: 0,
                auto_compound: false,
                last_claim_epoch: 0,
                pending_yield: 0,
            })
    }

    pub fn get_checkpoint(env: Env, epoch: u64) -> DistributionCheckpoint {
        env.storage()
            .persistent()
            .get(&DataKey::Checkpoint(epoch))
            .expect("checkpoint not found")
    }

    /// Deposit shares. If auto-compound is enabled, accrued yield is compounded
    /// into additional shares before the deposit is recorded.
    pub fn deposit(env: Env, user: Address, amount: i128, auto_compound: Option<bool>) {
        user.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        let config = Self::get_config(env.clone());
        let mut position = Self::get_position(env.clone(), user.clone());
        let auto = auto_compound.unwrap_or(config.auto_compound_default);
        position.auto_compound = auto;

        // Accrue pending yield before changing share balance.
        let accrued = Self::accrue_yield(&env, &mut position);
        if auto && accrued > 0 {
            // Compound: convert accrued yield into shares at current yield-per-share.
            let yps = Self::yield_per_share(&env);
            if yps > 0 {
                let compounded_shares = accrued / yps;
                position.shares += compounded_shares;
                position.pending_yield = accrued - compounded_shares * yps;
            } else {
                position.pending_yield += accrued;
            }
        } else {
            position.pending_yield += accrued;
        }

        position.shares += amount;
        let total_shares = Self::total_shares(&env) + amount;
        env.storage().instance().set(&DataKey::TotalShares, &total_shares);
        env.storage().persistent().set(&DataKey::Position(user), &position);
    }

    /// Withdraw shares. Auto-compound positions settle accrued yield first.
    pub fn withdraw(env: Env, user: Address, shares: i128) {
        user.require_auth();
        if shares <= 0 {
            panic!("shares must be positive");
        }
        let mut position = Self::get_position(env.clone(), user.clone());
        if position.shares < shares {
            panic!("insufficient shares");
        }
        let accrued = Self::accrue_yield(&env, &mut position);
        position.pending_yield += accrued;
        position.shares -= shares;
        let total_shares = Self::total_shares(&env) - shares;
        env.storage().instance().set(&DataKey::TotalShares, &total_shares);
        env.storage().persistent().set(&DataKey::Position(user), &position);
    }

    /// Manual claim for any user. Returns the amount claimed.
    pub fn claim(env: Env, user: Address) -> i128 {
        user.require_auth();
        let mut position = Self::get_position(env.clone(), user.clone());
        let accrued = Self::accrue_yield(&env, &mut position);
        let claimable = position.pending_yield + accrued;
        position.pending_yield = 0;
        position.last_claim_epoch = Self::current_epoch(&env);
        env.storage().persistent().set(&DataKey::Position(user), &position);
        claimable
    }

    /// Distribute yield across all shares, updating the per-share accumulator.
    /// Skew handling: if total_shares is zero, yield is held in pending pool.
    pub fn distribute_yield(env: Env, amount: i128) {
        if amount <= 0 {
            panic!("amount must be positive");
        }
        let total_shares = Self::total_shares(&env);
        let total_yield = Self::total_yield(&env) + amount;
        env.storage().instance().set(&DataKey::TotalYield, &total_yield);

        if total_shares > 0 {
            let yps = Self::yield_per_share(&env) + (amount * 1_000_000_000) / total_shares;
            env.storage().instance().set(&DataKey::YieldPerShare, &yps);
        }

        let epoch = Self::current_epoch(&env) + 1;
        env.storage().instance().set(&DataKey::CurrentEpoch, &epoch);
        let checkpoint = DistributionCheckpoint {
            epoch,
            timestamp: env.ledger().timestamp(),
            total_shares,
            yield_per_share: Self::yield_per_share(&env),
            total_distributed: amount,
        };
        env.storage().persistent().set(&DataKey::Checkpoint(epoch), &checkpoint);
    }

    /// Register a Merkle root for batch distribution in a given epoch.
    pub fn register_merkle_batch(env: Env, epoch: u64, root: BytesN<32>, total_amount: i128) {
        if total_amount <= 0 {
            panic!("amount must be positive");
        }
        let batch = MerkleBatch {
            root,
            epoch,
            total_amount,
            claimed: false,
        };
        env.storage().persistent().set(&DataKey::MerkleBatch(epoch), &batch);
    }

    /// Claim a Merkle-proof-based batch distribution.
    pub fn claim_merkle(env: Env, proof: ClaimProof) {
        proof.user.require_auth();
        let batch: MerkleBatch = env
            .storage()
            .persistent()
            .get(&DataKey::MerkleBatch(proof.epoch))
            .expect("batch not found");
        if batch.claimed {
            panic!("batch already claimed");
        }
        let claimed_key = DataKey::MerkleClaimed(proof.epoch, proof.user.clone());
        if env.storage().persistent().has(&claimed_key) {
            panic!("already claimed");
        }
        let leaf = Self::merkle_leaf(&env, &proof.user, proof.amount, proof.epoch);
        if !Self::verify_merkle(&env, leaf, &proof.proof, batch.root) {
            panic!("invalid merkle proof");
        }
        env.storage().persistent().set(&claimed_key, &true);
    }

    fn accrue_yield(env: &Env, position: &mut UserPosition) -> i128 {
        let yps = Self::yield_per_share(env);
        let delta = yps - position.last_claim_epoch as i128;
        if delta <= 0 || position.shares <= 0 {
            return 0;
        }
        (position.shares * delta) / 1_000_000_000
    }

    fn total_shares(env: &Env) -> i128 {
        env.storage().instance().get(&DataKey::TotalShares).unwrap_or(0)
    }

    fn total_yield(env: &Env) -> i128 {
        env.storage().instance().get(&DataKey::TotalYield).unwrap_or(0)
    }

    fn yield_per_share(env: &Env) -> i128 {
        env.storage().instance().get(&DataKey::YieldPerShare).unwrap_or(0)
    }

    fn current_epoch(env: &Env) -> u64 {
        env.storage().instance().get(&DataKey::CurrentEpoch).unwrap_or(0)
    }

    fn merkle_leaf(env: &Env, user: &Address, amount: i128, epoch: u64) -> BytesN<32> {
        let mut data = soroban_sdk::Bytes::new(env);
        data.append(&soroban_sdk::Bytes::from_slice(env, &amount.to_be_bytes()));
        data.append(&soroban_sdk::Bytes::from_slice(env, &epoch.to_be_bytes()));
        env.crypto().sha256(&data).into()
    }

    fn verify_merkle(env: &Env, leaf: BytesN<32>, proof: &Vec<BytesN<32>>, root: BytesN<32>) -> bool {
        let mut computed = leaf;
        for sibling in proof.iter() {
            let mut data = soroban_sdk::Bytes::new(env);
            data.append(&computed.into());
            data.append(&sibling.into());
            computed = env.crypto().sha256(&data).into();
        }
        computed == root
    }
}
