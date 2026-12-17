//! Advanced fee collection and distribution system.
//!
//! Supports independent configurations for management, performance,
//! withdrawal, and protocol fees, tiered fee schedules with grandfather
//! rules, performance fee benchmarking, and a queued distribution mechanism
//! that prevents front-running and atomicity issues.

use soroban_sdk::{contracttype, symbol_short, Address, Env, Map, Symbol, Vec};

/// Independent fee categories.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FeeCategory {
    Management = 0,
    Performance = 1,
    Withdrawal = 2,
    Protocol = 3,
}

/// How a fee is calculated.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FeeMethod {
    /// Accrued continuously over time (e.g. management fees).
    Accrual = 0,
    /// Computed against a snapshot (e.g. performance fees).
    Snapshot = 1,
}

/// Basis points denominator (100% = 10_000 bps).
pub const BPS_DENOMINATOR: u32 = 10_000;
/// Maximum allowed fee in basis points (100%).
pub const MAX_FEE_BPS: u32 = 10_000;

/// A single fee tier.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeTier {
    /// Minimum amount (or user tier level) required to qualify.
    pub threshold: i128,
    /// Fee rate in basis points for this tier.
    pub fee_bps: u32,
}

/// Configuration for a single fee category.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    pub category: FeeCategory,
    pub method: FeeMethod,
    /// Default fee rate in basis points when no tier applies.
    pub base_fee_bps: u32,
    /// Optional tiered schedule, ordered by ascending threshold.
    pub tiers: Vec<FeeTier>,
    /// Whether the fee is currently enabled.
    pub enabled: bool,
    /// Recipient of collected fees.
    pub recipient: Address,
}

/// Grandfather record preserving a user's prior fee rate across tier changes.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrandfatherRule {
    pub user: Address,
    pub category: FeeCategory,
    pub locked_fee_bps: u32,
    pub expires_at: u64,
}

/// A queued fee distribution entry.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DistributionEntry {
    pub id: u64,
    pub category: FeeCategory,
    pub recipient: Address,
    pub amount: i128,
    pub created_at: u64,
    pub processed: bool,
}

/// Audit trail record for transparency.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeAuditRecord {
    pub id: u64,
    pub category: FeeCategory,
    pub payer: Address,
    pub amount: i128,
    pub fee_bps: u32,
    pub timestamp: u64,
}

/// Performance fee benchmark snapshot.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerformanceSnapshot {
    pub user: Address,
    pub high_water_mark: i128,
    pub last_value: i128,
    pub last_updated: u64,
}

// Storage keys.
const CONFIG_KEY: Symbol = symbol_short!("FEECFG");
const GRANDFATHER_KEY: Symbol = symbol_short!("FEEGRAND");
const QUEUE_KEY: Symbol = symbol_short!("FEEQUEUE");
const AUDIT_KEY: Symbol = symbol_short!("FEEAUDIT");
const PERF_KEY: Symbol = symbol_short!("FEEPERF");
const NEXT_ID_KEY: Symbol = symbol_short!("FEENEXTID");

fn configs(env: &Env) -> Map<u32, FeeConfig> {
    env.storage().instance().get(&CONFIG_KEY).unwrap_or_else(|| Map::new(env))
}

fn save_configs(env: &Env, map: &Map<u32, FeeConfig>) {
    env.storage().instance().set(&CONFIG_KEY, map);
}

fn grandfathers(env: &Env) -> Map<Address, Vec<GrandfatherRule>> {
    env.storage().instance().get(&GRANDFATHER_KEY).unwrap_or_else(|| Map::new(env))
}

fn save_grandfathers(env: &Env, map: &Map<Address, Vec<GrandfatherRule>>) {
    env.storage().instance().set(&GRANDFATHER_KEY, map);
}

fn queue(env: &Env) -> Vec<DistributionEntry> {
    env.storage().instance().get(&QUEUE_KEY).unwrap_or_else(|| Vec::new(env))
}

fn save_queue(env: &Env, q: &Vec<DistributionEntry>) {
    env.storage().instance().set(&QUEUE_KEY, q);
}

fn audit_log(env: &Env) -> Vec<FeeAuditRecord> {
    env.storage().instance().get(&AUDIT_KEY).unwrap_or_else(|| Vec::new(env))
}

fn save_audit_log(env: &Env, log: &Vec<FeeAuditRecord>) {
    env.storage().instance().set(&AUDIT_KEY, log);
}

fn perf_snapshots(env: &Env) -> Map<Address, PerformanceSnapshot> {
    env.storage().instance().get(&PERF_KEY).unwrap_or_else(|| Map::new(env))
}

fn save_perf_snapshots(env: &Env, map: &Map<Address, PerformanceSnapshot>) {
    env.storage().instance().set(&PERF_KEY, map);
}

fn next_id(env: &Env) -> u64 {
    let id: u64 = env.storage().instance().get(&NEXT_ID_KEY).unwrap_or(0);
    env.storage().instance().set(&NEXT_ID_KEY, &(id + 1));
    id
}

/// Configure (or update) a fee category. Intended to be gated by governance.
pub fn set_fee_config(env: &Env, config: FeeConfig) {
    assert!(config.base_fee_bps <= MAX_FEE_BPS, "fee exceeds max");
    for tier in config.tiers.iter() {
        assert!(tier.fee_bps <= MAX_FEE_BPS, "tier fee exceeds max");
    }
    let mut map = configs(env);
    map.set(config.category as u32, config.clone());
    save_configs(env, &map);
    env.events().publish((symbol_short!("fee_cfg"), config.category as u32), config);
}

