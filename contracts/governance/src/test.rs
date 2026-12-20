#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Env, Vec};

use crate::{GovernanceContract, GovernanceContractClient, ProposalType};

fn setup(env: &Env) -> (GovernanceContractClient<'_>, Address, Address) {
    let contract_id = env.register_contract(None, GovernanceContract);
    let client = GovernanceContractClient::new(env, &contract_id);
    let admin = Address::generate(env);
    let token = Address::generate(env);
    client.initialize(&admin, &token, &10_000, &100, &500, &5_000);
    (client, admin, token)
}

#[test]
fn test_stake_and_unstake_with_time_lock() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);
    let user = Address::generate(&env);

    client.stake(&user, &1_000);
    assert_eq!(client.voting_power(&user), 1_000);

    // Unstake before lock expires should fail.
    let res = client.try_unstake(&user, &500);
    assert!(res.is_err());

    env.ledger().with_mut(|l| l.timestamp += 101);
    client.unstake(&user, &500);
    assert_eq!(client.voting_power(&user), 500);
}

#[test]
fn test_voting_power_proportional_to_stake() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);
    let user = Address::generate(&env);

    client.stake(&user, &2_500);
    assert_eq!(client.voting_power(&user), 2_500);
    client.stake(&user, &1_500);
    assert_eq!(client.voting_power(&user), 4_000);
}

#[test]
fn test_delegation_and_redelegation_chain() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);
    let a = Address::generate(&env);
    let b = Address::generate(&env);
    let c = Address::generate(&env);

    client.stake(&a, &1_000);
    client.stake(&b, &2_000);

    client.delegate(&a, &b);
    assert_eq!(client.voting_power(&b), 3_000);
    assert_eq!(client.voting_power(&a), 0);

    // Re-delegate b's accumulated power to c.
    client.delegate(&b, &c);
    assert_eq!(client.voting_power(&c), 3_000);
    assert_eq!(client.voting_power(&b), 0);
}

#[test]
fn test_proposal_creation_threshold() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);
    let user = Address::generate(&env);

    client.stake(&user, &5_000);
    let res = client.try_create_proposal(&user, &ProposalType::ParameterUpdate, &Vec::new(&env));
    assert!(res.is_err());

    client.stake(&user, &5_000);
    let id = client.create_proposal(&user, &ProposalType::ParameterUpdate, &Vec::new(&env));
    assert_eq!(id, 1);
}

#[test]
fn test_voting_with_snapshot_and_quorum() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, _token) = setup(&env);
    let proposer = Address::generate(&env);
    let voter = Address::generate(&env);

    client.stake(&proposer, &10_000);
    client.stake(&voter, &6_000);

    let id = client.create_proposal(&proposer, &ProposalType::Treasury, &Vec::new(&env));

    // Stake after snapshot should not affect voting power for this proposal.
    client.stake(&voter, &4_000);
    client.vote(&voter, &id, &true);

    env.ledger().with_mut(|l| l.timestamp += 501);
    assert!(client.execute_proposal(&id));
}
