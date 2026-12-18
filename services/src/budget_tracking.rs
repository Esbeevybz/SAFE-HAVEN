//! Provider-neutral budget accounting for externally reported usage costs.
//!
//! Costs are supplied by the caller in millionths of a currency unit. This
//! in-memory tracker is suitable for local use and testing; production
//! deployments must persist events and ingest costs from their billing source.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetConfig {
    /// Billing period in `YYYY-MM` form.
    pub period: String,
    /// Budget in millionths of the chosen currency unit (for USD, $1 = 1_000_000).
    pub budget_micros: u64,
    /// Alert thresholds as percentages of the budget.
    pub alert_thresholds_percent: Vec<u8>,
}

impl BudgetConfig {
    pub fn monthly(period: impl Into<String>, budget_micros: u64) -> Self {
        Self {
            period: period.into(),
            budget_micros,
            alert_thresholds_percent: vec![50, 80, 100],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostEvent {
    /// Stable source-generated identifier; repeated submissions are idempotent.
    pub event_id: String,
    /// Billing period in `YYYY-MM` form.
    pub period: String,
    pub service: String,
    /// Actual, observed cost in millionths of the configured currency unit.
    pub amount_micros: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetSnapshot {
    pub period: String,
    pub budget_micros: u64,
    pub used_micros: u64,
    pub remaining_micros: u64,
    pub utilization_percent: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetUpdate {
    pub snapshot: BudgetSnapshot,
    /// Thresholds crossed by this newly accepted event, not previously reported.
    pub newly_crossed_thresholds: Vec<u8>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BudgetError {
    #[error("billing period must use YYYY-MM format")]
    InvalidPeriod,
    #[error("budget must be greater than zero")]
    ZeroBudget,
    #[error("alert thresholds must be unique percentages from 1 through 100")]
    InvalidThresholds,
    #[error("cost event ID and service must not be empty")]
    EmptyField,
    #[error("cost event period does not match the configured budget period")]
    PeriodMismatch,
    #[error("event ID was already used for a different cost event")]
    ConflictingEvent,
    #[error("budget usage total overflowed")]
    UsageOverflow,
    #[error("budget tracker lock is poisoned")]
    LockPoisoned,
}

struct BudgetState {
    total_micros: u64,
    events: HashMap<String, CostEvent>,
}

/// Thread-safe budget counter that accepts observed costs from a billing feed.
pub struct BudgetTracker {
    config: BudgetConfig,
    state: Mutex<BudgetState>,
}

impl BudgetTracker {
    pub fn new(mut config: BudgetConfig) -> Result<Self, BudgetError> {
        if !valid_period(&config.period) {
            return Err(BudgetError::InvalidPeriod);
        }
        if config.budget_micros == 0 {
            return Err(BudgetError::ZeroBudget);
        }
        let thresholds: BTreeSet<_> = config.alert_thresholds_percent.iter().copied().collect();
        if thresholds.len() != config.alert_thresholds_percent.len()
            || thresholds.iter().any(|threshold| !(1..=100).contains(threshold))
        {
            return Err(BudgetError::InvalidThresholds);
        }
        config.alert_thresholds_percent.sort_unstable();

        Ok(Self {
            config,
            state: Mutex::new(BudgetState {
                total_micros: 0,
                events: HashMap::new(),
            }),
        })
    }

    /// Record one observed cost. Exact duplicate event submissions are safe to retry.
    pub fn record(&self, event: CostEvent) -> Result<BudgetUpdate, BudgetError> {
        if event.event_id.trim().is_empty() || event.service.trim().is_empty() {
            return Err(BudgetError::EmptyField);
        }
        if !valid_period(&event.period) {
            return Err(BudgetError::InvalidPeriod);
        }
        if event.period != self.config.period {
            return Err(BudgetError::PeriodMismatch);
        }

        let mut state = self.state.lock().map_err(|_| BudgetError::LockPoisoned)?;
        if let Some(previous) = state.events.get(&event.event_id) {
            if previous != &event {
                return Err(BudgetError::ConflictingEvent);
            }
            return Ok(BudgetUpdate {
                snapshot: self.make_snapshot(state.total_micros),
                newly_crossed_thresholds: Vec::new(),
            });
        }

        let next_total = state
            .total_micros
            .checked_add(event.amount_micros)
            .ok_or(BudgetError::UsageOverflow)?;
        let crossed = self
            .config
            .alert_thresholds_percent
            .iter()
            .copied()
            .filter(|threshold| {
                !at_threshold(state.total_micros, self.config.budget_micros, *threshold)
                    && at_threshold(next_total, self.config.budget_micros, *threshold)
            })
            .collect();

        state.total_micros = next_total;
        state.events.insert(event.event_id.clone(), event);
        Ok(BudgetUpdate {
            snapshot: self.make_snapshot(next_total),
            newly_crossed_thresholds: crossed,
        })
    }

    pub fn snapshot(&self) -> Result<BudgetSnapshot, BudgetError> {
        let state = self.state.lock().map_err(|_| BudgetError::LockPoisoned)?;
        Ok(self.make_snapshot(state.total_micros))
    }

    fn make_snapshot(&self, used_micros: u64) -> BudgetSnapshot {
        BudgetSnapshot {
            period: self.config.period.clone(),
            budget_micros: self.config.budget_micros,
            used_micros,
            remaining_micros: self.config.budget_micros.saturating_sub(used_micros),
            utilization_percent: used_micros as f64 / self.config.budget_micros as f64 * 100.0,
        }
    }
}

fn valid_period(period: &str) -> bool {
    let bytes = period.as_bytes();
    if bytes.len() != 7
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'-'
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        return false;
    }

    let month = (bytes[5] - b'0') * 10 + (bytes[6] - b'0');
    (1..=12).contains(&month)
}

fn at_threshold(usage: u64, budget: u64, threshold: u8) -> bool {
    u128::from(usage) * 100 >= u128::from(budget) * u128::from(threshold)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: &str, amount_micros: u64) -> CostEvent {
        CostEvent {
            event_id: id.to_string(),
            period: "2026-12".to_string(),
            service: "api".to_string(),
            amount_micros,
        }
    }

    #[test]
    fn records_costs_and_reports_each_crossed_threshold_once() {
        let tracker = BudgetTracker::new(BudgetConfig::monthly("2026-12", 1_000)).unwrap();
        let first = tracker.record(event("cost-1", 500)).unwrap();
        assert_eq!(first.newly_crossed_thresholds, vec![50]);
        let second = tracker.record(event("cost-2", 500)).unwrap();
        assert_eq!(second.newly_crossed_thresholds, vec![80, 100]);
        assert_eq!(second.snapshot.remaining_micros, 0);

        let duplicate = tracker.record(event("cost-2", 500)).unwrap();
        assert!(duplicate.newly_crossed_thresholds.is_empty());
        assert_eq!(duplicate.snapshot.used_micros, 1_000);
    }

    #[test]
    fn rejects_period_mismatch_and_conflicting_retries() {
        let tracker = BudgetTracker::new(BudgetConfig::monthly("2026-12", 1_000)).unwrap();
        let mut wrong_period = event("cost-1", 100);
        wrong_period.period = "2027-01".to_string();
        assert_eq!(tracker.record(wrong_period), Err(BudgetError::PeriodMismatch));

        tracker.record(event("cost-1", 100)).unwrap();
        assert_eq!(
            tracker.record(event("cost-1", 200)),
            Err(BudgetError::ConflictingEvent)
        );
    }

    #[test]
    fn rejects_invalid_periods_and_usage_overflow() {
        assert!(matches!(
            BudgetTracker::new(BudgetConfig::monthly("2026-13", 1)),
            Err(BudgetError::InvalidPeriod)
        ));
        let tracker = BudgetTracker::new(BudgetConfig::monthly("2026-12", u64::MAX)).unwrap();
        tracker.record(event("cost-1", u64::MAX)).unwrap();
        assert_eq!(
            tracker.record(event("cost-2", 1)),
            Err(BudgetError::UsageOverflow)
        );
    }
}
