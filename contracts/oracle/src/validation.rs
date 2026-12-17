//! Oracle price validation utilities: deviation detection, confidence interval
//! checks, stale price detection, and median aggregation across providers.

use soroban_sdk::{contracttype, symbol_short, Address, Env, Symbol, Vec};

/// Maximum allowed deviation between a new price and the previous price (5%).
/// Represented in basis points (1% = 100 bps).
pub const MAX_DEVIATION_BPS: u32 = 500;

/// Maximum allowed age of a price feed before it is considered stale (seconds).
pub const MAX_PRICE_AGE: u64 = 300;

/// Minimum acceptable confidence interval width, expressed as a fraction of the
/// reported price in basis points. A confidence interval wider than this is
/// rejected as unreliable.
pub const MAX_CONFIDENCE_BPS: u32 = 200;

/// A single oracle price observation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OraclePrice {
    pub provider: Address,
    pub price: i128,
    pub confidence: i128,
    pub timestamp: u64,
}

/// Result of validating an oracle price against safety thresholds.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ValidationError {
    StalePrice,
    DeviationTooHigh,
    ConfidenceTooWide,
    InvalidPrice,
    NoValidPrices,
}

/// Emitted when a price is rejected by validation.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleValidationEvent {
    pub provider: Address,
    pub reason: Symbol,
    pub price: i128,
    pub timestamp: u64,
}

/// Returns true if the price timestamp is within the maximum allowed age.
pub fn is_fresh(price_timestamp: u64, now: u64) -> bool {
    now.saturating_sub(price_timestamp) <= MAX_PRICE_AGE
}

/// Validates a single oracle price against freshness, positivity, and
/// confidence interval constraints.
pub fn validate_price(
    env: &Env,
    price: &OraclePrice,
    now: u64,
) -> Result<(), ValidationError> {
    if price.price <= 0 {
        emit_validation_event(env, price, symbol_short!("invalid"));
        return Err(ValidationError::InvalidPrice);
    }

    if !is_fresh(price.timestamp, now) {
        emit_validation_event(env, price, symbol_short!("stale"));
        return Err(ValidationError::StalePrice);
    }

    if price.confidence < 0 {
        emit_validation_event(env, price, symbol_short!("conf"));
        return Err(ValidationError::ConfidenceTooWide);
    }

    // Confidence interval width must not exceed MAX_CONFIDENCE_BPS of price.
    let max_confidence = price.price.saturating_mul(MAX_CONFIDENCE_BPS as i128) / 10_000;
    if price.confidence > max_confidence {
        emit_validation_event(env, price, symbol_short!("conf"));
        return Err(ValidationError::ConfidenceTooWide);
    }

    Ok(())
}

/// Checks whether `new_price` deviates from `previous_price` by more than
/// `MAX_DEVIATION_BPS`. Returns true when the deviation is within bounds.
pub fn is_within_deviation(previous_price: i128, new_price: i128) -> bool {
    if previous_price <= 0 {
        return true;
    }
    let diff = if new_price >= previous_price {
        new_price - previous_price
    } else {
        previous_price - new_price
    };
    let max_diff = previous_price.saturating_mul(MAX_DEVIATION_BPS as i128) / 10_000;
    diff <= max_diff
}

/// Computes the median price from a non-empty list of prices.
/// Sorts a copy and returns the middle value (or average of two middle values).
pub fn median_price(prices: &Vec<i128>) -> Option<i128> {
    let len = prices.len();
    if len == 0 {
        return None;
    }

    let mut sorted: Vec<i128> = Vec::new(prices.env());
    for i in 0..len {
        sorted.push_back(prices.get(i).unwrap());
    }

    // Simple insertion sort to avoid extra dependencies.
    for i in 1..len {
        let key = sorted.get(i).unwrap();
        let mut j = i;
        while j > 0 && sorted.get(j - 1).unwrap() > key {
            let prev = sorted.get(j - 1).unwrap();
            sorted.set(j, prev);
            j -= 1;
        }
        sorted.set(j, key);
    }

    if len % 2 == 1 {
        Some(sorted.get(len / 2).unwrap())
    } else {
        let a = sorted.get(len / 2 - 1).unwrap();
        let b = sorted.get(len / 2).unwrap();
        Some((a + b) / 2)
    }
}

/// Aggregates multiple oracle prices into a single validated median price.
///
/// - Filters out stale, invalid, or low-confidence observations.
/// - Computes the median of the remaining prices.
/// - Rejects the result if it deviates too far from `previous_price`.
///
/// Returns `Err(ValidationError::NoValidPrices)` if no observation passes
/// validation, allowing callers to fall back to a backup provider or manual
/// override.
pub fn aggregate_prices(
    env: &Env,
    prices: &Vec<OraclePrice>,
    previous_price: i128,
    now: u64,
) -> Result<i128, ValidationError> {
    let mut valid: Vec<i128> = Vec::new(env);

    for i in 0..prices.len() {
        let p = prices.get(i).unwrap();
        if validate_price(env, &p, now).is_ok() {
            valid.push_back(p.price);
        }
    }

    let median = match median_price(&valid) {
        Some(m) => m,
        None => return Err(ValidationError::NoValidPrices),
    };

    if !is_within_deviation(previous_price, median) {
        env.events().publish(
            (symbol_short!("oracle"), symbol_short!("deviation")),
            OracleValidationEvent {
                provider: env.current_contract_address(),
                reason: symbol_short!("deviation"),
                price: median,
                timestamp: now,
            },
        );
        return Err(ValidationError::DeviationTooHigh);
    }

    Ok(median)
}

fn emit_validation_event(env: &Env, price: &OraclePrice, reason: Symbol) {
    env.events().publish(
        (symbol_short!("oracle"), symbol_short!("rejected")),
        OracleValidationEvent {
            provider: price.provider.clone(),
            reason,
            price: price.price,
            timestamp: price.timestamp,
        },
    );
}
