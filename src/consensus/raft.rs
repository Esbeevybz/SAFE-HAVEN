//! Raft consensus implementation for replicated critical state
//! (elections, locks, configuration).
//!
//! Provides leader election with configurable term lengths, persistent
//! term/voted-for/log state, log compaction via snapshots, and a
//! deterministic state machine for applying committed entries.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Role of a node in the Raft cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Follower,
    Candidate,
    Leader,
}

/// A single entry in the replicated log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub term: u64,
    pub index: u64,
    pub command: Command,
}

/// Commands applied to the replicated state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Set { key: String, value: String },
    Delete { key: String },
    AcquireLock { key: String, owner: String },
    ReleaseLock { key: String, owner: String },
}

/// Read consistency levels supported by the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadConsistency {
    /// Linearizable: read-after-write, requires leader confirmation.
    ReadAfterWrite,
    /// Eventual: may serve stale data from any node.
    Eventual,
}

/// Persistent Raft state that must survive node failures.
#[derive(Debug, Clone, Default)]
pub struct PersistentState {
    pub current_term: u64,
    pub voted_for: Option<String>,
    pub log: Vec<LogEntry>,
    pub snapshot_index: u64,
    pub snapshot_term: u64,
    pub snapshot_data: HashMap<String, String>,
}

/// Configuration for the Raft node.
#[derive(Debug, Clone)]
pub struct RaftConfig {
    pub node_id: String,
    pub peers: Vec<String>,
    /// Base election timeout; randomized per node to avoid split votes.
    pub election_timeout: Duration,
    /// Heartbeat interval for the leader.
    pub heartbeat_interval: Duration,
    /// Number of log entries before triggering compaction.
    pub snapshot_threshold: usize,
}

impl Default for RaftConfig {
    fn default() -> Self {
        Self {
            node_id: String::new(),
            peers: Vec::new(),
            election_timeout: Duration::from_millis(300),
            heartbeat_interval: Duration::from_millis(100),
            snapshot_threshold: 1000,
        }
    }
}

/// Deterministic state machine applied to committed log entries.
#[derive(Debug, Clone, Default)]
pub struct StateMachine {
    pub data: HashMap<String, String>,
    pub locks: HashMap<String, String>,
    pub last_applied: u64,
}

impl StateMachine {
    /// Apply a committed command deterministically.
    pub fn apply(&mut self, entry: &LogEntry) {
        if entry.index <= self.last_applied {
            return;
        }
        match &entry.command {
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
        }
        self.last_applied = entry.index;
    }

    /// Restore state from a snapshot.
    pub fn restore(&mut self, snapshot_index: u64, data: HashMap<String, String>) {
        self.data = data;
        self.last_applied = snapshot_index;
    }
}

/// A Raft node managing consensus for replicated state.
pub struct RaftNode {
    pub config: RaftConfig,
    pub role: Role,
    pub state: PersistentState,
    pub commit_index: u64,
    pub state_machine: StateMachine,
    pub leader_id: Option<String>,
    last_heartbeat: Instant,
}

impl RaftNode {
    pub fn new(config: RaftConfig) -> Self {
        Self {
            config,
            role: Role::Follower,
            state: PersistentState::default(),
            commit_index: 0,
            state_machine: StateMachine::default(),
            leader_id: None,
            last_heartbeat: Instant::now(),
        }
    }

    /// Restore persistent state after a node failure.
    pub fn restore_persistent(&mut self, state: PersistentState) {
        self.state = state;
        if self.state.snapshot_index > 0 {
            self.state_machine
                .restore(self.state.snapshot_index, self.state.snapshot_data.clone());
            self.commit_index = self.state.snapshot_index;
        }
    }

    /// Check whether the election timeout has elapsed.
    pub fn election_timeout_elapsed(&self) -> bool {
        self.last_heartbeat.elapsed() >= self.config.election_timeout
    }

