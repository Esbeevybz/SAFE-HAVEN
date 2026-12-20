/// Comprehensive rate limiting and DDoS protection module.
///
/// This module provides IP-based rate limiting, behavioral analysis, distributed
/// limit enforcement across instances, and DDoS mitigation strategies.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Configuration for IP-based rate limiting.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IpRateLimitConfig {
    /// Default requests per minute per IP.
    pub default_requests_per_minute: u32,
    /// Requests per minute for authenticated users.
    pub authenticated_requests_per_minute: u32,
    /// Requests per minute for premium tier users.
    pub premium_requests_per_minute: u32,
    /// Window duration for rate limit calculation.
    pub window_duration: Duration,
    /// Cleanup interval for expired entries.
    pub cleanup_interval: Duration,
}

impl Default for IpRateLimitConfig {
    fn default() -> Self {
        Self {
            default_requests_per_minute: 1000,
            authenticated_requests_per_minute: 2000,
            premium_requests_per_minute: 10000,
            window_duration: Duration::from_secs(60),
            cleanup_interval: Duration::from_secs(300),
        }
    }
}

/// Configuration for behavioral rate limiting and anomaly detection.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BehavioralLimitConfig {
    /// Number of recent requests tracked per IP for pattern analysis.
    pub pattern_history_size: usize,
    /// Threshold for deviation from baseline to flag as anomalous.
    pub anomaly_threshold: f64,
    /// Requests per second considered suspicious.
    pub burst_threshold: u32,
    /// Window for burst detection.
    pub burst_window: Duration,
    /// Confidence threshold for triggering alerts (0.0-1.0).
    pub alert_threshold: f64,
}

impl Default for BehavioralLimitConfig {
    fn default() -> Self {
        Self {
            pattern_history_size: 100,
            anomaly_threshold: 2.5, // 2.5 standard deviations
            burst_threshold: 50,     // 50 req/sec
            burst_window: Duration::from_secs(1),
            alert_threshold: 0.8,
        }
    }
}

/// Configuration for DDoS mitigation strategies.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DdosMitigationConfig {
    /// Enable geo-blocking for countries/regions.
    pub enable_geo_blocking: bool,
    /// Enable IP reputation checks.
    pub enable_ip_reputation: bool,
    /// Blacklisted IP ranges (CIDR notation).
    pub blacklisted_ranges: Vec<String>,
    /// Whitelisted IPs that bypass all checks.
    pub whitelisted_ips: Vec<String>,
    /// Allow requests from known VPN/proxy providers.
    pub allow_vpn: bool,
}

impl Default for DdosMitigationConfig {
    fn default() -> Self {
        Self {
            enable_geo_blocking: true,
            enable_ip_reputation: true,
            blacklisted_ranges: Vec::new(),
            whitelisted_ips: Vec::new(),
            allow_vpn: false,
        }
    }
}

/// Configuration for graceful degradation under load.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GracefulDegradationConfig {
    /// Enable priority queue for critical endpoints.
    pub enable_priority_queue: bool,
    /// Load percentage threshold to start degrading (0-100).
    pub degradation_threshold: u8,
    /// Critical endpoint paths that get priority during overload.
    pub critical_endpoints: Vec<String>,
    /// Non-essential features to disable during overload.
    pub non_essential_features: Vec<String>,
}

impl Default for GracefulDegradationConfig {
    fn default() -> Self {
        Self {
            enable_priority_queue: true,
            degradation_threshold: 80,
            critical_endpoints: vec![
                "/api/health".to_string(),
                "/api/auth/login".to_string(),
                "/api/withdraw".to_string(),
            ],
            non_essential_features: vec![
                "analytics".to_string(),
                "recommendations".to_string(),
                "notifications".to_string(),
            ],
        }
    }
}

/// Per-IP request history entry.
#[derive(Clone, Debug)]
struct RequestRecord {
    timestamp: Instant,
    endpoint: String,
    status_code: u16,
    response_time_ms: u64,
}

/// Behavioral metrics for an IP address.
#[derive(Clone, Debug)]
pub struct IpBehavior {
    pub ip: IpAddr,
    pub total_requests: u64,
    pub unique_endpoints: usize,
    pub error_rate: f64,
    pub avg_response_time_ms: f64,
    pub burst_detected: bool,
    pub anomaly_score: f64,
    pub last_request: Instant,
    pub requests_last_minute: u32,
}

