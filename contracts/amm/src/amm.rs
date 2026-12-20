//! Constant-product Automated Market Maker (AMM) for internal asset swaps.
//!
//! Implements the x*y=k invariant with per-pair liquidity pools, slippage
//! protection, LP share tracking, swap-fee distribution, a reserve-based price
//! oracle, impermanent-loss tracking, and flash swaps with callback verification.

use std::collections::HashMap;

/// Basis points denominator (100% = 10_000 bps).
pub const BPS_DENOMINATOR: u128 = 10_000;
/// Default swap fee: 0.3% (30 bps).
pub const DEFAULT_SWAP_FEE_BPS: u128 = 30;
/// Portion of the swap fee routed to the protocol (rest goes to LPs).
pub const PROTOCOL_FEE_SHARE_BPS: u128 = 1_000; // 10% of the fee

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmmError {
    PoolNotFound,
    PoolAlreadyExists,
    InvalidAmount,
    InsufficientLiquidity,
    SlippageExceeded,
    InsufficientLpShares,
    FlashSwapNotRepaid,
    CallbackFailed,
    InvalidFee,
}

/// A single constant-product liquidity pool for a trading pair.
#[derive(Debug, Clone)]
pub struct Pool {
    pub reserve_a: u128,
    pub reserve_b: u128,
    pub total_lp_shares: u128,
    /// Accumulated protocol fees per asset (not claimable by LPs).
    pub protocol_fee_a: u128,
    pub protocol_fee_b: u128,
    /// Initial reserve ratio used to track impermanent loss for LPs.
    pub initial_ratio_a: u128,
    pub initial_ratio_b: u128,
}

impl Pool {
    fn new(amount_a: u128, amount_b: u128) -> Self {
        let shares = Self::initial_shares(amount_a, amount_b);
        Pool {
            reserve_a: amount_a,
            reserve_b: amount_b,
            total_lp_shares: shares,
            protocol_fee_a: 0,
            protocol_fee_b: 0,
            initial_ratio_a: amount_a,
            initial_ratio_b: amount_b,
        }
    }

    /// Geometric-mean style initial share count (sqrt(a*b)).
    fn initial_shares(amount_a: u128, amount_b: u128) -> u128 {
        isqrt(amount_a.saturating_mul(amount_b))
    }

    /// Constant product invariant k = x * y.
    pub fn invariant(&self) -> u128 {
        self.reserve_a.saturating_mul(self.reserve_b)
    }

    /// LP share of the pool proportional to the smaller reserve ratio.
    pub fn lp_share_for(&self, amount_a: u128, amount_b: u128) -> u128 {
        if self.total_lp_shares == 0 {
            return Self::initial_shares(amount_a, amount_b);
        }
        let share_a = amount_a.saturating_mul(self.total_lp_shares) / self.reserve_a.max(1);
        let share_b = amount_b.saturating_mul(self.total_lp_shares) / self.reserve_b.max(1);
        share_a.min(share_b)
    }

    /// Impermanent loss in basis points relative to the initial reserve ratio.
    /// Returns 0 when the pool ratio is unchanged.
    pub fn impermanent_loss_bps(&self) -> u128 {
        if self.initial_ratio_a == 0 || self.initial_ratio_b == 0 {
            return 0;
        }
        let current = self.reserve_a.saturating_mul(self.initial_ratio_b);
        let initial = self.initial_ratio_a.saturating_mul(self.reserve_b);
        if current >= initial {
            (current - initial).saturating_mul(BPS_DENOMINATOR) / initial.max(1)
        } else {
            (initial - current).saturating_mul(BPS_DENOMINATOR) / initial.max(1)
        }
    }
}

/// Result of a swap quote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub amount_out: u128,
    pub fee: u128,
    pub price_impact_bps: u128,
}

/// Result of executing a swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapResult {
    pub amount_in: u128,
    pub amount_out: u128,
    pub fee: u128,
    pub lp_fee: u128,
    pub protocol_fee: u128,
}

