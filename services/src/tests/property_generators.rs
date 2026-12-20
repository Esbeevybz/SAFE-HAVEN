/// Property generators for custom types used in Proptest.
///
/// This module defines strategies for generating test data for all custom types
/// in the application, enabling comprehensive property-based testing.

use proptest::prelude::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use crate::config::{
    BehavioralLimitConfig, DdosMitigationConfig, GracefulDegradationConfig,
    IpRateLimitConfig, RateLimitConfig,
};

/// Generator for valid IP addresses (both IPv4 and IPv6).
pub fn arb_ip_addr() -> impl Strategy<Value = IpAddr> {
    prop_oneof![
        any::<[u8; 4]>().prop_map(|bytes| IpAddr::V4(Ipv4Addr::from(bytes))),
        any::<[u8; 16]>().prop_map(|bytes| IpAddr::V6(Ipv6Addr::from(bytes))),
    ]
}

/// Generator for realistic request rates (1-100,000 requests per time window).
pub fn arb_request_rate() -> impl Strategy<Value = u32> {
    1u32..=100_000
}

/// Generator for valid rate limit percentages (0-100).
pub fn arb_percentage() -> impl Strategy<Value = u8> {
    0u8..=100
}

/// Generator for time durations (1ms to 1 hour).
pub fn arb_duration() -> impl Strategy<Value = Duration> {
    (1u64..=3_600_000).prop_map(Duration::from_millis)
}

/// Generator for IP address lists (0-10 addresses).
pub fn arb_ip_list() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(
        "([0-9]{1,3}\\.){3}[0-9]{1,3}",
        0..10,
    )
}

/// Generator for endpoint paths.
pub fn arb_endpoint_path() -> impl Strategy<Value = String> {
    r"/[a-z0-9/_-]{1,50}" // Simple paths starting with /
}

/// Generator for valid IpRateLimitConfig values.
pub fn arb_ip_rate_limit_config() -> impl Strategy<Value = IpRateLimitConfig> {
    (
        (100u32..=10_000),
        (1000u32..=50_000),
        (5000u32..=100_000),
        arb_duration(),
        arb_duration(),
    )
        .prop_map(
            |(default_limit, auth_limit, premium_limit, window_duration, cleanup_interval)| {
                IpRateLimitConfig {
                    default_requests_per_minute: default_limit,
                    authenticated_requests_per_minute: auth_limit,
                    premium_requests_per_minute: premium_limit,
                    window_duration,
                    cleanup_interval,
                }
            },
        )
}

/// Generator for valid BehavioralLimitConfig values.
pub fn arb_behavioral_limit_config() -> impl Strategy<Value = BehavioralLimitConfig> {
    (
        (10usize..=1000),
        (0.5f64..=10.0),
        (10u32..=1000),
        arb_duration(),
        (0.1f64..=0.95),
    )
        .prop_map(
            |(pattern_history, anomaly_threshold, burst_threshold, burst_window, alert_threshold)| {
                BehavioralLimitConfig {
                    pattern_history_size: pattern_history,
                    anomaly_threshold,
                    burst_threshold,
                    burst_window,
                    alert_threshold,
                }
            },
        )
}

/// Generator for valid DdosMitigationConfig values.
pub fn arb_ddos_mitigation_config() -> impl Strategy<Value = DdosMitigationConfig> {
    (
        any::<bool>(),
        any::<bool>(),
        arb_ip_list(),
        arb_ip_list(),
        any::<bool>(),
    )
        .prop_map(
            |(enable_geo, enable_rep, blacklist, whitelist, allow_vpn)| DdosMitigationConfig {
                enable_geo_blocking: enable_geo,
                enable_ip_reputation: enable_rep,
                blacklisted_ranges: blacklist,
                whitelisted_ips: whitelist,
                allow_vpn,
            },
        )
}

/// Generator for valid GracefulDegradationConfig values.
pub fn arb_graceful_degradation_config() -> impl Strategy<Value = GracefulDegradationConfig> {
    (
        any::<bool>(),
        (0u8..=100),
        prop::collection::vec(arb_endpoint_path(), 0..5),
        prop::collection::vec("[a-z_]+", 0..5),
    )
        .prop_map(
            |(enable_priority, threshold, critical_endpoints, features)| {
                GracefulDegradationConfig {
                    enable_priority_queue: enable_priority,
                    degradation_threshold: threshold,
                    critical_endpoints,
                    non_essential_features: features,
                }
            },
        )
}

/// Generator for valid RateLimitConfig values.
pub fn arb_rate_limit_config() -> impl Strategy<Value = RateLimitConfig> {
    (
        arb_ip_rate_limit_config(),
        arb_behavioral_limit_config(),
        arb_ddos_mitigation_config(),
        arb_graceful_degradation_config(),
    )
        .prop_map(
            |(ip_config, behavioral_config, ddos_config, degradation_config)| RateLimitConfig {
                ip_config,
                behavioral_config,
                ddos_config,
                degradation_config,
            },
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    proptest! {
        #[test]
        fn prop_ip_addr_is_valid(ip in arb_ip_addr()) {
            // All generated IPs should be valid and convertible to string
            let _ip_str = ip.to_string();
            assert!(!ip.to_string().is_empty());
        }

        #[test]
        fn prop_request_rate_is_positive(rate in arb_request_rate()) {
            assert!(rate > 0);
            assert!(rate <= 100_000);
        }

        #[test]
        fn prop_percentage_in_valid_range(pct in arb_percentage()) {
            assert!(pct <= 100);
        }

        #[test]
        fn prop_duration_is_positive(dur in arb_duration()) {
            assert!(dur.as_millis() > 0);
            assert!(dur.as_millis() <= 3_600_000);
        }

        #[test]
        fn prop_rate_limit_config_respects_constraints(config in arb_rate_limit_config()) {
            // Default <= Authenticated <= Premium
            assert!(config.ip_config.default_requests_per_minute <= 
                   config.ip_config.authenticated_requests_per_minute);
            assert!(config.ip_config.authenticated_requests_per_minute <= 
                   config.ip_config.premium_requests_per_minute);
            
            // All durations are positive
            assert!(config.ip_config.window_duration.as_millis() > 0);
            assert!(config.ip_config.cleanup_interval.as_millis() > 0);
        }
    }
}
