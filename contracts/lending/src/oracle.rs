//! Advanced collateral models with per-type LTV ratios, dynamic LTV,
//! liquidation thresholds, liquidation incentives, and multi-oracle valuation.

use soroban_sdk::{contracttype, Address, Env, Vec};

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

/// A price source with a priority (lower = preferred) and staleness limit.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleSource {
    pub oracle: Address,
    pub priority: u32,
    pub max_age_secs: u64,
}

/// Market condition inputs used to derive a dynamic LTV adjustment.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketConditions {
    /// Volatility in basis points (0 = stable, higher = more volatile).
    pub volatility_bps: u32,
    /// Liquidity depth in basis points (10000 = deep, lower = thin).
    pub liquidity_bps: u32,
}

/// Result of a health factor calculation, scaled by 10000.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HealthFactor {
    pub value_bps: u32,
    pub liquidatable: bool,
}

/// Result of a partial liquidation calculation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidationAmounts {
    /// Collateral to seize from the borrower (in collateral units).
    pub collateral_seized: i128,
    /// Debt repaid by the liquidator (in debt units).
    pub debt_repaid: i128,
    /// Bonus paid to the liquidator (in debt units).
    pub liquidator_bonus: i128,
}

const BPS_DENOMINATOR: u32 = 10_000;

/// Register or update a collateral type configuration.
pub fn set_collateral_config(
    env: &Env,
    asset: &Address,
    config: &CollateralConfig,
) {
    env.storage().persistent().set(asset, config);
}

/// Fetch the configuration for a collateral type.
pub fn get_collateral_config(env: &Env, asset: &Address) -> Option<CollateralConfig> {
    env.storage().persistent().get(asset)
}

/// Compute the effective LTV for a collateral type, adjusted for market conditions.
///
/// Dynamic adjustment reduces LTV when volatility is high or liquidity is thin,
/// bounded so it never exceeds the configured base LTV.
pub fn effective_ltv_bps(config: &CollateralConfig, conditions: &MarketConditions) -> u32 {
    let base = config.ltv_bps;
    // Penalty from volatility: up to 20% of base LTV at extreme volatility.
    let vol_penalty = (base as u64 * conditions.volatility_bps.min(BPS_DENOMINATOR) as u64)
        / (BPS_DENOMINATOR as u64 * 5);
    // Penalty from thin liquidity: up to 10% of base LTV when liquidity is zero.
    let liquidity_gap = BPS_DENOMINATOR.saturating_sub(conditions.liquidity_bps.min(BPS_DENOMINATOR));
    let liq_penalty = (base as u64 * liquidity_gap as u64) / (BPS_DENOMINATOR as u64 * 10);

    let total_penalty = vol_penalty + liq_penalty;
    let adjusted = (base as u64).saturating_sub(total_penalty);
    adjusted.min(base as u64) as u32
}

/// Compute the health factor for a position.
///
/// `collateral_value` and `debt_value` must be expressed in the same unit.
/// Health factor = (collateral_value * liquidation_threshold) / debt_value.
/// A position is liquidatable when the health factor is below 10000 (1.0).
pub fn health_factor(
    collateral_value: i128,
    debt_value: i128,
    liquidation_threshold_bps: u32,
) -> HealthFactor {
    if debt_value <= 0 {
        return HealthFactor {
            value_bps: u32::MAX,
            liquidatable: false,
        };
    }
    let numerator = collateral_value
        .saturating_mul(liquidation_threshold_bps as i128);
    let value = numerator / debt_value;
    let value_bps = if value > u32::MAX as i128 {
        u32::MAX
    } else if value < 0 {
        0
    } else {
        value as u32
    };
    HealthFactor {
        value_bps,
        liquidatable: value_bps < BPS_DENOMINATOR,
    }
}

/// Compute a partial liquidation for a position.
///
/// `debt_to_repay` is the amount the liquidator wishes to repay. The seized
/// collateral includes the liquidation bonus. `max_close_factor_bps` caps the
/// fraction of total debt that may be repaid in a single liquidation.
pub fn compute_partial_liquidation(
    debt_to_repay: i128,
    total_debt: i128,
    collateral_price: i128,
    debt_price: i128,
    bonus_bps: u32,
    max_close_factor_bps: u32,
) -> LiquidationAmounts {
    if debt_to_repay <= 0 || total_debt <= 0 || collateral_price <= 0 || debt_price <= 0 {
        return LiquidationAmounts {
            collateral_seized: 0,
            debt_repaid: 0,
            liquidator_bonus: 0,
        };
    }

    let max_repay = (total_debt * max_close_factor_bps as i128) / BPS_DENOMINATOR as i128;
    let debt_repaid = debt_to_repay.min(max_repay).min(total_debt);

    // Value of debt repaid in debt units, converted to collateral units.
    let debt_value = debt_repaid * debt_price;
    let base_collateral = debt_value / collateral_price;
    let bonus = (base_collateral * bonus_bps as i128) / BPS_DENOMINATOR as i128;
    let collateral_seized = base_collateral + bonus;

    // Bonus expressed in debt units for reporting.
    let liquidator_bonus = (debt_repaid * bonus_bps as i128) / BPS_DENOMINATOR as i128;

    LiquidationAmounts {
        collateral_seized,
        debt_repaid,
        liquidator_bonus,
    }
}

/// Fetch a price from the first healthy oracle in priority order.
///
/// `sources` is expected to be sorted by ascending priority. Each oracle is
/// queried via `price_fn`; the first source returning a positive price within
/// its staleness window is used. Returns `None` if no oracle is usable.
pub fn get_price_with_fallback<F>(
    env: &Env,
    sources: &Vec<OracleSource>,
    mut price_fn: F,
) -> Option<i128>
where
    F: FnMut(&Address) -> Option<(i128, u64)>,
{
    let now = env.ledger().timestamp();
    let mut best: Option<(u32, i128)> = None;

    for source in sources.iter() {
        if let Some((price, updated_at)) = price_fn(&source.oracle) {
            if price <= 0 {
                continue;
            }
            if now.saturating_sub(updated_at) > source.max_age_secs {
                continue;
            }
            match best {
                Some((best_priority, _)) if source.priority >= best_priority => {}
                _ => best = Some((source.priority, price)),
            }
        }
    }

    best.map(|(_, price)| price)
}
