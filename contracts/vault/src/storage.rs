use soroban_sdk::{contracttype, Address, BytesN, Env, Map, Vec};

/// Per-user yield position tracking.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct YieldPosition {
    /// Shares held by the user (scaled by SHARE_PRECISION).
    pub shares: i128,
    /// Accumulated yield index at the user's last checkpoint.
    pub yield_index_checkpoint: i128,
    /// Yield already claimed or compounded by the user.
    pub claimed_yield: i128,
    /// Whether the user opted into auto-compounding.
    pub auto_compound: bool,
}

/// Global yield distribution state.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct YieldState {
    /// Cumulative yield per share (scaled by SHARE_PRECISION).
    pub yield_per_share: i128,
    /// Total yield accrued but not yet distributed.
    pub pending_yield: i128,
    /// Total yield distributed to date.
    pub total_distributed: i128,
    /// Timestamp of the last distribution checkpoint.
    pub last_checkpoint: u64,
    /// Distribution interval in seconds (0 = manual only).
    pub distribution_interval: u64,
    /// Total shares outstanding.
    pub total_shares: i128,
}

/// Merkle-based batch distribution claim record.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchDistribution {
    /// Merkle root committing to (user, amount) leaves.
    pub merkle_root: BytesN<32>,
    /// Total amount allocated in this batch.
    pub total_amount: i128,
    /// Timestamp when the batch was created.
    pub created_at: u64,
    /// Whether the batch has been fully claimed.
    pub finalized: bool,
}

/// Storage keys for the yield distribution protocol.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum YieldDataKey {
    /// Global yield state.
    YieldState,
    /// Per-user yield positions.
    Positions(Address),
    /// Batch distribution records keyed by batch id.
    Batch(u64),
    /// Next batch id counter.
    NextBatchId,
    /// Claimed leaves per batch (batch_id -> user -> claimed).
    BatchClaimed(u64, Address),
    /// Fee tier applied to yield distributions (basis points).
    FeeTierBps,
    /// Accumulated fees withheld from yield.
    AccumulatedFees,
}

/// Precision used for per-share yield accounting to avoid rounding loss.
pub const SHARE_PRECISION: i128 = 1_000_000_000;

/// Default distribution interval (1 day).
pub const DEFAULT_DISTRIBUTION_INTERVAL: u64 = 86_400;

/// Read the global yield state, initializing defaults if absent.
pub fn get_yield_state(env: &Env) -> YieldState {
    env.storage()
        .persistent()
        .get(&YieldDataKey::YieldState)
        .unwrap_or(YieldState {
            yield_per_share: 0,
            pending_yield: 0,
            total_distributed: 0,
            last_checkpoint: env.ledger().timestamp(),
            distribution_interval: DEFAULT_DISTRIBUTION_INTERVAL,
            total_shares: 0,
        })
}

/// Persist the global yield state.
pub fn set_yield_state(env: &Env, state: &YieldState) {
    env.storage().persistent().set(&YieldDataKey::YieldState, state);
}

/// Read a user's yield position, initializing at the current index if absent.
pub fn get_position(env: &Env, user: &Address) -> YieldPosition {
    let state = get_yield_state(env);
    env.storage()
        .persistent()
        .get(&YieldDataKey::Positions(user.clone()))
        .unwrap_or(YieldPosition {
            shares: 0,
            yield_index_checkpoint: state.yield_per_share,
            claimed_yield: 0,
            auto_compound: false,
        })
}

/// Persist a user's yield position.
pub fn set_position(env: &Env, user: &Address, position: &YieldPosition) {
    env.storage()
        .persistent()
        .set(&YieldDataKey::Positions(user.clone()), position);
}

/// Compute accrued (unclaimed) yield for a position given the current index.
pub fn accrued_yield(position: &YieldPosition, current_index: i128) -> i128 {
    if position.shares <= 0 || current_index <= position.yield_index_checkpoint {
        return 0;
    }
    let delta = current_index - position.yield_index_checkpoint;
    (position.shares * delta) / SHARE_PRECISION
}

