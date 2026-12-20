use soroban_sdk::{contracttype, Address, Env, Map, Vec};

/// Governance staking state: tracks staked balances, time locks, voting power
/// snapshots, and delegation chains.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StakeInfo {
    pub amount: i128,
    pub unlock_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VotingSnapshot {
    pub snapshot_id: u64,
    pub voting_power: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proposal {
    pub id: u64,
    pub proposer: Address,
    pub snapshot_id: u64,
    pub start_time: u64,
    pub end_time: u64,
    pub quorum: i128,
    pub approval_threshold: i128,
    pub for_votes: i128,
    pub against_votes: i128,
    pub executed: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GovernanceConfig {
    pub proposal_threshold: i128,
    pub voting_period: u64,
    pub time_lock: u64,
    pub quorum: i128,
    pub approval_threshold: i128,
}

const KEY_STAKES: &str = "stakes";
const KEY_DELEGATES: &str = "delegates";
const KEY_SNAPSHOTS: &str = "snapshots";
const KEY_PROPOSALS: &str = "proposals";
const KEY_CONFIG: &str = "config";
const KEY_NEXT_PROPOSAL_ID: &str = "next_proposal_id";
const KEY_NEXT_SNAPSHOT_ID: &str = "next_snapshot_id";

fn stakes(env: &Env) -> Map<Address, StakeInfo> {
    env.storage().instance().get(&KEY_STAKES).unwrap_or(Map::new(env))
}

fn set_stakes(env: &Env, map: &Map<Address, StakeInfo>) {
    env.storage().instance().set(&KEY_STAKES, map);
}

fn delegates(env: &Env) -> Map<Address, Address> {
    env.storage().instance().get(&KEY_DELEGATES).unwrap_or(Map::new(env))
}

fn set_delegates(env: &Env, map: &Map<Address, Address>) {
    env.storage().instance().set(&KEY_DELEGATES, map);
}

fn snapshots(env: &Env) -> Map<u64, Map<Address, i128>> {
    env.storage().instance().get(&KEY_SNAPSHOTS).unwrap_or(Map::new(env))
}

fn set_snapshots(env: &Env, map: &Map<u64, Map<Address, i128>>) {
    env.storage().instance().set(&KEY_SNAPSHOTS, map);
}

fn proposals(env: &Env) -> Map<u64, Proposal> {
    env.storage().instance().get(&KEY_PROPOSALS).unwrap_or(Map::new(env))
}

fn set_proposals(env: &Env, map: &Map<u64, Proposal>) {
    env.storage().instance().set(&KEY_PROPOSALS, map);
}

pub fn get_config(env: &Env) -> GovernanceConfig {
    env.storage().instance().get(&KEY_CONFIG).unwrap_or(GovernanceConfig {
        proposal_threshold: 10_000,
        voting_period: 7 * 24 * 60 * 60,
        time_lock: 24 * 60 * 60,
        quorum: 100_000,
        approval_threshold: 50,
    })
}

pub fn set_config(env: &Env, config: GovernanceConfig) {
    env.storage().instance().set(&KEY_CONFIG, &config);
}

/// Stake tokens with a time lock. Voting power equals staked amount.
pub fn stake(env: &Env, staker: Address, amount: i128) {
    assert!(amount > 0, "stake amount must be positive");
    let config = get_config(env);
    let now = env.ledger().timestamp();
    let mut map = stakes(env);
    let mut info = map.get(staker.clone()).unwrap_or(StakeInfo { amount: 0, unlock_at: 0 });
    info.amount += amount;
    info.unlock_at = now + config.time_lock;
    map.set(staker, info);
    set_stakes(env, &map);
}

/// Unstake tokens, enforcing the time lock.
pub fn unstake(env: &Env, staker: Address, amount: i128) {
    assert!(amount > 0, "unstake amount must be positive");
    let now = env.ledger().timestamp();
    let mut map = stakes(env);
    let mut info = map.get(staker.clone()).expect("no stake found");
    assert!(now >= info.unlock_at, "stake is time-locked");
    assert!(info.amount >= amount, "insufficient staked balance");
    info.amount -= amount;
    if info.amount == 0 {
        map.remove(staker);
    } else {
        map.set(staker, info);
    }
    set_stakes(env, &map);
}

/// Resolve the effective delegate for an account, following delegation chains
/// with cycle protection.
pub fn resolve_delegate(env: &Env, account: Address) -> Address {
    let map = delegates(env);
    let mut current = account.clone();
    let mut visited: Vec<Address> = Vec::new(env);
    loop {
        if visited.contains(&current) {
            return current;
        }
        visited.push_back(current.clone());
        match map.get(current.clone()) {
            Some(next) if next != current => current = next,
            _ => return current,
        }
    }
}

/// Delegate voting power to another account (supports re-delegation).
pub fn delegate(env: &Env, delegator: Address, delegatee: Address) {
    assert!(delegator != delegatee, "cannot delegate to self");
    let mut map = delegates(env);
    map.set(delegator, delegatee);
    set_delegates(env, &map);
}

/// Revoke an existing delegation.
pub fn revoke_delegation(env: &Env, delegator: Address) {
    let mut map = delegates(env);
    map.remove(delegator);
    set_delegates(env, &map);
}

/// Compute effective voting power for an account, aggregating delegated stakes.
pub fn voting_power(env: &Env, account: Address) -> i128 {
    let stake_map = stakes(env);
    let mut total: i128 = 0;
    for (staker, info) in stake_map.iter() {
        if resolve_delegate(env, staker.clone()) == account {
            total += info.amount;
        }
    }
    total
}

/// Create a snapshot of voting power for all accounts at the current time.
pub fn create_snapshot(env: &Env) -> u64 {
    let id: u64 = env.storage().instance().get(&KEY_NEXT_SNAPSHOT_ID).unwrap_or(1);
    let stake_map = stakes(env);
    let mut snap: Map<Address, i128> = Map::new(env);
    for (staker, info) in stake_map.iter() {
        let delegate = resolve_delegate(env, staker.clone());
        let prev = snap.get(delegate.clone()).unwrap_or(0);
        snap.set(delegate, prev + info.amount);
    }
    let mut all = snapshots(env);
    all.set(id, snap);
    set_snapshots(env, &all);
    env.storage().instance().set(&KEY_NEXT_SNAPSHOT_ID, &(id + 1));
    id
}

/// Create a proposal if the proposer meets the token threshold.
pub fn create_proposal(env: &Env, proposer: Address) -> u64 {
    let config = get_config(env);
    let power = voting_power(env, proposer.clone());
    assert!(power >= config.proposal_threshold, "below proposal threshold");
    let snapshot_id = create_snapshot(env);
    let now = env.ledger().timestamp();
    let id: u64 = env.storage().instance().get(&KEY_NEXT_PROPOSAL_ID).unwrap_or(1);
    let proposal = Proposal {
        id,
        proposer,
        snapshot_id,
        start_time: now,
        end_time: now + config.voting_period,
        quorum: config.quorum,
        approval_threshold: config.approval_threshold,
        for_votes: 0,
        against_votes: 0,
        executed: false,
    };
    let mut map = proposals(env);
    map.set(id, proposal);
    set_proposals(env, &map);
    env.storage().instance().set(&KEY_NEXT_PROPOSAL_ID, &(id + 1));
    id
}

/// Cast a vote using snapshot-based voting power.
pub fn vote(env: &Env, voter: Address, proposal_id: u64, support: bool) {
    let now = env.ledger().timestamp();
    let mut map = proposals(env);
    let mut proposal = map.get(proposal_id).expect("proposal not found");
    assert!(now >= proposal.start_time && now <= proposal.end_time, "voting period closed");
    let all_snaps = snapshots(env);
    let snap = all_snaps.get(proposal.snapshot_id).expect("snapshot not found");
    let power = snap.get(voter).unwrap_or(0);
    assert!(power > 0, "no voting power");
    if support {
        proposal.for_votes += power;
    } else {
        proposal.against_votes += power;
    }
    map.set(proposal_id, proposal);
    set_proposals(env, &map);
}

/// Finalize a proposal, enforcing quorum and approval threshold.
pub fn finalize_proposal(env: &Env, proposal_id: u64) -> bool {
    let now = env.ledger().timestamp();
    let mut map = proposals(env);
    let mut proposal = map.get(proposal_id).expect("proposal not found");
    assert!(now > proposal.end_time, "voting period not ended");
    let total = proposal.for_votes + proposal.against_votes;
    let passed = total >= proposal.quorum
        && proposal.for_votes * 100 >= total * proposal.approval_threshold;
    proposal.executed = true;
    map.set(proposal_id, proposal);
    set_proposals(env, &map);
    passed
}
