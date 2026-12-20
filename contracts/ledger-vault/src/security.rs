//! Flash loan, oracle manipulation, and MEV/sandwich protection for the ledger vault.
//!
//! Attack vectors mitigated here:
//! - **Flash loan attacks**: a guard records the pre-operation token balance and
//!   verifies at the end of the transaction that the vault's balance matches the
//!   expected post-state, so borrowed capital cannot be used to skew accounting.
//! - **Oracle price manipulation**: deposits/withdrawals are priced against an
//!   oracle snapshot and rejected if the price deviates more than
//!   `MAX_ORACLE_DEVIATION_BPS` (2%) from the reference price.
//! - **Sandwich / MEV attacks**: operations carry a monotonically increasing
//!   nonce and a minimum/maximum acceptable price bound, preventing replay and
//!   ordering-based extraction.

use std::collections::BTreeMap;

/// Maximum allowed oracle price deviation, in basis points (2%).
/// 10_000 bps == 100%.
pub const MAX_ORACLE_DEVIATION_BPS: u64 = 200;

/// Basis-point denominator.
const BPS_DENOMINATOR: u64 = 10_000;

/// Errors returned by the security guards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityError {
    /// A flash loan guard is already active for this operation.
    GuardAlreadyActive,
    /// No active guard was found when finalizing.
    GuardNotActive,
    /// The vault balance at transaction end did not match the expected state.
    BalanceMismatch { expected: u128, actual: u128 },
    /// The oracle price deviated beyond the allowed threshold.
    OracleDeviation { reference: u128, observed: u128 },
    /// The operation nonce was not strictly greater than the last seen nonce.
    InvalidNonce { expected: u64, provided: u64 },
    /// The observed price fell outside the caller's sandwich-protection bounds.
    PriceOutOfBounds { price: u128, min: u128, max: u128 },
}

/// Snapshot captured at the start of a guarded operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashLoanGuard {
    /// Vault token balance before the operation began.
    pub pre_balance: u128,
    /// Expected net delta applied by the operation (positive = deposit,
    /// negative = withdrawal, encoded as signed i128).
    pub expected_delta: i128,
    /// Nonce of the guarded operation.
    pub nonce: u64,
}

/// Per-account ordering state used to prevent replay and sandwich ordering.
#[derive(Debug, Clone, Default)]
pub struct OrderingState {
    last_nonce: BTreeMap<[u8; 32], u64>,
}

impl OrderingState {
    /// Validate that `nonce` is strictly greater than the last nonce seen for
    /// `account`, then record it. This prevents replay and enforces ordering.
    pub fn check_and_advance(
        &mut self,
        account: [u8; 32],
        nonce: u64,
    ) -> Result<(), SecurityError> {
        let last = self.last_nonce.get(&account).copied().unwrap_or(0);
        let expected = last.saturating_add(1);
        if nonce < expected {
            return Err(SecurityError::InvalidNonce {
                expected,
                provided: nonce,
            });
        }
        self.last_nonce.insert(account, nonce);
        Ok(())
    }

    /// Return the last accepted nonce for an account (0 if none).
    pub fn last_nonce(&self, account: &[u8; 32]) -> u64 {
        self.last_nonce.get(account).copied().unwrap_or(0)
    }
}

/// Verify that `observed` is within `MAX_ORACLE_DEVIATION_BPS` of `reference`.
///
/// Uses integer math to avoid floating point: the absolute difference must be
/// `<= reference * MAX_ORACLE_DEVIATION_BPS / BPS_DENOMINATOR`.
pub fn check_oracle_deviation(reference: u128, observed: u128) -> Result<(), SecurityError> {
    if reference == 0 {
        return Err(SecurityError::OracleDeviation { reference, observed });
    }
    let diff = reference.abs_diff(observed);
    let max_diff = reference.saturating_mul(MAX_ORACLE_DEVIATION_BPS as u128) / BPS_DENOMINATOR as u128;
    if diff > max_diff {
        return Err(SecurityError::OracleDeviation { reference, observed });
    }
    Ok(())
}

/// Enforce caller-supplied sandwich-protection bounds on the execution price.
pub fn check_price_bounds(price: u128, min: u128, max: u128) -> Result<(), SecurityError> {
    if price < min || price > max {
        return Err(SecurityError::PriceOutOfBounds { price, min, max });
    }
    Ok(())
}