/// Advance the global yield index by distributing `amount` across total shares.
/// Returns the amount actually distributed (after fee tier withholding).
pub fn distribute_yield(env: &Env, amount: i128) -> i128 {
    let mut state = get_yield_state(env);
    if amount <= 0 || state.total_shares <= 0 {
        state.pending_yield += amount.max(0);
        set_yield_state(env, &state);
        return 0;
    }

    let fee_bps: i128 = env
        .storage()
        .persistent()
        .get(&YieldDataKey::FeeTierBps)
        .unwrap_or(0);
    let fee = (amount * fee_bps) / 10_000;
    let net = amount - fee;

    if fee > 0 {
        let acc: i128 = env
            .storage()
            .persistent()
            .get(&YieldDataKey::AccumulatedFees)
            .unwrap_or(0);
        env.storage()
            .persistent()
            .set(&YieldDataKey::AccumulatedFees, &(acc + fee));
    }

    state.yield_per_share += (net * SHARE_PRECISION) / state.total_shares;
    state.total_distributed += net;
    state.last_checkpoint = env.ledger().timestamp();
    set_yield_state(env, &state);
    net
}

/// Settle a user's position: optionally auto-compound or leave claimable.
/// Returns the yield amount settled for the user.
pub fn settle_position(env: &Env, user: &Address) -> i128 {
    let state = get_yield_state(env);
    let mut position = get_position(env, user);
    let accrued = accrued_yield(&position, state.yield_per_share);
    if accrued <= 0 {
        position.yield_index_checkpoint = state.yield_per_share;
        set_position(env, user, &position);
        return 0;
    }

    if position.auto_compound {
        // Compound: convert accrued yield into additional shares at current index.
        let new_shares = if state.yield_per_share > 0 {
            (accrued * SHARE_PRECISION) / state.yield_per_share
        } else {
            0
        };
        position.shares += new_shares;
        position.claimed_yield += accrued;
        let mut updated_state = state;
        updated_state.total_shares += new_shares;
        set_yield_state(env, &updated_state);
    }

    position.yield_index_checkpoint = state.yield_per_share;
    set_position(env, user, &position);
    accrued
}

/// Record a Merkle-based batch distribution.
pub fn create_batch(env: &Env, merkle_root: BytesN<32>, total_amount: i128) -> u64 {
    let id: u64 = env
        .storage()
        .persistent()
        .get(&YieldDataKey::NextBatchId)
        .unwrap_or(0);
    let batch = BatchDistribution {
        merkle_root,
        total_amount,
        created_at: env.ledger().timestamp(),
        finalized: false,
    };
    env.storage().persistent().set(&YieldDataKey::Batch(id), &batch);
    env.storage()
        .persistent()
        .set(&YieldDataKey::NextBatchId, &(id + 1));
    id
}

/// Mark a batch leaf as claimed for a user.
pub fn mark_batch_claimed(env: &Env, batch_id: u64, user: &Address) {
    env.storage()
        .persistent()
        .set(&YieldDataKey::BatchClaimed(batch_id, user.clone()), &true);
}

/// Check whether a user has already claimed from a batch.
pub fn is_batch_claimed(env: &Env, batch_id: u64, user: &Address) -> bool {
    env.storage()
        .persistent()
        .get(&YieldDataKey::BatchClaimed(batch_id, user.clone()))
        .unwrap_or(false)
}

/// Set the fee tier (basis points) applied to yield distributions.
pub fn set_fee_tier_bps(env: &Env, bps: i128) {
    env.storage().persistent().set(&YieldDataKey::FeeTierBps, &bps);
}

/// Read the fee tier (basis points) applied to yield distributions.
pub fn get_fee_tier_bps(env: &Env) -> i128 {
    env.storage()
        .persistent()
        .get(&YieldDataKey::FeeTierBps)
        .unwrap_or(0)
}

/// Read accumulated fees withheld from yield distributions.
pub fn get_accumulated_fees(env: &Env) -> i128 {
    env.storage()
        .persistent()
        .get(&YieldDataKey::AccumulatedFees)
        .unwrap_or(0)
}

/// Helper to build a Merkle leaf from a user and amount.
pub fn yield_leaf(env: &Env, user: &Address, amount: i128) -> BytesN<32> {
    let mut data = Vec::new(env);
    data.push_back(user.clone());
    data.push_back(amount);
    env.crypto().sha256(&data.try_into().unwrap())
}