/// Retrieve a fee category configuration.
pub fn get_fee_config(env: &Env, category: FeeCategory) -> Option<FeeConfig> {
    configs(env).get(category as u32)
}

/// Resolve the applicable fee rate for a user and amount, honoring tiers and
/// any active grandfather rule.
pub fn resolve_fee_bps(
    env: &Env,
    category: FeeCategory,
    user: &Address,
    amount: i128,
) -> u32 {
    let now = env.ledger().timestamp();
    if let Some(rules) = grandfathers(env).get(user.clone()) {
        for rule in rules.iter() {
            if rule.category == category && rule.expires_at > now {
                return rule.locked_fee_bps;
            }
        }
    }
    let cfg = match get_fee_config(env, category) {
        Some(c) => c,
        None => return 0,
    };
    if !cfg.enabled {
        return 0;
    }
    let mut rate = cfg.base_fee_bps;
    for tier in cfg.tiers.iter() {
        if amount >= tier.threshold {
            rate = tier.fee_bps;
        }
    }
    rate
}

/// Lock a user's current fee rate across upcoming tier changes.
pub fn set_grandfather_rule(
    env: &Env,
    user: Address,
    category: FeeCategory,
    locked_fee_bps: u32,
    expires_at: u64,
) {
    assert!(locked_fee_bps <= MAX_FEE_BPS, "fee exceeds max");
    let mut map = grandfathers(env);
    let mut rules = map.get(user.clone()).unwrap_or_else(|| Vec::new(env));
    rules.push_back(GrandfatherRule {
        user: user.clone(),
        category,
        locked_fee_bps,
        expires_at,
    });
    map.set(user.clone(), rules);
    save_grandfathers(env, &map);
    env.events().publish((symbol_short!("fee_grand"), user), (category as u32, locked_fee_bps, expires_at));
}

/// Compute a fee amount from a base amount and rate in basis points.
pub fn compute_fee(amount: i128, fee_bps: u32) -> i128 {
    if amount <= 0 || fee_bps == 0 {
        return 0;
    }
    (amount * fee_bps as i128) / BPS_DENOMINATOR as i128
}

/// Collect a fee, recording an audit entry and enqueuing distribution.
/// Returns the fee amount collected.
pub fn collect_fee(
    env: &Env,
    category: FeeCategory,
    payer: Address,
    amount: i128,
) -> i128 {
    let fee_bps = resolve_fee_bps(env, category, &payer, amount);
    let fee = compute_fee(amount, fee_bps);
    if fee <= 0 {
        return 0;
    }
    let now = env.ledger().timestamp();

    // Audit trail.
    let audit_id = next_id(env);
    let mut log = audit_log(env);
    log.push_back(FeeAuditRecord {
        id: audit_id,
        category,
        payer: payer.clone(),
        amount: fee,
        fee_bps,
        timestamp: now,
    });
    save_audit_log(env, &log);

    // Enqueue distribution to avoid atomicity issues.
    if let Some(cfg) = get_fee_config(env, category) {
        let mut q = queue(env);
        q.push_back(DistributionEntry {
            id: audit_id,
            category,
            recipient: cfg.recipient,
            amount: fee,
            created_at: now,
            processed: false,
        });
        save_queue(env, &q);
    }

    env.events().publish((symbol_short!("fee_coll"), category as u32), (payer, fee, fee_bps));
    fee
}

/// Process queued distributions in FIFO order, preventing front-running by
/// requiring entries to be at least `min_delay` old before release.
pub fn process_distribution_queue(env: &Env, min_delay: u64) -> u32 {
    let now = env.ledger().timestamp();
    let mut q = queue(env);
    let mut processed = 0u32;
    let mut updated = Vec::new(env);
    for mut entry in q.iter() {
        if !entry.processed && now >= entry.created_at + min_delay {
            entry.processed = true;
            processed += 1;
            env.events().publish(
                (symbol_short!("fee_dist"), entry.category as u32),
                (entry.recipient.clone(), entry.amount),
            );
        }
        updated.push_back(entry);
    }
    save_queue(env, &updated);
    processed
}

/// Compute a performance fee using a high-water-mark benchmark.
/// Only gains above the previous high-water mark are charged.
pub fn compute_performance_fee(
    env: &Env,
    user: Address,
    current_value: i128,
) -> i128 {
    let mut snaps = perf_snapshots(env);
    let now = env.ledger().timestamp();
    let snapshot = snaps.get(user.clone()).unwrap_or(PerformanceSnapshot {
        user: user.clone(),
        high_water_mark: current_value,
        last_value: current_value,
        last_updated: now,
    });

    let gain = current_value - snapshot.high_water_mark;
    let fee = if gain > 0 {
        let fee_bps = resolve_fee_bps(env, FeeCategory::Performance, &user, gain);
        compute_fee(gain, fee_bps)
    } else {
        0
    };

    let new_hwm = if current_value > snapshot.high_water_mark {
        current_value
    } else {
        snapshot.high_water_mark
    };
    snaps.set(
        user.clone(),
        PerformanceSnapshot {
            user: user.clone(),
            high_water_mark: new_hwm,
            last_value: current_value,
            last_updated: now,
        },
    );
    save_perf_snapshots(env, &snaps);

    env.events().publish((symbol_short!("fee_perf"), user), (current_value, fee));
    fee
}

/// Return the full audit trail for transparency.
pub fn get_audit_trail(env: &Env) -> Vec<FeeAuditRecord> {
    audit_log(env)
}

/// Return the current distribution queue.
pub fn get_distribution_queue(env: &Env) -> Vec<DistributionEntry> {
    queue(env)
}
