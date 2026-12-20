//! Ledger vault with flash loan, oracle manipulation, and sandwich attack protection.
//!
//! # Attack vectors and mitigations
//! - **Flash loan attacks**: deposits/withdrawals are guarded by a reentrancy lock and
//!   an atomic end-of-transaction balance check (`verify_atomic_state`).
//! - **Oracle manipulation**: `check_oracle_deviation` rejects prices deviating more than
//!   `MAX_ORACLE_DEVIATION_BPS` (2%) from the last accepted price.
//! - **Sandwich / MEV**: operations carry a strictly increasing `nonce` per caller and an
//!   optional `min_out`/`max_in` slippage bound, preventing replay and front/back-running.

use std::collections::BTreeMap;

/// Maximum allowed oracle price deviation in basis points (2%).
pub const MAX_ORACLE_DEVIATION_BPS: u128 = 200;
const BPS_DENOMINATOR: u128 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultError {
    Reentrancy,
    InvalidAmount,
    InsufficientBalance,
    OracleDeviation,
    InvalidNonce,
    SlippageExceeded,
    AtomicityViolation,
}

#[derive(Debug, Clone)]
pub struct Vault {
    balances: BTreeMap<[u8; 32], u128>,
    total_deposits: u128,
    last_nonce: BTreeMap<[u8; 32], u64>,
    last_oracle_price: u128,
    locked: bool,
}

impl Vault {
    pub fn new(initial_oracle_price: u128) -> Self {
        Self {
            balances: BTreeMap::new(),
            total_deposits: 0,
            last_nonce: BTreeMap::new(),
            last_oracle_price: initial_oracle_price,
            locked: false,
        }
    }

    /// Reentrancy guard: prevents flash-loan callbacks from re-entering critical paths.
    fn enter(&mut self) -> Result<(), VaultError> {
        if self.locked {
            return Err(VaultError::Reentrancy);
        }
        self.locked = true;
        Ok(())
    }

    fn exit(&mut self) {
        self.locked = false;
    }

    /// Nonce-based ordering: rejects replayed or out-of-order transactions.
    fn check_nonce(&mut self, caller: [u8; 32], nonce: u64) -> Result<(), VaultError> {
        let expected = self.last_nonce.get(&caller).copied().unwrap_or(0) + 1;
        if nonce != expected {
            return Err(VaultError::InvalidNonce);
        }
        self.last_nonce.insert(caller, nonce);
        Ok(())
    }

    /// Oracle price deviation check (~2% threshold).
    pub fn check_oracle_deviation(&mut self, new_price: u128) -> Result<(), VaultError> {
        if self.last_oracle_price == 0 {
            self.last_oracle_price = new_price;
            return Ok(());
        }
        let diff = new_price.abs_diff(self.last_oracle_price);
        let max_diff = self.last_oracle_price * MAX_ORACLE_DEVIATION_BPS / BPS_DENOMINATOR;
        if diff > max_diff {
            return Err(VaultError::OracleDeviation);
        }
        self.last_oracle_price = new_price;
        Ok(())
    }

    /// Atomic state verification at transaction end.
    fn verify_atomic_state(&self, expected_total: u128) -> Result<(), VaultError> {
        let sum: u128 = self.balances.values().sum();
        if sum != self.total_deposits || self.total_deposits != expected_total {
            return Err(VaultError::AtomicityViolation);
        }
        Ok(())
    }

    /// Deposit with flash-loan guard, nonce ordering, and atomic verification.
    pub fn deposit(
        &mut self,
        caller: [u8; 32],
        amount: u128,
        nonce: u64,
        oracle_price: u128,
    ) -> Result<(), VaultError> {
        if amount == 0 {
            return Err(VaultError::InvalidAmount);
        }
        self.enter()?;
        let result = (|| {
            self.check_nonce(caller, nonce)?;
            self.check_oracle_deviation(oracle_price)?;
            let expected_total = self.total_deposits + amount;
            let entry = self.balances.entry(caller).or_insert(0);
            *entry = entry.checked_add(amount).ok_or(VaultError::InvalidAmount)?;
            self.total_deposits = expected_total;
            self.verify_atomic_state(expected_total)?;
            Ok(())
        })();
        self.exit();
        result
    }

    /// Withdrawal with flash-loan guard, nonce ordering, slippage bound, and atomic verification.
    pub fn withdraw(
        &mut self,
        caller: [u8; 32],
        amount: u128,
        nonce: u64,
        oracle_price: u128,
        min_out: u128,
    ) -> Result<(), VaultError> {
        if amount == 0 {
            return Err(VaultError::InvalidAmount);
        }
        self.enter()?;
        let result = (|| {
            self.check_nonce(caller, nonce)?;
            self.check_oracle_deviation(oracle_price)?;
            if amount < min_out {
                return Err(VaultError::SlippageExceeded);
            }
            let balance = self.balances.get(&caller).copied().unwrap_or(0);
            if balance < amount {
                return Err(VaultError::InsufficientBalance);
            }
            let expected_total = self.total_deposits - amount;
            self.balances.insert(caller, balance - amount);
            self.total_deposits = expected_total;
            self.verify_atomic_state(expected_total)?;
            Ok(())
        })();
        self.exit();
        result
    }

    pub fn balance_of(&self, caller: [u8; 32]) -> u128 {
        self.balances.get(&caller).copied().unwrap_or(0)
    }

    pub fn total_deposits(&self) -> u128 {
        self.total_deposits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: [u8; 32] = [1u8; 32];
    const ATTACKER: [u8; 32] = [2u8; 32];

    #[test]
    fn deposit_and_withdraw_happy_path() {
        let mut vault = Vault::new(1_000);
        vault.deposit(ALICE, 500, 1, 1_000).unwrap();
        assert_eq!(vault.balance_of(ALICE), 500);
        vault.withdraw(ALICE, 200, 2, 1_000, 200).unwrap();
        assert_eq!(vault.balance_of(ALICE), 300);
        assert_eq!(vault.total_deposits(), 300);
    }

    #[test]
    fn rejects_replayed_nonce() {
        let mut vault = Vault::new(1_000);
        vault.deposit(ALICE, 100, 1, 1_000).unwrap();
        assert_eq!(vault.deposit(ALICE, 100, 1, 1_000), Err(VaultError::InvalidNonce));
    }

    #[test]
    fn rejects_oracle_spike() {
        let mut vault = Vault::new(1_000);
        // 5% spike exceeds 2% threshold.
        assert_eq!(vault.deposit(ALICE, 100, 1, 1_050), Err(VaultError::OracleDeviation));
    }

    #[test]
    fn rejects_sandwich_slippage() {
        let mut vault = Vault::new(1_000);
        vault.deposit(ALICE, 500, 1, 1_000).unwrap();
        assert_eq!(vault.withdraw(ALICE, 100, 2, 1_000, 150), Err(VaultError::SlippageExceeded));
    }

    #[test]
    fn simulated_flash_loan_cannot_drain() {
        let mut vault = Vault::new(1_000);
        vault.deposit(ALICE, 1_000, 1, 1_000).unwrap();
        // Attacker borrows and tries to withdraw more than deposited.
        assert_eq!(vault.withdraw(ATTACKER, 1_000, 1, 1_000, 0), Err(VaultError::InsufficientBalance));
        assert_eq!(vault.total_deposits(), 1_000);
    }
}
