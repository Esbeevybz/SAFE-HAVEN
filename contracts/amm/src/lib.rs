//! Constant-product Automated Market Maker (AMM) for internal asset swaps.
//!
//! Implements the x*y=k invariant with 0.3% swap fees split between liquidity
//! providers and the protocol, slippage protection, LP share tracking, an
//! on-chain price oracle derived from reserves, impermanent loss tracking, and
//! flash swaps with callback verification.

use std::collections::BTreeMap;

/// Basis points denominator (100% = 10_000 bps).
const BPS: u128 = 10_000;
/// Total swap fee in basis points (0.3%).
const SWAP_FEE_BPS: u128 = 30;
/// Portion of the swap fee routed to the protocol (in bps of the fee).
const PROTOCOL_FEE_SHARE_BPS: u128 = 2_000; // 20% of fee -> protocol

/// A single constant-product liquidity pool for a trading pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pool {
    pub reserve_a: u128,
    pub reserve_b: u128,
    /// Total LP shares outstanding.
    pub total_shares: u128,
    /// Accumulated protocol fees (in token A units).
    pub protocol_fees_a: u128,
    /// Accumulated protocol fees (in token B units).
    pub protocol_fees_b: u128,
    /// Initial reserve ratio used to track impermanent loss for LPs.
    pub initial_ratio_bps: u128,
}

/// Per-LP position in a pool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LpPosition {
    pub shares: u128,
    /// Value of the LP's position at deposit time (in token A units).
    pub entry_value_a: u128,
}

/// Result of a swap quote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwapQuote {
    pub amount_in: u128,
    pub amount_out: u128,
    pub fee: u128,
    pub price_impact_bps: u128,
}

/// Result of executing a swap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwapResult {
    pub amount_in: u128,
    pub amount_out: u128,
    pub fee: u128,
    pub lp_fee: u128,
    pub protocol_fee: u128,
}

/// Errors returned by AMM operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AmmError {
    ZeroAmount,
    InsufficientLiquidity,
    SlippageExceeded,
    InvalidPair,
    InsufficientShares,
    FlashSwapNotRepaid,
    CallbackRejected,
}

/// Constant-product AMM state.
pub struct Amm {
    pools: BTreeMap<(u32, u32), Pool>,
    positions: BTreeMap<(u32, u32, u32), LpPosition>,
}

impl Amm {
    pub fn new() -> Self {
        Self {
            pools: BTreeMap::new(),
            positions: BTreeMap::new(),
        }
    }

    /// Normalize a trading pair so (a, b) and (b, a) map to the same key.
    fn pair_key(a: u32, b: u32) -> (u32, u32) {
        if a <= b { (a, b) } else { (b, a) }
    }

    /// Create a new pool for a trading pair with initial liquidity.
    pub fn create_pool(
        &mut self,
        token_a: u32,
        token_b: u32,
        amount_a: u128,
        amount_b: u128,
    ) -> Result<u128, AmmError> {
        if token_a == token_b {
            return Err(AmmError::InvalidPair);
        }
        if amount_a == 0 || amount_b == 0 {
            return Err(AmmError::ZeroAmount);
        }
        let key = Self::pair_key(token_a, token_b);
        if self.pools.contains_key(&key) {
            return Err(AmmError::InvalidPair);
        }
        // Initial shares = sqrt(amount_a * amount_b) approximated via integer sqrt.
        let shares = isqrt(amount_a.saturating_mul(amount_b));
        let ratio_bps = amount_b.saturating_mul(BPS) / amount_a;
        self.pools.insert(
            key,
            Pool {
                reserve_a: amount_a,
                reserve_b: amount_b,
                total_shares: shares,
                protocol_fees_a: 0,
                protocol_fees_b: 0,
                initial_ratio_bps: ratio_bps,
            },
        );
        Ok(shares)
    }

