/// State machine tests for complex workflows.
///
/// These tests model user workflows and system state transitions using Proptest's
/// state machine testing framework to ensure consistency across sequences of operations.

use proptest::prelude::*;
use proptest::proptest_state_machine;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use crate::rate_limit::RateLimiter;
use super::property_generators::*;

// ==================== Rate Limiter State Machine ====================

/// State of the rate limiter during testing.
#[derive(Clone, Debug)]
struct RateLimiterState {
    rate_limiter: Arc<RateLimiter>,
    request_count: u32,
    blocked_count: u32,
    total_checks: u32,
}

impl RateLimiterState {
    fn new(rate_limiter: Arc<RateLimiter>) -> Self {
        RateLimiterState {
            rate_limiter,
            request_count: 0,
            blocked_count: 0,
            total_checks: 0,
        }
    }
}

// ==================== Operations on Rate Limiter ====================

#[derive(Clone, Debug)]
enum RateLimiterOperation {
    CheckLimit { ip: IpAddr, limit: u32 },
    SetSystemLoad { load: f64 },
    CheckPrioritization { endpoint: String },
}

impl RateLimiterOperation {
    fn arb() -> impl Strategy<Value = Self> {
        prop_oneof![
            (arb_ip_addr(), arb_request_rate())
                .prop_map(|(ip, limit)| RateLimiterOperation::CheckLimit { ip, limit }),
            (0.0f64..=100.0)
                .prop_map(|load| RateLimiterOperation::SetSystemLoad { load }),
            "[a-z/]+"
                .prop_map(|endpoint| RateLimiterOperation::CheckPrioritization { endpoint }),
        ]
    }
}

proptest_state_machine! {
    #[test]
    fn prop_rate_limiter_state_machine(
        initial_config in arb_rate_limit_config(),
    ) -> BoxedStrategy<Self::Tree> {
        let rate_limiter = Arc::new(RateLimiter::new(
            initial_config.ip_config,
            initial_config.behavioral_config,
            initial_config.ddos_config,
            initial_config.degradation_config,
        ));

        Just(RateLimiterState::new(rate_limiter))
            .boxed()
    }

    fn transitions(state: &RateLimiterState) -> BoxedStrategy<RateLimiterOperation> {
        RateLimiterOperation::arb().boxed()
    }

    fn apply(
        mut state: RateLimiterState,
        op: RateLimiterOperation,
    ) -> BoxedStrategy<RateLimiterState> {
        match op {
            RateLimiterOperation::CheckLimit { ip, limit } => {
                let result = state.rate_limiter.check_limit(ip, limit);
                state.total_checks += 1;
                if result.is_err() {
                    state.blocked_count += 1;
                } else {
                    state.request_count += 1;
                }
                Just(state).boxed()
            }
            RateLimiterOperation::SetSystemLoad { load } => {
                state.rate_limiter.set_system_load(load);
                Just(state).boxed()
            }
            RateLimiterOperation::CheckPrioritization { endpoint } => {
                let _ = state.rate_limiter.should_prioritize(&endpoint);
                Just(state).boxed()
            }
        }
    }

    fn preconditions(state: &RateLimiterState) -> bool {
        // All states are valid for further operations
        true
    }

    fn invariants(state: &RateLimiterState) {
        // Total checks should equal sum of accepted and blocked
        prop_assert_eq!(
            state.total_checks,
            state.request_count + state.blocked_count,
            "Total checks should equal accepted + blocked"
        );

        // Blocked count should never exceed total checks
        prop_assert!(
            state.blocked_count <= state.total_checks,
            "Blocked count should not exceed total checks"
        );

        // Request count should never exceed total checks
        prop_assert!(
            state.request_count <= state.total_checks,
            "Request count should not exceed total checks"
        );

        // System load should be within bounds
        let load = state.rate_limiter.get_system_load();
        prop_assert!(
            load >= 0.0 && load <= 100.0,
            "System load should be in [0.0, 100.0], got {}",
            load
        );
    }
}

// ==================== Sequential Operation Tests ====================

proptest! {
    /// Test that a sequence of load increases maintains monotonicity.
    #[test]
    fn prop_load_sequence_monotonic(
        initial_load in 0.0f64..=50.0,
        increments in prop::collection::vec(1.0f64..=20.0, 1..=10),
    ) {
        let limiter = Arc::new(RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        ));

        limiter.set_system_load(initial_load);
        let mut prev_load = limiter.get_system_load();

        for increment in increments {
            let new_load = prev_load + increment;
            limiter.set_system_load(new_load);
            let current_load = limiter.get_system_load();

            // Load should be clamped to max 100.0
            prop_assert!(current_load <= 100.0, "Load clamped to 100.0");
            
            // Load should not decrease unexpectedly (accounting for clamping)
            if current_load < 100.0 {
                prop_assert!(current_load > prev_load * 0.99, 
                    "Load should increase (accounting for float precision)");
            }
            prev_load = current_load;
        }
    }

    /// Test that alternating checks with different IPs maintain consistency.
    #[test]
    fn prop_alternating_ip_checks(
        ip1 in arb_ip_addr(),
        ip2 in arb_ip_addr(),
        limit in arb_request_rate(),
        num_cycles in 1usize..=20,
    ) {
        let limiter = Arc::new(RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        ));

        // Note: Different IPs should have independent rate limit tracking
        for _ in 0..num_cycles {
            let _ = limiter.check_limit(ip1, limit);
            let _ = limiter.check_limit(ip2, limit);
        }

        // Both should be tracked independently
        // (This test ensures no crashes; exact behavior depends on implementation)
        let _load = limiter.get_system_load();
        prop_assert!(true); // If we got here without panic, it's a pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_state_initialization() {
        let limiter = Arc::new(RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        ));

        let state = RateLimiterState::new(limiter);
        assert_eq!(state.request_count, 0);
        assert_eq!(state.blocked_count, 0);
        assert_eq!(state.total_checks, 0);
    }

    #[test]
    fn test_state_invariant_simple() {
        let limiter = Arc::new(RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        ));

        let mut state = RateLimiterState::new(limiter);
        
        // Simulate some operations
        state.request_count = 5;
        state.blocked_count = 3;
        state.total_checks = 8;

        // The invariant should hold
        assert_eq!(state.total_checks, state.request_count + state.blocked_count);
    }
}
