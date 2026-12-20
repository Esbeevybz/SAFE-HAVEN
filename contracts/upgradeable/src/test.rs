#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, BytesN, Env, Symbol};

use crate::{
    upgradeable::{UpgradeableContract, UpgradeableContractClient},
    UpgradeError, UpgradeProposal, UpgradeStatus,
};

const SEVEN_DAYS: u64 = 7 * 24 * 60 * 60;

fn setup() -> (Env, UpgradeableContractClient<'static>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, UpgradeableContract);
    let client = UpgradeableContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let multisig = Address::generate(&env);
    client.initialize(&admin, &multisig);
    (env, client, admin, multisig)
}

fn dummy_hash(env: &Env, seed: u8) -> BytesN<32> {
    BytesN::from_array(env, &[seed; 32])
}

#[test]
fn test_propose_and_queue_upgrade() {
    let (env, client, _admin, multisig) = setup();
    let new_impl = dummy_hash(&env, 1);
    let now = env.ledger().timestamp();

    let proposal_id = client.propose_upgrade(&multisig, &new_impl, &now);
    let proposal: UpgradeProposal = client.get_proposal(&proposal_id);

    assert_eq!(proposal.implementation, new_impl);
    assert_eq!(proposal.activation_time, now + SEVEN_DAYS);
    assert_eq!(proposal.status, UpgradeStatus::Queued);
}

#[test]
fn test_time_lock_enforced() {
    let (env, client, _admin, multisig) = setup();
    let new_impl = dummy_hash(&env, 2);
    let now = env.ledger().timestamp();

    let proposal_id = client.propose_upgrade(&multisig, &new_impl, &now);

    // Attempting to execute before the 7-day delay must fail.
    let result = client.try_execute_upgrade(&proposal_id);
    assert_eq!(result, Err(Ok(UpgradeError::TimeLockNotElapsed)));

    // Advance time past the delay and execute successfully.
    env.ledger().set_timestamp(now + SEVEN_DAYS + 1);
    client.execute_upgrade(&proposal_id);
    assert_eq!(client.get_implementation(), new_impl);
}

#[test]
fn test_exit_before_upgrade_activation() {
    let (env, client, _admin, multisig) = setup();
    let new_impl = dummy_hash(&env, 3);
    let now = env.ledger().timestamp();

    let proposal_id = client.propose_upgrade(&multisig, &new_impl, &now);

    // Users can exit while the upgrade is queued.
    let user = Address::generate(&env);
    client.exit_before_upgrade(&user, &proposal_id);
    assert!(client.has_exited(&user, &proposal_id));

    // Exiting after activation is no longer allowed.
    env.ledger().set_timestamp(now + SEVEN_DAYS + 1);
    client.execute_upgrade(&proposal_id);
    let late_user = Address::generate(&env);
    let result = client.try_exit_before_upgrade(&late_user, &proposal_id);
    assert_eq!(result, Err(Ok(UpgradeError::UpgradeAlreadyActive)));
}

#[test]
fn test_state_preserved_through_upgrade() {
    let (env, client, _admin, multisig) = setup();
    let key = Symbol::new(&env, "counter");
    client.set_value(&key, &42u64);

    let new_impl = dummy_hash(&env, 4);
    let now = env.ledger().timestamp();
    let proposal_id = client.propose_upgrade(&multisig, &new_impl, &now);

    env.ledger().set_timestamp(now + SEVEN_DAYS + 1);
    client.execute_upgrade(&proposal_id);

    assert_eq!(client.get_value(&key), Some(42u64));
}

#[test]
fn test_downgrade_scenario() {
    let (env, client, _admin, multisig) = setup();
    let original_impl = client.get_implementation();
    let new_impl = dummy_hash(&env, 5);
    let now = env.ledger().timestamp();

    let proposal_id = client.propose_upgrade(&multisig, &new_impl, &now);
    env.ledger().set_timestamp(now + SEVEN_DAYS + 1);
    client.execute_upgrade(&proposal_id);
    assert_eq!(client.get_implementation(), new_impl);

    // Downgrade back to the original implementation via the same time-locked flow.
    let downgrade_id = client.propose_upgrade(&multisig, &original_impl, &env.ledger().timestamp());
    env.ledger().set_timestamp(env.ledger().timestamp() + SEVEN_DAYS + 1);
    client.execute_upgrade(&downgrade_id);
    assert_eq!(client.get_implementation(), original_impl);
}

#[test]
fn test_emergency_pause_blocks_execution() {
    let (env, client, _admin, multisig) = setup();
    let new_impl = dummy_hash(&env, 6);
    let now = env.ledger().timestamp();

    let proposal_id = client.propose_upgrade(&multisig, &new_impl, &now);
    client.emergency_pause(&multisig);

    env.ledger().set_timestamp(now + SEVEN_DAYS + 1);
    let result = client.try_execute_upgrade(&proposal_id);
    assert_eq!(result, Err(Ok(UpgradeError::ContractPaused)));
}

#[test]
fn test_multisig_authorization_required() {
    let (env, client, _admin, _multisig) = setup();
    let unauthorized = Address::generate(&env);
    let new_impl = dummy_hash(&env, 7);
    let now = env.ledger().timestamp();

    let result = client.try_propose_upgrade(&unauthorized, &new_impl, &now);
    assert_eq!(result, Err(Ok(UpgradeError::Unauthorized)));
}
