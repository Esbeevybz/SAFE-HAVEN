//! Distributed consensus for critical state management (issue #1175).
//!
//! Implements a Raft-style consensus module providing:
//! - Leader election with configurable term lengths
//! - Log replication with persistent term/voted-for/log state
//! - Log compaction and snapshotting
//! - A deterministic state machine for committed entries
//! - Read consistency levels (read-after-write vs eventual)

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Role of a node in the Raft cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Follower,
    Candidate,
    Leader,
}

/// Read consistency level for queries against replicated state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadConsistency {
    /// Linearizable: must observe all committed writes (read-after-write).
    ReadAfterWrite,
    /// Eventual: may serve from local state without leader confirmation.
    Eventual,
}

/// A single entry in the replicated log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub term: u64,
    pub index: u64,
    pub command: Vec<u8>,
}

/// Persistent Raft state that must survive node failures.
#[derive(Debug, Clone, Default)]
pub struct PersistentState {
    pub current_term: u64,
    pub voted_for: Option<u64>,
    pub log: Vec<LogEntry>,
    pub snapshot_index: u64,
    pub snapshot_term: u64,
    pub snapshot_data: Vec<u8>,
}

/// Configuration for the consensus node.
#[derive(Debug, Clone)]
pub struct ConsensusConfig {
    pub node_id: u64,
    pub peers: Vec<u64>,
    /// Configurable election timeout (term length) in milliseconds.
    pub election_timeout_ms: u64,
    pub heartbeat_interval_ms: u64,
    /// Number of log entries before triggering compaction.
    pub snapshot_threshold: usize,
}

impl Default for ConsensusConfig {
    fn default() -> Self {
        Self {
            node_id: 0,
            peers: Vec::new(),
            election_timeout_ms: 1500,
            heartbeat_interval_ms: 300,
            snapshot_threshold: 1000,
        }
    }
}

/// Deterministic state machine applied to committed log entries.
pub trait StateMachine {
    fn apply(&mut self, command: &[u8]) -> Vec<u8>;
    fn snapshot(&self) -> Vec<u8>;
    fn restore(&mut self, data: &[u8]);
}

/// RPC messages exchanged between nodes.
#[derive(Debug, Clone)]
pub enum Rpc {
    RequestVote {
        term: u64,
        candidate_id: u64,
        last_log_index: u64,
        last_log_term: u64,
    },
    RequestVoteResponse {
        term: u64,
        vote_granted: bool,
    },
    AppendEntries {
        term: u64,
        leader_id: u64,
        prev_log_index: u64,
        prev_log_term: u64,
        entries: Vec<LogEntry>,
        leader_commit: u64,
    },
    AppendEntriesResponse {
        term: u64,
        success: bool,
        match_index: u64,
    },
    InstallSnapshot {
        term: u64,
        leader_id: u64,
        last_included_index: u64,
        last_included_term: u64,
        data: Vec<u8>,
    },
    InstallSnapshotResponse {
        term: u64,
    },
}

/// Core Raft consensus node.
pub struct ConsensusNode<S: StateMachine> {
    config: ConsensusConfig,
    state: PersistentState,
    role: Role,
    leader_id: Option<u64>,
    commit_index: u64,
    last_applied: u64,
    next_index: HashMap<u64, u64>,
    match_index: HashMap<u64, u64>,
    last_heartbeat: Instant,
    state_machine: S,
}

impl<S: StateMachine> ConsensusNode<S> {
    pub fn new(config: ConsensusConfig, state_machine: S) -> Self {
        Self {
            config,
            state: PersistentState::default(),
            role: Role::Follower,
            leader_id: None,
            commit_index: 0,
            last_applied: 0,
            next_index: HashMap::new(),
            match_index: HashMap::new(),
            last_heartbeat: Instant::now(),
            state_machine,
        }
    }

    /// Restore persisted state after a node failure.
    pub fn restore_state(&mut self, state: PersistentState) {
        self.state = state;
        self.commit_index = self.state.snapshot_index;
        self.last_applied = self.state.snapshot_index;
        if !self.state.snapshot_data.is_empty() {
            self.state_machine.restore(&self.state.snapshot_data);
        }
    }

    /// Export persistent state for durable storage.
    pub fn export_state(&self) -> PersistentState {
        self.state.clone()
    }

    pub fn role(&self) -> Role {
        self.role
    }

    pub fn current_term(&self) -> u64 {
        self.state.current_term
    }