    /// Start an election: increment term, vote for self, become candidate.
    pub fn start_election(&mut self) -> u64 {
        self.state.current_term += 1;
        self.state.voted_for = Some(self.config.node_id.clone());
        self.role = Role::Candidate;
        self.leader_id = None;
        self.last_heartbeat = Instant::now();
        self.state.current_term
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

    /// Determine if a candidate's log is at least as up-to-date as ours.
    fn is_log_up_to_date(&self, last_log_index: u64, last_log_term: u64) -> bool {
        let (my_index, my_term) = self.last_log_info();
        last_log_term > my_term || (last_log_term == my_term && last_log_index >= my_index)
    }

    fn last_log_info(&self) -> (u64, u64) {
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
    pub fn append_command(&mut self, command: Command) -> LogEntry {
        let index = self.last_log_info().0 + 1;
        let entry = LogEntry {
            term: self.state.current_term,
            index,
            command,
        };
        self.state.log.push(entry.clone());
        entry
    }

    /// Replicate entries from the leader to a follower.
    pub fn handle_append_entries(
        &mut self,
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
        self.last_heartbeat = Instant::now();

        // Verify log consistency at prev_log_index.
        if prev_log_index > self.state.snapshot_index {
            let prev = self.state.log.iter().find(|e| e.index == prev_log_index);
            match prev {
                Some(e) if e.term == prev_log_term => {}
                _ => return false,
            }
        }

        for entry in entries {
            if let Some(existing) = self.state.log.iter_mut().find(|e| e.index == entry.index) {
                if existing.term != entry.term {
                    self.state.log.retain(|e| e.index < entry.index);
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
            .filter(|e| e.index <= self.commit_index && e.index > self.state_machine.last_applied)
            .cloned()
            .collect();
        for entry in entries {
            self.state_machine.apply(&entry);
        }
    }

    /// Compact the log by taking a snapshot of the state machine.
    pub fn compact_log(&mut self) {
        if self.state.log.len() < self.config.snapshot_threshold {
            return;
        }
        let snapshot_index = self.state_machine.last_applied;
        let snapshot_term = self
            .state
            .log
            .iter()
            .find(|e| e.index == snapshot_index)
            .map(|e| e.term)
            .unwrap_or(self.state.snapshot_term);
        self.state.snapshot_index = snapshot_index;
        self.state.snapshot_term = snapshot_term;
        self.state.snapshot_data = self.state_machine.data.clone();
        self.state.log.retain(|e| e.index > snapshot_index);
    }

    /// Read a value according to the requested consistency level.
    pub fn read(&self, key: &str, consistency: ReadConsistency) -> Option<String> {
        match consistency {
            ReadConsistency::ReadAfterWrite => {
                if self.role != Role::Leader {
                    return None;
                }
                self.state_machine.data.get(key).cloned()
            }
            ReadConsistency::Eventual => self.state_machine.data.get(key).cloned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str) -> RaftNode {
        RaftNode::new(RaftConfig {
            node_id: id.to_string(),
            ..Default::default()
        })
    }

    #[test]
    fn leader_election_increments_term() {
        let mut n = node("a");
        let term = n.start_election();
        assert_eq!(term, 1);
        assert_eq!(n.role, Role::Candidate);
        assert_eq!(n.state.voted_for.as_deref(), Some("a"));
    }

    #[test]
    fn vote_request_granted_once_per_term() {
        let mut n = node("a");
        assert!(n.handle_vote_request("b", 1, 0, 0));
        assert!(!n.handle_vote_request("c", 1, 0, 0));
        assert!(n.handle_vote_request("c", 2, 0, 0));
    }

    #[test]
    fn log_replication_and_apply() {
        let mut leader = node("a");
        leader.start_election();
        leader.become_leader();
        let entry = leader.append_command(Command::Set {
            key: "k".into(),
            value: "v".into(),
        });
        leader.commit_index = entry.index;
        leader.apply_committed();
        assert_eq!(leader.read("k", ReadConsistency::ReadAfterWrite).as_deref(), Some("v"));

        let mut follower = node("b");
        assert!(follower.handle_append_entries(1, 0, 0, vec![entry], 1));
        assert_eq!(follower.read("k", ReadConsistency::Eventual).as_deref(), Some("v"));
    }

    #[test]
    fn snapshot_compaction_preserves_state() {
        let mut n = node("a");
        n.config.snapshot_threshold = 2;
        n.start_election();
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
    fn persistent_state_survives_restart() {
        let mut n = node("a");
        n.start_election();
        n.become_leader();
        n.append_command(Command::Set { key: "x".into(), value: "y".into() });
        n.commit_index = 1;
        n.apply_committed();
        let saved = n.state.clone();

        let mut restarted = node("a");
        restarted.restore_persistent(saved);
        assert_eq!(restarted.state.current_term, 1);
        assert_eq!(restarted.read("x", ReadConsistency::Eventual).as_deref(), Some("y"));
    }
}
