use soroban_sdk::{contracttype, Address, BytesN, Vec};

/// Configuration for the yield distribution protocol.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct YieldConfig {
    /// Whether auto-compounding is enabled for a depositor.
    pub auto_compound: bool,
    /// Fee tier (in basis points) applied to distributed yield.
    pub fee_tier_bps: u32,
    /// Minimum interval (in ledgers) between distribution checkpoints.
    pub distribution_interval: u64,
    /// Last ledger at which a distribution checkpoint was recorded.
    pub last_distribution_ledger: u64,
}

/// Per-share yield accrual checkpoint to avoid rounding issues.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct YieldCheckpoint {
    /// Cumulative yield accrued per share (scaled) at this checkpoint.
    pub yield_per_share: i128,
    /// Total shares outstanding at this checkpoint.
    pub total_shares: i128,
    /// Ledger sequence of this checkpoint.
    pub ledger: u64,
}

/// Per-user yield accounting state.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserYieldState {
    /// Shares held by the user.
    pub shares: i128,
    /// Yield per share already claimed/compounded by the user.
    pub yield_per_share_paid: i128,
    /// Accrued but unclaimed yield.
    pub accrued_yield: i128,
    /// Whether this user opted into auto-compounding.
    pub auto_compound: bool,
}

/// A single entry in a Merkle-based batch distribution.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchDistributionEntry {
    /// Recipient of the distributed yield.
    pub recipient: Address,
    /// Amount of yield to distribute.
    pub amount: i128,
}

/// Merkle proof for batch distribution verification.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerkleProof {
    /// Merkle root the proof is verified against.
    pub root: BytesN<32>,
    /// Sibling hashes along the path from leaf to root.
    pub path: Vec<BytesN<32>>,
    /// Leaf index within the tree.
    pub index: u32,
}

/// Result of a yield distribution operation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DistributionResult {
    /// Total yield distributed in this operation.
    pub total_distributed: i128,
    /// Total fees collected from the distribution.
    pub fees_collected: i128,
    /// Number of recipients processed.
    pub recipients_processed: u32,
    /// Ledger at which distribution occurred.
    pub ledger: u64,
}