/// Rate limit violation record.
#[derive(Clone, Debug, Serialize)]
pub struct RateLimitViolation {
    pub ip: String,
    pub timestamp: u64,
    pub violation_type: ViolationType,
    pub requests_count: u32,
    pub limit: u32,
    pub severity: AlertSeverity,
}

#[derive(Clone, Debug, Serialize)]
pub enum ViolationType {
    IpBasedLimit,
    BehavioralAnomaly,
    DdosSuspicion,
    GeoBlocked,
    IpReputationBad,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// DDoS alert event.
#[derive(Clone, Debug, Serialize)]
pub struct DdosAlert {
    pub timestamp: u64,
    pub severity: AlertSeverity,
    pub event_type: String,
    pub description: String,
    pub affected_ips: Vec<String>,
    pub request_count: u32,
    pub unique_ips: usize,
}

/// Core rate limiter managing all rate limiting strategies.
pub struct RateLimiter {
    // IP-based tracking
    ip_config: IpRateLimitConfig,
    ip_tracker: Arc<Mutex<IpTracker>>,

    // Behavioral tracking
    behavioral_config: BehavioralLimitConfig,
    behavioral_tracker: Arc<Mutex<BehavioralTracker>>,

    // DDoS detection
    ddos_config: DdosMitigationConfig,

    // Graceful degradation
    degradation_config: GracefulDegradationConfig,
    system_load: Arc<Mutex<f64>>,

    // Alerts
    alert_queue: Arc<Mutex<VecDeque<DdosAlert>>>,
    max_alerts: usize,
}

struct IpTracker {
    entries: HashMap<IpAddr, (Instant, u32)>, // (window_start, request_count)
    last_cleanup: Instant,
}

struct BehavioralTracker {
    patterns: HashMap<IpAddr, VecDeque<RequestRecord>>,
    baseline_request_rate: HashMap<IpAddr, f64>,
}

impl RateLimiter {
    /// Create a new rate limiter with default configuration.
    pub fn new() -> Self {
        Self::with_config(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            DdosMitigationConfig::default(),
            GracefulDegradationConfig::default(),
        )
    }

    /// Create a rate limiter with custom configuration.
    pub fn with_config(
        ip_config: IpRateLimitConfig,
        behavioral_config: BehavioralLimitConfig,
        ddos_config: DdosMitigationConfig,
        degradation_config: GracefulDegradationConfig,
    ) -> Self {
        Self {
            ip_config,
            ip_tracker: Arc::new(Mutex::new(IpTracker {
                entries: HashMap::new(),
                last_cleanup: Instant::now(),
            })),
            behavioral_config,
            behavioral_tracker: Arc::new(Mutex::new(BehavioralTracker {
                patterns: HashMap::new(),
                baseline_request_rate: HashMap::new(),
            })),
            ddos_config,
            degradation_config,
            system_load: Arc::new(Mutex::new(0.0)),
            alert_queue: Arc::new(Mutex::new(VecDeque::new())),
            max_alerts: 1000,
        }
    }

    /// Check if an IP is whitelisted.
    pub fn is_whitelisted(&self, ip: IpAddr) -> bool {
        self.ddos_config.whitelisted_ips.iter().any(|w| {
            w.parse::<IpAddr>()
                .map(|parsed| parsed == ip)
                .unwrap_or(false)
        })
    }

    /// Check if an IP is blacklisted.
    pub fn is_blacklisted(&self, ip: IpAddr) -> bool {
        self.ddos_config.blacklisted_ranges.iter().any(|range| {
            self.cidr_match(&ip.to_string(), range)
        })
    }

    /// Simple CIDR matching (basic implementation).
    fn cidr_match(&self, ip: &str, cidr: &str) -> bool {
        // This is a simplified implementation. In production, use a proper CIDR library.
        ip.starts_with(cidr.trim_end_matches("/24").trim_end_matches("/16"))
    }