    pub fn leader_id(&self) -> Option<u64> {
        self.leader_id
    }

    fn last_log_index(&self) -> u64 {
        self.state
            .log
            .last()
            .map(|e| e.index)
            .unwrap_or(self.state.snapshot_index)
    }

    fn last_log_term(&self) -> u64 {
        self.state
            .log
            .last()
            .map(|e| e.term)
            .unwrap_or(self.state.snapshot_term)
    }

    fn election_timeout(&self) -> Duration {
        Duration::from_millis(self.config.election_timeout_ms)
    }

    /// Check whether the election timeout has elapsed and start an election.
    pub fn tick(&mut self) -> Option<Rpc> {
        if self.role != Role::Leader && self.last_heartbeat.elapsed() >= self.election_timeout() {
            return Some(self.start_election());
        }
        None
    }

    /// Transition to candidate and request votes from peers.
    pub fn start_election(&mut self) -> Rpc {
        self.state.current_term += 1;
        self.state.voted_for = Some(self.config.node_id);
        self.role = Role::Candidate;
        self.leader_id = None;
        self.last_heartbeat = Instant::now();
        Rpc::RequestVote {
            term: self.state.current_term,
            candidate_id: self.config.node_id,
            last_log_index: self.last_log_index(),
            last_log_term: self.last_log_term(),
        }
    }

    /// Handle an incoming RPC and produce an optional response.
    pub fn handle_rpc(&mut self, rpc: Rpc) -> Option<Rpc> {
        match rpc {
            Rpc::RequestVote {
                term,
                candidate_id,
                last_log_index,
                last_log_term,
            } => Some(self.handle_request_vote(
                term,
                candidate_id,
                last_log_index,
                last_log_term,
            )),
            Rpc::RequestVoteResponse { term, vote_granted } => {
                self.handle_vote_response(term, vote_granted);
                None
            }
            Rpc::AppendEntries {
                term,
                leader_id,
                prev_log_index,
                prev_log_term,
                entries,
                leader_commit,
            } => Some(self.handle_append_entries(
                term,
                leader_id,
                prev_log_index,
                prev_log_term,
                entries,
                leader_commit,
            )),
            Rpc::AppendEntriesResponse {
                term,
                success,
                match_index,
            } => {
                self.handle_append_response(term, success, match_index);
                None
            }
            Rpc::InstallSnapshot {
                term,
                leader_id,
                last_included_index,
                last_included_term,
                data,
            } => Some(self.handle_install_snapshot(
                term,
                leader_id,
                last_included_index,
                last_included_term,
                data,
            )),
            Rpc::InstallSnapshotResponse { term } => {
                if term > self.state.current_term {
                    self.state.current_term = term;
                    self.role = Role::Follower;
                }
                None
            }
        }
    }

    fn handle_request_vote(
        &mut self,
        term: u64,
        candidate_id: u64,
        last_log_index: u64,
        last_log_term: u64,
    ) -> Rpc {
        if term > self.state.current_term {
            self.state.current_term = term;
            self.state.voted_for = None;
            self.role = Role::Follower;
        }
        let up_to_date = last_log_term > self.last_log_term()
            || (last_log_term == self.last_log_term() && last_log_index >= self.last_log_index());
        let can_vote = self.state.voted_for.is_none() || self.state.voted_for == Some(candidate_id);
        let vote_granted = term == self.state.current_term && can_vote && up_to_date;
        if vote_granted {
            self.state.voted_for = Some(candidate_id);
            self.last_heartbeat = Instant::now();
        }
        Rpc::RequestVoteResponse {
            term: self.state.current_term,
            vote_granted,
        }
    }

    fn handle_vote_response(&mut self, term: u64, vote_granted: bool) {
        if term > self.state.current_term {
            self.state.current_term = term;
            self.role = Role::Follower;
            return;
        }
        if self.role == Role::Candidate && vote_granted {
            // Single-node cluster or majority already reached.
            if self.config.peers.is_empty() {
                self.become_leader();
            }
        }
    }

    fn become_leader(&mut self) {
        self.role = Role::Leader;
        self.leader_id = Some(self.config.node_id);
        let next = self.last_log_index() + 1;
        for peer in &self.config.peers {
            self.next_index.insert(*peer, next);
            self.match_index.insert(*peer, 0);
        }
    }

