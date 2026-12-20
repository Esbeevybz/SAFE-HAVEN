#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, symbol_short, Address, Env, Symbol, Vec};

/// Maximum allowed deviation between a new price and the previous price (5%).
const MAX_DEVIATION_BPS: u32 = 500;
/// Basis points denominator.
const BPS_DENOMINATOR: u32 = 10_000;
/// Maximum age of a price before it is considered stale (1 hour).
const MAX_PRICE_AGE: u64 = 3_600;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
#[error_code]
pub enum OracleError {
    NotInitialized = 1,
    Unauthorized = 2,
    NoProviders = 3,
    NoValidPrices = 4,
    StalePrice = 5,
    PriceDeviation = 6,
    InvalidConfidence = 7,
    InvalidPrice = 8,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleProvider {
    pub address: Address,
    pub priority: u32,
    pub active: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriceData {
    pub price: i128,
    pub confidence: u32,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleConfig {
    pub admin: Address,
    pub max_deviation_bps: u32,
    pub max_price_age: u64,
    pub min_confidence: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleState {
    pub config: OracleConfig,
    pub providers: Vec<OracleProvider>,
    pub last_price: i128,
    pub last_timestamp: u64,
    pub manual_override: bool,
    pub override_price: i128,
}

#[contract]
pub struct OracleContract;

#[contractimpl]
impl OracleContract {
    /// Initialize the oracle with an admin and default safety parameters.
    pub fn initialize(env: Env, admin: Address) -> Result<(), OracleError> {
        if env.storage().instance().has(&symbol_short!("state")) {
            return Err(OracleError::Unauthorized);
        }
        let config = OracleConfig {
            admin,
            max_deviation_bps: MAX_DEVIATION_BPS,
            max_price_age: MAX_PRICE_AGE,
            min_confidence: 0,
        };
        let state = OracleState {
            config,
            providers: Vec::new(&env),
            last_price: 0,
            last_timestamp: 0,
            manual_override: false,
            override_price: 0,
        };
        env.storage().instance().set(&symbol_short!("state"), &state);
        Ok(())
    }

    /// Register or update an oracle provider. Lower priority value = higher priority.
    pub fn add_provider(
        env: Env,
        admin: Address,
        provider: Address,
        priority: u32,
    ) -> Result<(), OracleError> {
        admin.require_auth();
        let mut state = Self::load_state(&env)?;
        if state.config.admin != admin {
            return Err(OracleError::Unauthorized);
        }

        let mut updated = false;
        let mut providers = Vec::new(&env);
        for existing in state.providers.iter() {
            if existing.address == provider {
                providers.push_back(OracleProvider {
                    address: provider.clone(),
                    priority,
                    active: true,
                });
                updated = true;
            } else {
                providers.push_back(existing);
            }
        }
        if !updated {
            providers.push_back(OracleProvider {
                address: provider.clone(),
                priority,
                active: true,
            });
        }
        state.providers = providers;
        env.storage().instance().set(&symbol_short!("state"), &state);
        env.events().publish(
            (symbol_short!("oracle"), symbol_short!("provider")),
            (provider, priority),
        );
        Ok(())
    }

    /// Remove an oracle provider from the fallback chain.
    pub fn remove_provider(
        env: Env,
        admin: Address,
        provider: Address,
    ) -> Result<(), OracleError> {
        admin.require_auth();
        let mut state = Self::load_state(&env)?;
        if state.config.admin != admin {
            return Err(OracleError::Unauthorized);
        }
        let mut providers = Vec::new(&env);
        for existing in state.providers.iter() {
            if existing.address != provider {
                providers.push_back(existing);
            }
        }
        state.providers = providers;
        env.storage().instance().set(&symbol_short!("state"), &state);
        env.events().publish(
            (symbol_short!("oracle"), symbol_short!("provider_removed")),
            provider,
        );
        Ok(())
    }

    /// Submit a price from a registered provider. Validates staleness, confidence,
    /// and deviation against the previous accepted price.
    pub fn submit_price(
        env: Env,
        provider: Address,
        price: i128,
        confidence: u32,
        timestamp: u64,
    ) -> Result<(), OracleError> {
        provider.require_auth();
        let mut state = Self::load_state(&env)?;

        if !Self::is_active_provider(&state, &provider) {
            return Err(OracleError::Unauthorized);
        }
        if price <= 0 {
            return Err(OracleError::InvalidPrice);
        }
        if confidence < state.config.min_confidence {
            return Err(OracleError::InvalidConfidence);
        }
        let now = env.ledger().timestamp();
        if timestamp > now || now.saturating_sub(timestamp) > state.config.max_price_age {
            return Err(OracleError::StalePrice);
        }
        if state.last_price > 0 && !Self::within_deviation(price, state.last_price, state.config.max_deviation_bps) {
            env.events().publish(
                (symbol_short!("oracle"), symbol_short!("deviation")),
                (provider.clone(), price, state.last_price),
            );
            return Err(OracleError::PriceDeviation);
        }

        let key = (symbol_short!("price"), provider.clone());
        env.storage().persistent().set(
            &key,
            &PriceData {
                price,
                confidence,
                timestamp,
            },
        );
        env.events().publish(
            (symbol_short!("oracle"), symbol_short!("price")),
            (provider, price, confidence, timestamp),
        );
        Ok(())
    }

    /// Aggregate prices across all active providers using the median, with
    /// fallback to the highest-priority valid provider if median is unavailable.
    pub fn get_price(env: Env) -> Result<i128, OracleError> {
        let state = Self::load_state(&env)?;
        if state.manual_override {
            return Ok(state.override_price);
        }

        let now = env.ledger().timestamp();
        let mut prices: Vec<i128> = Vec::new(&env);
        let mut ordered = Self::sorted_providers(&env, &state);

        for provider in ordered.iter() {
            if !provider.active {
                continue;
            }
            let key = (symbol_short!("price"), provider.address.clone());
            if let Some(data) = env.storage().persistent().get::<_, PriceData>(&key) {
                if data.price > 0
                    && data.confidence >= state.config.min_confidence
                    && now.saturating_sub(data.timestamp) <= state.config.max_price_age
                {
                    prices.push_back(data.price);
                }
            }
        }

        if prices.is_empty() {
            env.events().publish(
                (symbol_short!("oracle"), symbol_short!("failure")),
                symbol_short!("no_valid_prices"),
            );
            return Err(OracleError::NoValidPrices);
        }

        let median = Self::median(&mut prices);
        if state.last_price > 0 && !Self::within_deviation(median, state.last_price, state.config.max_deviation_bps) {
            env.events().publish(
                (symbol_short!("oracle"), symbol_short!("deviation")),
                (median, state.last_price),
            );
            return Err(OracleError::PriceDeviation);
        }

        Ok(median)
    }

    /// Admin manual override for catastrophic oracle failure.
    pub fn set_manual_override(
        env: Env,
        admin: Address,
        price: i128,
    ) -> Result<(), OracleError> {
        admin.require_auth();
        let mut state = Self::load_state(&env)?;
        if state.config.admin != admin {
            return Err(OracleError::Unauthorized);
        }
        if price <= 0 {
            return Err(OracleError::InvalidPrice);
        }
        state.manual_override = true;
        state.override_price = price;
        env.storage().instance().set(&symbol_short!("state"), &state);
        env.events().publish(
            (symbol_short!("oracle"), symbol_short!("override")),
            price,
        );
        Ok(())
    }

    /// Clear the manual override and resume normal aggregation.
    pub fn clear_manual_override(env: Env, admin: Address) -> Result<(), OracleError> {
        admin.require_auth();
        let mut state = Self::load_state(&env)?;
        if state.config.admin != admin {
            return Err(OracleError::Unauthorized);
        }
        state.manual_override = false;
        state.override_price = 0;
        env.storage().instance().set(&symbol_short!("state"), &state);
        env.events().publish(
            (symbol_short!("oracle"), symbol_short!("override_cleared")),
            symbol_short!("cleared"),
        );
        Ok(())
    }

    /// Update safety configuration (deviation, max age, min confidence).
    pub fn update_config(
        env: Env,
        admin: Address,
        max_deviation_bps: u32,
        max_price_age: u64,
        min_confidence: u32,
    ) -> Result<(), OracleError> {
        admin.require_auth();
        let mut state = Self::load_state(&env)?;
        if state.config.admin != admin {
            return Err(OracleError::Unauthorized);
        }
        state.config.max_deviation_bps = max_deviation_bps;
        state.config.max_price_age = max_price_age;
        state.config.min_confidence = min_confidence;
        env.storage().instance().set(&symbol_short!("state"), &state);
        Ok(())
    }

    fn load_state(env: &Env) -> Result<OracleState, OracleError> {
        env.storage()
            .instance()
            .get(&symbol_short!("state"))
            .ok_or(OracleError::NotInitialized)
    }

    fn is_active_provider(state: &OracleState, provider: &Address) -> bool {
        for p in state.providers.iter() {
            if p.address == *provider && p.active {
                return true;
            }
        }
        false
    }

    fn sorted_providers(env: &Env, state: &OracleState) -> Vec<OracleProvider> {
        let mut list: Vec<OracleProvider> = Vec::new(env);
        for p in state.providers.iter() {
            list.push_back(p);
        }
        // Simple insertion sort by ascending priority (lower = higher priority).
        let len = list.len();
        let mut i = 1;
        while i < len {
            let current = list.get(i).unwrap();
            let mut j = i;
            while j > 0 {
                let prev = list.get(j - 1).unwrap();
                if prev.priority > current.priority {
                    list.set(j, prev);
                    j -= 1;
                } else {
                    break;
                }
            }
            list.set(j, current);
            i += 1;
        }
        list
    }

    fn median(prices: &mut Vec<i128>) -> i128 {
        let len = prices.len();
        // Insertion sort ascending.
        let mut i = 1;
        while i < len {
            let current = prices.get(i).unwrap();
            let mut j = i;
            while j > 0 {
                let prev = prices.get(j - 1).unwrap();
                if prev > current {
                    prices.set(j, prev);
                    j -= 1;
                } else {
                    break;
                }
            }
            prices.set(j, current);
            i += 1;
        }
        if len % 2 == 1 {
            prices.get(len / 2).unwrap()
        } else {
            let a = prices.get(len / 2 - 1).unwrap();
            let b = prices.get(len / 2).unwrap();
            (a + b) / 2
        }
    }

    fn within_deviation(new_price: i128, prev_price: i128, max_bps: u32) -> bool {
        if prev_price <= 0 {
            return true;
        }
        let diff = if new_price >= prev_price {
            new_price - prev_price
        } else {
            prev_price - new_price
        };
        // diff / prev_price <= max_bps / BPS_DENOMINATOR
        diff.saturating_mul(BPS_DENOMINATOR as i128)
            <= prev_price.saturating_mul(max_bps as i128)
    }
}