/// Callback invoked during a flash swap; must return `true` when the loan is
/// repaid (principal + fee) before the transaction settles.
pub type FlashSwapCallback<'a> = &'a mut dyn FnMut(&Pool, u128, bool) -> bool;

/// The AMM engine managing all trading pairs.
pub struct Amm {
    pools: HashMap<(String, String), Pool>,
    fee_bps: u128,
}

impl Amm {
    pub fn new() -> Self {
        Amm {
            pools: HashMap::new(),
            fee_bps: DEFAULT_SWAP_FEE_BPS,
        }
    }

    pub fn with_fee(fee_bps: u128) -> Result<Self, AmmError> {
        if fee_bps >= BPS_DENOMINATOR {
            return Err(AmmError::InvalidFee);
        }
        Ok(Amm {
            pools: HashMap::new(),
            fee_bps,
        })
    }

    fn pair_key(a: &str, b: &str) -> (String, String) {
        if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        }
    }

    /// Create a new liquidity pool for a trading pair.
    pub fn create_pool(
        &mut self,
        asset_a: &str,
        asset_b: &str,
        amount_a: u128,
        amount_b: u128,
    ) -> Result<u128, AmmError> {
        if amount_a == 0 || amount_b == 0 {
            return Err(AmmError::InvalidAmount);
        }
        let key = Self::pair_key(asset_a, asset_b);
        if self.pools.contains_key(&key) {
            return Err(AmmError::PoolAlreadyExists);
        }
        let pool = Pool::new(amount_a, amount_b);
        let shares = pool.total_lp_shares;
        self.pools.insert(key, pool);
        Ok(shares)
    }

    /// Add liquidity to an existing pool, minting LP shares.
    pub fn add_liquidity(
        &mut self,
        asset_a: &str,
        asset_b: &str,
        amount_a: u128,
        amount_b: u128,
    ) -> Result<u128, AmmError> {
        if amount_a == 0 || amount_b == 0 {
            return Err(AmmError::InvalidAmount);
        }
        let key = Self::pair_key(asset_a, asset_b);
        let pool = self.pools.get_mut(&key).ok_or(AmmError::PoolNotFound)?;
        let shares = pool.lp_share_for(amount_a, amount_b);
        if shares == 0 {
            return Err(AmmError::InvalidAmount);
        }
        pool.reserve_a = pool.reserve_a.saturating_add(amount_a);
        pool.reserve_b = pool.reserve_b.saturating_add(amount_b);
        pool.total_lp_shares = pool.total_lp_shares.saturating_add(shares);
        Ok(shares)
    }

    /// Remove liquidity, burning LP shares and returning proportional reserves.
    pub fn remove_liquidity(
        &mut self,
        asset_a: &str,
        asset_b: &str,
        shares: u128,
    ) -> Result<(u128, u128), AmmError> {
        if shares == 0 {
            return Err(AmmError::InvalidAmount);
        }
        let key = Self::pair_key(asset_a, asset_b);
        let pool = self.pools.get_mut(&key).ok_or(AmmError::PoolNotFound)?;
        if shares > pool.total_lp_shares {
            return Err(AmmError::InsufficientLpShares);
        }
        let out_a = shares.saturating_mul(pool.reserve_a) / pool.total_lp_shares;
        let out_b = shares.saturating_mul(pool.reserve_b) / pool.total_lp_shares;
        pool.reserve_a -= out_a;
        pool.reserve_b -= out_b;
        pool.total_lp_shares -= shares;
        Ok((out_a, out_b))
    }

    /// Quote a swap using the constant-product formula with fee and price impact.
    pub fn quote(
        &self,
        asset_in: &str,
        asset_out: &str,
        amount_in: u128,
    ) -> Result<Quote, AmmError> {
        if amount_in == 0 {
            return Err(AmmError::InvalidAmount);
        }
        let key = Self::pair_key(asset_in, asset_out);
        let pool = self.pools.get(&key).ok_or(AmmError::PoolNotFound)?;
        let (reserve_in, reserve_out) = if asset_in <= asset_out {
            (pool.reserve_a, pool.reserve_b)
        } else {
            (pool.reserve_b, pool.reserve_a)
        };
        if reserve_in == 0 || reserve_out == 0 {
            return Err(AmmError::InsufficientLiquidity);
        }
        let fee = amount_in.saturating_mul(self.fee_bps) / BPS_DENOMINATOR;
        let amount_in_after_fee = amount_in - fee;
        // x*y = k => amount_out = (reserve_out * amount_in_after_fee) / (reserve_in + amount_in_after_fee)
        let amount_out = reserve_out
            .saturating_mul(amount_in_after_fee)
            / reserve_in.saturating_add(amount_in_after_fee);
        if amount_out == 0 || amount_out >= reserve_out {
            return Err(AmmError::InsufficientLiquidity);
        }
        // Price impact relative to the spot price before the trade.
        let spot_out = reserve_out.saturating_mul(amount_in) / reserve_in.max(1);
        let price_impact_bps = if spot_out > amount_out {
            (spot_out - amount_out).saturating_mul(BPS_DENOMINATOR) / spot_out.max(1)
        } else {
            0
        };
        Ok(Quote {
            amount_out,
            fee,
            price_impact_bps,
        })
    }

    /// Execute a swap with slippage protection via `min_amount_out`.
    pub fn swap(
        &mut self,
        asset_in: &str,
        asset_out: &str,
        amount_in: u128,
        min_amount_out: u128,
    ) -> Result<SwapResult, AmmError> {
        let quote = self.quote(asset_in, asset_out, amount_in)?;
        if quote.amount_out < min_amount_out {
            return Err(AmmError::SlippageExceeded);
        }
        let key = Self::pair_key(asset_in, asset_out);
        let pool = self.pools.get_mut(&key).ok_or(AmmError::PoolNotFound)?;
        let protocol_fee = quote.fee.saturating_mul(PROTOCOL_FEE_SHARE_BPS) / BPS_DENOMINATOR;
        let lp_fee = quote.fee - protocol_fee;

        if asset_in <= asset_out {
            pool.reserve_a = pool.reserve_a.saturating_add(amount_in);
            pool.reserve_b -= quote.amount_out;
            pool.protocol_fee_a = pool.protocol_fee_a.saturating_add(protocol_fee);
        } else {
            pool.reserve_b = pool.reserve_b.saturating_add(amount_in);
            pool.reserve_a -= quote.amount_out;
            pool.protocol_fee_b = pool.protocol_fee_b.saturating_add(protocol_fee);
        }
        // LP fee stays in the reserves, increasing the value of each LP share.
        Ok(SwapResult {
            amount_in,
            amount_out: quote.amount_out,
            fee: quote.fee,
            lp_fee,
            protocol_fee,
        })
    }

    /// Price oracle: marginal price of `asset_out` per unit of `asset_in`,
    /// scaled by `PRICE_SCALE` (1e6) to preserve precision.
    pub fn price(&self, asset_in: &str, asset_out: &str) -> Result<u128, AmmError> {
        let key = Self::pair_key(asset_in, asset_out);
        let pool = self.pools.get(&key).ok_or(AmmError::PoolNotFound)?;
        let (reserve_in, reserve_out) = if asset_in <= asset_out {
            (pool.reserve_a, pool.reserve_b)
        } else {
            (pool.reserve_b, pool.reserve_a)
        };
        if reserve_in == 0 {
            return Err(AmmError::InsufficientLiquidity);
        }
        Ok(reserve_out.saturating_mul(1_000_000) / reserve_in)
    }

    /// Flash swap: lend `amount_out` of `asset_out` and require the borrower to
    /// repay `amount_in` of `asset_in` (plus fee) inside the callback.
    pub fn flash_swap(
        &mut self,
        asset_in: &str,
        asset_out: &str,
        amount_out: u128,
        callback: FlashSwapCallback,
    ) -> Result<SwapResult, AmmError> {
        if amount_out == 0 {
            return Err(AmmError::InvalidAmount);
        }
        let key = Self::pair_key(asset_in, asset_out);
        let pool = self.pools.get(&key).ok_or(AmmError::PoolNotFound)?;
        let (reserve_in, reserve_out) = if asset_in <= asset_out {
            (pool.reserve_a, pool.reserve_b)
        } else {
            (pool.reserve_b, pool.reserve_a)
        };
        if amount_out >= reserve_out {
            return Err(AmmError::InsufficientLiquidity);
        }
        // Required input to keep k constant after lending amount_out.
        let amount_in = (reserve_in.saturating_mul(amount_out)
            / reserve_out.saturating_sub(amount_out))
            .saturating_add(1);
        let fee = amount_in.saturating_mul(self.fee_bps) / BPS_DENOMINATOR;
        let required_in = amount_in.saturating_add(fee);

        // Verify repayment via callback before mutating state.
        let repaid = callback(pool, required_in, asset_in <= asset_out);
        if !repaid {
            return Err(AmmError::FlashSwapNotRepaid);
        }

        let pool = self.pools.get_mut(&key).ok_or(AmmError::PoolNotFound)?;
        let protocol_fee = fee.saturating_mul(PROTOCOL_FEE_SHARE_BPS) / BPS_DENOMINATOR;
        let lp_fee = fee - protocol_fee;
        if asset_in <= asset_out {
            pool.reserve_a = pool.reserve_a.saturating_add(required_in);
            pool.reserve_b -= amount_out;
            pool.protocol_fee_a = pool.protocol_fee_a.saturating_add(protocol_fee);
        } else {
            pool.reserve_b = pool.reserve_b.saturating_add(required_in);
            pool.reserve_a -= amount_out;
            pool.protocol_fee_b = pool.protocol_fee_b.saturating_add(protocol_fee);
        }
        Ok(SwapResult {
            amount_in: required_in,
            amount_out,
            fee,
            lp_fee,
            protocol_fee,
        })
    }

    /// Read-only access to a pool for inspection / oracle consumers.
    pub fn get_pool(&self, asset_a: &str, asset_b: &str) -> Option<&Pool> {
        self.pools.get(&Self::pair_key(asset_a, asset_b))
    }
}