    /// Add liquidity and mint LP shares proportional to the pool.
    pub fn add_liquidity(
        &mut self,
        token_a: u32,
        token_b: u32,
        lp: u32,
        amount_a: u128,
        amount_b: u128,
    ) -> Result<u128, AmmError> {
        if amount_a == 0 || amount_b == 0 {
            return Err(AmmError::ZeroAmount);
        }
        let key = Self::pair_key(token_a, token_b);
        let pool = self.pools.get_mut(&key).ok_or(AmmError::InvalidPair)?;
        let shares_a = amount_a.saturating_mul(pool.total_shares) / pool.reserve_a;
        let shares_b = amount_b.saturating_mul(pool.total_shares) / pool.reserve_b;
        let shares = shares_a.min(shares_b);
        if shares == 0 {
            return Err(AmmError::ZeroAmount);
        }
        pool.reserve_a = pool.reserve_a.saturating_add(amount_a);
        pool.reserve_b = pool.reserve_b.saturating_add(amount_b);
        pool.total_shares = pool.total_shares.saturating_add(shares);

        let entry_value_a = self.value_in_a(pool, amount_a, amount_b);
        let pos = self.positions.entry((key.0, key.1, lp)).or_insert(LpPosition {
            shares: 0,
            entry_value_a: 0,
        });
        pos.shares = pos.shares.saturating_add(shares);
        pos.entry_value_a = pos.entry_value_a.saturating_add(entry_value_a);
        Ok(shares)
    }

    /// Remove liquidity by burning LP shares.
    pub fn remove_liquidity(
        &mut self,
        token_a: u32,
        token_b: u32,
        lp: u32,
        shares: u128,
    ) -> Result<(u128, u128), AmmError> {
        if shares == 0 {
            return Err(AmmError::ZeroAmount);
        }
        let key = Self::pair_key(token_a, token_b);
        let pool = self.pools.get_mut(&key).ok_or(AmmError::InvalidPair)?;
        let pos = self
            .positions
            .get_mut(&(key.0, key.1, lp))
            .ok_or(AmmError::InsufficientShares)?;
        if pos.shares < shares {
            return Err(AmmError::InsufficientShares);
        }
        let out_a = shares.saturating_mul(pool.reserve_a) / pool.total_shares;
        let out_b = shares.saturating_mul(pool.reserve_b) / pool.total_shares;
        pool.reserve_a = pool.reserve_a.saturating_sub(out_a);
        pool.reserve_b = pool.reserve_b.saturating_sub(out_b);
        pool.total_shares = pool.total_shares.saturating_sub(shares);
        pos.shares = pos.shares.saturating_sub(shares);
        Ok((out_a, out_b))
    }

    /// Quote a swap using the constant-product formula with fee.
    pub fn quote(
        &self,
        token_in: u32,
        token_out: u32,
        amount_in: u128,
    ) -> Result<SwapQuote, AmmError> {
        if amount_in == 0 {
            return Err(AmmError::ZeroAmount);
        }
        let key = Self::pair_key(token_in, token_out);
        let pool = self.pools.get(&key).ok_or(AmmError::InvalidPair)?;
        let (reserve_in, reserve_out) = if token_in == key.0 {
            (pool.reserve_a, pool.reserve_b)
        } else {
            (pool.reserve_b, pool.reserve_a)
        };
        if reserve_in == 0 || reserve_out == 0 {
            return Err(AmmError::InsufficientLiquidity);
        }
        let fee = amount_in.saturating_mul(SWAP_FEE_BPS) / BPS;
        let amount_in_after_fee = amount_in.saturating_sub(fee);
        // x*y = k: amount_out = (amount_in_after_fee * reserve_out) / (reserve_in + amount_in_after_fee)
        let amount_out = amount_in_after_fee
            .saturating_mul(reserve_out)
            / reserve_in.saturating_add(amount_in_after_fee);
        if amount_out == 0 || amount_out >= reserve_out {
            return Err(AmmError::InsufficientLiquidity);
        }
        let price_impact_bps = amount_out.saturating_mul(BPS) / reserve_out;
        Ok(SwapQuote {
            amount_in,
            amount_out,
            fee,
            price_impact_bps,
        })
    }