/// Begin a guarded deposit/withdrawal operation.
///
/// Captures the pre-operation vault balance and expected delta. The caller must
/// invoke [`finalize_guard`] at the end of the transaction with the actual
/// post-operation balance.
pub fn begin_guard(
    active: &mut Option<FlashLoanGuard>,
    pre_balance: u128,
    expected_delta: i128,
    nonce: u64,
) -> Result<(), SecurityError> {
    if active.is_some() {
        return Err(SecurityError::GuardAlreadyActive);
    }
    *active = Some(FlashLoanGuard {
        pre_balance,
        expected_delta,
        nonce,
    });
    Ok(())
}

/// Finalize a guarded operation and verify atomic state consistency.
///
/// The actual post-operation balance must equal `pre_balance + expected_delta`.
/// Any mismatch (e.g. flash-loan-funded balance inflation) aborts the operation.
pub fn finalize_guard(
    active: &mut Option<FlashLoanGuard>,
    post_balance: u128,
) -> Result<(), SecurityError> {
    let guard = active.take().ok_or(SecurityError::GuardNotActive)?;
    let expected = if guard.expected_delta >= 0 {
        guard.pre_balance.saturating_add(guard.expected_delta as u128)
    } else {
        guard
            .pre_balance
            .checked_sub(guard.expected_delta.unsigned_abs())
            .ok_or(SecurityError::BalanceMismatch {
                expected: 0,
                actual: post_balance,
            })?
    };
    if post_balance != expected {
        return Err(SecurityError::BalanceMismatch {
            expected,
            actual: post_balance,
        });
    }
    Ok(())
}

/// Convenience wrapper combining all guards for a single deposit/withdrawal.
///
/// Performs, in order:
/// 1. Nonce ordering check (replay / sandwich ordering protection).
/// 2. Oracle deviation check against the reference price.
/// 3. Caller price-bound check (sandwich protection).
/// 4. Flash loan guard begin.
///
/// The caller performs the state mutation and then calls [`finalize_guard`].
pub fn pre_operation_checks(
    ordering: &mut OrderingState,
    account: [u8; 32],
    nonce: u64,
    reference_price: u128,
    observed_price: u128,
    min_price: u128,
    max_price: u128,
    active_guard: &mut Option<FlashLoanGuard>,
    pre_balance: u128,
    expected_delta: i128,
) -> Result<(), SecurityError> {
    ordering.check_and_advance(account, nonce)?;
    check_oracle_deviation(reference_price, observed_price)?;
    check_price_bounds(observed_price, min_price, max_price)?;
    begin_guard(active_guard, pre_balance, expected_delta, nonce)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oracle_deviation_within_threshold_passes() {
        // 2% of 10_000 is 200; 10_200 is exactly at the boundary.
        assert!(check_oracle_deviation(10_000, 10_200).is_ok());
        assert!(check_oracle_deviation(10_000, 9_800).is_ok());
    }

    #[test]
    fn oracle_deviation_beyond_threshold_fails() {
        assert!(matches!(
            check_oracle_deviation(10_000, 10_201),
            Err(SecurityError::OracleDeviation { .. })
        ));
        assert!(matches!(
            check_oracle_deviation(10_000, 9_799),
            Err(SecurityError::OracleDeviation { .. })
        ));
    }

    #[test]
    fn nonce_replay_is_rejected() {
        let mut ordering = OrderingState::default();
        let acct = [1u8; 32];
        assert!(ordering.check_and_advance(acct, 1).is_ok());
        assert!(matches!(
            ordering.check_and_advance(acct, 1),
            Err(SecurityError::InvalidNonce { .. })
        ));
        assert!(ordering.check_and_advance(acct, 2).is_ok());
    }

    #[test]
    fn flash_loan_balance_mismatch_is_rejected() {
        let mut guard = None;
        begin_guard(&mut guard, 1_000, 500, 1).unwrap();
        // Simulated flash loan inflates balance beyond expected 1_500.
        assert!(matches!(
            finalize_guard(&mut guard, 1_600),
            Err(SecurityError::BalanceMismatch { .. })
        ));
    }

    #[test]
    fn flash_loan_balance_match_succeeds() {
        let mut guard = None;
        begin_guard(&mut guard, 1_000, 500, 1).unwrap();
        assert!(finalize_guard(&mut guard, 1_500).is_ok());
    }

    #[test]
    fn withdrawal_balance_match_succeeds() {
        let mut guard = None;
        begin_guard(&mut guard, 1_000, -400, 1).unwrap();
        assert!(finalize_guard(&mut guard, 600).is_ok());
    }

    #[test]
    fn sandwich_price_out_of_bounds_is_rejected() {
        assert!(matches!(
            check_price_bounds(105, 100, 102),
            Err(SecurityError::PriceOutOfBounds { .. })
        ));
        assert!(check_price_bounds(101, 100, 102).is_ok());
    }
}
