/// Edge case generation for comprehensive test coverage.

use super::parameters::{ParameterSet, TestParameter};

/// Generator for edge case parameter combinations.
pub struct EdgeCaseGenerator;

impl EdgeCaseGenerator {
    /// Generate rate limiting edge cases.
    pub fn rate_limit_edge_cases() -> Vec<ParameterSet> {
        vec![
            // Boundary: exactly at limit
            ParameterSet::new("edge-rl-01".to_string(), "Rate limit at exact boundary".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(1000))
                .with_param("limit".to_string(), TestParameter::Integer(1000))
                .with_param("window_ms".to_string(), TestParameter::Duration(60000))
                .with_expected_behavior("Should allow exactly 1000 requests".to_string())
                .as_edge_case(),

            // Boundary: one over limit
            ParameterSet::new("edge-rl-02".to_string(), "Rate limit exceeded by one".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(1001))
                .with_param("limit".to_string(), TestParameter::Integer(1000))
                .with_param("window_ms".to_string(), TestParameter::Duration(60000))
                .with_expected_behavior("Should reject the 1001st request".to_string())
                .as_edge_case(),

            // Boundary: zero limit
            ParameterSet::new("edge-rl-03".to_string(), "Zero rate limit".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(1))
                .with_param("limit".to_string(), TestParameter::Integer(0))
                .with_param("window_ms".to_string(), TestParameter::Duration(60000))
                .with_expected_behavior("Should reject all requests".to_string())
                .as_edge_case(),

            // Boundary: negative limit (invalid)
            ParameterSet::new("edge-rl-04".to_string(), "Negative rate limit".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(1))
                .with_param("limit".to_string(), TestParameter::Integer(-1))
                .with_param("window_ms".to_string(), TestParameter::Duration(60000))
                .with_expected_behavior("Should handle gracefully with error".to_string())
                .as_edge_case(),

            // Boundary: very large limit
            ParameterSet::new("edge-rl-05".to_string(), "Very large rate limit".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(1000000))
                .with_param("limit".to_string(), TestParameter::Integer(10000000))
                .with_param("window_ms".to_string(), TestParameter::Duration(60000))
                .with_expected_behavior("Should handle large numbers correctly".to_string())
                .as_edge_case(),

            // Boundary: zero window duration
            ParameterSet::new("edge-rl-06".to_string(), "Zero window duration".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(1))
                .with_param("limit".to_string(), TestParameter::Integer(1000))
                .with_param("window_ms".to_string(), TestParameter::Duration(0))
                .with_expected_behavior("Should reset immediately or error".to_string())
                .as_edge_case(),

            // Timing: request at window boundary
            ParameterSet::new("edge-rl-07".to_string(), "Request at window boundary".to_string())
                .with_param("requests_before".to_string(), TestParameter::Integer(999))
                .with_param("requests_after".to_string(), TestParameter::Integer(1))
                .with_param("window_ms".to_string(), TestParameter::Duration(60000))
                .with_expected_behavior("Window should reset at boundary".to_string())
                .as_edge_case(),
        ]
    }

    /// Generate DDoS detection edge cases.
    pub fn ddos_detection_edge_cases() -> Vec<ParameterSet> {
        vec![
            // Boundary: exactly at threshold
            ParameterSet::new("edge-ddos-01".to_string(), "DDoS threshold exact".to_string())
                .with_param("requests_per_sec".to_string(), TestParameter::Integer(100))
                .with_param("threshold".to_string(), TestParameter::Integer(100))
                .with_expected_behavior("Should trigger at exact threshold".to_string())
                .as_edge_case(),

            // Pattern: uniform traffic
            ParameterSet::new("edge-ddos-02".to_string(), "Uniform traffic pattern".to_string())
                .with_param("pattern".to_string(), TestParameter::String("uniform".to_string()))
                .with_param("duration_sec".to_string(), TestParameter::Integer(60))
                .with_expected_behavior("Legitimate traffic should not trigger alerts".to_string())
                .as_edge_case(),

            // Pattern: burst traffic
            ParameterSet::new("edge-ddos-03".to_string(), "Burst traffic pattern".to_string())
                .with_param("pattern".to_string(), TestParameter::String("burst".to_string()))
                .with_param("burst_size".to_string(), TestParameter::Integer(10000))
                .with_expected_behavior("Should detect burst anomaly".to_string())
                .as_edge_case(),

            // Pattern: distributed sources
            ParameterSet::new("edge-ddos-04".to_string(), "Distributed source IPs".to_string())
                .with_param("unique_ips".to_string(), TestParameter::Integer(10000))
                .with_param("requests_per_ip".to_string(), TestParameter::Integer(1))
                .with_expected_behavior("Should identify distributed attack".to_string())
                .as_edge_case(),

            // Whitelist: whitelisted IP exceeding limit
            ParameterSet::new("edge-ddos-05".to_string(), "Whitelisted IP bypasses limit".to_string())
                .with_param("ip".to_string(), TestParameter::IpAddress("192.168.1.1".to_string()))
                .with_param("whitelisted".to_string(), TestParameter::Boolean(true))
                .with_param("requests".to_string(), TestParameter::Integer(100000))
                .with_expected_behavior("Whitelisted IPs should bypass limits".to_string())
                .as_edge_case(),

            // Blacklist: blacklisted IP immediate rejection
            ParameterSet::new("edge-ddos-06".to_string(), "Blacklisted IP rejection".to_string())
                .with_param("ip".to_string(), TestParameter::IpAddress("203.0.113.0".to_string()))
                .with_param("blacklisted".to_string(), TestParameter::Boolean(true))
                .with_param("requests".to_string(), TestParameter::Integer(1))
                .with_expected_behavior("Blacklisted IPs should be rejected immediately".to_string())
                .as_edge_case(),
        ]
    }

