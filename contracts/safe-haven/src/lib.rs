// ============================================================
//  SAFE-HAVEN -- Soroban Smart Contract
//  Stellar Blockchain | Soroban SDK v22
// ============================================================

#![no_std]
// Deny silent integer overflow in all arithmetic operations.
// All arithmetic must use checked, saturating, or wrapping variants.
// This catches potential overflow bugs at compile time rather than silently
// wrapping at runtime in the deterministic Soroban WASM environment.
#![deny(clippy::arithmetic_side_effects)]

mod allowlist;
mod constants;
mod contract;
mod errors;
mod events;
mod mev_detection;
mod mev_integration;
mod mev_recovery_precision;
mod merkle;
mod merkle_utils;
mod storage;
mod types;

// Prediction Market modules
mod prediction_market;
mod prediction_market_errors;
mod prediction_market_events;
mod prediction_market_storage;
mod prediction_market_types;

pub use constants::{
    EPOCH_SIZE_LEDGERS, MAX_BATCH_SIZE, MAX_DEPOSIT_AMOUNT, MAX_LOCK_DURATION_SECS,
    MIN_LOCK_DURATION_SECS, WITHDRAWAL_LIMIT_PER_EPOCH,
};

pub use types::{
    CircuitBreakerActivation, DepositSubscription, DepositType, MultiTokenVaultEntry, Page,
    SubscriptionExecution, SubscriptionStats, TaxLossHarvest, TokenDeposit, STORAGE_VERSION,
    MAX_EMERGENCY_WITHDRAWAL_PER_LEDGER, MAX_TOKENS_PER_DEPOSIT, BatchWithdrawalResult,
    WithdrawalResult, StakerInfo,
};
pub use pq::{ML_DSA_PUBLIC_KEY_BYTES, ML_DSA_SIGNATURE_BYTES};

pub use contract::SafeHaven;
pub use contract::SafeHavenClient;

// Merkle Allowlist exports
pub use merkle::{
    build_tree, generate_proof, hash_leaf, keccak256, verify_proof, AllowlistConfig,
    AllowlistCreated, AllowlistRootUpdated, Hash256, MerkleLeaf, MerkleProof, ProofVerified,
};

pub use allowlist::{
    create_allowlist, deactivate_allowlist, get_allowlist_by_type, get_allowlist_config,
    get_allowlist_counter, initialize_allowlist_governance, is_address_verified,
    update_allowlist_root, update_governance_admin, verify_access, AllowlistType,
};

// Prediction Market exports
pub use prediction_market_types::{
    PredictionMarket, MarketOutcome, MarketWithOutcomes, Bet, MarketStatus, MarketConfig,
};
pub use prediction_market_errors::PredictionMarketError;

#[cfg(test)]
mod test;

#[cfg(test)]
mod merkle_tests;

#[cfg(test)]
mod smart_wallet_tests;
mod test_deposit_id_counter;
mod prediction_market_test;
