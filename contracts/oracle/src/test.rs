#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

use crate::{
    types::{OracleConfig, OracleError, OracleProvider, PriceData},
    OracleContract, OracleContractClient,
};

fn setup(env: &Env) -> (OracleContractClient<'_>, Address, Address) {
    let contract_id = env.register_contract(None, OracleContract);
    let client = OracleContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    let asset = Address::generate(env);
    client.initialize(&admin, &OracleConfig::default());
    (client, admin, asset)
}

fn provider(env: &Env, id: u32) -> OracleProvider {
    OracleProvider {
        id,
        address: Address::generate(env),
        weight: 1,
        active: true,
    }
}

fn price(env: &Env, value: i128, confidence: i128, timestamp: u64) -> PriceData {
    PriceData {
        price: value,
        confidence,
        timestamp,
        source: Address::generate(env),
    }
}

#[test]
fn test_median_price_from_multiple_sources() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    let p1 = provider(&env, 1);
    let p2 = provider(&env, 2);
    let p3 = provider(&env, 3);
    client.add_provider(&admin, &p1);
    client.add_provider(&admin, &p2);
    client.add_provider(&admin, &p3);

    let now = env.ledger().timestamp();
    client.submit_price(&p1.address, &asset, &price(&env, 100, 5, now));
    client.submit_price(&p2.address, &asset, &price(&env, 102, 5, now));
    client.submit_price(&p3.address, &asset, &price(&env, 98, 5, now));

    let result = client.get_price(&asset);
    assert_eq!(result.price, 100);
}

#[test]
fn test_fallback_chain_uses_backup_provider() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    let primary = provider(&env, 1);
    let backup = provider(&env, 2);
    client.add_provider(&admin, &primary);
    client.add_provider(&admin, &backup);

    let now = env.ledger().timestamp();
    // Primary fails to submit; backup provides a valid price.
    client.submit_price(&backup.address, &asset, &price(&env, 250, 5, now));

    let result = client.get_price(&asset);
    assert_eq!(result.price, 250);
}

#[test]
fn test_price_deviation_detection() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    let p1 = provider(&env, 1);
    client.add_provider(&admin, &p1);

    let now = env.ledger().timestamp();
    client.submit_price(&p1.address, &asset, &price(&env, 100, 5, now));
    let first = client.get_price(&asset);
    assert_eq!(first.price, 100);

    // A >5% deviation should be rejected.
    let deviating = client.try_submit_price(&p1.address, &asset, &price(&env, 120, 5, now));
    assert_eq!(deviating, Err(Ok(OracleError::PriceDeviation)));
}

#[test]
fn test_confidence_interval_validation() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    let p1 = provider(&env, 1);
    client.add_provider(&admin, &p1);

    let now = env.ledger().timestamp();
    // Confidence wider than the allowed interval must be rejected.
    let invalid = client.try_submit_price(&p1.address, &asset, &price(&env, 100, 50, now));
    assert_eq!(invalid, Err(Ok(OracleError::InvalidConfidence)));
}

#[test]
fn test_stale_price_detection() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    let p1 = provider(&env, 1);
    client.add_provider(&admin, &p1);

    let now = env.ledger().timestamp();
    client.submit_price(&p1.address, &asset, &price(&env, 100, 5, now));

    // Advance ledger time beyond the maximum age threshold.
    env.ledger().set_timestamp(now + 86_400);

    let stale = client.try_get_price(&asset);
    assert_eq!(stale, Err(Ok(OracleError::StalePrice)));
}

#[test]
fn test_manual_override_on_total_failure() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    // No providers have submitted; admin manually overrides the price.
    client.manual_override(&admin, &asset, &price(&env, 42, 1, env.ledger().timestamp()));

    let result = client.get_price(&asset);
    assert_eq!(result.price, 42);
}

#[test]
fn test_complete_oracle_failure_returns_error() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, asset) = setup(&env);

    let result = client.try_get_price(&asset);
    assert_eq!(result, Err(Ok(OracleError::NoValidPrice)));
}

#[test]
fn test_provider_removal_skips_inactive_source() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, asset) = setup(&env);

    let p1 = provider(&env, 1);
    let p2 = provider(&env, 2);
    client.add_provider(&admin, &p1);
    client.add_provider(&admin, &p2);

    let now = env.ledger().timestamp();
    client.submit_price(&p1.address, &asset, &price(&env, 100, 5, now));
    client.remove_provider(&admin, &p1.id);
    client.submit_price(&p2.address, &asset, &price(&env, 101, 5, now));

    let result = client.get_price(&asset);
    assert_eq!(result.price, 101);
}
