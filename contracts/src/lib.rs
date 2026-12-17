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
    InvalidFeeConfig,
    Unauthorized,
    InsufficientFees,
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

#[contract]
pub struct VaultContract;

#[contractimpl]
impl VaultContract {
    /// Deposit funds and lock them until `unlock_time` (ledger timestamp, seconds).
    pub fn deposit(env: Env, owner: Address, amount: i128, unlock_time: u64) -> Result<(), VaultError> {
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

        // Validation passed: clear state before transferring tokens.
        env.storage().persistent().remove(&owner);

        let token_client = token::Client::new(&env, &deposit.owner);
        token_client.transfer(&env.current_contract_address(), &owner, &deposit.amount);

        Ok(())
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
    /// above the previous high-water mark, preventing double-charging.
    pub fn calculate_performance_fee(
        env: Env,
        user: Address,
        current_value: i128,
    ) -> i128 {
        if current_value <= 0 {
            return 0;
        }
        let key = (symbol_short!("hwm"), user.clone());
        let benchmark: PerformanceBenchmark = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or(PerformanceBenchmark {
                high_water_mark: 0,
                benchmark_rate_bps: 0,
            });
        if current_value <= benchmark.high_water_mark {
            return 0;
        }
        let gain = current_value - benchmark.high_water_mark;
        let rate = Self::resolve_fee_rate(env.clone(), FeeCategory::Performance, gain);
        let fee = (gain * rate as i128) / 10_000;
        env.storage().persistent().set(
            &key,
            &PerformanceBenchmark {
                high_water_mark: current_value,
                benchmark_rate_bps: rate,
            },
        );
        env.events().publish((symbol_short!("perf_fee"), user), fee);
        fee
    }

    /// Record a fee charge in the audit trail for transparency.
    pub fn record_fee(
        env: Env,
        category: FeeCategory,
        user: Address,
        amount: i128,
        fee: i128,
    ) -> Result<(), VaultError> {
        if fee < 0 || amount < 0 {
            return Err(VaultError::InvalidAmount);
        }
        let entry = FeeAuditEntry {
            category: category.clone(),
            user: user.clone(),
            amount,
            fee,
            timestamp: env.ledger().timestamp(),
        };
        let audit_key = (symbol_short!("audit"), user.clone());
        let mut trail: Vec<FeeAuditEntry> = env
            .storage()
            .persistent()
            .get(&audit_key)
            .unwrap_or(Vec::new(&env));
        trail.push_back(entry);
        env.storage().persistent().set(&audit_key, &trail);
        env.events().publish((symbol_short!("fee_rec"), category), fee);
        Ok(())
    }

    /// Queue a fee distribution to prevent atomicity/front-running issues.
    pub fn queue_distribution(
        env: Env,
        recipient: Address,
        amount: i128,
    ) -> Result<(), VaultError> {
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        let entry = DistributionEntry {
            recipient: recipient.clone(),
            amount,
            queued_at: env.ledger().timestamp(),
        };
        let queue_key = symbol_short!("distq");
        let mut queue: Vec<DistributionEntry> = env
            .storage()
            .persistent()
            .get(&queue_key)
            .unwrap_or(Vec::new(&env));
        queue.push_back(entry);
        env.storage().persistent().set(&queue_key, &queue);
        env.events().publish((symbol_short!("dist_q"), recipient), amount);
        Ok(())
    }

    /// Process the next queued distribution entry in FIFO order.
    pub fn process_distribution(env: Env) -> Result<Option<DistributionEntry>, VaultError> {
        let queue_key = symbol_short!("distq");
        let mut queue: Vec<DistributionEntry> = env
            .storage()
            .persistent()
            .get(&queue_key)
            .unwrap_or(Vec::new(&env));
        if queue.is_empty() {
            return Ok(None);
        }
        let entry = queue.get(0).unwrap();
        queue.remove(0);
        env.storage().persistent().set(&queue_key, &queue);
        env.events().publish((symbol_short!("dist_p"), entry.recipient.clone()), entry.amount);
        Ok(Some(entry))
    }
}