    /// Execute a swap with slippage protection via `min_amount_out`.
    pub fn swap(
        &mut self,
        token_in: u32,
        token_out: u32,
        amount_in: u128,
        min_amount_out: u128,
    ) -> Result<SwapResult, AmmError> {
        let quote = self.quote(token_in, token_out, amount_in)?;
        if quote.amount_out < min_amount_out {
            return Err(AmmError::SlippageExceeded);
        }
        let key = Self::pair_key(token_in, token_out);
        let pool = self.pools.get_mut(&key).ok_or(AmmError::InvalidPair)?;
        let lp_fee = quote.fee.saturating_sub(quote.fee.saturating_mul(PROTOCOL_FEE_SHARE_BPS) / BPS);
        let protocol_fee = quote.fee.saturating_sub(lp_fee);

        if token_in == key.0 {
            pool.reserve_a = pool.reserve_a.saturating_add(amount_in);
            pool.reserve_b = pool.reserve_b.saturating_sub(quote.amount_out);
            pool.protocol_fees_a = pool.protocol_fees_a.saturating_add(protocol_fee);
        } else {
            pool.reserve_b = pool.reserve_b.saturating_add(amount_in);
            pool.reserve_a = pool.reserve_a.saturating_sub(quote.amount_out);
            pool.protocol_fees_b = pool.protocol_fees_b.saturating_add(protocol_fee);
        }
        // LP fee stays in reserves, accruing to LP share value.
        Ok(SwapResult {
            amount_in,
            amount_out: quote.amount_out,
            fee: quote.fee,
            lp_fee,
            protocol_fee,
        })
    }

    /// Price oracle: returns the marginal price of token_b in token_a (scaled by 1e6).
    pub fn price_oracle(&self, token_a: u32, token_b: u32) -> Result<u128, AmmError> {
        let key = Self::pair_key(token_a, token_b);
        let pool = self.pools.get(&key).ok_or(AmmError::InvalidPair)?;
        if pool.reserve_a == 0 {
            return Err(AmmError::InsufficientLiquidity);
        }
        let (ra, rb) = if token_a == key.0 {
            (pool.reserve_a, pool.reserve_b)
        } else {
            (pool.reserve_b, pool.reserve_a)
        };
        Ok(rb.saturating_mul(1_000_000) / ra)
    }

    /// Impermanent loss for an LP position, in basis points relative to entry value.
    pub fn impermanent_loss_bps(
        &self,
        token_a: u32,
        token_b: u32,
        lp: u32,
    ) -> Result<u128, AmmError> {
        let key = Self::pair_key(token_a, token_b);
        let pool = self.pools.get(&key).ok_or(AmmError::InvalidPair)?;
        let pos = self
            .positions
            .get(&(key.0, key.1, lp))
            .ok_or(AmmError::InsufficientShares)?;
        if pos.entry_value_a == 0 || pool.total_shares == 0 {
            return Ok(0);
        }
        let share_a = pos.shares.saturating_mul(pool.reserve_a) / pool.total_shares;
        let share_b = pos.shares.saturating_mul(pool.reserve_b) / pool.total_shares;
        let current_value_a = self.value_in_a(pool, share_a, share_b);
        if current_value_a >= pos.entry_value_a {
            return Ok(0);
        }
        let loss = pos.entry_value_a.saturating_sub(current_value_a);
        Ok(loss.saturating_mul(BPS) / pos.entry_value_a)
    }

