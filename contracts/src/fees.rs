use soroban_sdk::{contracttype, symbol_short, Address, Env, Map, Symbol, Vec};

/// Maximum depth of the referral tree (direct referrer = level 1).
pub const MAX_REFERRAL_DEPTH: u32 = 3;
/// Minimum deposit amount (in base units) required to earn referral rewards.
pub const MIN_REFERRAL_DEPOSIT: i128 = 1_000_000;
/// Basis points denominator.
pub const BPS_DENOMINATOR: i128 = 10_000;

/// Commission rates per referral level, in basis points.
/// Level 1 (direct referrer): 500 bps = 5%
/// Level 2: 200 bps = 2%
/// Level 3: 100 bps = 1%
const LEVEL_BPS: [i128; 3] = [500, 200, 100];

/// Maximum commission (in basis points of the deposit) that can be paid out
/// across the entire referral chain, capping gaming exposure.
const MAX_TOTAL_COMMISSION_BPS: i128 = 800;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralNode {
    pub referrer: Option<Address>,
    pub depth: u32,
    pub total_earned: i128,
    pub referral_count: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralConfig {
    pub enabled: bool,
    pub max_depth: u32,
    pub min_deposit: i128,
    pub max_total_commission_bps: i128,
}

impl Default for ReferralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_depth: MAX_REFERRAL_DEPTH,
            min_deposit: MIN_REFERRAL_DEPOSIT,
            max_total_commission_bps: MAX_TOTAL_COMMISSION_BPS,
        }
    }
}

fn config_key() -> Symbol {
    symbol_short!("ref_cfg")
}

fn tree_key() -> Symbol {
    symbol_short!("ref_tree")
}

fn get_config(env: &Env) -> ReferralConfig {
    env.storage()
        .instance()
        .get(&config_key())
        .unwrap_or_default()
}

fn get_tree(env: &Env) -> Map<Address, ReferralNode> {
    env.storage()
        .instance()
        .get(&tree_key())
        .unwrap_or_else(|| Map::new(env))
}

fn save_tree(env: &Env, tree: &Map<Address, ReferralNode>) {
    env.storage().instance().set(&tree_key(), tree);
}

/// Configure referral program parameters. Only callable by the contract admin
/// (caller is expected to have been authorized upstream).
pub fn set_referral_config(env: &Env, config: ReferralConfig) {
    env.storage().instance().set(&config_key(), &config);
    env.events()
        .publish((symbol_short!("ref_cfg"),), config);
}

pub fn get_referral_config(env: &Env) -> ReferralConfig {
    get_config(env)
}

/// Register `referrer` as the referrer for `referee`.
///
/// Enforces:
/// - no self-referral
/// - no cycles (referrer must not already be downstream of referee)
/// - tree depth limit
/// - sybil resistance: a referrer must have at least one qualifying deposit
///   (tracked via `has_qualifying_deposit`) before they can earn from referrals.
pub fn register_referral(env: &Env, referee: Address, referrer: Address) -> bool {
    let config = get_config(env);
    if !config.enabled {
        return false;
    }
    if referee == referrer {
        return false;
    }

    let mut tree = get_tree(env);

    // Prevent cycles: walk up from referrer; if we hit referee, reject.
    let mut cursor = Some(referrer.clone());
    let mut hops = 0u32;
    while let Some(node_addr) = cursor {
        if node_addr == referee {
            return false;
        }
        hops += 1;
        if hops > config.max_depth {
            break;
        }
        cursor = tree
            .get(node_addr)
            .and_then(|n| n.referrer);
    }

    // Determine depth of the new relationship.
    let referrer_depth = tree
        .get(referrer.clone())
        .map(|n| n.depth)
        .unwrap_or(0);
    let new_depth = referrer_depth + 1;
    if new_depth > config.max_depth {
        return false;
    }

    // Sybil resistance: referrer must have a qualifying deposit.
    if !has_qualifying_deposit(env, &referrer) {
        return false;
    }

    let existing = tree.get(referee.clone());
    if let Some(node) = existing {
        if node.referrer == Some(referrer.clone()) {
            return true;
        }
        // Referral chain changes are disallowed once set to prevent gaming.
        return false;
    }

    tree.set(
        referee.clone(),
        ReferralNode {
            referrer: Some(referrer.clone()),
            depth: new_depth,
            total_earned: 0,
            referral_count: 0,
        },
    );

    // Increment referrer's referral count.
    let mut referrer_node = tree.get(referrer.clone()).unwrap_or(ReferralNode {
        referrer: None,
        depth: 0,
        total_earned: 0,
        referral_count: 0,
    });
    referrer_node.referral_count += 1;
    tree.set(referrer.clone(), referrer_node);

    save_tree(env, &tree);

    env.events().publish(
        (symbol_short!("ref_reg"),),
        (referee, referrer, new_depth),
    );
    true
}

