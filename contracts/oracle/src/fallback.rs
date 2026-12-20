//! Advanced oracle integration with multi-provider fallback, median aggregation,
//! deviation detection, confidence validation, and stale price handling.

use soroban_sdk::{contracterror, contracttype, Address, Env, Symbol, Vec};

/// Maximum allowed deviation between a new price and the previous price (5%).
const MAX_DEVIATION_BPS: u32 = 500;
/// Basis points denominator.
const BPS_DENOMINATOR: u32 = 10_000;
/// Maximum age of a price before it is considered stale (seconds).
const MAX_PRICE_AGE: u64 = 300;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
#[error("oracle error")]
pub enum OracleError {
    NoProviders = 1,
    AllProvidersFailed = 2,
    StalePrice = 3,
    PriceDeviation = 4,
    InvalidConfidence = 5,
    InvalidPrice = 6,
    Unauthorized = 7,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OraclePrice {
    pub price: i128,
    pub confidence: u32,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleConfig {
    pub max_deviation_bps: u32,
    pub max_price_age: u64,
    pub min_confidence: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleState {
    pub last_price: i128,
    pub last_timestamp: u64,
    pub manual_override: bool,
    pub override_price: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OracleEvent {
    PriceUpdated(i128, u64),
    FallbackUsed(u32),
    DeviationDetected(i128, i128),
    StalePriceDetected(u64),
    ManualOverrideSet(i128),
    ManualOverrideCleared,
    AllProvidersFailed,
}

fn emit(env: &Env, event: OracleEvent) {
    env.events().publish((Symbol::new(env, "oracle"),), event);
}

/// Returns the configured oracle settings, falling back to defaults.
pub fn get_config(env: &Env) -> OracleConfig {
    env.storage()
        .instance()
        .get(&Symbol::new(env, "oracle_cfg"))
        .unwrap_or(OracleConfig {
            max_deviation_bps: MAX_DEVIATION_BPS,
            max_price_age: MAX_PRICE_AGE,
            min_confidence: 0,
        })
}

pub fn set_config(env: &Env, config: OracleConfig) {
    env.storage()
        .instance()
        .set(&Symbol::new(env, "oracle_cfg"), &config);
}

pub fn get_state(env: &Env) -> OracleState {
    env.storage()
        .instance()
        .get(&Symbol::new(env, "oracle_state"))
        .unwrap_or(OracleState {
            last_price: 0,
            last_timestamp: 0,
            manual_override: false,
            override_price: 0,
        })
}

fn save_state(env: &Env, state: &OracleState) {
    env.storage()
        .instance()
        .set(&Symbol::new(env, "oracle_state"), state);
}

/// Validates a single oracle response for staleness, confidence, and sanity.
pub fn validate_response(
    env: &Env,
    response: &OraclePrice,
    config: &OracleConfig,
) -> Result<(), OracleError> {
    if response.price <= 0 {
        return Err(OracleError::InvalidPrice);
    }
    if response.confidence < config.min_confidence {
        return Err(OracleError::InvalidConfidence);
    }
    let now = env.ledger().timestamp();
    if now.saturating_sub(response.timestamp) > config.max_price_age {
        emit(env, OracleEvent::StalePriceDetected(response.timestamp));
        return Err(OracleError::StalePrice);
    }
    Ok(())
}

/// Computes the median price from a set of validated responses.
pub fn median_price(mut prices: Vec<i128>) -> Result<i128, OracleError> {
    let len = prices.len();
    if len == 0 {
        return Err(OracleError::NoProviders);
    }
    // Simple insertion sort (provider counts are small).
    for i in 1..len {
        let key = prices.get(i).unwrap();
        let mut j = i;
        while j > 0 && prices.get(j - 1).unwrap() > key {
            let prev = prices.get(j - 1).unwrap();
            prices.set(j, prev);
            j -= 1;
        }
        prices.set(j, key);
    }
    if len % 2 == 1 {
        Ok(prices.get(len / 2).unwrap())
    } else {
        let a = prices.get(len / 2 - 1).unwrap();
        let b = prices.get(len / 2).unwrap();
        Ok((a + b) / 2)
    }
}

/// Checks whether `new_price` deviates from `previous` beyond the allowed bps.
pub fn check_deviation(
    env: &Env,
    previous: i128,
    new_price: i128,
    max_deviation_bps: u32,
) -> Result<(), OracleError> {
    if previous <= 0 {
        return Ok(());
    }
    let diff = if new_price >= previous {
        new_price - previous
    } else {
        previous - new_price
    };
    let allowed = previous
        .checked_mul(max_deviation_bps as i128)
        .unwrap_or(i128::MAX)
        / BPS_DENOMINATOR as i128;
    if diff > allowed {
        emit(env, OracleEvent::DeviationDetected(previous, new_price));
        return Err(OracleError::PriceDeviation);
    }
    Ok(())
}

/// Fetches a price by walking the provider fallback chain.
///
/// `providers` is ordered primary-first. Each provider is queried via the
/// supplied closure; the first valid response is returned. If all providers
/// fail, an error is returned and an event is emitted.
pub fn fetch_with_fallback<F>(
    env: &Env,
    providers: &Vec<Address>,
    config: &OracleConfig,
    mut query: F,
) -> Result<(OraclePrice, u32), OracleError>
where
    F: FnMut(&Address) -> Option<OraclePrice>,
{
    if providers.len() == 0 {
        return Err(OracleError::NoProviders);
    }
    for i in 0..providers.len() {
        let provider = providers.get(i).unwrap();
        if let Some(response) = query(&provider) {
            if validate_response(env, &response, config).is_ok() {
                if i > 0 {
                    emit(env, OracleEvent::FallbackUsed(i));
                }
                return Ok((response, i));
            }
        }
    }
    emit(env, OracleEvent::AllProvidersFailed);
    Err(OracleError::AllProvidersFailed)
}

/// Aggregates multiple provider responses into a median price and validates
/// deviation against the previously stored price.
pub fn aggregate_prices(
    env: &Env,
    responses: &Vec<OraclePrice>,
    config: &OracleConfig,
) -> Result<i128, OracleError> {
    let mut valid_prices: Vec<i128> = Vec::new(env);
    for i in 0..responses.len() {
        let r = responses.get(i).unwrap();
        if validate_response(env, &r, config).is_ok() {
            valid_prices.push_back(r.price);
        }
    }
    if valid_prices.len() == 0 {
        emit(env, OracleEvent::AllProvidersFailed);
        return Err(OracleError::AllProvidersFailed);
    }
    let median = median_price(valid_prices)?;
    let state = get_state(env);
    check_deviation(env, state.last_price, median, config.max_deviation_bps)?;
    Ok(median)
}

/// Records a validated price into state and emits an update event.
pub fn record_price(env: &Env, price: i128) -> Result<(), OracleError> {
    let mut state = get_state(env);
    state.last_price = price;
    state.last_timestamp = env.ledger().timestamp();
    save_state(env, &state);
    emit(env, OracleEvent::PriceUpdated(price, state.last_timestamp));
    Ok(())
}

/// Sets a manual override price for recovery when all oracles fail.
pub fn set_manual_override(env: &Env, price: i128) -> Result<(), OracleError> {
    if price <= 0 {
        return Err(OracleError::InvalidPrice);
    }
    let mut state = get_state(env);
    state.manual_override = true;
    state.override_price = price;
    state.last_price = price;
    state.last_timestamp = env.ledger().timestamp();
    save_state(env, &state);
    emit(env, OracleEvent::ManualOverrideSet(price));
    Ok(())
}

/// Clears the manual override, returning control to oracle providers.
pub fn clear_manual_override(env: &Env) {
    let mut state = get_state(env);
    state.manual_override = false;
    state.override_price = 0;
    save_state(env, &state);
    emit(env, OracleEvent::ManualOverrideCleared);
}

/// Returns the current effective price, honoring manual override if active.
pub fn current_price(env: &Env) -> Result<i128, OracleError> {
    let state = get_state(env);
    if state.manual_override {
        return Ok(state.override_price);
    }
    if state.last_price <= 0 {
        return Err(OracleError::NoProviders);
    }
    let config = get_config(env);
    let now = env.ledger().timestamp();
    if now.saturating_sub(state.last_timestamp) > config.max_price_age {
        emit(env, OracleEvent::StalePriceDetected(state.last_timestamp));
        return Err(OracleError::StalePrice);
    }
    Ok(state.last_price)
}
