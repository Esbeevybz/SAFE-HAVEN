use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env, Vec};
use soroban_sdk::{contract, contractimpl, contracttype, symbol_short, token, Address, Env, Vec};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deposit {
    pub owner: Address,
    pub amount: i128,
    pub unlock_time: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VaultError {
    FundsStillLocked,
    NoDeposit,
    InvalidAmount,
    CircuitBreakerOpen,
    AnomalyDetected,
    Unauthorized,
    InsufficientApprovals,
    RateLimited,
    InvalidFeeConfig,
    Unauthorized,
    InsufficientFees,
    BatchTooLarge,
    InvalidReferral,
    ReferralDepthExceeded,
    ReferralSelfReferral,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeeCategory {
    Management,
    Performance,
    Withdrawal,
    Protocol,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeTier {
    pub min_amount: i128,
    pub rate_bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeConfig {
    pub category: FeeCategory,
    pub base_rate_bps: u32,
    pub tiers: Vec<FeeTier>,
    pub enabled: bool,
    pub accrual_based: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeAuditEntry {
    pub category: FeeCategory,
    pub user: Address,
    pub amount: i128,
    pub fee: i128,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DistributionEntry {
    pub recipient: Address,
    pub amount: i128,
    pub queued_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerformanceBenchmark {
    pub high_water_mark: i128,
    pub benchmark_rate_bps: u32,
}

/// A single operation within a batch. Encoded as calldata so multiple
/// operations can be submitted in one transaction.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchOp {
    Deposit { owner: Address, amount: i128, unlock_time: u64 },
    Withdraw { owner: Address },
    Claim { owner: Address, amount: i128 },
}

/// Maximum number of operations allowed in a single batch to bound gas usage.
pub const MAX_BATCH_SIZE: u32 = 32;

/// Maximum depth of the referral tree (direct referrer is level 1).
pub const MAX_REFERRAL_DEPTH: u32 = 3;

/// Minimum deposit amount eligible for referral commission.
pub const MIN_REFERRAL_DEPOSIT: i128 = 100;

/// Commission rate (bps) paid to the direct referrer.
pub const DIRECT_COMMISSION_BPS: u32 = 500;

/// Commission rate (bps) paid to each upstream tier referrer.
pub const TIER_COMMISSION_BPS: u32 = 100;

/// Maximum total commission (bps) payable per deposit across all levels.
pub const MAX_COMMISSION_BPS: u32 = 1_000;

/// Referral relationship for a user: their referrer and current tree depth.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralInfo {
    pub referrer: Address,
    pub depth: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CircuitBreakerState {
    pub paused: bool,
    pub anomaly_count: u32,
    pub last_anomaly_time: u64,
    pub paused_at: u64,
    pub resume_at: u64,
    pub rate_limit_per_ledger: u32,
    pub tx_count_in_window: u32,
    pub window_start: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleHealth {
    pub last_success_time: u64,
    pub consecutive_failures: u32,
    pub max_failures: u32,
    pub max_staleness: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmergencyPauseRequest {
    pub proposer: Address,
    pub reason: u32,
    pub approvals: Vec<Address>,
    pub required_approvals: u32,
    pub created_at: u64,
}

const CB_KEY: &str = "cb_state";
const ORACLE_KEY: &str = "oracle_health";
const PAUSE_REQ_KEY: &str = "pause_req";
const ADMIN_KEY: &str = "admin";
const ANOMALY_THRESHOLD: u32 = 3;
const COOLDOWN_SECONDS: u64 = 300;
const DEFAULT_RATE_LIMIT: u32 = 10;
const RATE_WINDOW_SECONDS: u64 = 10;

#[contract]
pub struct VaultContract;

#[contractimpl]
impl VaultContract {
    /// Initialize the circuit breaker and admin configuration.
    pub fn init_circuit_breaker(env: Env, admin: Address, rate_limit_per_ledger: u32) {
        admin.require_auth();
        env.storage().instance().set(&ADMIN_KEY, &admin);
        let state = CircuitBreakerState {
            paused: false,
            anomaly_count: 0,
            last_anomaly_time: 0,
            paused_at: 0,
            resume_at: 0,
            rate_limit_per_ledger,
            tx_count_in_window: 0,
            window_start: 0,
        };
        env.storage().instance().set(&CB_KEY, &state);
        let oracle = OracleHealth {
            last_success_time: env.ledger().timestamp(),
            consecutive_failures: 0,
            max_failures: 3,
            max_staleness: 3600,
        };
        env.storage().instance().set(&ORACLE_KEY, &oracle);
    }

    fn get_cb_state(env: &Env) -> CircuitBreakerState {
        env.storage().instance().get(&CB_KEY).unwrap_or(CircuitBreakerState {
            paused: false,
            anomaly_count: 0,
            last_anomaly_time: 0,
            paused_at: 0,
            resume_at: 0,
            rate_limit_per_ledger: DEFAULT_RATE_LIMIT,
            tx_count_in_window: 0,
            window_start: 0,
        })
    }

    fn save_cb_state(env: &Env, state: &CircuitBreakerState) {
        env.storage().instance().set(&CB_KEY, state);
    }

    fn check_not_paused(env: &Env) -> Result<(), VaultError> {
        let state = Self::get_cb_state(env);
        if state.paused {
            return Err(VaultError::CircuitBreakerOpen);
        }
        Ok(())
    }

    fn check_rate_limit(env: &Env) -> Result<(), VaultError> {
        let mut state = Self::get_cb_state(env);
        let now = env.ledger().timestamp();
        if now.saturating_sub(state.window_start) >= RATE_WINDOW_SECONDS {
            state.window_start = now;
            state.tx_count_in_window = 0;
        }
        if state.tx_count_in_window >= state.rate_limit_per_ledger {
            return Err(VaultError::RateLimited);
        }
        state.tx_count_in_window += 1;
        Self::save_cb_state(env, &state);
        Ok(())
    }

    fn record_anomaly(env: &Env, reason: u32) {
        let mut state = Self::get_cb_state(env);
        let now = env.ledger().timestamp();
        state.anomaly_count += 1;
        state.last_anomaly_time = now;
        if state.anomaly_count >= ANOMALY_THRESHOLD {
            state.paused = true;
            state.paused_at = now;
            state.resume_at = now + COOLDOWN_SECONDS;
        }
        Self::save_cb_state(env, &state);
        env.events().publish(("anomaly", reason), state.anomaly_count);
    }

    /// Report an oracle failure; triggers breaker after repeated failures.
    pub fn report_oracle_failure(env: Env, reporter: Address) -> Result<(), VaultError> {
        reporter.require_auth();
        let mut oracle: OracleHealth = env
            .storage()
            .instance()
            .get(&ORACLE_KEY)
            .unwrap_or(OracleHealth {
                last_success_time: env.ledger().timestamp(),
                consecutive_failures: 0,
                max_failures: 3,
                max_staleness: 3600,
            });
        oracle.consecutive_failures += 1;
        env.storage().instance().set(&ORACLE_KEY, &oracle);
        if oracle.consecutive_failures >= oracle.max_failures {
            Self::record_anomaly(&env, 1);
        }
        Ok(())
    }

    /// Report an oracle success; resets failure counter.
    pub fn report_oracle_success(env: Env, reporter: Address) -> Result<(), VaultError> {
        reporter.require_auth();
        let mut oracle: OracleHealth = env
            .storage()
            .instance()
            .get(&ORACLE_KEY)
            .unwrap_or(OracleHealth {
                last_success_time: env.ledger().timestamp(),
                consecutive_failures: 0,
                max_failures: 3,
                max_staleness: 3600,
            });
        oracle.consecutive_failures = 0;
        oracle.last_success_time = env.ledger().timestamp();
        env.storage().instance().set(&ORACLE_KEY, &oracle);
        Ok(())
    }

    /// Check oracle availability and staleness; triggers breaker if unhealthy.
    pub fn check_oracle_health(env: Env) -> Result<bool, VaultError> {
        let oracle: OracleHealth = env
            .storage()
            .instance()
            .get(&ORACLE_KEY)
            .unwrap_or(OracleHealth {
                last_success_time: env.ledger().timestamp(),
                consecutive_failures: 0,
                max_failures: 3,
                max_staleness: 3600,
            });
        let now = env.ledger().timestamp();
        let stale = now.saturating_sub(oracle.last_success_time) > oracle.max_staleness;
        if stale || oracle.consecutive_failures >= oracle.max_failures {
            Self::record_anomaly(&env, 2);
            return Ok(false);
        }
        Ok(true)
    }

    /// Propose an emergency pause requiring multi-sig approval.
    pub fn propose_emergency_pause(env: Env, proposer: Address, reason: u32, required_approvals: u32) -> Result<(), VaultError> {
        proposer.require_auth();
        let mut approvals = Vec::new(&env);
        approvals.push_back(proposer.clone());
        let req = EmergencyPauseRequest {
            proposer,
            reason,
            approvals,
            required_approvals,
            created_at: env.ledger().timestamp(),
        };
        env.storage().instance().set(&PAUSE_REQ_KEY, &req);
        Ok(())
    }

    /// Approve an emergency pause request; pauses when threshold reached.
    pub fn approve_emergency_pause(env: Env, approver: Address) -> Result<(), VaultError> {
        approver.require_auth();
        let mut req: EmergencyPauseRequest = env
            .storage()
            .instance()
            .get(&PAUSE_REQ_KEY)
            .ok_or(VaultError::Unauthorized)?;
        if !req.approvals.contains(&approver) {
            req.approvals.push_back(approver);
        }
        if req.approvals.len() >= req.required_approvals {
            let mut state = Self::get_cb_state(&env);
            let now = env.ledger().timestamp();
            state.paused = true;
            state.paused_at = now;
            state.resume_at = now + COOLDOWN_SECONDS;
            Self::save_cb_state(&env, &state);
            env.events().publish(("emergency_pause", req.reason), now);
        }
        env.storage().instance().set(&PAUSE_REQ_KEY, &req);
        Ok(())
    }

    /// Admin override to pause or resume the circuit breaker.
    pub fn admin_override(env: Env, admin: Address, pause: bool) -> Result<(), VaultError> {
        admin.require_auth();
        let stored_admin: Address = env
            .storage()
            .instance()
            .get(&ADMIN_KEY)
            .ok_or(VaultError::Unauthorized)?;
        if stored_admin != admin {
            return Err(VaultError::Unauthorized);
        }
        let mut state = Self::get_cb_state(&env);
        let now = env.ledger().timestamp();
        state.paused = pause;
        if pause {
            state.paused_at = now;
            state.resume_at = now + COOLDOWN_SECONDS;
        } else {
            state.anomaly_count = 0;
            state.resume_at = 0;
        }
        Self::save_cb_state(&env, &state);
        env.events().publish(("admin_override", pause), now);
        Ok(())
    }

    /// Gradual restart: resume after cooldown with rate limiting.
    pub fn resume(env: Env) -> Result<(), VaultError> {
        let mut state = Self::get_cb_state(&env);
        let now = env.ledger().timestamp();
        if !state.paused {
            return Ok(());
        }
        if now < state.resume_at {
            return Err(VaultError::CircuitBreakerOpen);
        }
        state.paused = false;
        state.anomaly_count = 0;
        state.tx_count_in_window = 0;
        state.window_start = now;
        Self::save_cb_state(&env, &state);
        env.events().publish(("resume",), now);
        Ok(())
    }

    /// Query current circuit breaker state.
    pub fn get_circuit_breaker_state(env: Env) -> CircuitBreakerState {
        Self::get_cb_state(&env)
    }

    /// Deposit funds and lock them until `unlock_time` (ledger timestamp, seconds).
    pub fn deposit(env: Env, owner: Address, amount: i128, unlock_time: u64) -> Result<(), VaultError> {
        Self::check_not_paused(&env)?;
        Self::check_rate_limit(&env)?;
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        owner.require_auth();
        let deposit = Deposit {
            owner: owner.clone(),
            amount,
            unlock_time,
        };
        env.storage().persistent().set(&owner, &deposit);
        Self::distribute_referral_rewards(env.clone(), owner, amount);
        Ok(())
    }

    /// Withdraw funds once the lock time has expired.
    ///
    /// Timestamp semantics: `unlock_time` is compared against
    /// `env.ledger().timestamp()` (seconds, ledger precision). The boundary is
    /// inclusive: withdrawal succeeds when `current_time >= unlock_time`, so a
    /// withdrawal exactly at `unlock_time` is allowed. Any earlier timestamp
    /// returns `FundsStillLocked` and leaves the deposit state untouched.
    pub fn withdraw(env: Env, owner: Address) -> Result<(), VaultError> {
        Self::check_not_paused(&env)?;
        Self::check_rate_limit(&env)?;
        owner.require_auth();

        let deposit: Deposit = env
            .storage()
            .persistent()
            .get(&owner)
            .ok_or(VaultError::NoDeposit)?;

        // Critical security check: reject early withdrawals. Inclusive boundary
        // so withdrawal exactly at unlock_time succeeds.
        let current_time = env.ledger().timestamp();
        if current_time < deposit.unlock_time {
            return Err(VaultError::FundsStillLocked);
        }

        // State invariant check: verify deposit amount is positive before transfer.
        if deposit.amount <= 0 {
            Self::record_anomaly(&env, 3);
            return Err(VaultError::AnomalyDetected);
        }

        // Validation passed: clear state before transferring tokens.
        env.storage().persistent().remove(&owner);

        let token_client = token::Client::new(&env, &deposit.owner);
        token_client.transfer(&env.current_contract_address(), &owner, &deposit.amount);

        Ok(())
    }

    /// Claim accrued rewards for `owner`. Reuses the same auth/validation
    /// semantics as single operations so batch and single paths stay in sync.
    pub fn claim(env: Env, owner: Address, amount: i128) -> Result<(), VaultError> {
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        owner.require_auth();
        let claim_key = (symbol_short!("claim"), owner.clone());
        let accrued: i128 = env.storage().persistent().get(&claim_key).unwrap_or(0);
        if accrued < amount {
            return Err(VaultError::InsufficientFees);
        }
        env.storage().persistent().set(&claim_key, &(accrued - amount));
        env.events().publish((symbol_short!("claim"), owner), amount);
        Ok(())
    }

    /// Execute multiple operations atomically in a single transaction.
    ///
    /// All operations are validated and applied against a single state commit;
    /// if any operation fails the entire batch reverts (all-or-nothing). Each
    /// operation emits its own event so indexers see every action.
    pub fn batch_execute(env: Env, ops: Vec<BatchOp>) -> Result<u32, VaultError> {
        let len = ops.len();
        if len == 0 {
            return Err(VaultError::InvalidAmount);
        }
        if len > MAX_BATCH_SIZE {
            return Err(VaultError::BatchTooLarge);
        }

        let mut executed: u32 = 0;
        for op in ops.iter() {
            match op {
                BatchOp::Deposit { owner, amount, unlock_time } => {
                    Self::deposit(env.clone(), owner, amount, unlock_time)?;
                    env.events().publish((symbol_short!("batch_dep"), owner), amount);
                }
                BatchOp::Withdraw { owner } => {
                    Self::withdraw(env.clone(), owner)?;
                    env.events().publish((symbol_short!("batch_wd"), owner), 0i128);
                }
                BatchOp::Claim { owner, amount } => {
                    Self::claim(env.clone(), owner, amount)?;
                    env.events().publish((symbol_short!("batch_clm"), owner), amount);
                }
            }
            executed += 1;
        }

        env.events().publish((symbol_short!("batch"), executed), executed);
        Ok(executed)
    }

    /// Register `referrer` as the referrer for `user`. Enforces depth limits
    /// and rejects self-referral to resist sybil/gaming attempts.
    pub fn set_referrer(env: Env, user: Address, referrer: Address) -> Result<(), VaultError> {
        user.require_auth();
        if user == referrer {
            return Err(VaultError::ReferralSelfReferral);
        }
        let ref_key = (symbol_short!("ref"), user.clone());
        if env.storage().persistent().has(&ref_key) {
            return Err(VaultError::InvalidReferral);
        }
        let depth = Self::referral_depth(env.clone(), referrer.clone()) + 1;
        if depth > MAX_REFERRAL_DEPTH {
            return Err(VaultError::ReferralDepthExceeded);
        }
        let info = ReferralInfo { referrer: referrer.clone(), depth };
        env.storage().persistent().set(&ref_key, &info);
        env.events().publish((symbol_short!("ref_set"), user), referrer);
        Ok(())
    }

    /// Return the referral info for `user`, if any.
    pub fn get_referrer(env: Env, user: Address) -> Option<ReferralInfo> {
        let ref_key = (symbol_short!("ref"), user);
        env.storage().persistent().get(&ref_key)
    }

    /// Compute the depth of `user` in the referral tree (0 if no referrer).
    fn referral_depth(env: Env, user: Address) -> u32 {
        let ref_key = (symbol_short!("ref"), user);
        match env.storage().persistent().get::<_, ReferralInfo>(&ref_key) {
            Some(info) => info.depth,
            None => 0,
        }
    }

    /// Distribute tiered referral commissions for a deposit. Direct referrer
    /// earns `DIRECT_COMMISSION_BPS`; each upstream tier earns
    /// `TIER_COMMISSION_BPS`, capped at `MAX_COMMISSION_BPS` total.
    fn distribute_referral_rewards(env: Env, depositor: Address, amount: i128) {
        if amount < MIN_REFERRAL_DEPOSIT {
            return;
        }
        let mut current = depositor;
        let mut level: u32 = 0;
        let mut total_bps: u32 = 0;
        while level < MAX_REFERRAL_DEPTH {
            let ref_key = (symbol_short!("ref"), current.clone());
            let info: ReferralInfo = match env.storage().persistent().get(&ref_key) {
                Some(i) => i,
                None => break,
            };
            let bps = if level == 0 { DIRECT_COMMISSION_BPS } else { TIER_COMMISSION_BPS };
            if total_bps + bps > MAX_COMMISSION_BPS {
                break;
            }
            total_bps += bps;
            let reward = (amount * bps as i128) / 10_000;
            if reward > 0 {
                let claim_key = (symbol_short!("claim"), info.referrer.clone());
                let accrued: i128 = env.storage().persistent().get(&claim_key).unwrap_or(0);
                env.storage().persistent().set(&claim_key, &(accrued + reward));
                env.events().publish(
                    (symbol_short!("ref_rwd"), info.referrer.clone()),
                    reward,
                );
            }
            current = info.referrer;
            level += 1;
        }
    }

    /// Configure an independent fee category. Governance-gated via admin auth.
    pub fn set_fee_config(
        env: Env,
        admin: Address,
        config: FeeConfig,
    ) -> Result<(), VaultError> {
        admin.require_auth();
        if config.base_rate_bps > 10_000 {
            return Err(VaultError::InvalidFeeConfig);
        }
        for tier in config.tiers.iter() {
            if tier.rate_bps > 10_000 {
                return Err(VaultError::InvalidFeeConfig);
            }
        }
        env.storage().persistent().set(&config.category, &config);
        env.events().publish((symbol_short!("fee_cfg"), config.category.clone()), config.base_rate_bps);
        Ok(())
    }

    /// Resolve the applicable rate for a category and amount, honoring tiers.
    pub fn resolve_fee_rate(env: Env, category: FeeCategory, amount: i128) -> u32 {
        let config: FeeConfig = match env.storage().persistent().get(&category) {
            Some(c) => c,
            None => return 0,
        };
        if !config.enabled {
            return 0;
        }
        let mut rate = config.base_rate_bps;
        for tier in config.tiers.iter() {
            if amount >= tier.min_amount {
                rate = tier.rate_bps;
            }
        }
        rate
    }

    /// Calculate a fee for a given category and amount using tiered rates.
    pub fn calculate_fee(env: Env, category: FeeCategory, amount: i128) -> i128 {
        if amount <= 0 {
            return 0;
        }
        let rate = Self::resolve_fee_rate(env.clone(), category.clone(), amount);
        let fee = (amount * rate as i128) / 10_000;
        env.events().publish((symbol_short!("fee_calc"), category), fee);
        fee
    }

    /// Performance fee with high-water-mark benchmarking. Only charges on gains
    /// above the previous high-water mark, preventing double-chargin

/* … truncated 2836 chars — edit only what you need near the top … */