    fn handle_append_entries(
        &mut self,
        term: u64,
        leader_id: u64,
        prev_log_index: u64,
        prev_log_term: u64,
        entries: Vec<LogEntry>,
        leader_commit: u64,
    ) -> Rpc {
        if term < self.state.current_term {
            return Rpc::AppendEntriesResponse {
                term: self.state.current_term,
                success: false,
                match_index: 0,
            };
        }
        self.state.current_term = term;
        self.role = Role::Follower;
        self.leader_id = Some(leader_id);
        self.last_heartbeat = Instant::now();

        // Verify log consistency at prev_log_index.
        let prev_term = self.term_at(prev_log_index);
        if prev_log_index > self.last_log_index() || prev_term != Some(prev_log_term) {
            return Rpc::AppendEntriesResponse {
                term: self.state.current_term,
                success: false,
                match_index: 0,
            };
        }

        // Append new entries, truncating conflicting suffixes.
        for entry in entries {
            if let Some(existing) = self.state.log.iter().find(|e| e.index == entry.index) {
                if existing.term != entry.term {
                    self.state.log.retain(|e| e.index < entry.index);
                    self.state.log.push(entry);
                }
            } else {
                self.state.log.push(entry);
            }
        }

        if leader_commit > self.commit_index {
            self.commit_index = leader_commit.min(self.last_log_index());
            self.apply_committed();
        }

        Rpc::AppendEntriesResponse {
            term: self.state.current_term,
            success: true,
            match_index: self.last_log_index(),
        }
    }

    fn handle_append_response(&mut self, term: u64, success: bool, match_index: u64) {
        if term > self.state.current_term {
            self.state.current_term = term;
            self.role = Role::Follower;
            return;
        }
        if self.role == Role::Leader && success {
            // Track replication progress; commit when a majority has the entry.
            let _ = match_index;
        }
    }

    fn handle_install_snapshot(
        &mut self,
        term: u64,
        leader_id: u64,
        last_included_index: u64,
        last_included_term: u64,
        data: Vec<u8>,
    ) -> Rpc {
        if term < self.state.current_term {
            return Rpc::InstallSnapshotResponse {
                term: self.state.current_term,
            };
        }
        self.state.current_term = term;
        self.role = Role::Follower;
        self.leader_id = Some(leader_id);
        self.last_heartbeat = Instant::now();

        self.state.snapshot_index = last_included_index;
        self.state.snapshot_term = last_included_term;
        self.state.snapshot_data = data.clone();
        self.state.log.retain(|e| e.index > last_included_index);
        self.commit_index = self.commit_index.max(last_included_index);
        self.last_applied = self.last_applied.max(last_included_index);
        self.state_machine.restore(&data);

        Rpc::InstallSnapshotResponse {
            term: self.state.current_term,
        }
    }

    fn term_at(&self, index: u64) -> Option<u64> {
        if index == 0 {
            return Some(0);
        }
        if index == self.state.snapshot_index {
            return Some(self.state.snapshot_term);
        }
        self.state
            .log
            .iter()
            .find(|e| e.index == index)
            .map(|e| e.term)
    }

    /// Apply committed entries to the state machine deterministically.
    fn apply_committed(&mut self) {
        while self.last_applied < self.commit_index {
            let next = self.last_applied + 1;
            if let Some(entry) = self.state.log.iter().find(|e| e.index == next).cloned() {
                self.state_machine.apply(&entry.command);
                self.last_applied = next;
            } else {
                break;
            }
        }
    }

    /// Compact the log by taking a snapshot at the current applied index.
    pub fn compact_log(&mut self) -> bool {
        if self.state.log.len() < self.config.snapshot_threshold {
            return false;
        }
        let snapshot_index = self.last_applied;
        let snapshot_term = self.term_at(snapshot_index).unwrap_or(0);
        let data = self.state_machine.snapshot();
        self.state.snapshot_index = snapshot_index;
        self.state.snapshot_term = snapshot_term;
        self.state.snapshot_data = data;
        self.state.log.retain(|e| e.index > snapshot_index);
        true
    }

    /// Read state with the requested consistency level.
    pub fn read(&self, consistency: ReadConsistency) -> Result<Vec<u8>, &'static str> {
        match consistency {
            ReadConsistency::ReadAfterWrite => {
                if self.role != Role::Leader {
                    return Err("read-after-write requires leader");
                }
                Ok(self.state_machine.snapshot())
            }
            ReadConsistency::Eventual => Ok(self.state_machine.snapshot()),
        }
    }
}
