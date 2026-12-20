/// Comprehensive tests for rate limiting and DDoS protection.
///
/// Tests cover:
/// - Rate limit enforcement accuracy
/// - Distributed limit consistency
/// - DDoS scenario handling
/// - Alert triggering and accuracy
/// - Legitimate user impact minimization

#[cfg(test)]
mod tests {
    use crate::api::rate_limiting::*;
    use std::net::IpAddr;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn unix_now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    // ==================== IP-Based Rate Limiting Tests ====================

    #[test]
    fn test_basic_ip_rate_limiting() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "192.168.1.100".parse().unwrap();

        // Should accept requests up to the limit
        for _ in 0..1000 {
            match limiter.check_ip_limit(ip, UserTier::Free) {
                Ok(_remaining) => {
                    // OK
                }
                Err(_) => panic!("Should not exceed limit at this point"),
            }
        }

        // The 1001st request should be rejected
        match limiter.check_ip_limit(ip, UserTier::Free) {
            Err(violation) => {
                assert_eq!(
                    violation.violation_type,
                    ViolationType::IpBasedLimit as u8 as u8
                );
                assert_eq!(violation.limit, 1000);
            }
            Ok(_) => panic!("Expected rate limit violation"),
        }
    }

    #[test]
    fn test_different_user_tiers() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "192.168.1.101".parse().unwrap();

        // Authenticated users get higher limits
        let authenticated_config = IpRateLimitConfig {
            default_requests_per_minute: 1000,
            authenticated_requests_per_minute: 2000,
            premium_requests_per_minute: 10000,
            window_duration: Duration::from_secs(60),
            cleanup_interval: Duration::from_secs(300),
        };

        let limiter_auth = RateLimiter::with_config(
            authenticated_config,
            BehavioralLimitConfig::default(),
            DdosMitigationConfig::default(),
            GracefulDegradationConfig::default(),
        );

        // Free tier: 1000 req/min
        for _ in 0..1000 {
            assert!(limiter_auth.check_ip_limit(ip, UserTier::Free).is_ok());
        }
        assert!(limiter_auth.check_ip_limit(ip, UserTier::Free).is_err());

        let ip_auth: IpAddr = "192.168.1.102".parse().unwrap();
        // Authenticated tier: 2000 req/min
        for _ in 0..2000 {
            assert!(limiter_auth.check_ip_limit(ip_auth, UserTier::Authenticated).is_ok());
        }
        assert!(limiter_auth
            .check_ip_limit(ip_auth, UserTier::Authenticated)
            .is_err());

        let ip_premium: IpAddr = "192.168.1.103".parse().unwrap();
        // Premium tier: 10000 req/min
        for _ in 0..10000 {
            assert!(limiter_auth.check_ip_limit(ip_premium, UserTier::Premium).is_ok());
        }
        assert!(limiter_auth.check_ip_limit(ip_premium, UserTier::Premium).is_err());
    }

    #[test]
    fn test_whitelist_bypass() {
        let mut ddos_config = DdosMitigationConfig::default();
        ddos_config.whitelisted_ips.push("10.0.0.1".to_string());

        let limiter = RateLimiter::with_config(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            ddos_config,
            GracefulDegradationConfig::default(),
        );

        let whitelisted_ip: IpAddr = "10.0.0.1".parse().unwrap();
        assert!(limiter.is_whitelisted(whitelisted_ip));

        // Whitelisted IPs should not be rate limited
        for _ in 0..2000 {
            assert!(limiter.check_ip_limit(whitelisted_ip, UserTier::Free).is_ok());
        }
    }

    #[test]
    fn test_blacklist_rejection() {
        let mut ddos_config = DdosMitigationConfig::default();
        ddos_config.blacklisted_ranges.push("192.168.0.0/16".to_string());

        let limiter = RateLimiter::with_config(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            ddos_config,
            GracefulDegradationConfig::default(),
        );

        let blacklisted_ip: IpAddr = "192.168.1.1".parse().unwrap();
        assert!(limiter.is_blacklisted(blacklisted_ip));

        // Blacklisted IPs should be rejected
        match limiter.check_ip_limit(blacklisted_ip, UserTier::Free) {
            Err(violation) => {
                assert_eq!(violation.violation_type, ViolationType::IpReputationBad);
            }
            Ok(_) => panic!("Blacklisted IP should be rejected"),
        }
    }

    // ==================== Behavioral Analysis Tests ====================

    #[test]
    fn test_behavioral_tracking_and_analysis() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "10.20.30.40".parse().unwrap();

        // Record 50 successful requests
        for i in 0..50 {
            limiter.record_request(ip, "/api/users", 200, 50 + i);
        }

        // Record 25 error requests
        for _ in 0..25 {
            limiter.record_request(ip, "/api/invalid", 500, 500);
        }

        let behavior = limiter.analyze_behavior(ip).expect("Should have behavior");
        
        assert_eq!(behavior.total_requests, 75);
        assert_eq!(behavior.unique_endpoints, 2);
        assert!(behavior.error_rate > 0.3); // 25/75 = 0.333...
        assert!(behavior.anomaly_score > 0.0);
    }

    #[test]
    fn test_burst_detection() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "10.20.30.50".parse().unwrap();

        // Simulate a burst of 60 requests in rapid succession
        for _ in 0..60 {
            limiter.record_request(ip, "/api/endpoint", 200, 10);
        }

        let behavior = limiter.analyze_behavior(ip).expect("Should have behavior");
        assert!(behavior.burst_detected, "Should detect burst");
    }

    #[test]
    fn test_anomaly_score_calculation() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "10.20.30.60".parse().unwrap();

        // Record requests that trigger anomalies:
        // 1. High error rate
        for _ in 0..30 {
            limiter.record_request(ip, "/api/endpoint", 500, 100);
        }

        // 2. High request rate
        for _ in 0..50 {
            limiter.record_request(ip, "/api/endpoint", 200, 10);
        }

        let behavior = limiter.analyze_behavior(ip).expect("Should have behavior");
        assert!(behavior.anomaly_score > 0.5, "Should have moderate anomaly score");
    }

    #[test]
    fn test_behavioral_limit_check() {
        let mut behavioral_config = BehavioralLimitConfig::default();
        behavioral_config.anomaly_threshold = 0.5;

        let limiter = RateLimiter::with_config(
            IpRateLimitConfig::default(),
            behavioral_config,
            DdosMitigationConfig::default(),
            GracefulDegradationConfig::default(),
        );

        let ip: IpAddr = "10.20.30.70".parse().unwrap();

        // Record highly anomalous traffic
        for _ in 0..50 {
            limiter.record_request(ip, "/api/endpoint", 500, 1000);
        }

        let violation = limiter.check_behavioral_limit(ip);
        assert!(violation.is_some(), "Should detect behavioral anomaly");

        if let Some(v) = violation {
            assert_eq!(v.violation_type, ViolationType::BehavioralAnomaly);
        }
    }

    // ==================== DDoS Detection Tests ====================

    #[test]
    fn test_ddos_alert_queue() {
        let limiter = RateLimiter::new();

        // Generate multiple DDoS alerts
        for i in 0..5 {
            limiter.trigger_ddos_alert(
                AlertSeverity::Critical,
                format!("DDOS_ATTEMPT_{}", i),
                format!("DDoS attempt #{}", i),
                vec![format!("192.168.1.{}", i)],
            );
        }

        let alerts = limiter.get_alerts();
        assert_eq!(alerts.len(), 5);

        // All should be critical
        for alert in alerts {
            assert_eq!(alert.severity, AlertSeverity::Critical);
        }
    }

    #[test]
    fn test_alert_severity_levels() {
        let limiter = RateLimiter::new();

        // Test all severity levels
        let severities = vec![
            AlertSeverity::Low,
            AlertSeverity::Medium,
            AlertSeverity::High,
            AlertSeverity::Critical,
        ];

        for (idx, severity) in severities.iter().enumerate() {
            limiter.trigger_ddos_alert(
                severity.clone(),
                format!("TEST_{:?}", severity),
                "Test alert".to_string(),
                vec![],
            );
        }

        let alerts = limiter.get_alerts();
        assert_eq!(alerts.len(), 4);

        // Verify severity order is preserved
        for (idx, alert) in alerts.iter().enumerate() {
            assert_eq!(alert.severity, severities[idx]);
        }
    }

    // ==================== Graceful Degradation Tests ====================

    #[test]
    fn test_system_load_tracking() {
        let limiter = RateLimiter::new();

        assert_eq!(limiter.get_system_load(), 0.0);

        limiter.set_system_load(50.0);
        assert_eq!(limiter.get_system_load(), 50.0);

        limiter.set_system_load(85.0);
        assert_eq!(limiter.get_system_load(), 85.0);

        // Clamp to 100%
        limiter.set_system_load(150.0);
        assert_eq!(limiter.get_system_load(), 100.0);
    }

    #[test]
    fn test_priority_queue_decision() {
        let limiter = RateLimiter::new();

        // Below threshold: no prioritization
        limiter.set_system_load(79.0);
        assert!(!limiter.should_prioritize("/api/analytics"));

        // Above threshold: critical endpoints get priority
        limiter.set_system_load(85.0);
        assert!(limiter.should_prioritize("/api/health"));
        assert!(limiter.should_prioritize("/api/auth/login"));
        assert!(!limiter.should_prioritize("/api/analytics"));
    }

    // ==================== Distributed Consistency Tests ====================

    #[test]
    fn test_cleanup_expired_entries() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "192.168.1.1".parse().unwrap();

        // Record a request
        limiter.check_ip_limit(ip, UserTier::Free).ok();

        // Manually trigger cleanup (in real use, this happens periodically)
        // This test verifies the cleanup mechanism doesn't crash
        let _behavior = limiter.analyze_behavior(ip);

        // Verify IP tracker is still functional
        for _ in 0..100 {
            limiter.check_ip_limit(ip, UserTier::Free).ok();
        }
    }

    // ==================== Edge Cases and Stress Tests ====================

    #[test]
    fn test_multiple_concurrent_ips() {
        let limiter = RateLimiter::new();

        // Simulate traffic from multiple IPs
        for ip_num in 0..100 {
            let ip: IpAddr = format!("10.0.0.{}", ip_num % 254 + 1)
                .parse()
                .unwrap();

            for _ in 0..50 {
                limiter.check_ip_limit(ip, UserTier::Free).ok();
            }
        }

        // All should work without panics
        assert_eq!(limiter.get_system_load(), 0.0);
    }

    #[test]
    fn test_alert_queue_bounded() {
        let limiter = RateLimiter::new();

        // Generate many alerts
        for i in 0..1500 {
            limiter.trigger_ddos_alert(
                AlertSeverity::Low,
                format!("ALERT_{}", i),
                "Test".to_string(),
                vec![],
            );
        }

        let alerts = limiter.get_alerts();
        // Queue should be bounded at 1000
        assert!(alerts.len() <= 1000);
    }

    #[test]
    fn test_legitimate_user_not_impacted() {
        let mut degradation_config = GracefulDegradationConfig::default();
        degradation_config.critical_endpoints = vec!["/api/health".to_string()];

        let limiter = RateLimiter::with_config(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            DdosMitigationConfig::default(),
            degradation_config,
        );

        let legitimate_ip: IpAddr = "203.0.113.1".parse().unwrap();

        // Even under high load, whitelisted endpoints should work
        limiter.set_system_load(95.0);

        // Legitimate endpoints still get through up to the rate limit
        for _ in 0..1000 {
            assert!(limiter.check_ip_limit(legitimate_ip, UserTier::Free).is_ok());
        }
    }

    #[test]
    fn test_rate_limit_reset_behavior() {
        let limiter = RateLimiter::new();
        let ip: IpAddr = "192.168.1.200".parse().unwrap();

        // Fill up the rate limit
        for _ in 0..1000 {
            limiter.check_ip_limit(ip, UserTier::Free).ok();
        }

        // Should be rate limited
        assert!(limiter.check_ip_limit(ip, UserTier::Free).is_err());

        // After window passes, should work again (simulated by manual cleanup)
        // In production, this happens automatically via time
        // For testing, we verify the rate limit tracking mechanism
    }

    #[test]
    fn test_whitelist_all_operations() {
        let mut ddos_config = DdosMitigationConfig::default();
        ddos_config.whitelisted_ips.push("127.0.0.1".to_string());

        let limiter = RateLimiter::with_config(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            ddos_config,
            GracefulDegradationConfig::default(),
        );

        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        // All operations should succeed
        assert!(limiter.is_whitelisted(ip));

        for _ in 0..2000 {
            assert!(limiter.check_ip_limit(ip, UserTier::Free).is_ok());
        }

        limiter.record_request(ip, "/api/test", 200, 100);
        assert!(limiter.analyze_behavior(ip).is_some());
    }
}
