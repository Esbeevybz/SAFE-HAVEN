use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Vec};

use crate::events;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchOp {
    Deposit(Address, i128),
    Withdraw(Address, i128),
    Claim(Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchResult {
    pub processed: u32,
    pub total_amount: i128,
}

#[contract]
pub struct BatchContract;

#[contractimpl]
impl BatchContract {
    /// Execute multiple deposit/withdraw/claim operations atomically.
    /// All operations succeed or the entire batch reverts (all-or-nothing).
    pub fn batch_execute(env: Env, ops: Vec<BatchOp>) -> BatchResult {
        let mut processed: u32 = 0;
        let mut total_amount: i128 = 0;

        for op in ops.iter() {
            match op {
                BatchOp::Deposit(user, amount) => {
                    Self::deposit(&env, &user, amount);
                    total_amount = total_amount.checked_add(amount).expect("overflow");
                }
                BatchOp::Withdraw(user, amount) => {
                    Self::withdraw(&env, &user, amount);
                    total_amount = total_amount.checked_add(amount).expect("overflow");
                }
                BatchOp::Claim(user) => {
                    Self::claim(&env, &user);
                }
            }
            processed += 1;
        }

        events::batch_executed(&env, processed, total_amount);
        BatchResult {
            processed,
            total_amount,
        }
    }

    /// Batch deposits only.
    pub fn batch_deposit(env: Env, deposits: Vec<(Address, i128)>) -> BatchResult {
        let mut processed: u32 = 0;
        let mut total_amount: i128 = 0;

        for (user, amount) in deposits.iter() {
            Self::deposit(&env, &user, amount);
            total_amount = total_amount.checked_add(amount).expect("overflow");
            processed += 1;
        }

        events::batch_executed(&env, processed, total_amount);
        BatchResult {
            processed,
            total_amount,
        }
    }

    /// Batch withdrawals only.
    pub fn batch_withdraw(env: Env, withdrawals: Vec<(Address, i128)>) -> BatchResult {
        let mut processed: u32 = 0;
        let mut total_amount: i128 = 0;

        for (user, amount) in withdrawals.iter() {
            Self::withdraw(&env, &user, amount);
            total_amount = total_amount.checked_add(amount).expect("overflow");
            processed += 1;
        }

        events::batch_executed(&env, processed, total_amount);
        BatchResult {
            processed,
            total_amount,
        }
    }

    /// Batch claims only.
    pub fn batch_claim(env: Env, claims: Vec<Address>) -> BatchResult {
        let mut processed: u32 = 0;

        for user in claims.iter() {
            Self::claim(&env, &user);
            processed += 1;
        }

        events::batch_executed(&env, processed, 0);
        BatchResult {
            processed,
            total_amount: 0,
        }
    }

    fn deposit(env: &Env, user: &Address, amount: i128) {
        assert!(amount > 0, "deposit amount must be positive");
        events::deposit(env, user, amount);
    }

    fn withdraw(env: &Env, user: &Address, amount: i128) {
        assert!(amount > 0, "withdraw amount must be positive");
        events::withdraw(env, user, amount);
    }

    fn claim(env: &Env, user: &Address) {
        events::claim(env, user);
    }
}
