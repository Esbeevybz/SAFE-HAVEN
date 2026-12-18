/// Core property-based tests for mathematical operations and invariants.
///
/// These tests verify that core operations satisfy mathematical properties
/// such as commutativity, associativity, identity, and idempotence.

use proptest::prelude::*;
use std::collections::HashSet;
use std::net::IpAddr;

use crate::models::RateLimitCheckResult;
use crate::rate_limit::RateLimiter;

use super::property_generators::*;

// ==================== Rate Limiting Invariant Properties ====================

proptest! {
    /// Property: Rate limit should never exceed the configured maximum.
    /// 
    /// For any IP and limit configuration, the remaining count should never be negative
    /// and should never exceed the original limit.
    #[test]
    fn prop_rate_limit_never_exceeds_max(
        ip in arb_ip_addr(),
        limit in arb_request_rate(),
    ) {
        let config = IpRateLimitConfig::default();
        let limiter = RateLimiter::new(
            config.clone(),
            Default::default(),
            Default::default(),
            Default::default(),
        );

        match limiter.check_limit(ip, limit) {
            Ok(remaining) => {
                // Remaining should never exceed the limit
                prop_assert!(remaining <= limit, 
                    "Remaining {} should not exceed limit {}", remaining, limit);
                // Remaining should be non-negative
                prop_assert!(remaining >= 0, 
                    "Remaining should be non-negative");
            }
            Err(_) => {
                // Rate limit exceeded, which is acceptable
            }
        }
    }

    /// Property: Multiple checks should gradually decrease remaining count.
    /// 
    /// This tests monotonicity: each additional request should not increase the remaining quota.
    #[test]
    fn prop_rate_limit_monotonic_decrease(
        ip in arb_ip_addr(),
        limit in 10u32..=1000,
        num_requests in 1usize..=100,
    ) {
        let config = IpRateLimitConfig::default();
        let limiter = RateLimiter::new(
            config,
            Default::default(),
            Default::default(),
            Default::default(),
        );

        let mut prev_remaining = Some(limit);

        for _ in 0..num_requests {
            match limiter.check_limit(ip, limit) {
                Ok(remaining) => {
                    if let Some(prev) = prev_remaining {
                        // Current remaining should be less than or equal to previous
                        prop_assert!(remaining <= prev,
                            "Remaining should decrease or stay same: {} > {}", remaining, prev);
                    }
                    prev_remaining = Some(remaining);
                }
                Err(_) => {
                    // Once rate limit is exceeded, subsequent checks should also fail
                    for _ in 0..5 {
                        let result = limiter.check_limit(ip, limit);
                        prop_assert!(result.is_err(), 
                            "After rate limit exceeded, subsequent requests should fail");
                    }
                    return Ok(());
                }
            }
        }

        Ok(())
    }
}

// ==================== Whitelist/Blacklist Invariant Properties ====================

proptest! {
    /// Property: Whitelisted IPs should always be allowed (idempotence).
    ///
    /// Whitelist status should be consistent regardless of request count.
    #[test]
    fn prop_whitelist_is_always_allowed(
        ip_parts in (0u8..=255u8, 0u8..=255u8, 0u8..=255u8, 0u8..=255u8),
    ) {
        use std::net::Ipv4Addr;
        let ip = IpAddr::V4(Ipv4Addr::new(ip_parts.0, ip_parts.1, ip_parts.2, ip_parts.3));
        
        let mut config = Default::default();
        // Create config with this IP whitelisted
        if let crate::config::DdosMitigationConfig { 
            ref mut whitelisted_ips, .. 
        } = &mut config {
            whitelisted_ips.push(ip.to_string());
        }

        let limiter = RateLimiter::new(
            Default::default(),
            Default::default(),
            config,
            Default::default(),
        );

        // A whitelisted IP should bypass rate limiting
        let result = limiter.check_limit(ip, 100);
        prop_assert!(result.is_ok(), "Whitelisted IP should be allowed");
    }

    /// Property: Blacklisted IPs should always be denied (idempotence).
    ///
    /// Blacklist status should be consistent regardless of attempt count.
    #[test]
    fn prop_blacklist_is_always_denied(
        attempts in 1usize..=20,
    ) {
        let test_ip = "192.168.1.0/24";
        let mut config = Default::default();
        
        if let crate::config::DdosMitigationConfig { 
            ref mut blacklisted_ranges, .. 
        } = &mut config {
            blacklisted_ranges.push(test_ip.to_string());
        }

        let limiter = RateLimiter::new(
            Default::default(),
            Default::default(),
            config,
            Default::default(),
        );

        // Try to use a blacklisted IP multiple times
        for _ in 0..attempts {
            use std::net::Ipv4Addr;
            let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50));
            let result = limiter.check_limit(ip, 100);
            prop_assert!(result.is_err(), "Blacklisted IP should always be denied");
        }
    }
}

// ==================== System Load Invariant Properties ====================

proptest! {
    /// Property: System load should remain within valid bounds [0.0, 100.0].
    ///
    /// Load percentage clamping should ensure it never goes outside valid range.
    #[test]
    fn prop_system_load_always_in_bounds(
        load_values in prop::collection::vec(any::<f64>(), 1..=100),
    ) {
        let limiter = RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        );

        for load in load_values {
            limiter.set_system_load(load);
            let current_load = limiter.get_system_load();
            
            prop_assert!(current_load >= 0.0 && current_load <= 100.0,
                "Load {} should be in range [0.0, 100.0]", current_load);
        }
    }

    /// Property: Set-then-get should return the same value (idempotence).
    ///
    /// Reading system load immediately after setting should return the set value.
    #[test]
    fn prop_system_load_set_get_consistency(load in 0.0f64..=100.0) {
        let limiter = RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        );

        limiter.set_system_load(load);
        let retrieved = limiter.get_system_load();
        
        prop_assert!((retrieved - load).abs() < 1e-6,
            "Retrieved load {} should equal set load {}", retrieved, load);
    }
}

// ==================== Prioritization Invariant Properties ====================

proptest! {
    /// Property: Critical endpoints should have consistent prioritization.
    ///
    /// For the same endpoint and load, prioritization should remain constant.
    #[test]
    fn prop_prioritization_is_deterministic(
        endpoint in "[a-z/]+",
        load in 0.0f64..=100.0,
    ) {
        let limiter = RateLimiter::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        );

        limiter.set_system_load(load);
        let first_check = limiter.should_prioritize(&endpoint);
        
        // Set load again and check
        limiter.set_system_load(load);
        let second_check = limiter.should_prioritize(&endpoint);
        
        prop_assert_eq!(first_check, second_check,
            "Prioritization should be deterministic for same input");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::IpRateLimitConfig;

    #[test]
    fn test_rate_limit_check_ok_case() {
        let config = IpRateLimitConfig::default();
        let limiter = RateLimiter::new(
            config,
            Default::default(),
            Default::default(),
            Default::default(),
        );

        use std::net::Ipv4Addr;
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        let result = limiter.check_limit(ip, 100);
        
        assert!(result.is_ok());
        let remaining = result.unwrap();
        assert!(remaining > 0 && remaining <= 100);
    }
}