pub fn get_referrer(env: &Env, user: &Address) -> Option<Address> {
    get_tree(env).get(user.clone()).and_then(|n| n.referrer)
}

pub fn get_referral_node(env: &Env, user: &Address) -> Option<ReferralNode> {
    get_tree(env).get(user.clone())
}

fn qualifying_key(user: &Address) -> (Symbol, Address) {
    (symbol_short!("ref_qual"), user.clone())
}

fn has_qualifying_deposit(env: &Env, user: &Address) -> bool {
    env.storage()
        .instance()
        .get(&qualifying_key(user))
        .unwrap_or(false)
}

fn mark_qualifying_deposit(env: &Env, user: &Address) {
    env.storage()
        .instance()
        .set(&qualifying_key(user), &true);
}

/// Compute the commission payout for a deposit of `amount` across the
/// referral chain of `depositor`. Returns a list of (recipient, amount) pairs.
///
/// Enforces the per-tier cap and the total commission cap.
pub fn compute_referral_commissions(
    env: &Env,
    depositor: &Address,
    amount: i128,
) -> Vec<(Address, i128)> {
    let mut payouts: Vec<(Address, i128)> = Vec::new(env);
    let config = get_config(env);
    if !config.enabled || amount < config.min_deposit {
        return payouts;
    }

    let tree = get_tree(env);
    let mut cursor = tree.get(depositor.clone()).and_then(|n| n.referrer);
    let mut level = 0usize;
    let mut total_bps: i128 = 0;

    while let Some(referrer) = cursor {
        if level >= LEVEL_BPS.len() || (level as u32) >= config.max_depth {
            break;
        }
        let bps = LEVEL_BPS[level];
        if total_bps + bps > config.max_total_commission_bps {
            break;
        }
        let commission = amount * bps / BPS_DENOMINATOR;
        if commission > 0 {
            payouts.push_back((referrer.clone(), commission));
            total_bps += bps;
        }
        cursor = tree.get(referrer).and_then(|n| n.referrer);
        level += 1;
    }

    payouts
}

/// Process a deposit: mark qualifying deposit, compute and distribute referral
/// commissions, and emit events. Returns total commission distributed.
pub fn process_deposit_referrals(env: &Env, depositor: Address, amount: i128) -> i128 {
    let config = get_config(env);
    if amount >= config.min_deposit {
        mark_qualifying_deposit(env, &depositor);
    }

    let payouts = compute_referral_commissions(env, &depositor, amount);
    if payouts.is_empty() {
        return 0;
    }

    let mut tree = get_tree(env);
    let mut total: i128 = 0;

    for (recipient, commission) in payouts.iter() {
        total += commission;
        if let Some(mut node) = tree.get(recipient.clone()) {
            node.total_earned += commission;
            tree.set(recipient.clone(), node);
        }
        env.events().publish(
            (symbol_short!("ref_pay"),),
            (depositor.clone(), recipient, commission),
        );
    }

    save_tree(env, &tree);

    env.events().publish(
        (symbol_short!("ref_dist"),),
        (depositor, amount, total),
    );

    total
}
