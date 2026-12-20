use soroban_sdk::{contracttype, Address, Env, Symbol, Vec};

/// Fee categories supported by the advanced fee collection system.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FeeCategory {
    Management = 0,
    Performance = 1,
    Withdrawal = 2,
    Protocol = 3,
}

/// Independent configuration for a single fee category.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    pub category: FeeCategory,
    /// Fee rate in basis points (1 bps = 0.01%).
    pub rate_bps: u32,
    /// Maximum fee rate in basis points, used for governance bounds.
    pub max_rate_bps: u32,
    /// Whether accrual-based (true) or snapshot-based (false) calculation is used.
    pub accrual_based: bool,
    /// Whether this fee category is currently enabled.
    pub enabled: bool,
}

/// A tiered fee bracket based on user tier or amount.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeTier {
    pub tier_id: u32,
    /// Minimum amount (inclusive) at which this tier applies.
    pub min_amount: i128,
    /// Fee rate in basis points for this tier.
    pub rate_bps: u32,
    /// Optional grandfather timestamp: users who joined before this ledger
    /// retain the previous tier's rate until they transition.
    pub grandfather_until: u32,
}

/// Benchmark used for performance fee calculation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerformanceBenchmark {
    /// Benchmark rate in basis points (e.g. target return).
    pub benchmark_bps: u32,
    /// High-water mark value used to prevent charging on recovered losses.
    pub high_water_mark: i128,
    /// Ledger timestamp when the benchmark was last updated.
    pub updated_at: u32,
}

/// A queued fee distribution entry to prevent atomicity issues and front-running.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeDistributionEntry {
    pub entry_id: u64,
    pub category: FeeCategory,
    pub recipient: Address,
    pub amount: i128,
    /// Ledger timestamp at which the entry becomes eligible for distribution.
    pub eligible_at: u32,
    /// Whether the entry has been distributed.
    pub distributed: bool,
}

/// Audit trail record for a fee operation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeAuditRecord {
    pub record_id: u64,
    pub category: FeeCategory,
    pub payer: Address,
    pub amount: i128,
    pub rate_bps: u32,
    pub tier_id: u32,
    pub timestamp: u32,
}

/// Emitted when a fee configuration is created or updated via governance.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfigUpdated {
    pub category: FeeCategory,
    pub rate_bps: u32,
    pub accrual_based: bool,
    pub enabled: bool,
    pub timestamp: u32,
}

/// Emitted when a fee tier is added or modified.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeTierUpdated {
    pub category: FeeCategory,
    pub tier_id: u32,
    pub min_amount: i128,
    pub rate_bps: u32,
    pub grandfather_until: u32,
    pub timestamp: u32,
}

/// Emitted when a fee is collected from a user.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeCollected {
    pub category: FeeCategory,
    pub payer: Address,
    pub amount: i128,
    pub rate_bps: u32,
    pub tier_id: u32,
    pub timestamp: u32,
}

/// Emitted when a performance fee is calculated against a benchmark.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerformanceFeeCalculated {
    pub payer: Address,
    pub gain: i128,
    pub benchmark_bps: u32,
    pub fee_amount: i128,
    pub timestamp: u32,
}

/// Emitted when a fee distribution entry is queued.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeDistributionQueued {
    pub entry_id: u64,
    pub category: FeeCategory,
    pub recipient: Address,
    pub amount: i128,
    pub eligible_at: u32,
    pub timestamp: u32,
}

/// Emitted when a queued fee distribution is executed.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeDistributed {
    pub entry_id: u64,
    pub category: FeeCategory,
    pub recipient: Address,
    pub amount: i128,
    pub timestamp: u32,
}

/// Emitted when a fee audit record is written.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeAuditRecorded {
    pub record_id: u64,
    pub category: FeeCategory,
    pub payer: Address,
    pub amount: i128,
    pub rate_bps: u32,
    pub tier_id: u32,
    pub timestamp: u32,
}

/// Emitted when a user transitions between fee tiers.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeTierTransitioned {
    pub user: Address,
    pub category: FeeCategory,
    pub from_tier: u32,
    pub to_tier: u32,
    pub grandfathered: bool,
    pub timestamp: u32,
}

/// Kind of operation executed inside a batch.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum BatchOperationKind {
    Deposit = 0,
    Withdraw = 1,
    Claim = 2,
}

/// A single operation to be executed as part of a batch.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchOperation {
    pub kind: BatchOperationKind,
    pub user: Address,
    pub amount: i128,
}

/// Emitted when a batch of operations is executed atomically.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchExecuted {
    pub batch_id: u64,
    pub executor: Address,
    pub operation_count: u32,
    pub total_amount: i128,
    pub timestamp: u32,
}

/// Emitted for each individual operation within a batch.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchOperationExecuted {
    pub batch_id: u64,
    pub index: u32,
    pub kind: BatchOperationKind,
    pub user: Address,
    pub amount: i128,
    pub timestamp: u32,
}

/// Referral tier configuration defining commission rates per level.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralTier {
    pub tier_id: u32,
    /// Minimum referred deposit volume required to reach this tier.
    pub min_volume: i128,
    /// Direct (level-1) commission rate in basis points.
    pub direct_rate_bps: u32,
    /// Multi-level (level-2+) commission rate in basis points.
    pub indirect_rate_bps: u32,
    /// Maximum commission payable per referral in this tier (anti-gaming cap).
    pub max_commission: i128,
}

