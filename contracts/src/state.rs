//! Circuit breaker for contract state anomalies.
//!
//! Detects unexpected balance changes and oracle failures, pauses operations
//! automatically, and supports admin override plus multi-sig emergency pause
//! and gradual restart with transaction rate limiting.

use soroban_sdk::{contracttype, Address, Env, Vec};

/// Threshold (in basis points) above which a balance delta is considered anomalous.
const BALANCE_ANOMALY_BPS: i128 = 5_000; // 50%
/// Number of consecutive oracle failures that trips the breaker.
const ORACLE_FAILURE_THRESHOLD: u32 = 3;
/// Minimum approvals required for an emergency pause.
const MULTISIG_THRESHOLD: u32 = 2;
/// Maximum transactions allowed per window during gradual restart.
const RESTART_RATE_LIMIT: u32 = 10;
/// Window (in ledgers) for the restart rate limit.
const RESTART_WINDOW: u32 = 100;

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum AnomalyKind {
    BalanceMismatch,
    OracleFailure,
    ManualEmergency,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitBreaker {
    pub state: BreakerState,
    pub reason: AnomalyKind,
    pub opened_at: u32,
    pub oracle_failures: u32,
    pub restart_window_start: u32,
    pub restart_tx_count: u32,
    pub approvals: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct BreakerConfig {
    pub admin: Address,
    pub balance_anomaly_bps: i128,
    pub oracle_failure_threshold: u32,
    pub multisig_threshold: u32,
    pub restart_rate_limit: u32,
    pub restart_window: u32,
}

const BREAKER_KEY: &str = "breaker";
const CONFIG_KEY: &str = "breaker_cfg";

fn default_breaker(env: &Env) -> CircuitBreaker {
    CircuitBreaker {
        state: BreakerState::Closed,
        reason: AnomalyKind::BalanceMismatch,
        opened_at: 0,
        oracle_failures: 0,
        restart_window_start: 0,
        restart_tx_count: 0,
        approvals: Vec::new(env),
    }
}

pub fn get_config(env: &Env) -> BreakerConfig {
    env.storage()
        .instance()
        .get(&CONFIG_KEY)
        .unwrap_or(BreakerConfig {
            admin: Address::from_str(env, ""),
            balance_anomaly_bps: BALANCE_ANOMALY_BPS,
            oracle_failure_threshold: ORACLE_FAILURE_THRESHOLD,
            multisig_threshold: MULTISIG_THRESHOLD,
            restart_rate_limit: RESTART_RATE_LIMIT,
            restart_window: RESTART_WINDOW,
        })
}

pub fn set_config(env: &Env, cfg: &BreakerConfig) {
    env.storage().instance().set(&CONFIG_KEY, cfg);
}

pub fn get_breaker(env: &Env) -> CircuitBreaker {
    env.storage()
        .instance()
        .get(&BREAKER_KEY)
        .unwrap_or_else(|| default_breaker(env))
}

fn save_breaker(env: &Env, b: &CircuitBreaker) {
    env.storage().instance().set(&BREAKER_KEY, b);
}

/// Returns true if operations are currently allowed.
pub fn is_operational(env: &Env) -> bool {
    let b = get_breaker(env);
    match b.state {
        BreakerState::Closed => true,
        BreakerState::Open => false,
        BreakerState::HalfOpen => {
            let now = env.ledger().sequence();
            let cfg = get_config(env);
            if now.saturating_sub(b.restart_window_start) >= cfg.restart_window {
                true
            } else {
                b.restart_tx_count < cfg.restart_rate_limit
            }
        }
    }
}

/// Records a transaction during half-open restart and enforces rate limiting.
pub fn record_restart_tx(env: &Env) {
    let mut b = get_breaker(env);
    if b.state != BreakerState::HalfOpen {
        return;
    }
    let now = env.ledger().sequence();
    let cfg = get_config(env);
    if now.saturating_sub(b.restart_window_start) >= cfg.restart_window {
        b.restart_window_start = now;
        b.restart_tx_count = 0;
    }
    b.restart_tx_count = b.restart_tx_count.saturating_add(1);
    save_breaker(env, &b);
}

/// Trips the breaker, pausing operations with a clear reason.
pub fn trip(env: &Env, reason: AnomalyKind) {
    let mut b = get_breaker(env);
    b.state = BreakerState::Open;
    b.reason = reason;
    b.opened_at = env.ledger().sequence();
    b.approvals = Vec::new(env);
    save_breaker(env, &b);
}

/// State invariant check: compares expected vs actual balance before/after an op.
pub fn check_balance_invariant(env: &Env, expected: i128, actual: i128) {
    if expected == 0 {
        if actual != 0 {
            trip(env, AnomalyKind::BalanceMismatch);
        }
        return;
    }
    let diff = (actual - expected).abs();
    let threshold = expected.abs() * get_config(env).balance_anomaly_bps / 10_000;
    if diff > threshold {
        trip(env, AnomalyKind::BalanceMismatch);
    }
}

/// Records an oracle failure; trips the breaker after the configured threshold.
pub fn record_oracle_failure(env: &Env) {
    let mut b = get_breaker(env);
    b.oracle_failures = b.oracle_failures.saturating_add(1);
    let threshold = get_config(env).oracle_failure_threshold;
    if b.oracle_failures >= threshold {
        b.state = BreakerState::Open;
        b.reason = AnomalyKind::OracleFailure;
        b.opened_at = env.ledger().sequence();
        b.approvals = Vec::new(env);
    }
    save_breaker(env, &b);
}

/// Resets oracle failure counter after a successful oracle read.
pub fn record_oracle_success(env: &Env) {
    let mut b = get_breaker(env);
    if b.oracle_failures != 0 {
        b.oracle_failures = 0;
        save_breaker(env, &b);
    }
}

/// Admin override: immediately resumes operations (false-positive recovery).
pub fn admin_override(env: &Env, caller: &Address) {
    let cfg = get_config(env);
    caller.require_auth();
    assert!(caller == &cfg.admin, "not admin");
    let mut b = get_breaker(env);
    b.state = BreakerState::Closed;
    b.oracle_failures = 0;
    b.restart_tx_count = 0;
    b.approvals = Vec::new(env);
    save_breaker(env, &b);
}

/// Multi-sig emergency pause: requires threshold approvals before tripping.
pub fn emergency_pause(env: &Env, approver: &Address) {
    approver.require_auth();
    let mut b = get_breaker(env);
    if !b.approvals.contains(approver) {
        b.approvals.push_back(approver.clone());
    }
    let threshold = get_config(env).multisig_threshold;
    if b.approvals.len() >= threshold {
        b.state = BreakerState::Open;
        b.reason = AnomalyKind::ManualEmergency;
        b.opened_at = env.ledger().sequence();
    }
    save_breaker(env, &b);
}

/// Begins gradual restart: moves Open -> HalfOpen with rate limiting.
pub fn begin_gradual_restart(env: &Env, caller: &Address) {
    let cfg = get_config(env);
    caller.require_auth();
    assert!(caller == &cfg.admin, "not admin");
    let mut b = get_breaker(env);
    b.state = BreakerState::HalfOpen;
    b.restart_window_start = env.ledger().sequence();
    b.restart_tx_count = 0;
    b.approvals = Vec::new(env);
    save_breaker(env, &b);
}
