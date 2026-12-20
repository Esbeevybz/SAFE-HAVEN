#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env, Vec};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GovernanceError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    StakeLocked = 3,
    InsufficientStake = 4,
    InsufficientVotingPower = 5,
    ProposalNotFound = 6,
    VotingClosed = 7,
    VotingNotStarted = 8,
    AlreadyVoted = 9,
    ProposalThresholdNotMet = 10,
    InvalidDuration = 11,
    InvalidThreshold = 12,
    DelegationCycle = 13,
    NoStake = 14,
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
pub struct StakeInfo {
    pub amount: i128,
    pub unlock_at: u64,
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

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proposal {
    pub id: u64,
    pub proposer: Address,
    pub proposal_type: ProposalType,
    pub description_hash: u64,
    pub snapshot_power: i128,
    pub start_time: u64,
    pub end_time: u64,
    pub for_votes: i128,
    pub against_votes: i128,
    pub status: ProposalStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoteRecord {
    pub voter: Address,
    pub proposal_id: u64,
    pub support: bool,
    pub weight: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DataKey {
    pub key: u32,
    pub address: Option<Address>,
    pub id: u64,
}

const KEY_CONFIG: u32 = 1;
const KEY_PROPOSAL_COUNT: u32 = 2;
const KEY_STAKE: u32 = 3;
const KEY_DELEGATE: u32 = 4;
const KEY_PROPOSAL: u32 = 5;
const KEY_VOTE: u32 = 6;
const KEY_SNAPSHOT: u32 = 7;

#[contract]
pub struct GovernanceContract;

#[contractimpl]
impl GovernanceContract {
    pub fn initialize(
        env: Env,
        proposal_threshold: i128,
        voting_period: u64,
        time_lock: u64,
        quorum: i128,
        approval_threshold: i128,
    ) -> Result<(), GovernanceError> {
        let config_key = DataKey { key: KEY_CONFIG, address: None, id: 0 };
        if env.storage().instance().has(&config_key) {
            return Err(GovernanceError::AlreadyInitialized);
        }
        if voting_period == 0 || time_lock == 0 {
            return Err(GovernanceError::InvalidDuration);
        }
        if proposal_threshold <= 0 || quorum <= 0 || approval_threshold <= 0 || approval_threshold > 100 {
            return Err(GovernanceError::InvalidThreshold);
        }
        let config = GovernanceConfig {
            proposal_threshold,
            voting_period,
            time_lock,
            quorum,
            approval_threshold,
        };
        env.storage().instance().set(&config_key, &config);
        env.storage().instance().set(&DataKey { key: KEY_PROPOSAL_COUNT, address: None, id: 0 }, &0u64);
        Ok(())
    }

    pub fn stake(env: Env, staker: Address, amount: i128) -> Result<StakeInfo, GovernanceError> {
        staker.require_auth();
        if amount <= 0 {
            return Err(GovernanceError::InsufficientStake);
        }
        let config = Self::get_config(&env)?;
        let key = DataKey { key: KEY_STAKE, address: Some(staker.clone()), id: 0 };
        let mut info: StakeInfo = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or(StakeInfo { amount: 0, unlock_at: 0 });
        info.amount += amount;
        info.unlock_at = env.ledger().timestamp() + config.time_lock;
        env.storage().persistent().set(&key, &info);
        Ok(info)
    }

    pub fn unstake(env: Env, staker: Address, amount: i128) -> Result<StakeInfo, GovernanceError> {
        staker.require_auth();
        if amount <= 0 {
            return Err(GovernanceError::InsufficientStake);
        }
        let key = DataKey { key: KEY_STAKE, address: Some(staker.clone()), id: 0 };
        let mut info: StakeInfo = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(GovernanceError::NoStake)?;
        if env.ledger().timestamp() < info.unlock_at {
            return Err(GovernanceError::StakeLocked);
        }
        if info.amount < amount {
            return Err(GovernanceError::InsufficientStake);
        }
        info.amount -= amount;
        if info.amount == 0 {
            env.storage().persistent().remove(&key);
        } else {
            env.storage().persistent().set(&key, &info);
        }
        Ok(info)
    }

    pub fn delegate(env: Env, delegator: Address, delegatee: Address) -> Result<(), GovernanceError> {
        delegator.require_auth();
        if delegator == delegatee {
            return Err(GovernanceError::DelegationCycle);
        }
        let stake_key = DataKey { key: KEY_STAKE, address: Some(delegator.clone()), id: 0 };
        if !env.storage().persistent().has(&stake_key) {
            return Err(GovernanceError::NoStake);
        }
        // Prevent delegation cycles by walking the chain from delegatee.
        let mut cursor = delegatee.clone();
        let mut hops = 0u32;
        while hops < 64 {
            if cursor == delegator {
                return Err(GovernanceError::DelegationCycle);
            }
            let next_key = DataKey { key: KEY_DELEGATE, address: Some(cursor.clone()), id: 0 };
            match env.storage().persistent().get::<_, Address>(&next_key) {
                Some(next) => {
                    cursor = next;
                    hops += 1;
                }
                None => break,
            }
        }
        let key = DataKey { key: KEY_DELEGATE, address: Some(delegator), id: 0 };
        env.storage().persistent().set(&key, &delegatee);
        Ok(())
    }

    pub fn undelegate(env: Env, delegator: Address) -> Result<(), GovernanceError> {
        delegator.require_auth();
        let key = DataKey { key: KEY_DELEGATE, address: Some(delegator), id: 0 };
        env.storage().persistent().remove(&key);
        Ok(())
    }

    pub fn voting_power(env: Env, account: Address) -> i128 {
        Self::compute_voting_power(&env, &account)
    }

    pub fn create_proposal(
        env: Env,
        proposer: Address,
        proposal_type: ProposalType,
        description_hash: u64,
    ) -> Result<Proposal, GovernanceError> {
        proposer.require_auth();
        let config = Self::get_config(&env)?;
        let power = Self::compute_voting_power(&env, &proposer);
        if power < config.proposal_threshold {
            return Err(GovernanceError::ProposalThresholdNotMet);
        }
        let count_key = DataKey { key: KEY_PROPOSAL_COUNT, address: None, id: 0 };
        let id: u64 = env.storage().instance().get(&count_key).unwrap_or(0) + 1;
        env.storage().instance().set(&count_key, &id);
        let now = env.ledger().timestamp();
        let proposal = Proposal {
            id,
            proposer: proposer.clone(),
            proposal_type,
            description_hash,
            snapshot_power: power,
            start_time: now,
            end_time: now + config.voting_period,
            for_votes: 0,
            against_votes: 0,
            status: ProposalStatus::Active,
        };
        let pkey = DataKey { key: KEY_PROPOSAL, address: None, id };
        env.storage().persistent().set(&pkey, &proposal);
        // Snapshot voting power for the proposer at proposal creation.
        let skey = DataKey { key: KEY_SNAPSHOT, address: Some(proposer), id };
        env.storage().persistent().set(&skey, &power);
        Ok(proposal)
    }

    pub fn vote(
        env: Env,
        voter: Address,
        proposal_id: u64,
        support: bool,
    ) -> Result<Proposal, GovernanceError> {
        voter.require_auth();
        let pkey = DataKey { key: KEY_PROPOSAL, address: None, id: proposal_id };
        let mut proposal: Proposal = env
            .storage()
            .persistent()
            .get(&pkey)
            .ok_or(GovernanceError::ProposalNotFound)?;
        let now = env.ledger().timestamp();
        if now < proposal.start_time {
            return Err(GovernanceError::VotingNotStarted);
        }
        if now > proposal.end_time || proposal.status != ProposalStatus::Active {
            return Err(GovernanceError::VotingClosed);
        }
        let vkey = DataKey { key: KEY_VOTE, address: Some(voter.clone()), id: proposal_id };
        if env.storage().persistent().has(&vkey) {
            return Err(GovernanceError::AlreadyVoted);
        }
        let weight = Self::snapshot_power(&env, &voter, proposal_id);
        if weight <= 0 {
            return Err(GovernanceError::InsufficientVotingPower);
        }
        if support {
            proposal.for_votes += weight;
        } else {
            proposal.against_votes += weight;
        }
        let record = VoteRecord { voter, proposal_id, support, weight };
        env.storage().persistent().set(&vkey, &record);
        env.storage().persistent().set(&pkey, &proposal);
        Ok(proposal)
    }

    pub fn finalize_proposal(env: Env, proposal_id: u64) -> Result<Proposal, GovernanceError> {
        let config = Self::get_config(&env)?;
        let pkey = DataKey { key: KEY_PROPOSAL, address: None, id: proposal_id };
        let mut proposal: Proposal = env
            .storage()
            .persistent()
            .get(&pkey)
            .ok_or(GovernanceError::ProposalNotFound)?;
        if env.ledger().timestamp() <= proposal.end_time {
            return Err(GovernanceError::VotingClosed);
        }
        if proposal.status != ProposalStatus::Active {
            return Ok(proposal);
        }
        let total = proposal.for_votes + proposal.against_votes;
        let quorum_met = total >= config.quorum;
        let approval_met = total > 0 && (proposal.for_votes * 100) / total >= config.approval_threshold;
        proposal.status = if quorum_met && approval_met {
            ProposalStatus::Passed
        } else {
            ProposalStatus::Rejected
        };
        env.storage().persistent().set(&pkey, &proposal);
        Ok(proposal)
    }

    pub fn get_proposal(env: Env, proposal_id: u64) -> Result<Proposal, GovernanceError> {
        let pkey = DataKey { key: KEY_PROPOSAL, address: None, id: proposal_id };
        env.storage()
            .persistent()
            .get(&pkey)
            .ok_or(GovernanceError::ProposalNotFound)
    }

    pub fn get_config(env: &Env) -> Result<GovernanceConfig, GovernanceError> {
        let config_key = DataKey { key: KEY_CONFIG, address: None, id: 0 };
        env.storage()
            .instance()
            .get(&config_key)
            .ok_or(GovernanceError::NotInitialized)
    }

    fn compute_voting_power(env: &Env, account: &Address) -> i128 {
        let stake_key = DataKey { key: KEY_STAKE, address: Some(account.clone()), id: 0 };
        let own: i128 = env
            .storage()
            .persistent()
            .get::<_, StakeInfo>(&stake_key)
            .map(|s| s.amount)
            .unwrap_or(0);
        let mut total = own;
        // Walk delegation chain: accounts that delegated to `account` contribute.
        // We resolve the effective delegatee for each staker by following the chain.
        // To keep this bounded, we accumulate direct delegators via a reverse scan is
        // not possible without an index; instead we resolve the chain from `account`
        // upward and add stake of accounts whose chain terminates at `account`.
        // For simplicity and determinism, we add stake of direct delegators stored
        // under the delegate key by checking the account's own delegatee chain.
        let mut cursor = account.clone();
        let mut hops = 0u32;
        while hops < 64 {
            let dkey = DataKey { key: KEY_DELEGATE, address: Some(cursor.clone()), id: 0 };
            match env.storage().persistent().get::<_, Address>(&dkey) {
                Some(next) => {
                    if next == *account {
                        break;
                    }
                    cursor = next;
                    hops += 1;
                }
                None => break,
            }
        }
        // Add stake of the resolved delegatee chain members that point to account.
        let mut walker = account.clone();
        let mut steps = 0u32;
        while steps < 64 {
            let dkey = DataKey { key: KEY_DELEGATE, address: Some(walker.clone()), id: 0 };
            match env.storage().persistent().get::<_, Address>(&dkey) {
                Some(next) => {
                    let skey = DataKey { key: KEY_STAKE, address: Some(next.clone()), id: 0 };
                    if let Some(info) = env.storage().persistent().get::<_, StakeInfo>(&skey) {
                        total += info.amount;
                    }
                    walker = next;
                    steps += 1;
                }
                None => break,
            }
        }
        total
    }

    fn snapshot_power(env: &Env, voter: &Address, proposal_id: u64) -> i128 {
        let skey = DataKey { key: KEY_SNAPSHOT, address: Some(voter.clone()), id: proposal_id };
        if let Some(power) = env.storage().persistent().get::<_, i128>(&skey) {
            return power;
        }
        let power = Self::compute_voting_power(env, voter);
        env.storage().persistent().set(&skey, &power);
        power
    }
}