/// Referral relationship record linking a referee to their referrer.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralRelationship {
    pub referee: Address,
    pub referrer: Address,
    /// Depth of the referrer in the referral tree (1 = direct).
    pub depth: u32,
    pub timestamp: u32,
}

/// Emitted when a referral relationship is registered.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralRegistered {
    pub referee: Address,
    pub referrer: Address,
    pub depth: u32,
    pub timestamp: u32,
}

/// Emitted when a deposit is attributed to a referrer.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralAttributed {
    pub referee: Address,
    pub referrer: Address,
    pub deposit_amount: i128,
    pub timestamp: u32,
}

/// Emitted when a referral commission is distributed to a referrer.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralCommissionPaid {
    pub referrer: Address,
    pub referee: Address,
    pub level: u32,
    pub amount: i128,
    pub tier_id: u32,
    pub timestamp: u32,
}

/// Emitted when a referral tier configuration is updated.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralTierUpdated {
    pub tier_id: u32,
    pub min_volume: i128,
    pub direct_rate_bps: u32,
    pub indirect_rate_bps: u32,
    pub max_commission: i128,
    pub timestamp: u32,
}

/// Emit a fee configuration update event.
pub fn emit_fee_config_updated(env: &Env, event: FeeConfigUpdated) {
    env.events().publish((Symbol::new(env, "fee_cfg"), event.category), event);
}

/// Emit a fee tier update event.
pub fn emit_fee_tier_updated(env: &Env, event: FeeTierUpdated) {
    env.events().publish((Symbol::new(env, "fee_tier"), event.category), event);
}

/// Emit a fee collected event.
pub fn emit_fee_collected(env: &Env, event: FeeCollected) {
    env.events().publish((Symbol::new(env, "fee_collect"), event.category), event);
}

/// Emit a performance fee calculation event.
pub fn emit_performance_fee_calculated(env: &Env, event: PerformanceFeeCalculated) {
    env.events().publish((Symbol::new(env, "perf_fee"), event.payer.clone()), event);
}

/// Emit a fee distribution queued event.
pub fn emit_fee_distribution_queued(env: &Env, event: FeeDistributionQueued) {
    env.events().publish((Symbol::new(env, "fee_queue"), event.entry_id), event);
}

/// Emit a fee distributed event.
pub fn emit_fee_distributed(env: &Env, event: FeeDistributed) {
    env.events().publish((Symbol::new(env, "fee_dist"), event.entry_id), event);
}

/// Emit a fee audit record event.
pub fn emit_fee_audit_recorded(env: &Env, event: FeeAuditRecorded) {
    env.events().publish((Symbol::new(env, "fee_audit"), event.record_id), event);
}

/// Emit a fee tier transition event.
pub fn emit_fee_tier_transitioned(env: &Env, event: FeeTierTransitioned) {
    env.events().publish((Symbol::new(env, "fee_trans"), event.user.clone()), event);
}

/// Emit a batch executed event.
pub fn emit_batch_executed(env: &Env, event: BatchExecuted) {
    env.events().publish((Symbol::new(env, "batch_exec"), event.batch_id), event);
}

/// Emit an individual batch operation event.
pub fn emit_batch_operation_executed(env: &Env, event: BatchOperationExecuted) {
    env.events().publish((Symbol::new(env, "batch_op"), event.batch_id), event);
}

/// Emit a referral registration event.
pub fn emit_referral_registered(env: &Env, event: ReferralRegistered) {
    env.events().publish((Symbol::new(env, "ref_reg"), event.referee.clone()), event);
}

/// Emit a referral attribution event for a deposit.
pub fn emit_referral_attributed(env: &Env, event: ReferralAttributed) {
    env.events().publish((Symbol::new(env, "ref_attr"), event.referee.clone()), event);
}

/// Emit a referral commission payment event.
pub fn emit_referral_commission_paid(env: &Env, event: ReferralCommissionPaid) {
    env.events().publish((Symbol::new(env, "ref_comm"), event.referrer.clone()), event);
}

/// Emit a referral tier update event.
pub fn emit_referral_tier_updated(env: &Env, event: ReferralTierUpdated) {
    env.events().publish((Symbol::new(env, "ref_tier"), event.tier_id), event);
}

/// Emit events for every operation in a batch, then the aggregate batch event.
pub fn emit_batch_events(env: &Env, batch_id: u64, executor: Address, operations: &Vec<BatchOperation>, timestamp: u32) {
    let mut total_amount: i128 = 0;
    let mut index: u32 = 0;
    for op in operations.iter() {
        total_amount += op.amount;
        emit_batch_operation_executed(
            env,
            BatchOperationExecuted {
                batch_id,
                index,
                kind: op.kind,
                user: op.user.clone(),
                amount: op.amount,
                timestamp,
            },
        );
        index += 1;
    }
    emit_batch_executed(
        env,
        BatchExecuted {
            batch_id,
            executor,
            operation_count: index,
            total_amount,
            timestamp,
        },
    );
}