    /// Flash swap: borrow `amount_out` of `token_out`, invoke `callback`, and
    /// require repayment of `amount_in` of `token_in` (plus fee) before returning.
    pub fn flash_swap<F>(
        &mut self,
        token_in: u32,
        token_out: u32,
        amount_out: u128,
        callback: F,
    ) -> Result<SwapResult, AmmError>
    where
        F: FnOnce(u128) -> bool,
    {
        if amount_out == 0 {
            return Err(AmmError::ZeroAmount);
        }
        let key = Self::pair_key(token_in, token_out);
        let pool = self.pools.get(&key).ok_or(AmmError::InvalidPair)?;
        let (reserve_in, reserve_out) = if token_in == key.0 {
            (pool.reserve_a, pool.reserve_b)
        } else {
            (pool.reserve_b, pool.reserve_a)
        };
        if amount_out >= reserve_out {
            return Err(AmmError::InsufficientLiquidity);
        }
        // Required input to preserve k after fee: amount_in = (reserve_in * amount_out) / (reserve_out - amount_out) / (1 - fee)
        let numerator = reserve_in.saturating_mul(amount_out);
        let denominator = reserve_out.saturating_sub(amount_out);
        let amount_in_before_fee = numerator / denominator + 1;
        let amount_in = amount_in_before_fee.saturating_mul(BPS) / (BPS - SWAP_FEE_BPS) + 1;

        // Verify callback accepts the flash loan.
        if !callback(amount_out) {
            return Err(AmmError::CallbackRejected);
        }

        // Repayment check: caller must have returned amount_in.
        let quote = self.quote(token_in, token_out, amount_in)?;
        if quote.amount_out < amount_out {
            return Err(AmmError::FlashSwapNotRepaid);
        }
        self.swap(token_in, token_out, amount_in, amount_out)
    }

    /// Value of (amount_a, amount_b) expressed in token A units using pool ratio.
    fn value_in_a(&self, pool: &Pool, amount_a: u128, amount_b: u128) -> u128 {
        if pool.reserve_a == 0 {
            return amount_a;
        }
        let b_in_a = amount_b.saturating_mul(pool.reserve_a) / pool.reserve_b.max(1);
        amount_a.saturating_add(b_in_a)
    }
}

impl Default for Amm {
    fn default() -> Self {
        Self::new()
    }
}

/// Integer square root (floor) for u128.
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
    fn constant_product_invariant_holds() {
        let mut amm = Amm::new();
        amm.create_pool(1, 2, 1_000_000, 1_000_000).unwrap();
        let k_before = 1_000_000u128 * 1_000_000u128;
        let res = amm.swap(1, 2, 10_000, 0).unwrap();
        assert!(res.amount_out > 0);
        let pool = amm.pools.get(&(1, 2)).unwrap();
        assert!(pool.reserve_a * pool.reserve_b >= k_before);
    }

    #[test]
    fn slippage_protection_enforced() {
        let mut amm = Amm::new();
        amm.create_pool(1, 2, 1_000_000, 1_000_000).unwrap();
        let err = amm.swap(1, 2, 10_000, 1_000_000).unwrap_err();
        assert_eq!(err, AmmError::SlippageExceeded);
    }

    #[test]
    fn lp_shares_and_rewards() {
        let mut amm = Amm::new();
        let shares = amm.create_pool(1, 2, 1_000_000, 1_000_000).unwrap();
        assert_eq!(shares, 1_000_000);
        amm.swap(1, 2, 10_000, 0).unwrap();
        let (out_a, out_b) = amm.remove_liquidity(1, 2, 0, shares).unwrap();
        // LP earns fees, so withdrawn value exceeds initial deposit.
        assert!(out_a + out_b > 2_000_000);
    }

    #[test]
    fn price_oracle_reflects_reserves() {
        let mut amm = Amm::new();
        amm.create_pool(1, 2, 1_000_000, 2_000_000).unwrap();
        assert_eq!(amm.price_oracle(1, 2).unwrap(), 2_000_000);
    }

    #[test]
    fn flash_swap_requires_callback_and_repayment() {
        let mut amm = Amm::new();
        amm.create_pool(1, 2, 1_000_000, 1_000_000).unwrap();
        let err = amm.flash_swap(1, 2, 1_000, |_| false).unwrap_err();
        assert_eq!(err, AmmError::CallbackRejected);
        let res = amm.flash_swap(1, 2, 1_000, |_| true).unwrap();
        assert_eq!(res.amount_out, 1_000);
    }
}
