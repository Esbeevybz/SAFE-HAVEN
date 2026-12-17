use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env, Vec};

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
}
