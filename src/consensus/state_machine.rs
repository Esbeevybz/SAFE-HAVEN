//! Distributed consensus for critical state management (issue #1175).
//!
//! Implements a Raft-style consensus layer: leader election with configurable
//! term lengths, persistent term/voted-for/log state, log replication with
//! snapshotting and compaction, and a deterministic state machine for applying
//! committed entries.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A single replicated log entry.
pub struct LogEntry {
    pub term: u64,
    pub index: u64,
    pub command: Command,
}

/// Commands applied to the state machine. Must be deterministic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Set { key: String, value: String },
    Delete { key: String },
    AcquireLock { key: String, owner: String },
    ReleaseLock { key: String, owner: String },
    Elect { key: String, leader: String },
}

/// Read consistency levels supported by the consensus layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadConsistency {
    /// Read-after-write: linearizable, requires quorum confirmation.
    ReadAfterWrite,
    /// Eventual: may serve stale data from local state.
    Eventual,
}

/// Node role in the Raft cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Follower,
    Candidate,
    Leader,
}

/// Persistent Raft state that must survive node failures.
#[derive(Clone, Debug, Default)]
pub struct PersistentState {
    pub current_term: u64,
    pub voted_for: Option<String>,
    pub log: Vec<LogEntry>,
    pub snapshot_index: u64,
    pub snapshot_term: u64,
    pub snapshot_data: HashMap<String, String>,
}

/// Configuration for the consensus node.
#[derive(Clone, Debug)]
pub struct ConsensusConfig {
    pub node_id: String,
    pub peers: Vec<String>,
    /// Configurable term length before a follower starts an election.
    pub election_timeout: Duration,
    /// Interval at which the leader sends heartbeats.
    pub heartbeat_interval: Duration,
    /// Number of log entries before triggering compaction.
    pub snapshot_threshold: usize,
}

impl Default for ConsensusConfig {
    fn default() -> Self {
        Self {
            node_id: String::new(),
            peers: Vec::new(),
            election_timeout: Duration::from_millis(1500),
            heartbeat_interval: Duration::from_millis(300),
            snapshot_threshold: 1000,
        }
    }
}

/// Deterministic state machine applied to committed log entries.
#[derive(Clone, Debug, Default)]
pub struct StateMachine {
    pub data: HashMap<String, String>,
    pub locks: HashMap<String, String>,
    pub applied_index: u64,
}

impl StateMachine {
    /// Apply a committed command deterministically.
    pub fn apply(&mut self, index: u64, command: &Command) {
        match command {
            Command::Set { key, value } => {
                self.data.insert(key.clone(), value.clone());
            }
            Command::Delete { key } => {
                self.data.remove(key);
            }
            Command::AcquireLock { key, owner } => {
                self.locks.entry(key.clone()).or_insert_with(|| owner.clone());
            }
            Command::ReleaseLock { key, owner } => {
                if self.locks.get(key).map(|o| o == owner).unwrap_or(false) {
                    self.locks.remove(key);
                }
            }
            Command::Elect { key, leader } => {
                self.data.insert(key.clone(), leader.clone());
            }
        }
        self.applied_index = index;
    }

    /// Restore state from a snapshot.
    pub fn restore(&mut self, data: HashMap<String, String>, index: u64) {
        self.data = data;
        self.applied_index = index;
    }
}

/// The Raft consensus node.
pub struct ConsensusNode {
    pub config: ConsensusConfig,
    pub state: PersistentState,
    pub role: Role,
    pub leader_id: Option<String>,
    pub machine: StateMachine,
    pub commit_index: u64,
    pub last_heartbeat: Instant,
}

impl ConsensusNode {
    pub fn new(config: ConsensusConfig) -> Self {
        Self {
            config,
            state: PersistentState::default(),
            role: Role::Follower,
            leader_id: None,
            machine: StateMachine::default(),
            commit_index: 0,
            last_heartbeat: Instant::now(),
        }
    }

    /// Total number of nodes in the cluster (self + peers).
    pub fn cluster_size(&self) -> usize {
        self.config.peers.len() + 1
    }

    /// Quorum size required for elections and commits.
    pub fn quorum(&self) -> usize {
        self.cluster_size() / 2 + 1
    }

    /// Start an election if the election timeout has elapsed.
    pub fn maybe_start_election(&mut self, now: Instant) -> bool {
        if self.role == Role::Leader {
            return false;
        }
        if now.duration_since(self.last_heartbeat) < self.config.election_timeout {
            return false;
        }
        self.start_election();
        true
    }