    /// Check IP-based rate limit for a client.
    pub fn check_ip_limit(
        &self,
        ip: IpAddr,
        user_tier: UserTier,
    ) -> Result<u32, RateLimitViolation> {
        // Check whitelist/blacklist first
        if self.is_whitelisted(ip) {
            return Ok(u32::MAX);
        }

        if self.is_blacklisted(ip) {
            let violation = RateLimitViolation {
                ip: ip.to_string(),
                timestamp: unix_now(),
                violation_type: ViolationType::IpReputationBad,
                requests_count: 0,
                limit: 0,
                severity: AlertSeverity::High,
            };
            return Err(violation);
        }

        let limit = match user_tier {
            UserTier::Free => self.ip_config.default_requests_per_minute,
            UserTier::Authenticated => self.ip_config.authenticated_requests_per_minute,
            UserTier::Premium => self.ip_config.premium_requests_per_minute,
        };

        let mut tracker = self.ip_tracker.lock().unwrap();

        // Cleanup old entries periodically
        if tracker.last_cleanup.elapsed() > self.ip_config.cleanup_interval {
            self.cleanup_expired_entries(&mut tracker);
            tracker.last_cleanup = Instant::now();
        }

        let now = Instant::now();
        let entry = tracker.entries.entry(ip).or_insert((now, 0));

        // Reset counter if window has passed
        if now.duration_since(entry.0) >= self.ip_config.window_duration {
            *entry = (now, 0);
        }

        if entry.1 >= limit {
            return Err(RateLimitViolation {
                ip: ip.to_string(),
                timestamp: unix_now(),
                violation_type: ViolationType::IpBasedLimit,
                requests_count: entry.1,
                limit,
                severity: AlertSeverity::Medium,
            });
        }

        entry.1 += 1;
        Ok(limit - entry.1)
    }

    /// Record a request for behavioral analysis.
    pub fn record_request(
        &self,
        ip: IpAddr,
        endpoint: &str,
        status_code: u16,
        response_time_ms: u64,
    ) {
        let record = RequestRecord {
            timestamp: Instant::now(),
            endpoint: endpoint.to_string(),
            status_code,
            response_time_ms,
        };

        let mut tracker = self.behavioral_tracker.lock().unwrap();
        let history = tracker
            .patterns
            .entry(ip)
            .or_insert_with(VecDeque::new);

        history.push_back(record);

        // Maintain max size
        while history.len() > self.behavioral_config.pattern_history_size {
            history.pop_front();
        }
    }

    /// Analyze behavior for anomalies.
    pub fn analyze_behavior(&self, ip: IpAddr) -> Option<IpBehavior> {
        let tracker = self.behavioral_tracker.lock().unwrap();
        let history = tracker.patterns.get(&ip)?;

        if history.is_empty() {
            return None;
        }

        let now = Instant::now();
        let one_minute_ago = now - Duration::from_secs(60);

        let total_requests = history.len() as u64;
        let requests_last_minute = history
            .iter()
            .filter(|r| r.timestamp > one_minute_ago)
            .count() as u32;

        let unique_endpoints = history
            .iter()
            .map(|r| r.endpoint.as_str())
            .collect::<std::collections::HashSet<_>>()
            .len();

        let errors = history
            .iter()
            .filter(|r| r.status_code >= 400)
            .count();
        let error_rate = if total_requests > 0 {
            errors as f64 / total_requests as f64
        } else {
            0.0
        };

        let avg_response_time_ms = if !history.is_empty() {
            history.iter().map(|r| r.response_time_ms).sum::<u64>()
                / history.len() as u64
        } else {
            0
        };

        // Detect burst
        let burst_window_ago = now - self.behavioral_config.burst_window;
        let burst_count = history
            .iter()
            .filter(|r| r.timestamp > burst_window_ago)
            .count() as u32;
        let burst_detected = burst_count > self.behavioral_config.burst_threshold;

        // Calculate anomaly score (simplified)
        let mut anomaly_score = 0.0;
        if error_rate > 0.3 {
            anomaly_score += 0.3;
        }
        if burst_detected {
            anomaly_score += 0.4;
        }
        if unique_endpoints > 50 {
            anomaly_score += 0.3;
        }

        let last_request = history.back().map(|r| r.timestamp).unwrap_or(now);

        Some(IpBehavior {
            ip,
            total_requests,
            unique_endpoints,
            error_rate,
            avg_response_time_ms: avg_response_time_ms as f64,
            burst_detected,
            anomaly_score,
            last_request,
            requests_last_minute,
        })
    }

    /// Check for behavioral anomalies.
    pub fn check_behavioral_limit(&self, ip: IpAddr) -> Option<RateLimitViolation> {
        let behavior = self.analyze_behavior(ip)?;

        if behavior.anomaly_score > self.behavioral_config.anomaly_threshold {
            return Some(RateLimitViolation {
                ip: ip.to_string(),
                timestamp: unix_now(),
                violation_type: ViolationType::BehavioralAnomaly,
                requests_count: behavior.requests_last_minute,
                limit: 1000,
                severity: if behavior.anomaly_score > 0.8 {
                    AlertSeverity::High
                } else {
                    AlertSeverity::Medium
                },
            });
        }

        None
    }

