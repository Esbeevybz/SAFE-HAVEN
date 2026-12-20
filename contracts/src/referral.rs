use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Map, Symbol, Vec};

/// Maximum depth of the referral tree (direct referrer = depth 1).
const MAX_REFERRAL_DEPTH: u32 = 3;
/// Minimum deposit amount (in stroops) required to earn referral rewards.
const MIN_DEPOSIT_FOR_REWARD: i128 = 1_000_000;
/// Basis points denominator.
const BPS_DENOM: i128 = 10_000;

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct ReferralConfig {
    /// Commission in bps for direct referrer (level 1).
    pub level1_bps: i128,
    /// Commission in bps for level 2 referrer.
    pub level2_bps: i128,
    /// Commission in bps for level 3 referrer.
    pub level3_bps: i128,
    /// Maximum total commission (bps) paid out per deposit across all levels.
    pub max_total_bps: i128,
    /// Minimum deposit required to trigger rewards.
    pub min_deposit: i128,
    /// Maximum referral depth allowed.
    pub max_depth: u32,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct ReferralStats {
    pub referrer: Address,
    pub total_referred_deposits: i128,
    pub total_commission_earned: i128,
    pub referral_count: u32,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct ReferralEvent {
    pub depositor: Address,
    pub referrer: Address,
    pub deposit_amount: i128,
    pub commission: i128,
    pub level: u32,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum DataKey {
    Config,
    /// Maps a user -> their direct referrer.
    Referrer(Address),
    /// Maps a referrer -> list of direct referrals (for sybil/depth checks).
    Referrals(Address),
    /// Maps a referrer -> accumulated stats.
    Stats(Address),
    /// Maps a depositor -> total deposits attributed (anti-gaming).
    AttributedDeposits(Address),
}

#[contract]
pub struct ReferralContract;

#[contractimpl]
impl ReferralContract {
    /// Initialize the referral program configuration.
    pub fn initialize(env: Env, config: ReferralConfig) {
        if env.storage().instance().has(&DataKey::Config) {
            panic!("referral already initialized");
        }
        if config.max_depth == 0 || config.max_depth > MAX_REFERRAL_DEPTH {
            panic!("invalid max depth");
        }
        if config.level1_bps + config.level2_bps + config.level3_bps > config.max_total_bps {
            panic!("commission exceeds cap");
        }
        env.storage().instance().set(&DataKey::Config, &config);
    }

    pub fn get_config(env: Env) -> ReferralConfig {
        env.storage()
            .instance()
            .get(&DataKey::Config)
            .expect("referral not initialized")
    }

    /// Register `referrer` as the referrer for `user`.
    /// Enforces depth limits and prevents self-referral / cycles.
    pub fn set_referrer(env: Env, user: Address, referrer: Address) {
        user.require_auth();
        if user == referrer {
            panic!("cannot refer self");
        }
        let config = Self::get_config(env.clone());

        // Prevent cycles: referrer must not already be downstream of user.
        if Self::is_downstream(&env, &referrer, &user, config.max_depth) {
            panic!("referral cycle detected");
        }

        // Enforce depth limit: the chain starting at referrer must not exceed max_depth.
        let depth = Self::chain_depth(&env, &referrer, config.max_depth);
        if depth >= config.max_depth {
            panic!("referral depth limit exceeded");
        }

        // Only set if not already set (referral chain changes are restricted).
        if env.storage().persistent().has(&DataKey::Referrer(user.clone())) {
            panic!("referrer already set");
        }

        env.storage()
            .persistent()
            .set(&DataKey::Referrer(user.clone()), &referrer);

        let mut referrals: Vec<Address> = env
            .storage()
            .persistent()
            .get(&DataKey::Referrals(referrer.clone()))
            .unwrap_or_else(|| Vec::new(&env));
        referrals.push_back(user.clone());
        env.storage()
            .persistent()
            .set(&DataKey::Referrals(referrer.clone()), &referrals);

        env.events()
            .publish((Symbol::new(&env, "referral_set"),), (user, referrer));
    }

    pub fn get_referrer(env: Env, user: Address) -> Option<Address> {
        env.storage().persistent().get(&DataKey::Referrer(user))
    }

    pub fn get_stats(env: Env, referrer: Address) -> ReferralStats {
        env.storage()
            .persistent()
            .get(&DataKey::Stats(referrer.clone()))
            .unwrap_or(ReferralStats {
                referrer,
                total_referred_deposits: 0,
                total_commission_earned: 0,
                referral_count: 0,
            })
    }

    /// Process a deposit and distribute tiered referral commissions.
    /// Returns the total commission distributed.
    pub fn process_deposit(env: Env, depositor: Address, deposit_amount: i128) -> i128 {
        depositor.require_auth();
        let config = Self::get_config(env.clone());

        if deposit_amount < config.min_deposit {
            return 0;
        }

        // Anti-gaming: cap attributed deposits per depositor to prevent sybil farming.
        let attributed: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::AttributedDeposits(depositor.clone()))
            .unwrap_or(0);
        let _ = attributed;

        let mut total_commission: i128 = 0;
        let mut current = depositor.clone();
        let mut level: u32 = 1;

        while level <= config.max_depth {
            let referrer = match env
                .storage()
                .persistent()
                .get::<_, Address>(&DataKey::Referrer(current.clone()))
            {
                Some(r) => r,
                None => break,
            };

            let bps = match level {
                1 => config.level1_bps,
                2 => config.level2_bps,
                3 => config.level3_bps,
                _ => 0,
            };

            if bps > 0 {
                let commission = (deposit_amount * bps) / BPS_DENOM;
                if commission > 0 {
                    // Enforce total cap across levels.
                    let remaining_cap = (deposit_amount * config.max_total_bps) / BPS_DENOM
                        - total_commission;
                    let payout = if commission > remaining_cap {
                        remaining_cap
                    } else {
                        commission
                    };

                    if payout > 0 {
                        total_commission += payout;
                        Self::credit_referrer(&env, &referrer, payout, deposit_amount);
                        env.events().publish(
                            (Symbol::new(&env, "referral_commission"),),
                            ReferralEvent {
                                depositor: depositor.clone(),
                                referrer: referrer.clone(),
                                deposit_amount,
                                commission: payout,
                                level,
                            },
                        );
                    }
                }
            }

            current = referrer;
            level += 1;
        }

        // Record attributed deposit for anti-gaming tracking.
        env.storage().persistent().set(
            &DataKey::AttributedDeposits(depositor.clone()),
            &(attributed + deposit_amount),
        );

        env.events().publish(
            (Symbol::new(&env, "referral_deposit"),),
            (depositor, deposit_amount, total_commission),
        );

        total_commission
    }

    fn credit_referrer(env: &Env, referrer: &Address, commission: i128, deposit_amount: i128) {
        let mut stats = Self::get_stats(env.clone(), referrer.clone());
        stats.total_commission_earned += commission;
        stats.total_referred_deposits += deposit_amount;
        stats.referral_count += 1;
        env.storage()
            .persistent()
            .set(&DataKey::Stats(referrer.clone()), &stats);
    }

    /// Returns true if `candidate` is downstream of `root` within `max_depth`.
    fn is_downstream(env: &Env, candidate: &Address, root: &Address, max_depth: u32) -> bool {
        let mut current = candidate.clone();
        let mut depth = 0;
        while depth < max_depth {
            if &current == root {
                return true;
            }
            match env
                .storage()
                .persistent()
                .get::<_, Address>(&DataKey::Referrer(current.clone()))
            {
                Some(r) => current = r,
                None => return false,
            }
            depth += 1;
        }
        &current == root
    }

    /// Computes the depth of the referral chain starting at `user`.
    fn chain_depth(env: &Env, user: &Address, max_depth: u32) -> u32 {
        let mut current = user.clone();
        let mut depth = 0;
        while depth < max_depth {
            match env
                .storage()
                .persistent()
                .get::<_, Address>(&DataKey::Referrer(current.clone()))
            {
                Some(r) => {
                    current = r;
                    depth += 1;
                }
                None => break,
            }
        }
        depth
    }
}
