//! Advanced collateral models with per-type LTV ratios, dynamic LTV,
//! liquidation thresholds, liquidation incentives, multi-oracle valuation,
//! partial liquidation, and health factor calculation.

use soroban_sdk::{contracttype, Address, Env, Map, Symbol, Vec};

/// Basis points denominator (100% = 10_000 bps).
pub const BPS_DENOMINATOR: u32 = 10_000;

/// Default liquidation bonus applied to liquidators (5%).
pub const DEFAULT_LIQUIDATION_BONUS_BPS: u32 = 500;

/// Health factor threshold below which a position is liquidatable (1.0).
pub const HEALTH_FACTOR_LIQUIDATION_THRESHOLD: u32 = 10_000;

/// Configuration for a single collateral type.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct CollateralConfig {
    /// Asset identifier for this collateral type.
    pub asset: Address,
    /// Base loan-to-value ratio in basis points (e.g. 7500 = 75%).
    pub ltv_bps: u32,
    /// Liquidation threshold in basis points (e.g. 8000 = 80%).
    pub liquidation_threshold_bps: u32,
    /// Liquidation bonus paid to liquidators in basis points (e.g. 500 = 5%).
    pub liquidation_bonus_bps: u32,
    /// Whether this collateral type is currently enabled.
    pub enabled: bool,
}

/// Market condition snapshot used to derive dynamic LTV adjustments.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct MarketConditions {
    /// Volatility index in basis points (higher = more volatile).
    pub volatility_bps: u32,
    /// Liquidity depth in basis points (higher = deeper liquidity).
    pub liquidity_bps: u32,
}

/// A price feed source for a collateral asset.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct OraclePrice {
    /// Oracle identifier.
    pub oracle: Symbol,
    /// Price in the protocol's base unit.
    pub price: i128,
    /// Timestamp when the price was reported.
    pub timestamp: u64,
}

/// A single collateral position entry.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct CollateralPosition {
    /// Collateral asset.
    pub asset: Address,
    /// Amount of collateral deposited.
    pub amount: i128,
}

/// Result of a liquidation operation.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct LiquidationResult {
    /// Amount of collateral seized from the borrower.
    pub collateral_seized: i128,
    /// Amount of debt repaid by the liquidator.
    pub debt_repaid: i128,
    /// Bonus paid to the liquidator.
    pub liquidator_bonus: i128,
    /// Remaining collateral after liquidation.
    pub remaining_collateral: i128,
}

/// Registry of collateral configurations keyed by asset address.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct CollateralRegistry {
    pub configs: Map<Address, CollateralConfig>,
}

impl CollateralRegistry {
    pub fn new(env: &Env) -> Self {
        Self {
            configs: Map::new(env),
        }
    }

    /// Register or update a collateral type configuration.
    pub fn register(&mut self, config: CollateralConfig) {
        self.configs.set(config.asset.clone(), config);
    }

    /// Fetch a collateral configuration, if registered.
    pub fn get(&self, asset: &Address) -> Option<CollateralConfig> {
        self.configs.get(asset.clone())
    }

    /// Remove a collateral type from the registry.
    pub fn remove(&mut self, asset: &Address) {
        self.configs.remove(asset.clone());
    }
}

/// Compute the effective (dynamic) LTV for a collateral type given market conditions.
///
/// Dynamic LTV reduces the base LTV when volatility is high or liquidity is thin,
/// and can slightly increase it when conditions are favorable, capped at the
/// configured liquidation threshold.
pub fn dynamic_ltv_bps(config: &CollateralConfig, conditions: &MarketConditions) -> u32 {
    let base = config.ltv_bps;

    // Penalty for volatility: up to 20% reduction of base LTV.
    let volatility_penalty = (base * conditions.volatility_bps.min(BPS_DENOMINATOR)) / (BPS_DENOMINATOR * 5);

    // Penalty for thin liquidity: up to 10% reduction of base LTV.
    let liquidity_penalty = (base * (BPS_DENOMINATOR.saturating_sub(conditions.liquidity_bps.min(BPS_DENOMINATOR)))) / (BPS_DENOMINATOR * 10);

    let adjusted = base.saturating_sub(volatility_penalty).saturating_sub(liquidity_penalty);

    // Never exceed the liquidation threshold.
    adjusted.min(config.liquidation_threshold_bps)
}

/// Select a price from multiple oracle feeds with fallback.
///
/// Feeds are evaluated in order; the first valid (positive) price is used.
/// Returns `None` if no valid price is available.
pub fn select_price(feeds: &Vec<OraclePrice>) -> Option<i128> {
    for feed in feeds.iter() {
        if feed.price > 0 {
            return Some(feed.price);
        }
    }
    None
}

