#![cfg(test)]

use soroban_sdk::{testutils::{Address as _, Ledger}, Address, BytesN, Env, Vec};

use crate::{MultisigContract, MultisigContractClient, Operation, OperationStatus};

fn setup(env: &Env, signers: &[Address], threshold: u32, timelock: u64) -> (MultisigContractClient, Vec<Address>) {
    let contract_id = env.register_contract(None, MultisigContract);
    let client = MultisigContractClient::new(env, &contract_id);
    let mut signer_vec = Vec::new(env);
    for s in signers {
        signer_vec.push_back(s.clone());
    }
    client.initialize(&signer_vec, &threshold, &timelock);
    (client, signer_vec)
}

fn dummy_op(env: &Env) -> Operation {
    Operation {
        target: Address::generate(env),
        data: BytesN::from_array(env, &[0u8; 32]),
        value: 0,
    }
}

#[test]
fn test_signature_collection_and_execution() {
    let env = Env::default();
    env.mock_all_auths();
    let s1 = Address::generate(&env);
    let s2 = Address::generate(&env);
    let s3 = Address::generate(&env);
    let (client, _) = setup(&env, &[s1.clone(), s2.clone(), s3.clone()], 2, 48 * 3600);

    let op = dummy_op(&env);
    let id = client.propose(&s1, &op);

    // Below threshold: cannot execute
    client.approve(&s1, &id);
    assert_eq!(client.get_operation(&id).status, OperationStatus::Pending);

    // Reach threshold
    client.approve(&s2, &id);
    let queued = client.get_operation(&id);
    assert_eq!(queued.status, OperationStatus::Queued);
    assert!(queued.eta > env.ledger().timestamp());

    // Before timelock: execution rejected
    let res = client.try_execute(&id);
    assert!(res.is_err());

    // After timelock: execution succeeds
    env.ledger().set_timestamp(queued.eta + 1);
    client.execute(&id);
    assert_eq!(client.get_operation(&id).status, OperationStatus::Executed);
}

#[test]
fn test_public_queue_exposes_timestamps() {
    let env = Env::default();
    env.mock_all_auths();
    let s1 = Address::generate(&env);
    let s2 = Address::generate(&env);
    let (client, _) = setup(&env, &[s1.clone(), s2.clone()], 2, 3600);

    let op = dummy_op(&env);
    let id = client.propose(&s1, &op);
    client.approve(&s1, &id);
    client.approve(&s2, &id);

    let queue = client.get_queued_operations();
    assert_eq!(queue.len(), 1);
    let entry = queue.get(0).unwrap();
    assert_eq!(entry.id, id);
    assert!(entry.eta > 0);
}

#[test]
fn test_cancellation_requires_majority() {
    let env = Env::default();
    env.mock_all_auths();
    let s1 = Address::generate(&env);
    let s2 = Address::generate(&env);
    let s3 = Address::generate(&env);
    let (client, _) = setup(&env, &[s1.clone(), s2.clone(), s3.clone()], 2, 3600);

    let op = dummy_op(&env);
    let id = client.propose(&s1, &op);
    client.approve(&s1, &id);
    client.approve(&s2, &id);

    // Single signer cannot cancel
    assert!(client.try_cancel(&s1, &id).is_err());

    // Majority (2 of 3) can cancel
    client.cancel(&s1, &id);
    client.cancel(&s2, &id);
    assert_eq!(client.get_operation(&id).status, OperationStatus::Cancelled);
}

#[test]
fn test_threshold_change_edge_case() {
    let env = Env::default();
    env.mock_all_auths();
    let s1 = Address::generate(&env);
    let s2 = Address::generate(&env);
    let s3 = Address::generate(&env);
    let (client, _) = setup(&env, &[s1.clone(), s2.clone(), s3.clone()], 2, 3600);

    // Raising threshold requires full signer approval
    let mut new_signers = Vec::new(&env);
    new_signers.push_back(s1.clone());
    new_signers.push_back(s2.clone());
    new_signers.push_back(s3.clone());
    client.update_signers(&s1, &new_signers, &3);
    client.update_signers(&s2, &new_signers, &3);
    client.update_signers(&s3, &new_signers, &3);
    assert_eq!(client.get_threshold(), 3);

    // Now 2 approvals are insufficient
    let op = dummy_op(&env);
    let id = client.propose(&s1, &op);
    client.approve(&s1, &id);
    client.approve(&s2, &id);
    assert_eq!(client.get_operation(&id).status, OperationStatus::Pending);
}

#[test]
fn test_emergency_pause_blocks_execution() {
    let env = Env::default();
    env.mock_all_auths();
    let s1 = Address::generate(&env);
    let s2 = Address::generate(&env);
    let (client, _) = setup(&env, &[s1.clone(), s2.clone()], 2, 3600);

    let op = dummy_op(&env);
    let id = client.propose(&s1, &op);
    client.approve(&s1, &id);
    client.approve(&s2, &id);

    client.pause(&s1);
    env.ledger().set_timestamp(client.get_operation(&id).eta + 1);
    assert!(client.try_execute(&id).is_err());

    client.unpause(&s1);
    client.execute(&id);
    assert_eq!(client.get_operation(&id).status, OperationStatus::Executed);
}
