#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

use crate::{Vault, VaultClient};

fn setup(env: &Env) -> (VaultClient, Address, Address) {
    let admin = Address::generate(env);
    let token = Address::generate(env);
    let contract_id = env.register_contract(None, Vault);
    let client = VaultClient::new(env, &contract_id);
    client.initialize(&admin, &token);
    (client, admin, token)
}

#[test]
fn test_yield_accrual_per_share() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);

    let user = Address::generate(&env);
    client.deposit(&user, &1_000);

    // Accrue yield and verify per-share accounting avoids rounding loss.
    client.accrue_yield(&100);
    let accrued = client.accrued_yield(&user);
    assert_eq!(accrued, 100);
}

#[test]
fn test_manual_claim() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);

    let user = Address::generate(&env);
    client.deposit(&user, &1_000);
    client.accrue_yield(&50);

    let claimed = client.claim(&user);
    assert_eq!(claimed, 50);
    assert_eq!(client.accrued_yield(&user), 0);
}

#[test]
fn test_auto_compound_toggle() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);

    let user = Address::generate(&env);
    client.deposit(&user, &1_000);
    client.set_auto_compound(&user, &true);
    assert!(client.auto_compound(&user));

    client.accrue_yield(&100);
    // Auto-compound folds yield into principal on next trigger.
    client.compound(&user);
    assert_eq!(client.accrued_yield(&user), 0);
    assert_eq!(client.balance(&user), 1_100);
}

#[test]
fn test_batch_distribution_merkle() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);

    let users = Vec::from_array(
        &env,
        [Address::generate(&env), Address::generate(&env)],
    );
    let amounts = Vec::from_array(&env, [100u128, 200u128]);

    let root = client.build_merkle_root(&users, &amounts);
    let proof = client.merkle_proof(&users, &amounts, &0);

    client.distribute_batch(&users.get(0).unwrap(), &100, &proof, &root);
    assert_eq!(client.accrued_yield(&users.get(0).unwrap()), 100);
}
