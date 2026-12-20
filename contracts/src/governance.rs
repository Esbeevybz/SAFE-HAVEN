use soroban_sdk::{contracttype, Address, Env, Map, Symbol, Vec};

/// Fee categories supported by the advanced fee system.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeeCategory {
    Management,
    Performance,
    Withdrawal,
    Protocol,
}

/// Independent configuration for a single fee category.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    pub category: FeeCategory,
    /// Base fee in basis points (1 bps = 0.01%).
    pub base_bps: u32,
    /// Maximum fee in basis points, enforced on all calculations.
    pub max_bps: u32,
    /// Whether fees accrue over time (true) or are snapshotted per operation (false).
    pub accrual_based: bool,
    /// Whether the category is currently enabled.
    pub enabled: bool,
}

/// A fee tier keyed by user tier level or amount threshold.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeTier {
    /// Minimum tier level or amount required to qualify for this tier.
    pub threshold: i128,
    /// Fee rate in basis points applied at this tier.
    pub bps: u32,
}

/// Grandfather rule preserving a user's prior tier rate across transitions.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrandfatherRule {
    pub user: Address,
    pub category: FeeCategory,
    /// Locked fee rate in basis points.
    pub locked_bps: u32,
    /// Ledger timestamp until which the locked rate applies.
    pub expires_at: u64,
}

/// Benchmark reference used for performance fee calculation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerformanceBenchmark {
    /// Benchmark return in basis points (e.g. index return).
    pub benchmark_bps: i32,
    /// High-water mark in basis points.
    pub high_water_mark_bps: i32,
}

/// A queued fee distribution entry to avoid atomicity issues and front-running.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeDistributionEntry {
    pub id: u64,
    pub category: FeeCategory,
    pub recipient: Address,
    pub amount: i128,
    /// Ledger sequence at which the entry becomes eligible for processing.
    pub eligible_ledger: u32,
    pub processed: bool,
}

/// Audit trail record for every fee operation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeAuditRecord {
    pub id: u64,
    pub category: FeeCategory,
    pub user: Address,
    pub amount: i128,
    pub bps_applied: u32,
    pub ledger: u32,
    pub timestamp: u64,
}

/// Storage keys for the fee system.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeeDataKey {
    Config(FeeCategory),
    Tiers(FeeCategory),
    Grandfather(Address, FeeCategory),
    Benchmark,
    DistributionQueue,
    AuditTrail,
    NextId,
    Governance,
}

/// Emitted for every fee operation to provide transparency.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeEvent {
    pub category: FeeCategory,
    pub user: Address,
    pub amount: i128,
    pub bps_applied: u32,
    pub ledger: u32,
}

const BPS_DENOMINATOR: i128 = 10_000;

/// Set the governance address authorized to update fee configurations.
pub fn set_governance(env: &Env, governance: Address) {
    env.storage().instance().set(&FeeDataKey::Governance, &governance);
}

fn require_governance(env: &Env) {
    let governance: Address = env
        .storage()
        .instance()
        .get(&FeeDataKey::Governance)
        .expect("governance not set");
    governance.require_auth();
}

/// Configure an independent fee category. Governance-gated.
pub fn set_fee_config(env: &Env, config: FeeConfig) {
    require_governance(env);
    assert!(config.base_bps <= config.max_bps, "base exceeds max");
    assert!(config.max_bps <= BPS_DENOMINATOR as u32, "max exceeds 100%");
    env.storage()
        .instance()
        .set(&FeeDataKey::Config(config.category), &config);
    env.events().publish(
        (Symbol::new(env, "fee_config_updated"), config.category),
        config.base_bps,
    );
}

/// Retrieve the configuration for a fee category.
pub fn get_fee_config(env: &Env, category: FeeCategory) -> FeeConfig {
    env.storage()
        .instance()
        .get(&FeeDataKey::Config(category))
        .expect("fee config not set")
}

/// Configure tiers for a fee category. Governance-gated.
pub fn set_fee_tiers(env: &Env, category: FeeCategory, tiers: Vec<FeeTier>) {
    require_governance(env);
    env.storage()
        .instance()
        .set(&FeeDataKey::Tiers(category), &tiers);
    env.events()
        .publish((Symbol::new(env, "fee_tiers_updated"), category), tiers.len());
}

/// Resolve the applicable fee rate in bps for a user given their tier/amount.
pub fn resolve_fee_bps(env: &Env, category: FeeCategory, user: &Address, amount: i128) -> u32 {
    let config = get_fee_config(env, category);
    if !config.enabled {
        return 0;
    }

    // Grandfather rule takes precedence while active.
    if let Some(rule) = env
        .storage()
        .instance()
        .get::<_, GrandfatherRule>(&FeeDataKey::Grandfather(user.clone(), category))
    {
        if env.ledger().timestamp() <= rule.expires_at {
            return rule.locked_bps.min(config.max_bps);
        }
    }

    let mut bps = config.base_bps;
    if let Some(tiers) = env
        .storage()
        .instance()
        .get::<_, Vec<FeeTier>>(&FeeDataKey::Tiers(category))
    {
        for tier in tiers.iter() {
            if amount >= tier.threshold {
                bps = tier.bps;
            }
        }
    }
    bps.min(config.max_bps)
}

/// Apply a grandfather rule locking a user's current rate across tier transitions.
pub fn set_grandfather_rule(env: &Env, rule: GrandfatherRule) {
    require_governance(env);
    env.storage().instance().set(
        &FeeDataKey::Grandfather(rule.user.clone(), rule.category),
        &rule,
    );
    env.events().publish(
        (Symbol::new(env, "fee_grandfather_set"), rule.category),
        rule.locked_bps,
    );
}

