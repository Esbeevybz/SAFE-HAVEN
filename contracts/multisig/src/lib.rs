//! Multi-signature wallet for critical operations (upgrades, parameter changes, emergency withdraw).
//!
//! Supports a configurable M-of-N signer scheme, a timelock delay before execution,
//! public visibility of queued operations, majority-approved cancellation, and
//! emergency pause functionality.

use std::collections::BTreeMap;

/// A queued operation awaiting timelock expiry and execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedOperation {
    pub id: u64,
    pub proposer: String,
    pub target: String,
    pub action: String,
    pub queued_at: u64,
    pub executable_at: u64,
    pub executed: bool,
    pub cancelled: bool,
    pub approvals: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MultisigError {
    NotSigner,
    AlreadySigned,
    ThresholdNotMet,
    TimelockNotElapsed,
    OperationNotFound,
    AlreadyExecuted,
    AlreadyCancelled,
    Paused,
    InvalidThreshold,
    InvalidSignerSet,
    NotEnoughApprovalsToCancel,
}

pub struct MultiSigWallet {
    signers: Vec<String>,
    threshold: u32,
    timelock_delay: u64,
    paused: bool,
    next_id: u64,
    operations: BTreeMap<u64, QueuedOperation>,
}

impl MultiSigWallet {
    /// Create a new wallet with the given signers, M-of-N threshold, and timelock delay (seconds).
    pub fn new(
        signers: Vec<String>,
        threshold: u32,
        timelock_delay: u64,
    ) -> Result<Self, MultisigError> {
        if signers.is_empty() || threshold == 0 || threshold as usize > signers.len() {
            return Err(MultisigError::InvalidThreshold);
        }
        Ok(Self {
            signers,
            threshold,
            timelock_delay,
            paused: false,
            next_id: 1,
            operations: BTreeMap::new(),
        })
    }

    pub fn is_signer(&self, who: &str) -> bool {
        self.signers.iter().any(|s| s == who)
    }

    pub fn signers(&self) -> &[String] {
        &self.signers
    }

    pub fn threshold(&self) -> u32 {
        self.threshold
    }

    pub fn timelock_delay(&self) -> u64 {
        self.timelock_delay
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Update the signer set and threshold. Requires the current threshold of approvals.
    pub fn update_signers(
        &mut self,
        new_signers: Vec<String>,
        new_threshold: u32,
        approvals: &[String],
    ) -> Result<(), MultisigError> {
        if new_signers.is_empty() || new_threshold == 0 || new_threshold as usize > new_signers.len() {
            return Err(MultisigError::InvalidSignerSet);
        }
        self.require_approvals(approvals)?;
        self.signers = new_signers;
        self.threshold = new_threshold;
        Ok(())
    }

    /// Update the timelock delay. Requires the current threshold of approvals.
    pub fn update_timelock(&mut self, new_delay: u64, approvals: &[String]) -> Result<(), MultisigError> {
        self.require_approvals(approvals)?;
        self.timelock_delay = new_delay;
        Ok(())
    }

    /// Emergency pause. Requires the current threshold of approvals.
    pub fn pause(&mut self, approvals: &[String]) -> Result<(), MultisigError> {
        self.require_approvals(approvals)?;
        self.paused = true;
        Ok(())
    }

    /// Unpause. Requires the current threshold of approvals.
    pub fn unpause(&mut self, approvals: &[String]) -> Result<(), MultisigError> {
        self.require_approvals(approvals)?;
        self.paused = false;
        Ok(())
    }

    /// Propose a new critical operation. The proposer's signature is recorded.
    pub fn propose(
        &mut self,
        proposer: &str,
        target: &str,
        action: &str,
        now: u64,
    ) -> Result<u64, MultisigError> {
        if self.paused {
            return Err(MultisigError::Paused);
        }
        if !self.is_signer(proposer) {
            return Err(MultisigError::NotSigner);
        }
        let id = self.next_id;
        self.next_id += 1;
        let op = QueuedOperation {
            id,
            proposer: proposer.to_string(),
            target: target.to_string(),
            action: action.to_string(),
            queued_at: now,
            executable_at: now + self.timelock_delay,
            executed: false,
            cancelled: false,
            approvals: vec![proposer.to_string()],
        };
        self.operations.insert(id, op);
        Ok(id)
    }

    /// Add a signature to a queued operation.
    pub fn approve(&mut self, id: u64, signer: &str) -> Result<(), MultisigError> {
        if !self.is_signer(signer) {
            return Err(MultisigError::NotSigner);
        }
        let op = self.operations.get_mut(&id).ok_or(MultisigError::OperationNotFound)?;
        if op.executed {
            return Err(MultisigError::AlreadyExecuted);
        }
        if op.cancelled {
            return Err(MultisigError::AlreadyCancelled);
        }
        if op.approvals.iter().any(|s| s == signer) {
            return Err(MultisigError::AlreadySigned);
        }
        op.approvals.push(signer.to_string());
        Ok(())
    }

    /// Execute a queued operation once the threshold and timelock have been satisfied.
    pub fn execute(&mut self, id: u64, now: u64) -> Result<(), MultisigError> {
        if self.paused {
            return Err(MultisigError::Paused);
        }
        let op = self.operations.get_mut(&id).ok_or(MultisigError::OperationNotFound)?;
        if op.executed {
            return Err(MultisigError::AlreadyExecuted);
        }
        if op.cancelled {
            return Err(MultisigError::AlreadyCancelled);
        }
        if (op.approvals.len() as u32) < self.threshold {
            return Err(MultisigError::ThresholdNotMet);
        }
        if now < op.executable_at {
            return Err(MultisigError::TimelockNotElapsed);
        }
        op.executed = true;
        Ok(())
    }

    /// Cancel a queued operation. Requires a majority of the current signer set.
    pub fn cancel(&mut self, id: u64, approvals: &[String]) -> Result<(), MultisigError> {
        let op = self.operations.get_mut(&id).ok_or(MultisigError::OperationNotFound)?;
        if op.executed {
            return Err(MultisigError::AlreadyExecuted);
        }
        if op.cancelled {
            return Err(MultisigError::AlreadyCancelled);
        }
        let majority = (self.signers.len() as u32 / 2) + 1;
        let valid = self.count_valid_approvals(approvals);
        if valid < majority {
            return Err(MultisigError::NotEnoughApprovalsToCancel);
        }
        op.cancelled = true;
        Ok(())
    }

    /// Publicly list all queued operations with their timestamps.
    pub fn queued_operations(&self) -> Vec<QueuedOperation> {
        self.operations.values().cloned().collect()
    }

    pub fn get_operation(&self, id: u64) -> Option<&QueuedOperation> {
        self.operations.get(&id)
    }

    fn count_valid_approvals(&self, approvals: &[String]) -> u32 {
        let mut seen: Vec<&String> = Vec::new();
        for a in approvals {
            if self.is_signer(a) && !seen.iter().any(|s| *s == a) {
                seen.push(a);
            }
        }
        seen.len() as u32
    }

    fn require_approvals(&self, approvals: &[String]) -> Result<(), MultisigError> {
        if self.count_valid_approvals(approvals) < self.threshold {
            return Err(MultisigError::ThresholdNotMet);
        }
        Ok(())
    }
}