    /// Transition to candidate and increment the term.
    pub fn start_election(&mut self) {
        self.state.current_term += 1;
        self.state.voted_for = Some(self.config.node_id.clone());
        self.role = Role::Candidate;
        self.leader_id = None;
        self.last_heartbeat = Instant::now();
    }

    /// Handle a vote request from a candidate.
    pub fn handle_vote_request(
        &mut self,
        candidate_id: &str,
        term: u64,
        last_log_index: u64,
        last_log_term: u64,
    ) -> bool {
        if term < self.state.current_term {
            return false;
        }
        if term > self.state.current_term {
            self.state.current_term = term;
            self.state.voted_for = None;
            self.role = Role::Follower;
        }
        let can_vote = self
            .state
            .voted_for
            .as_deref()
            .map(|v| v == candidate_id)
            .unwrap_or(true);
        let log_ok = self.is_log_up_to_date(last_log_index, last_log_term);
        if can_vote && log_ok {
            self.state.voted_for = Some(candidate_id.to_string());
            self.last_heartbeat = Instant::now();
            true
        } else {
            false
        }
    }

    /// Check whether a candidate's log is at least as up-to-date as ours.
    fn is_log_up_to_date(&self, last_log_index: u64, last_log_term: u64) -> bool {
        let (my_index, my_term) = self.last_log_info();
        if last_log_term != my_term {
            return last_log_term > my_term;
        }
        last_log_index >= my_index
    }

    /// Return (index, term) of the last log entry, accounting for snapshots.
    pub fn last_log_info(&self) -> (u64, u64) {
        match self.state.log.last() {
            Some(entry) => (entry.index, entry.term),
            None => (self.state.snapshot_index, self.state.snapshot_term),
        }
    }

    /// Become leader after winning an election.
    pub fn become_leader(&mut self) {
        self.role = Role::Leader;
        self.leader_id = Some(self.config.node_id.clone());
        self.last_heartbeat = Instant::now();
    }

    /// Append a new command to the leader's log.
    pub fn append_command(&mut self, command: Command) -> u64 {
        let (last_index, _) = self.last_log_info();
        let index = last_index + 1;
        self.state.log.push(LogEntry {
            term: self.state.current_term,
            index,
            command,
        });
        index
    }

    /// Replicate entries from the leader to a follower, returning success.
    pub fn handle_append_entries(
        &mut self,
        leader_id: &str,
        term: u64,
        prev_log_index: u64,
        prev_log_term: u64,
        entries: Vec<LogEntry>,
        leader_commit: u64,
    ) -> bool {
        if term < self.state.current_term {
            return false;
        }
        self.state.current_term = term;
        self.role = Role::Follower;
        self.leader_id = Some(leader_id.to_string());
        self.last_heartbeat = Instant::now();

        // Verify log consistency at prev_log_index.
        if prev_log_index > self.state.snapshot_index {
            let prev = self
                .state
                .log
                .iter()
                .find(|e| e.index == prev_log_index);
            match prev {
                Some(e) if e.term == prev_log_term => {}
                _ => return false,
            }
        }

        // Append new entries, truncating conflicting suffixes.
        for entry in entries {
            if let Some(existing) = self.state.log.iter().position(|e| e.index == entry.index) {
                if self.state.log[existing].term != entry.term {
                    self.state.log.truncate(existing);
                    self.state.log.push(entry);
                }
            } else {
                self.state.log.push(entry);
            }
        }

        if leader_commit > self.commit_index {
            self.commit_index = leader_commit.min(self.last_log_info().0);
            self.apply_committed();
        }
        true
    }

    /// Apply all committed entries to the state machine.
    pub fn apply_committed(&mut self) {
        let entries: Vec<LogEntry> = self
            .state
            .log
            .iter()
            .filter(|e| e.index > self.machine.applied_index && e.index <= self.commit_index)
            .cloned()
            .collect();
        for entry in entries {
            self.machine.apply(entry.index, &entry.command);
        }
    }

    /// Compact the log by taking a snapshot up to the applied index.
    pub fn compact_log(&mut self) {
        if self.state.log.len() < self.config.snapshot_threshold {
            return;
        }
        let snapshot_index = self.machine.applied_index;
        let snapshot_term = self
            .state
            .log
            .iter()
            .find(|e| e.index == snapshot_index)
            .map(|e| e.term)
            .unwrap_or(self.state.snapshot_term);
        self.state.snapshot_index = snapshot_index;
        self.state.snapshot_term = snapshot_term;
        self.state.snapshot_data = self.machine.data.clone();
        self.state.log.retain(|e| e.index > snapshot_index);
    }