/// Set the performance benchmark used for performance fee calculation.
pub fn set_benchmark(env: &Env, benchmark: PerformanceBenchmark) {
    require_governance(env);
    env.storage()
        .instance()
        .set(&FeeDataKey::Benchmark, &benchmark);
}

/// Calculate a performance fee using benchmark and high-water mark methodology.
/// Only the excess return above the benchmark and high-water mark is charged.
pub fn calculate_performance_fee(
    env: &Env,
    user: &Address,
    gain_bps: i32,
    principal: i128,
) -> i128 {
    let config = get_fee_config(env, FeeCategory::Performance);
    if !config.enabled || principal <= 0 {
        return 0;
    }
    let benchmark: PerformanceBenchmark = env
        .storage()
        .instance()
        .get(&FeeDataKey::Benchmark)
        .unwrap_or(PerformanceBenchmark {
            benchmark_bps: 0,
            high_water_mark_bps: 0,
        });

    let hurdle = benchmark.benchmark_bps.max(benchmark.high_water_mark_bps);
    let excess_bps = gain_bps - hurdle;
    if excess_bps <= 0 {
        return 0;
    }

    let bps = resolve_fee_bps(env, FeeCategory::Performance, user, principal);
    let excess_amount = principal * (excess_bps as i128) / BPS_DENOMINATOR;
    let fee = excess_amount * (bps as i128) / BPS_DENOMINATOR;
    fee.min(principal * (config.max_bps as i128) / BPS_DENOMINATOR)
}

/// Calculate a fee for a given category and amount, applying tier and max caps.
pub fn calculate_fee(
    env: &Env,
    category: FeeCategory,
    user: &Address,
    amount: i128,
) -> (i128, u32) {
    if amount <= 0 {
        return (0, 0);
    }
    let bps = resolve_fee_bps(env, category, user, amount);
    let fee = amount * (bps as i128) / BPS_DENOMINATOR;
    (fee, bps)
}

/// Enqueue a fee distribution to prevent atomicity issues and front-running.
/// Entries become eligible after a delay so they cannot be front-run atomically.
pub fn enqueue_fee_distribution(
    env: &Env,
    category: FeeCategory,
    recipient: Address,
    amount: i128,
) -> u64 {
    assert!(amount > 0, "amount must be positive");
    let id = next_id(env);
    let entry = FeeDistributionEntry {
        id,
        category,
        recipient,
        amount,
        eligible_ledger: env.ledger().sequence() + 1,
        processed: false,
    };
    let mut queue: Vec<FeeDistributionEntry> = env
        .storage()
        .instance()
        .get(&FeeDataKey::DistributionQueue)
        .unwrap_or_else(|| Vec::new(env));
    queue.push_back(entry);
    env.storage()
        .instance()
        .set(&FeeDataKey::DistributionQueue, &queue);
    env.events()
        .publish((Symbol::new(env, "fee_distribution_queued"), category), id);
    id
}

/// Process eligible queued distributions in FIFO order for fairness.
pub fn process_fee_distributions(env: &Env) -> u32 {
    let mut queue: Vec<FeeDistributionEntry> = env
        .storage()
        .instance()
        .get(&FeeDataKey::DistributionQueue)
        .unwrap_or_else(|| Vec::new(env));
    let current_ledger = env.ledger().sequence();
    let mut processed = 0u32;
    let mut remaining: Vec<FeeDistributionEntry> = Vec::new(env);

    for mut entry in queue.iter() {
        if !entry.processed && entry.eligible_ledger <= current_ledger {
            entry.processed = true;
            processed += 1;
            env.events().publish(
                (Symbol::new(env, "fee_distributed"), entry.category),
                entry.amount,
            );
        } else {
            remaining.push_back(entry);
        }
    }
    env.storage()
        .instance()
        .set(&FeeDataKey::DistributionQueue, &remaining);
    processed
}

/// Record a fee operation in the audit trail for transparency.
pub fn record_fee_audit(
    env: &Env,
    category: FeeCategory,
    user: Address,
    amount: i128,
    bps_applied: u32,
) -> u64 {
    let id = next_id(env);
    let record = FeeAuditRecord {
        id,
        category,
        user: user.clone(),
        amount,
        bps_applied,
        ledger: env.ledger().sequence(),
        timestamp: env.ledger().timestamp(),
    };
    let mut trail: Vec<FeeAuditRecord> = env
        .storage()
        .instance()
        .get(&FeeDataKey::AuditTrail)
        .unwrap_or_else(|| Vec::new(env));
    trail.push_back(record);
    env.storage()
        .instance()
        .set(&FeeDataKey::AuditTrail, &trail);
    env.events().publish(
        (Symbol::new(env, "fee_audit"), category),
        FeeEvent {
            category,
            user,
            amount,
            bps_applied,
            ledger: env.ledger().sequence(),
        },
    );
    id
}

/// Retrieve the full fee audit trail.
pub fn get_fee_audit_trail(env: &Env) -> Vec<FeeAuditRecord> {
    env.storage()
        .instance()
        .get(&FeeDataKey::AuditTrail)
        .unwrap_or_else(|| Vec::new(env))
}

fn next_id(env: &Env) -> u64 {
    let id: u64 = env
        .storage()
        .instance()
        .get(&FeeDataKey::NextId)
        .unwrap_or(0);
    env.storage().instance().set(&FeeDataKey::NextId, &(id + 1));
    id + 1
}