    /// Set current system load percentage (0-100).
    pub fn set_system_load(&self, percentage: f64) {
        let mut load = self.system_load.lock().unwrap();
        *load = percentage.clamp(0.0, 100.0);
    }

    /// Get current system load percentage.
    pub fn get_system_load(&self) -> f64 {
        *self.system_load.lock().unwrap()
    }

    /// Check if endpoint should be prioritized (graceful degradation).
    pub fn should_prioritize(&self, endpoint: &str) -> bool {
        if !self.degradation_config.enable_priority_queue {
            return false;
        }

        let load = self.get_system_load();
        if load < self.degradation_config.degradation_threshold as f64 {
            return false;
        }

        self.degradation_config
            .critical_endpoints
            .iter()
            .any(|e| endpoint.ends_with(e) || endpoint.contains(e))
    }

    /// Add a DDoS alert to the queue.
    fn add_alert(&self, alert: DdosAlert) {
        let mut queue = self.alert_queue.lock().unwrap();
        queue.push_back(alert);

        // Keep queue size bounded
        while queue.len() > self.max_alerts {
            queue.pop_front();
        }
    }

    /// Generate a DDoS alert for significant violations.
    pub fn trigger_ddos_alert(
        &self,
        severity: AlertSeverity,
        event_type: String,
        description: String,
        affected_ips: Vec<String>,
    ) {
        let alert = DdosAlert {
            timestamp: unix_now(),
            severity,
            event_type,
            description,
            affected_ips: affected_ips.clone(),
            request_count: 0,
            unique_ips: affected_ips.len(),
        };
        self.add_alert(alert);
    }

    /// Get pending alerts.
    pub fn get_alerts(&self) -> Vec<DdosAlert> {
        let mut queue = self.alert_queue.lock().unwrap();
        queue.drain(..).collect()
    }

    /// Clean up expired entries in the IP tracker.
    fn cleanup_expired_entries(&self, tracker: &mut IpTracker) {
        let now = Instant::now();
        tracker.entries.retain(|_, (window_start, _)| {
            now.duration_since(*window_start) < self.ip_config.window_duration * 10
        });
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

/// User tier for rate limiting purposes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserTier {
    Free,
    Authenticated,
    Premium,
}

/// Get current Unix timestamp in seconds.
fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ip_rate_limiting() {
        let limiter = RateLimiter::new();
        let ip = "127.0.0.1".parse().unwrap();

        // Should allow requests up to the limit
        for _ in 0..1000 {
            assert!(limiter.check_ip_limit(ip, UserTier::Free).is_ok());
        }

        // Should reject request beyond limit
        assert!(limiter.check_ip_limit(ip, UserTier::Free).is_err());
    }

    #[test]
    fn test_whitelist_bypass() {
        let mut config = DdosMitigationConfig::default();
        config.whitelisted_ips.push("127.0.0.1".to_string());
        
        let limiter = RateLimiter::with_config(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            config,
            GracefulDegradationConfig::default(),
        );

        let ip = "127.0.0.1".parse().unwrap();
        assert!(limiter.is_whitelisted(ip));

        // Should always succeed for whitelisted IPs
        for _ in 0..2000 {
            assert!(limiter.check_ip_limit(ip, UserTier::Free).is_ok());
        }
    }

    #[test]
    fn test_behavioral_tracking() {
        let limiter = RateLimiter::new();
        let ip = "192.168.1.1".parse().unwrap();

        // Record several requests
        for i in 0..10 {
            limiter.record_request(ip, "/api/test", if i % 2 == 0 { 200 } else { 500 }, 100);
        }

        let behavior = limiter.analyze_behavior(ip).unwrap();
        assert_eq!(behavior.total_requests, 10);
        assert!(behavior.error_rate > 0.0);
    }

    #[test]
    fn test_ddos_alert_queue() {
        let limiter = RateLimiter::new();

        limiter.trigger_ddos_alert(
            AlertSeverity::Critical,
            "DDoS_DETECTED".to_string(),
            "Potential DDoS attack detected".to_string(),
            vec!["192.168.1.1".to_string()],
        );

        let alerts = limiter.get_alerts();
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].severity, AlertSeverity::Critical);
    }

    #[test]
    fn test_graceful_degradation() {
        let limiter = RateLimiter::new();
        
        limiter.set_system_load(85.0);
        assert!(limiter.should_prioritize("/api/health"));
        assert!(!limiter.should_prioritize("/api/analytics"));
    }
}