impl Default for Amm {
    fn default() -> Self {
        Self::new()
    }
}

/// Integer square root (floor) for u128, used for initial LP share minting.
fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_product_swap() {
        let mut amm = Amm::new();
        amm.create_pool("A", "B", 1_000, 1_000).unwrap();
        let res = amm.swap("A", "B", 100, 0).unwrap();
        // fee = 0.3 -> 0.3% of 100 = 0 (integer), amount_out = 1000*100/1100 = 90
        assert_eq!(res.amount_out, 90);
        let pool = amm.get_pool("A", "B").unwrap();
        assert!(pool.invariant() >= 1_000 * 1_000);
    }

    #[test]
    fn slippage_protection() {
        let mut amm = Amm::new();
        amm.create_pool("A", "B", 1_000, 1_000).unwrap();
        let err = amm.swap("A", "B", 100, 1_000).unwrap_err();
        assert_eq!(err, AmmError::SlippageExceeded);
    }

    #[test]
    fn lp_shares_and_removal() {
        let mut amm = Amm::new();
        let shares = amm.create_pool("A", "B", 1_000, 1_000).unwrap();
        assert_eq!(shares, 1_000);
        let (a, b) = amm.remove_liquidity("A", "B", shares).unwrap();
        assert_eq!((a, b), (1_000, 1_000));
    }

    #[test]
    fn flash_swap_requires_repayment() {
        let mut amm = Amm::new();
        amm.create_pool("A", "B", 1_000, 1_000).unwrap();
        let mut cb = |_pool: &Pool, _required: u128, _a_in: bool| false;
        let err = amm.flash_swap("A", "B", 100, &mut cb).unwrap_err();
        assert_eq!(err, AmmError::FlashSwapNotRepaid);
    }

    #[test]
    fn price_oracle() {
        let mut amm = Amm::new();
        amm.create_pool("A", "B", 1_000, 2_000).unwrap();
        assert_eq!(amm.price("A", "B").unwrap(), 2_000_000);
    }
}