    /// Generate IP handling edge cases.
    pub fn ip_handling_edge_cases() -> Vec<ParameterSet> {
        vec![
            // IPv4: localhost
            ParameterSet::new("edge-ip-01".to_string(), "IPv4 localhost".to_string())
                .with_param("ip".to_string(), TestParameter::IpAddress("127.0.0.1".to_string()))
                .with_expected_behavior("Should handle localhost correctly".to_string())
                .as_edge_case(),

            // IPv4: broadcast
            ParameterSet::new("edge-ip-02".to_string(), "IPv4 broadcast".to_string())
                .with_param("ip".to_string(), TestParameter::IpAddress("255.255.255.255".to_string()))
                .with_expected_behavior("Should handle broadcast address".to_string())
                .as_edge_case(),

            // IPv4: private ranges
            ParameterSet::new("edge-ip-03".to_string(), "IPv4 private range".to_string())
                .with_param("ip".to_string(), TestParameter::IpAddress("10.0.0.1".to_string()))
                .with_expected_behavior("Should handle private IP ranges".to_string())
                .as_edge_case(),

            // IPv6: localhost
            ParameterSet::new("edge-ip-04".to_string(), "IPv6 localhost".to_string())
                .with_param("ip".to_string(), TestParameter::IpAddress("::1".to_string()))
                .with_expected_behavior("Should handle IPv6 localhost".to_string())
                .as_edge_case(),

            // Invalid IP: malformed
            ParameterSet::new("edge-ip-05".to_string(), "Malformed IP address".to_string())
                .with_param("ip".to_string(), TestParameter::String("not.an.ip".to_string()))
                .with_expected_behavior("Should reject malformed IP".to_string())
                .as_edge_case(),
        ]
    }

    /// Generate concurrent request edge cases.
    pub fn concurrency_edge_cases() -> Vec<ParameterSet> {
        vec![
            // Concurrency: single request
            ParameterSet::new("edge-conc-01".to_string(), "Single concurrent request".to_string())
                .with_param("concurrent_requests".to_string(), TestParameter::Integer(1))
                .with_expected_behavior("Should handle single request correctly".to_string())
                .as_edge_case(),

            // Concurrency: exactly at limit
            ParameterSet::new("edge-conc-02".to_string(), "Concurrency at limit".to_string())
                .with_param("concurrent_requests".to_string(), TestParameter::Integer(1000))
                .with_param("limit".to_string(), TestParameter::Integer(1000))
                .with_expected_behavior("Should allow concurrent requests up to limit".to_string())
                .as_edge_case(),

            // Concurrency: extremely high
            ParameterSet::new("edge-conc-03".to_string(), "High concurrency stress".to_string())
                .with_param("concurrent_requests".to_string(), TestParameter::Integer(100000))
                .with_expected_behavior("Should handle high concurrency gracefully".to_string())
                .as_edge_case(),

            // Concurrency: rapid fire
            ParameterSet::new("edge-conc-04".to_string(), "Rapid fire requests".to_string())
                .with_param("requests".to_string(), TestParameter::Integer(10000))
                .with_param("duration_ms".to_string(), TestParameter::Duration(1000))
                .with_expected_behavior("Should handle rapid fire requests".to_string())
                .as_edge_case(),
        ]
    }

    /// Get all edge cases.
    pub fn all_edge_cases() -> Vec<ParameterSet> {
        let mut all = Vec::new();
        all.extend(Self::rate_limit_edge_cases());
        all.extend(Self::ddos_detection_edge_cases());
        all.extend(Self::ip_handling_edge_cases());
        all.extend(Self::concurrency_edge_cases());
        all
    }

    /// Count edge cases by category.
    pub fn edge_case_summary() -> std::collections::HashMap<String, usize> {
        let mut summary = std::collections::HashMap::new();
        summary.insert(
            "rate_limiting".to_string(),
            Self::rate_limit_edge_cases().len(),
        );
        summary.insert(
            "ddos_detection".to_string(),
            Self::ddos_detection_edge_cases().len(),
        );
        summary.insert(
            "ip_handling".to_string(),
            Self::ip_handling_edge_cases().len(),
        );
        summary.insert(
            "concurrency".to_string(),
            Self::concurrency_edge_cases().len(),
        );
        summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limit_edge_cases_generation() {
        let cases = EdgeCaseGenerator::rate_limit_edge_cases();
        assert!(!cases.is_empty());
        assert!(cases.iter().all(|c| c.is_edge_case));
    }

    #[test]
    fn test_all_edge_cases_generation() {
        let cases = EdgeCaseGenerator::all_edge_cases();
        assert!(cases.len() > 20);
    }

    #[test]
    fn test_edge_case_summary() {
        let summary = EdgeCaseGenerator::edge_case_summary();
        assert!(summary.contains_key("rate_limiting"));
        assert!(summary.contains_key("ddos_detection"));
        assert!(summary.contains_key("ip_handling"));
        assert!(summary.contains_key("concurrency"));
    }
}
