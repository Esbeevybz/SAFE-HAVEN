#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env, Map, Symbol, Vec};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum LendingError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    CollateralNotRegistered = 3,
    CollateralAlreadyRegistered = 4,
    InvalidLtv = 5,
    InvalidThreshold = 6,
    InvalidBonus = 7,
    NoPriceAvailable = 8,
    InsufficientCollateral = 9,
    PositionHealthy = 10,
    InvalidAmount = 11,
    NoDebt = 12,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollateralConfig {
    /// Loan-to-value ratio in basis points (e.g. 7500 = 75%).
    pub ltv_bps: u32,
    /// Liquidation threshold in basis points (e.g. 8000 = 80%).
    pub liquidation_threshold_bps: u32,
    /// Bonus paid to liquidators in basis points (e.g. 500 = 5%).
    pub liquidation_bonus_bps: u32,
    /// Dynamic LTV adjustment in basis points applied to market conditions.
    pub dynamic_ltv_adjustment_bps: i32,
    /// Whether this collateral type is enabled.
    pub enabled: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OraclePrice {
    pub oracle: Address,
    pub price: i128,
    pub timestamp: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    pub owner: Address,
    pub debt: i128,
    pub collateral: Map<Address, i128>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidationResult {
    pub collateral_seized: i128,
    pub debt_repaid: i128,
    pub bonus_paid: i128,
    pub remaining_debt: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketCondition {
    /// Market volatility in basis points; higher values reduce dynamic LTV.
    pub volatility_bps: u32,
    /// Liquidity score in basis points; higher values increase dynamic LTV.
    pub liquidity_bps: u32,
}

#[contract]
pub struct LendingContract;

#[contractimpl]
impl LendingContract {
    pub fn initialize(env: Env, admin: Address) {
        if env.storage().instance().has(&Symbol::new(&env, "admin")) {
            panic!("already initialized");
        }
        env.storage().instance().set(&Symbol::new(&env, "admin"), &admin);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "collaterals"), &Map::<Address, CollateralConfig>::new(&env));
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "positions"), &Map::<Address, Position>::new(&env));
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "oracles"), &Map::<Address, Vec<Address>>::new(&env));
    }

    pub fn register_collateral(
        env: Env,
        collateral: Address,
        ltv_bps: u32,
        liquidation_threshold_bps: u32,
        liquidation_bonus_bps: u32,
        dynamic_ltv_adjustment_bps: i32,
    ) -> Result<(), LendingError> {
        if ltv_bps == 0 || ltv_bps > 10_000 {
            return Err(LendingError::InvalidLtv);
        }
        if liquidation_threshold_bps == 0 || liquidation_threshold_bps > 10_000 {
            return Err(LendingError::InvalidThreshold);
        }
        if liquidation_threshold_bps < ltv_bps {
            return Err(LendingError::InvalidThreshold);
        }
        if liquidation_bonus_bps > 2_000 {
            return Err(LendingError::InvalidBonus);
        }

        let mut collaterals: Map<Address, CollateralConfig> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "collaterals"))
            .unwrap_or_else(|| Map::new(&env));

        if collaterals.contains_key(collateral.clone()) {
            return Err(LendingError::CollateralAlreadyRegistered);
        }

        collaterals.set(
            collateral,
            CollateralConfig {
                ltv_bps,
                liquidation_threshold_bps,
                liquidation_bonus_bps,
                dynamic_ltv_adjustment_bps,
                enabled: true,
            },
        );
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "collaterals"), &collaterals);
        Ok(())
    }

    pub fn set_collateral_enabled(env: Env, collateral: Address, enabled: bool) -> Result<(), LendingError> {
        let mut collaterals: Map<Address, CollateralConfig> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "collaterals"))
            .unwrap_or_else(|| Map::new(&env));
        let mut config = collaterals
            .get(collateral.clone())
            .ok_or(LendingError::CollateralNotRegistered)?;
        config.enabled = enabled;
        collaterals.set(collateral, config);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "collaterals"), &collaterals);
        Ok(())
    }

    pub fn set_oracles(env: Env, collateral: Address, oracles: Vec<Address>) {
        let mut oracle_map: Map<Address, Vec<Address>> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "oracles"))
            .unwrap_or_else(|| Map::new(&env));
        oracle_map.set(collateral, oracles);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "oracles"), &oracle_map);
    }

    pub fn set_oracle_price(env: Env, collateral: Address, oracle: Address, price: i128) {
        let key = (Symbol::new(&env, "price"), collateral, oracle);
        env.storage().instance().set(
            &key,
            &OraclePrice {
                oracle,
                price,
                timestamp: env.ledger().timestamp(),
            },
        );
    }

    pub fn get_collateral_price(env: Env, collateral: Address) -> Result<i128, LendingError> {
        let oracle_map: Map<Address, Vec<Address>> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "oracles"))
            .unwrap_or_else(|| Map::new(&env));
        let oracles = oracle_map
            .get(collateral.clone())
            .ok_or(LendingError::NoPriceAvailable)?;

        let mut total: i128 = 0;
        let mut count: i128 = 0;
        for oracle in oracles.iter() {
            let key = (Symbol::new(&env, "price"), collateral.clone(), oracle);
            if let Some(price) = env.storage().instance().get::<_, OraclePrice>(&key) {
                if price.price > 0 {
                    total += price.price;
                    count += 1;
                }
            }
        }
        if count == 0 {
            return Err(LendingError::NoPriceAvailable);
        }
        Ok(total / count)
    }

    pub fn effective_ltv_bps(
        env: Env,
        collateral: Address,
        market: MarketCondition,
    ) -> Result<u32, LendingError> {
        let collaterals: Map<Address, CollateralConfig> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "collaterals"))
            .unwrap_or_else(|| Map::new(&env));
        let config = collaterals
            .get(collateral)
            .ok_or(LendingError::CollateralNotRegistered)?;

        let mut ltv = config.ltv_bps as i64;
        ltv += config.dynamic_ltv_adjustment_bps as i64;
        ltv -= (market.volatility_bps as i64) / 2;
        ltv += (market.liquidity_bps as i64) / 4;

        if ltv < 0 {
            ltv = 0;
        }
        if ltv > config.liquidation_threshold_bps as i64 {
            ltv = config.liquidation_threshold_bps as i64;
        }
        Ok(ltv as u32)
    }

    pub fn deposit_collateral(
        env: Env,
        owner: Address,
        collateral: Address,
        amount: i128,
    ) -> Result<(), LendingError> {
        if amount <= 0 {
            return Err(LendingError::InvalidAmount);
        }
        let collaterals: Map<Address, CollateralConfig> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "collaterals"))
            .unwrap_or_else(|| Map::new(&env));
        let config = collaterals
            .get(collateral.clone())
            .ok_or(LendingError::CollateralNotRegistered)?;
        if !config.enabled {
            return Err(LendingError::CollateralNotRegistered);
        }

        let mut positions: Map<Address, Position> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "positions"))
            .unwrap_or_else(|| Map::new(&env));
        let mut position = positions.get(owner.clone()).unwrap_or(Position {
            owner: owner.clone(),
            debt: 0,
            collateral: Map::new(&env),
        });
        let current = position.collateral.get(collateral.clone()).unwrap_or(0);
        position.collateral.set(collateral, current + amount);
        positions.set(owner, position);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "positions"), &positions);
        Ok(())
    }

    pub fn borrow(
        env: Env,
        owner: Address,
        amount: i128,
        market: MarketCondition,
    ) -> Result<(), LendingError> {
        if amount <= 0 {
            return Err(LendingError::InvalidAmount);
        }
        let mut positions: Map<Address, Position> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "positions"))
            .unwrap_or_else(|| Map::new(&env));
        let mut position = positions.get(owner.clone()).ok_or(LendingError::InsufficientCollateral)?;
        position.debt += amount;

        let health = Self::health_factor_internal(&env, &position, &market)?;
        if health < 10_000 {
            return Err(LendingError::InsufficientCollateral);
        }

        positions.set(owner, position);
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "positions"), &positions);
        Ok(())
    }

    pub fn health_factor(
        env: Env,
        owner: Address,
        market: MarketCondition,
    ) -> Result<i128, LendingError> {
        let positions: Map<Address, Position> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "positions"))
            .unwrap_or_else(|| Map::new(&env));
        let position = positions.get(owner).ok_or(LendingError::InsufficientCollateral)?;
        Self::health_factor_internal(&env, &position, &market)
    }

    fn health_factor_internal(
        env: &Env,
        position: &Position,
        market: &MarketCondition,
    ) -> Result<i128, LendingError> {
        if position.debt == 0 {
            return Ok(i128::MAX);
        }
        let collaterals: Map<Address, CollateralConfig> = env
            .storage()
            .instance()
            .get(&Symbol::new(env, "collaterals"))
            .unwrap_or_else(|| Map::new(env));

        let mut weighted_value: i128 = 0;
        for (collateral, amount) in position.collateral.iter() {
            let config = collaterals
                .get(collateral.clone())
                .ok_or(LendingError::CollateralNotRegistered)?;
            let price = Self::get_collateral_price(env.clone(), collateral.clone())?;
            let value = amount * price;
            weighted_value += value * (config.liquidation_threshold_bps as i128) / 10_000;
        }

        Ok(weighted_value * 10_000 / position.debt)
    }

    pub fn liquidate(
        env: Env,
        liquidator: Address,
        owner: Address,
        collateral: Address,
        repay_amount: i128,
        market: MarketCondition,
    ) -> Result<LiquidationResult, LendingError> {
        if repay_amount <= 0 {
            return Err(LendingError::InvalidAmount);
        }
        let mut positions: Map<Address, Position> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "positions"))
            .unwrap_or_else(|| Map::new(&env));
        let mut position = positions.get(owner.clone()).ok_or(LendingError::NoDebt)?;
        if position.debt <= 0 {
            return Err(LendingError::NoDebt);
        }

        let health = Self::health_factor_internal(&env, &position, &market)?;
        if health >= 10_000 {
            return Err(LendingError::PositionHealthy);
        }

        let collaterals: Map<Address, CollateralConfig> = env
            .storage()
            .instance()
            .get(&Symbol::new(&env, "collaterals"))
            .unwrap_or_else(|| Map::new(&env));
        let config = collaterals
            .get(collateral.clone())
            .ok_or(LendingError::CollateralNotRegistered)?;

        let price = Self::get_collateral_price(env.clone(), collateral.clone())?;
        let available = position.collateral.get(collateral.clone()).unwrap_or(0);
        if available <= 0 {
            return Err(LendingError::InsufficientCollateral);
        }

        let repay = if repay_amount > position.debt {
            position.debt
        } else {
            repay_amount
        };

        let bonus_bps = config.liquidation_bonus_bps as i128;
        let debt_value = repay * price / 10_000;
        let seize_value = debt_value * (10_000 + bonus_bps) / 10_000;
        let mut seize_amount = seize_value / price;
        if seize_amount > available {
            seize_amount = available;
        }
        if seize_amount <= 0 {
            return Err(LendingError::InsufficientCollateral);
        }

        let bonus_paid = seize_amount * price * bonus_bps / 10_000;
        position.debt -= repay;
        position.collateral.set(collateral.clone(), available - seize_amount);

        positions.set(owner, position.clone());
        env.storage()
            .instance()
            .set(&Symbol::new(&env, "positions"), &positions);

        let _ = liquidator;

        Ok(LiquidationResult {
            collateral_seized: seize_amount,
            debt_repaid: repay,
            bonus_paid,
            remaining_debt: position.debt,
        })
    }
}
