use soroban_sdk::{contracttype, Address, Env, Map, Vec};

/// Configuration for a single collateral type.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollateralConfig {
    /// Base loan-to-value ratio in basis points (e.g. 7500 = 75%).
    pub ltv_bps: u32,
    /// Liquidation threshold in basis points (e.g. 8000 = 80%).
    pub liquidation_threshold_bps: u32,
    /// Bonus paid to liquidators in basis points (e.g. 500 = 5%).
    pub liquidation_bonus_bps: u32,
    /// Whether this collateral type is enabled.
    pub enabled: bool,
}

/// Market condition multiplier applied to LTV.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketCondition {
    /// Multiplier in basis points (10000 = 1.0x, 8000 = 0.8x).
    pub ltv_multiplier_bps: u32,
}

/// A single oracle price source with priority (lower = preferred).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OraclePrice {
    pub oracle: Address,
    pub price: i128,
    pub priority: u32,
}

/// Position health information.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HealthFactor {
    /// Health factor scaled by 10000 (10000 = 1.0).
    pub value: u32,
    pub is_liquidatable: bool,
}

/// Result of a liquidation operation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidationResult {
    pub collateral_seized: i128,
    pub debt_repaid: i128,
    pub liquidator_bonus: i128,
    pub remaining_debt: i128,
}

const BPS_DENOMINATOR: u32 = 10_000;

/// Register or update a collateral type configuration.
pub fn set_collateral_config(
    env: &Env,
    collateral: &Address,
    config: CollateralConfig,
) {
    let mut registry: Map<Address, CollateralConfig> = env
        .storage()
        .instance()
        .get(&"collateral_registry")
        .unwrap_or_else(|| Map::new(env));
    registry.set(collateral.clone(), config);
    env.storage()
        .instance()
        .set(&"collateral_registry", &registry);
}

/// Fetch a collateral type configuration.
pub fn get_collateral_config(env: &Env, collateral: &Address) -> Option<CollateralConfig> {
    let registry: Map<Address, CollateralConfig> = env
        .storage()
        .instance()
        .get(&"collateral_registry")
        .unwrap_or_else(|| Map::new(env));
    registry.get(collateral.clone())
}

/// Set the current market condition multiplier.
pub fn set_market_condition(env: &Env, condition: MarketCondition) {
    env.storage()
        .instance()
        .set(&"market_condition", &condition);
}

/// Get the current market condition multiplier (defaults to 1.0x).
pub fn get_market_condition(env: &Env) -> MarketCondition {
    env.storage()
        .instance()
        .get(&"market_condition")
        .unwrap_or(MarketCondition {
            ltv_multiplier_bps: BPS_DENOMINATOR,
        })
}

/// Compute the effective (dynamic) LTV for a collateral type in basis points.
/// Effective LTV = base LTV * market multiplier, capped at the liquidation threshold.
pub fn effective_ltv_bps(env: &Env, collateral: &Address) -> u32 {
    let config = match get_collateral_config(env, collateral) {
        Some(c) => c,
        None => return 0,
    };
    if !config.enabled {
        return 0;
    }
    let condition = get_market_condition(env);
    let dynamic = (config.ltv_bps as u64 * condition.ltv_multiplier_bps as u64)
        / BPS_DENOMINATOR as u64;
    let capped = dynamic.min(config.liquidation_threshold_bps as u64);
    capped as u32
}

/// Resolve a collateral price from multiple oracles with priority fallback.
/// Returns the price from the highest-priority oracle with a positive price.
pub fn resolve_price(oracles: &Vec<OraclePrice>) -> Option<i128> {
    let mut best: Option<OraclePrice> = None;
    for i in 0..oracles.len() {
        let candidate = oracles.get(i).unwrap();
        if candidate.price <= 0 {
            continue;
        }
        match &best {
            Some(current) if current.priority <= candidate.priority => {}
            _ => best = Some(candidate),
        }
    }
    best.map(|o| o.price)
}

/// Calculate the health factor for a position.
/// health = (collateral_value * liquidation_threshold) / debt
/// Scaled by 10000. Returns u32::MAX when debt is zero.
pub fn calculate_health_factor(
    collateral_value: i128,
    debt: i128,
    liquidation_threshold_bps: u32,
) -> HealthFactor {
    if debt <= 0 {
        return HealthFactor {
            value: u32::MAX,
            is_liquidatable: false,
        };
    }
    let numerator = collateral_value as u128 * liquidation_threshold_bps as u128;
    let denominator = debt as u128 * BPS_DENOMINATOR as u128;
    let value = if denominator == 0 {
        u32::MAX
    } else {
        (numerator / denominator).min(u32::MAX as u128) as u32
    };
    HealthFactor {
        value,
        is_liquidatable: value < BPS_DENOMINATOR,
    }
}

/// Perform a (possibly partial) liquidation of a position.
///
/// `debt_to_repay` is the amount the liquidator wishes to repay. If it exceeds
/// the position's debt, it is capped at the full debt. The liquidator receives
/// collateral worth `debt_repaid * (1 + bonus)` at the resolved price.
///
pub fn liquidate(
    env: &Env,
    collateral: &Address,
    collateral_amount: i128,
    debt: i128,
    debt_to_repay: i128,
    oracles: &Vec<OraclePrice>,
) -> LiquidationResult {
    let config = match get_collateral_config(env, collateral) {
        Some(c) if c.enabled => c,
        _ => {
            return LiquidationResult {
                collateral_seized: 0,
                debt_repaid: 0,
                liquidator_bonus: 0,
                remaining_debt: debt,
            }
        }
    };

    let price = match resolve_price(oracles) {
        Some(p) => p,
        None => {
            return LiquidationResult {
                collateral_seized: 0,
                debt_repaid: 0,
                liquidator_bonus: 0,
                remaining_debt: debt,
            }
        }
    };

    let health = calculate_health_factor(
        collateral_amount * price,
        debt,
        config.liquidation_threshold_bps,
    );
    if !health.is_liquidatable {
        return LiquidationResult {
            collateral_seized: 0,
            debt_repaid: 0,
            liquidator_bonus: 0,
            remaining_debt: debt,
        };
    }

    // Cap repayment at outstanding debt (supports partial liquidation).
    let debt_repaid = if debt_to_repay > debt { debt } else { debt_to_repay };
    if debt_repaid <= 0 {
        return LiquidationResult {
            collateral_seized: 0,
            debt_repaid: 0,
            liquidator_bonus: 0,
            remaining_debt: debt,
        };
    }

    // Value of collateral to seize including liquidator bonus.
    let bonus_bps = config.liquidation_bonus_bps as u128;
    let seize_value = (debt_repaid as u128 * (BPS_DENOMINATOR as u128 + bonus_bps))
        / BPS_DENOMINATOR as u128;
    let mut collateral_seized = (seize_value / price as u128) as i128;
    if collateral_seized > collateral_amount {
        collateral_seized = collateral_amount;
    }

    let liquidator_bonus = ((collateral_seized as u128 * price as u128) / BPS_DENOMINATOR as u128
        * bonus_bps) as i128;

    LiquidationResult {
        collateral_seized,
        debt_repaid,
        liquidator_bonus,
        remaining_debt: debt - debt_repaid,
    }
}