/// Compute the total value of a set of collateral positions using oracle feeds.
///
/// `price_feeds` maps each asset to its ordered list of oracle prices.
/// Returns `None` if any position lacks a valid price.
pub fn collateral_value(
    positions: &Vec<CollateralPosition>,
    price_feeds: &Map<Address, Vec<OraclePrice>>,
) -> Option<i128> {
    let mut total: i128 = 0;
    for position in positions.iter() {
        let feeds = price_feeds.get(position.asset.clone())?;
        let price = select_price(&feeds)?;
        total = total.checked_add(position.amount.checked_mul(price)?)?;
    }
    Some(total)
}

/// Compute the weighted liquidation threshold across multiple collateral positions.
///
/// Returns the effective threshold in basis points weighted by collateral value.
pub fn weighted_liquidation_threshold_bps(
    positions: &Vec<CollateralPosition>,
    registry: &CollateralRegistry,
    price_feeds: &Map<Address, Vec<OraclePrice>>,
) -> Option<u32> {
    let mut total_value: i128 = 0;
    let mut weighted: i128 = 0;

    for position in positions.iter() {
        let config = registry.get(&position.asset)?;
        let feeds = price_feeds.get(position.asset.clone())?;
        let price = select_price(&feeds)?;
        let value = position.amount.checked_mul(price)?;
        total_value = total_value.checked_add(value)?;
        weighted = weighted.checked_add(value.checked_mul(config.liquidation_threshold_bps as i128)?)?;
    }

    if total_value == 0 {
        return None;
    }

    Some((weighted / total_value) as u32)
}

/// Compute the health factor for a position in basis points.
///
/// Health factor = (collateral_value * liquidation_threshold) / debt.
/// A value below `HEALTH_FACTOR_LIQUIDATION_THRESHOLD` (10_000 = 1.0) means
/// the position is liquidatable. Returns `None` if debt is zero or prices are missing.
pub fn health_factor_bps(
    positions: &Vec<CollateralPosition>,
    debt: i128,
    registry: &CollateralRegistry,
    price_feeds: &Map<Address, Vec<OraclePrice>>,
) -> Option<u32> {
    if debt <= 0 {
        return None;
    }
    let threshold_bps = weighted_liquidation_threshold_bps(positions, registry, price_feeds)?;
    let value = collateral_value(positions, price_feeds)?;
    let numerator = value.checked_mul(threshold_bps as i128)?;
    let hf = numerator / debt;
    Some(hf as u32)
}

/// Determine whether a position is liquidatable.
pub fn is_liquidatable(
    positions: &Vec<CollateralPosition>,
    debt: i128,
    registry: &CollateralRegistry,
    price_feeds: &Map<Address, Vec<OraclePrice>>,
) -> bool {
    match health_factor_bps(positions, debt, registry, price_feeds) {
        Some(hf) => hf < HEALTH_FACTOR_LIQUIDATION_THRESHOLD,
        None => false,
    }
}

/// Perform a (possibly partial) liquidation of a position.
///
/// `debt_to_repay` is the amount the liquidator wishes to repay. The function
/// computes the collateral seized including the liquidation bonus, capped by
/// the available collateral. Supports partial liquidation for large positions.
pub fn liquidate(
    position: &CollateralPosition,
    config: &CollateralConfig,
    price: i128,
    debt_to_repay: i128,
) -> Option<LiquidationResult> {
    if debt_to_repay <= 0 || price <= 0 || position.amount <= 0 {
        return None;
    }

    let bonus_bps = if config.liquidation_bonus_bps == 0 {
        DEFAULT_LIQUIDATION_BONUS_BPS
    } else {
        config.liquidation_bonus_bps
    };

    // Collateral value equivalent of the debt being repaid.
    let base_collateral = debt_to_repay.checked_mul(BPS_DENOMINATOR as i128)? / price;
    // Add liquidation bonus.
    let bonus_collateral = base_collateral.checked_mul(bonus_bps as i128)? / BPS_DENOMINATOR as i128;
    let total_seized = base_collateral.checked_add(bonus_collateral)?;

    // Cap at available collateral (partial liquidation support).
    let seized = total_seized.min(position.amount);
    let remaining = position.amount.checked_sub(seized)?;

    // Recompute actual debt repaid proportional to seized collateral.
    let actual_debt_repaid = if seized == total_seized {
        debt_to_repay
    } else {
        seized.checked_mul(price)? / BPS_DENOMINATOR as i128
    };

    let liquidator_bonus = seized.checked_sub(
        actual_debt_repaid.checked_mul(BPS_DENOMINATOR as i128)? / price
    )?;

    Some(LiquidationResult {
        collateral_seized: seized,
        debt_repaid: actual_debt_repaid,
        liquidator_bonus,
        remaining_collateral: remaining,
    })
}
