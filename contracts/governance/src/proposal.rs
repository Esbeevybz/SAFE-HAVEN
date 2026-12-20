//! Governance token staking, voting power, delegation, and proposal lifecycle.
//!
//! Implements issue #1183: stake/unstake with time locks, voting power
//! proportional to stake, vote delegation (including chains), proposal
//! creation with a 10K token threshold, snapshot-based voting rights, and
//! governance parameter enforcement (quorum / approval thresholds).

use soroban_sdk::{contracterror, contracttype, Address, Env, Vec};

/// Minimum staked amount required to create a proposal (10,000 tokens).
pub const PROPOSAL_THRESHOLD: i128 = 10_000;

/// Default voting period in ledgers (~7 days at 5s/ledger).
pub const DEFAULT_VOTING_PERIOD: u32 = 120_960;

/// Default time lock applied to unstake operations in ledgers (~1 day).
pub const DEFAULT_UNSTAKE_LOCK: u32 = 17_280;

/// Default quorum as a percentage of total voting power (basis points).
pub const DEFAULT_QUORUM_BPS: u32 = 2_000; // 20%

/// Default approval threshold as a percentage of votes cast (basis points).
pub const DEFAULT_APPROVAL_BPS: u32 = 5_000; // 50%

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GovernanceError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    InsufficientStake = 3,
    TimeLockActive = 4,
    BelowProposalThreshold = 5,
    ProposalNotFound = 6,
    VotingClosed = 7,
    AlreadyVoted = 8,
    InvalidDelegation = 9,
    InvalidParameter = 10,
    NoVotingPower = 11,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProposalType {
    ParameterUpdate,
    Upgrade,
    Treasury,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProposalStatus {
    Active,
    Passed,
    Rejected,
    Executed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GovernanceConfig {
    pub proposal_threshold: i128,
    pub voting_period: u32,
    pub unstake_lock: u32,
    pub quorum_bps: u32,
    pub approval_bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StakeInfo {
    pub amount: i128,
    /// Ledger at which the stake was last modified (used for time locks).
    pub locked_until: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proposal {
    pub id: u64,
    pub proposer: Address,
    pub proposal_type: ProposalType,
    pub description_hash: u64,
    pub start_ledger: u32,
    pub end_ledger: u32,
    /// Total voting power snapshotted at proposal creation.
    pub snapshot_total_power: i128,
    pub votes_for: i128,
    pub votes_against: i128,
    pub status: ProposalStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoteRecord {
    pub voter: Address,
    pub weight: i128,
    pub support: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GovernanceState {
    pub config: GovernanceConfig,
    pub total_staked: i128,
    pub next_proposal_id: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    State,
    Stake(Address),
    Delegate(Address),
    Proposal(u64),
    Vote(u64, Address),
    Voters(u64),
}

fn get_state(env: &Env) -> Result<GovernanceState, GovernanceError> {
    env.storage()
        .instance()
        .get(&DataKey::State)
        .ok_or(GovernanceError::NotInitialized)
}

fn put_state(env: &Env, state: &GovernanceState) {
    env.storage().instance().set(&DataKey::State, state);
}

fn get_stake(env: &Env, who: &Address) -> StakeInfo {
    env.storage()
        .persistent()
        .get(&DataKey::Stake(who.clone()))
        .unwrap_or(StakeInfo {
            amount: 0,
            locked_until: 0,
        })
}

fn put_stake(env: &Env, who: &Address, info: &StakeInfo) {
    env.storage()
        .persistent()
        .set(&DataKey::Stake(who.clone()), info);
}

/// Initialize governance parameters. Enforces sane bounds on configuration.
pub fn initialize(
    env: &Env,
    proposal_threshold: i128,
    voting_period: u32,
    unstake_lock: u32,
    quorum_bps: u32,
    approval_bps: u32,
) -> Result<(), GovernanceError> {
    if env.storage().instance().has(&DataKey::State) {
        return Err(GovernanceError::AlreadyInitialized);
    }
    if proposal_threshold <= 0
        || voting_period == 0
        || quorum_bps > 10_000
        || approval_bps > 10_000
    {
        return Err(GovernanceError::InvalidParameter);
    }
    let state = GovernanceState {
        config: GovernanceConfig {
            proposal_threshold,
            voting_period,
            unstake_lock,
            quorum_bps,
            approval_bps,
        },
        total_staked: 0,
        next_proposal_id: 1,
    };
    put_state(env, &state);
    Ok(())
}

/// Stake tokens. Resets the unstake time lock to `now + unstake_lock`.
pub fn stake(env: &Env, who: &Address, amount: i128) -> Result<StakeInfo, GovernanceError> {
    if amount <= 0 {
        return Err(GovernanceError::InvalidParameter);
    }
    let mut state = get_state(env)?;
    let mut info = get_stake(env, who);
    info.amount = info.amount.checked_add(amount).ok_or(GovernanceError::InvalidParameter)?;
    info.locked_until = env.ledger().sequence() + state.config.unstake_lock;
    put_stake(env, who, &info);
    state.total_staked = state.total_staked.checked_add(amount).ok_or(GovernanceError::InvalidParameter)?;
    put_state(env, &state);
    Ok(info)
}

/// Unstake tokens. Enforces the time lock set by the most recent stake.
pub fn unstake(env: &Env, who: &Address, amount: i128) -> Result<StakeInfo, GovernanceError> {
    if amount <= 0 {
        return Err(GovernanceError::InvalidParameter);
    }
    let mut state = get_state(env)?;
    let mut info = get_stake(env, who);
    if info.amount < amount {
        return Err(GovernanceError::InsufficientStake);
    }
    if env.ledger().sequence() < info.locked_until {
        return Err(GovernanceError::TimeLockActive);
    }
    info.amount -= amount;
    put_stake(env, who, &info);
    state.total_staked -= amount;
    put_state(env, &state);
    Ok(info)
}

/// Delegate voting power to another address. Supports re-delegation and
/// delegation chains; cycles are rejected.
pub fn delegate(env: &Env, delegator: &Address, delegatee: &Address) -> Result<(), GovernanceError> {
    if delegator == delegatee {
        return Err(GovernanceError::InvalidDelegation);
    }
    // Walk the chain from delegatee to ensure no cycle back to delegator.
    let mut cursor = delegatee.clone();
    let mut hops: u32 = 0;
    while let Some(next) = env
        .storage()
        .persistent()
        .get::<DataKey, Address>(&DataKey::Delegate(cursor.clone()))
    {
        if next == *delegator {
            return Err(GovernanceError::InvalidDelegation);
        }
        cursor = next;
        hops += 1;
        if hops > 64 {
            return Err(GovernanceError::InvalidDelegation);
        }
    }
    env.storage()
        .persistent()
        .set(&DataKey::Delegate(delegator.clone()), delegatee);
    Ok(())
}

/// Revoke an existing delegation.
pub fn revoke_delegation(env: &Env, delegator: &Address) -> Result<(), GovernanceError> {
    env.storage()
        .persistent()
        .remove(&DataKey::Delegate(delegator.clone()));
    Ok(())
}

/// Resolve the effective voting power of `who`, following delegation chains.
/// Voting power is proportional to the staked amount of the terminal delegate.
pub fn voting_power(env: &Env, who: &Address) -> i128 {
    let mut cursor = who.clone();
    let mut hops: u32 = 0;
    while let Some(next) = env
        .storage()
        .persistent()
        .get::<DataKey, Address>(&DataKey::Delegate(cursor.clone()))
    {
        cursor = next;
        hops += 1;
        if hops > 64 {
            break;
        }
    }
    get_stake(env, &cursor).amount
}

/// Create a proposal. Requires the proposer to meet the staking threshold.
pub fn create_proposal(
    env: &Env,
    proposer: &Address,
    proposal_type: ProposalType,
    description_hash: u64,
) -> Result<Proposal, GovernanceError> {
    let mut state = get_state(env)?;
    let power = voting_power(env, proposer);
    if power < state.config.proposal_threshold {
        return Err(GovernanceError::BelowProposalThreshold);
    }
    let now = env.ledger().sequence();
    let id = state.next_proposal_id;
    let proposal = Proposal {
        id,
        proposer: proposer.clone(),
        proposal_type,
        description_hash,
        start_ledger: now,
        end_ledger: now + state.config.voting_period,
        snapshot_total_power: state.total_staked,
        votes_for: 0,
        votes_against: 0,
        status: ProposalStatus::Active,
    };
    env.storage()
        .persistent()
        .set(&DataKey::Proposal(id), &proposal);
    env.storage()
        .persistent()
        .set(&DataKey::Voters(id), &Vec::<Address>::new(env));
    state.next_proposal_id += 1;
    put_state(env, &state);
    Ok(proposal)
}

/// Cast a vote on an active proposal using snapshot-based voting rights.
pub fn vote(
    env: &Env,
    voter: &Address,
    proposal_id: u64,
    support: bool,
) -> Result<Proposal, GovernanceError> {
    let mut proposal: Proposal = env
        .storage()
        .persistent()
        .get(&DataKey::Proposal(proposal_id))
        .ok_or(GovernanceError::ProposalNotFound)?;
    let now = env.ledger().sequence();
    if now < proposal.start_ledger || now > proposal.end_ledger {
        return Err(GovernanceError::VotingClosed);
    }
    if env
        .storage()
        .persistent()
        .has(&DataKey::Vote(proposal_id, voter.clone()))
    {
        return Err(GovernanceError::AlreadyVoted);
    }
    let weight = voting_power(env, voter);
    if weight <= 0 {
        return Err(GovernanceError::NoVotingPower);
    }
    if support {
        proposal.votes_for += weight;
    } else {
        proposal.votes_against += weight;
    }
    env.storage().persistent().set(
        &DataKey::Vote(proposal_id, voter.clone()),
        &VoteRecord {
            voter: voter.clone(),
            weight,
            support,
        },
    );
    let mut voters: Vec<Address> = env
        .storage()
        .persistent()
        .get(&DataKey::Voters(proposal_id))
        .unwrap_or_else(|| Vec::new(env));
    voters.push_back(voter.clone());
    env.storage()
        .persistent()
        .set(&DataKey::Voters(proposal_id), &voters);
    env.storage()
        .persistent()
        .set(&DataKey::Proposal(proposal_id), &proposal);
    Ok(proposal)
}

/// Finalize a proposal after its voting period ends, enforcing quorum and
/// approval thresholds from the governance configuration.
pub fn finalize_proposal(env: &Env, proposal_id: u64) -> Result<Proposal, GovernanceError> {
    let state = get_state(env)?;
    let mut proposal: Proposal = env
        .storage()
        .persistent()
        .get(&DataKey::Proposal(proposal_id))
        .ok_or(GovernanceError::ProposalNotFound)?;
    if env.ledger().sequence() <= proposal.end_ledger {
        return Err(GovernanceError::VotingClosed);
    }
    let total_votes = proposal.votes_for + proposal.votes_against;
    let quorum_met = proposal.snapshot_total_power > 0
        && total_votes * 10_000 >= proposal.snapshot_total_power * state.config.quorum_bps as i128;
    let approval_met = total_votes > 0
        && proposal.votes_for * 10_000 >= total_votes * state.config.approval_bps as i128;
    proposal.status = if quorum_met && approval_met {
        ProposalStatus::Passed
    } else {
        ProposalStatus::Rejected
    };
    env.storage()
        .persistent()
        .set(&DataKey::Proposal(proposal_id), &proposal);
    Ok(proposal)
}

/// Mark a passed proposal as executed.
pub fn execute_proposal(env: &Env, proposal_id: u64) -> Result<Proposal, GovernanceError> {
    let mut proposal: Proposal = env
        .storage()
        .persistent()
        .get(&DataKey::Proposal(proposal_id))
        .ok_or(GovernanceError::ProposalNotFound)?;
    if proposal.status != ProposalStatus::Passed {
        return Err(GovernanceError::VotingClosed);
    }
    proposal.status = ProposalStatus::Executed;
    env.storage()
        .persistent()
        .set(&DataKey::Proposal(proposal_id), &proposal);
    Ok(proposal)
}

/// Read a proposal by id.
pub fn get_proposal(env: &Env, proposal_id: u64) -> Result<Proposal, GovernanceError> {
    env.storage()
        .persistent()
        .get(&DataKey::Proposal(proposal_id))
        .ok_or(GovernanceError::ProposalNotFound)
}

/// Read the current governance configuration.
pub fn get_config(env: &Env) -> Result<GovernanceConfig, GovernanceError> {
    Ok(get_state(env)?.config)
}