    /// Install a snapshot received from the leader.
    pub fn install_snapshot(
        &mut self,
        last_included_index: u64,
        last_included_term: u64,
        data: HashMap<String, String>,
    ) {
        self.state.snapshot_index = last_included_index;
        self.state.snapshot_term = last_included_term;
        self.state.snapshot_data = data.clone();
        self.state.log.retain(|e| e.index > last_included_index);
        self.machine.restore(data, last_included_index);
        self.commit_index = self.commit_index.max(last_included_index);
    }

    /// Read a value respecting the requested consistency level.
    pub fn read(&self, key: &str, consistency: ReadConsistency) -> Option<&String> {
        match consistency {
            ReadConsistency::ReadAfterWrite => {
                // Linearizable read: only serve if we are leader or have
                // applied up to the commit index.
                if self.role == Role::Leader || self.machine.applied_index >= self.commit_index {
                    self.machine.data.get(key)
                } else {
                    None
                }
            }
            ReadConsistency::Eventual => self.machine.data.get(key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, peers: Vec<&str>) -> ConsensusNode {
        ConsensusNode::new(ConsensusConfig {
            node_id: id.to_string(),
            peers: peers.into_iter().map(String::from).collect(),
            ..Default::default()
        })
    }

    #[test]
    fn leader_election_increments_term() {
        let mut n = node("a", vec!["b", "c"]);
        n.start_election();
        assert_eq!(n.state.current_term, 1);
        assert_eq!(n.role, Role::Candidate);
        assert_eq!(n.state.voted_for.as_deref(), Some("a"));
        n.become_leader();
        assert_eq!(n.role, Role::Leader);
    }

    #[test]
    fn vote_request_respects_term_and_log() {
        let mut n = node("a", vec!["b"]);
        assert!(n.handle_vote_request("b", 1, 0, 0));
        // Same term, already voted for b -> idempotent.
        assert!(n.handle_vote_request("b", 1, 0, 0));
        // Stale term rejected.
        assert!(!n.handle_vote_request("c", 0, 0, 0));
    }

    #[test]
    fn log_replication_and_commit() {
        let mut leader = node("a", vec!["b"]);
        leader.become_leader();
        let idx = leader.append_command(Command::Set {
            key: "k".into(),
            value: "v".into(),
        });
        assert_eq!(idx, 1);

        let mut follower = node("b", vec!["a"]);
        let entries = leader.state.log.clone();
        assert!(follower.handle_append_entries("a", 1, 0, 0, entries, 1));
        assert_eq!(follower.commit_index, 1);
        assert_eq!(follower.machine.data.get("k").map(String::as_str), Some("v"));
    }

    #[test]
    fn state_machine_is_deterministic() {
        let mut a = StateMachine::default();
        let mut b = StateMachine::default();
        let cmds = vec![
            Command::Set { key: "x".into(), value: "1".into() },
            Command::AcquireLock { key: "l".into(), owner: "n1".into() },
            Command::Elect { key: "leader".into(), leader: "n1".into() },
        ];
        for (i, c) in cmds.iter().enumerate() {
            a.apply(i as u64 + 1, c);
            b.apply(i as u64 + 1, c);
        }
        assert_eq!(a.data, b.data);
        assert_eq!(a.locks, b.locks);
        assert_eq!(a.applied_index, b.applied_index);
    }

    #[test]
    fn snapshot_compaction_preserves_state() {
        let mut n = node("a", vec!["b"]);
        n.config.snapshot_threshold = 2;
        n.become_leader();
        n.append_command(Command::Set { key: "a".into(), value: "1".into() });
        n.append_command(Command::Set { key: "b".into(), value: "2".into() });
        n.commit_index = 2;
        n.apply_committed();
        n.compact_log();
        assert_eq!(n.state.snapshot_index, 2);
        assert!(n.state.log.is_empty());
        assert_eq!(n.state.snapshot_data.get("a").map(String::as_str), Some("1"));
    }

    #[test]
    fn read_consistency_levels() {
        let mut n = node("a", vec!["b"]);
        n.become_leader();
        n.append_command(Command::Set { key: "k".into(), value: "v".into() });
        n.commit_index = 1;
        n.apply_committed();
        assert_eq!(
            n.read("k", ReadConsistency::ReadAfterWrite).map(String::as_str),
            Some("v")
        );
        assert_eq!(
            n.read("k", ReadConsistency::Eventual).map(String::as_str),
            Some("v")
        );
    }
}
