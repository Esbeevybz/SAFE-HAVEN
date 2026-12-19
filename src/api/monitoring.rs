/// Real-time monitoring and alerting for DDoS protection.
///
/// This module provides metrics collection, alert generation, and
/// real-time monitoring capabilities for DDoS detection and response.

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use std::collections::VecDeque;

/// Monitoring metrics for rate limiting.
#[derive(Clone, Debug, Serialize)]
pub struct RateLimitMetrics {
    pub timestamp: u64,
    pub total_requests: u64,
    pub blocked_requests: u64,
    pub unique_ips: usize,
    pub unique_endpoints: usize,
    pub violation_rate: f64,
    pub anomalies_detected: u64,
    pub active_alerts: usize,
}

/// DDoS attack indicators.
#[derive(Clone, Debug, Serialize)]
pub struct DdosIndicators {
    pub timestamp: u64,
    pub suspicious_ips: Vec<String>,
    pub attack_intensity: AttackIntensity,
    pub estimated_requests_per_second: u64,
    pub top_targeted_endpoints: Vec<(String, u64)>,
    pub geographic_distribution: Vec<(String, usize)>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub enum AttackIntensity {
    None,
    Low,
    Medium,
    High,
    Critical,
}

impl AttackIntensity {
    pub fn from_rps(rps: u64) -> Self {
        match rps {
            0..=100 => AttackIntensity::None,
            101..=1000 => AttackIntensity::Low,
            1001..=5000 => AttackIntensity::Medium,
            5001..=50000 => AttackIntensity::High,
            _ => AttackIntensity::Critical,
        }
    }
}

/// Alert routing configuration.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AlertConfig {
    /// Enable email alerts.
    pub email_enabled: bool,
    pub email_recipients: Vec<String>,
    
    /// Enable webhook alerts.
    pub webhook_enabled: bool,
    pub webhook_urls: Vec<String>,
    
    /// Enable Slack alerts.
    pub slack_enabled: bool,
    pub slack_webhook: Option<String>,
    
    /// Enable PagerDuty alerts for critical incidents.
    pub pagerduty_enabled: bool,
    pub pagerduty_key: Option<String>,
    
    /// Minimum alert severity to trigger notifications.
    pub min_severity: AlertSeverityLevel,
    
    /// Alert throttling (minimum seconds between alerts for same type).
    pub throttle_seconds: u64,
}

impl Default for AlertConfig {
    fn default() -> Self {
        Self {
            email_enabled: false,
            email_recipients: Vec::new(),
            webhook_enabled: false,
            webhook_urls: Vec::new(),
            slack_enabled: false,
            slack_webhook: None,
            pagerduty_enabled: false,
            pagerduty_key: None,
            min_severity: AlertSeverityLevel::Warning,
            throttle_seconds: 300,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSeverityLevel {
    Info,
    Warning,
    Critical,
    Emergency,
}

/// Real-time alert for DDoS detection.
#[derive(Clone, Debug, Serialize)]
pub struct RealtimeAlert {
    pub id: String,
    pub timestamp: u64,
    pub severity: AlertSeverityLevel,
    pub alert_type: AlertType,
    pub message: String,
    pub context: AlertContext,
    pub actions_taken: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub enum AlertType {
    RateLimitViolation,
    BehavioralAnomaly,
    DdosAttack,
    SuspiciousActivity,
    SystemOverload,
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertContext {
    pub source_ips: Vec<String>,
    pub target_endpoints: Vec<String>,
    pub request_count: u64,
    pub time_window_seconds: u64,
    pub additional_data: std::collections::HashMap<String, String>,
}

/// Monitoring system that tracks metrics and generates alerts.
pub struct MonitoringSystem {
    config: AlertConfig,
    metrics_history: Arc<Mutex<VecDeque<RateLimitMetrics>>>,
    alert_history: Arc<Mutex<VecDeque<RealtimeAlert>>>,
    last_alert_time: Arc<Mutex<std::collections::HashMap<String, u64>>>,
    max_history: usize,
}

impl MonitoringSystem {
    /// Create a new monitoring system.
    pub fn new(config: AlertConfig) -> Self {
        Self {
            config,
            metrics_history: Arc::new(Mutex::new(VecDeque::new())),
            alert_history: Arc::new(Mutex::new(VecDeque::new())),
            last_alert_time: Arc::new(Mutex::new(std::collections::HashMap::new())),
            max_history: 10000,
        }
    }

    /// Record metrics snapshot.
    pub fn record_metrics(&self, metrics: RateLimitMetrics) {
        let mut history = self.metrics_history.lock().unwrap();
        history.push_back(metrics);

        // Keep history bounded
        while history.len() > self.max_history {
            history.pop_front();
        }
    }

    /// Generate an alert.
    pub fn generate_alert(&self, alert: RealtimeAlert) -> bool {
        // Check if alert should be throttled
        let key = format!("{:?}_{}", alert.alert_type, alert.context.target_endpoints.join(","));
        let now = unix_now();
        
        let mut last_times = self.last_alert_time.lock().unwrap();
        
        if let Some(last_time) = last_times.get(&key) {
            if now - last_time < self.config.throttle_seconds {
                return false; // Throttled
            }
        }

        last_times.insert(key, now);

        // Check severity filter
        if alert.severity < self.config.min_severity {
            return false;
        }

        // Store alert
        let mut history = self.alert_history.lock().unwrap();
        history.push_back(alert.clone());

        while history.len() > self.max_history {
            history.pop_front();
        }

        // Send notifications
        self.send_notifications(&alert);

        true
    }

    /// Send notifications based on configuration.
    fn send_notifications(&self, alert: &RealtimeAlert) {
        if self.config.email_enabled {
            self.send_email_alert(alert);
        }
        if self.config.webhook_enabled {
            self.send_webhook_alert(alert);
        }
        if self.config.slack_enabled {
            self.send_slack_alert(alert);
        }
        if self.config.pagerduty_enabled && alert.severity == AlertSeverityLevel::Emergency {
            self.send_pagerduty_alert(alert);
        }
    }

    fn send_email_alert(&self, alert: &RealtimeAlert) {
        // In production: use a mail service
        tracing::info!(
            "Sending email alert to {:?}: {}",
            self.config.email_recipients,
            alert.message
        );
    }

    fn send_webhook_alert(&self, alert: &RealtimeAlert) {
        // In production: POST to webhook URLs
        for url in &self.config.webhook_urls {
            tracing::info!("Sending webhook alert to {}: {}", url, alert.message);
        }
    }

    fn send_slack_alert(&self, alert: &RealtimeAlert) {
        // In production: use Slack API
        if let Some(webhook) = &self.config.slack_webhook {
            tracing::info!("Sending Slack alert to {}: {}", webhook, alert.message);
        }
    }

    fn send_pagerduty_alert(&self, alert: &RealtimeAlert) {
        // In production: use PagerDuty API
        if let Some(_key) = &self.config.pagerduty_key {
            tracing::info!("Sending PagerDuty alert: {}", alert.message);
        }
    }

    /// Get recent metrics.
    pub fn get_metrics_history(&self, limit: usize) -> Vec<RateLimitMetrics> {
        let history = self.metrics_history.lock().unwrap();
        history.iter().rev().take(limit).cloned().collect()
    }

    /// Get recent alerts.
    pub fn get_alert_history(&self, limit: usize) -> Vec<RealtimeAlert> {
        let history = self.alert_history.lock().unwrap();
        history.iter().rev().take(limit).cloned().collect()
    }

    /// Get alerts by severity.
    pub fn get_alerts_by_severity(&self, severity: AlertSeverityLevel) -> Vec<RealtimeAlert> {
        let history = self.alert_history.lock().unwrap();
        history
            .iter()
            .filter(|a| a.severity == severity)
            .cloned()
            .collect()
    }

    /// Analyze metrics trend for predictive alerting.
    pub fn analyze_trend(&self) -> Option<TrendAnalysis> {
        let history = self.metrics_history.lock().unwrap();
        
        if history.len() < 2 {
            return None;
        }

        let metrics: Vec<_> = history.iter().collect();
        let recent = metrics[metrics.len() - 1];
        let previous = metrics[metrics.len() - 2];

        let blocked_rate_change = recent.blocked_requests as f64 - previous.blocked_requests as f64;
        let violation_rate_change = recent.violation_rate - previous.violation_rate;

        let trend = if blocked_rate_change > 0.0 && violation_rate_change > 0.1 {
            Trend::Increasing
        } else if blocked_rate_change < 0.0 && violation_rate_change < -0.1 {
            Trend::Decreasing
        } else {
            Trend::Stable
        };

        Some(TrendAnalysis {
            trend,
            blocked_rate_change,
            violation_rate_change,
            timestamp: unix_now(),
        })
    }
}

impl Default for MonitoringSystem {
    fn default() -> Self {
        Self::new(AlertConfig::default())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct TrendAnalysis {
    pub trend: Trend,
    pub blocked_rate_change: f64,
    pub violation_rate_change: f64,
    pub timestamp: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub enum Trend {
    Increasing,
    Decreasing,
    Stable,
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
    fn test_attack_intensity_classification() {
        assert_eq!(AttackIntensity::from_rps(50), AttackIntensity::None);
        assert_eq!(AttackIntensity::from_rps(500), AttackIntensity::Low);
        assert_eq!(AttackIntensity::from_rps(3000), AttackIntensity::Medium);
        assert_eq!(AttackIntensity::from_rps(10000), AttackIntensity::High);
        assert_eq!(AttackIntensity::from_rps(100000), AttackIntensity::Critical);
    }

    #[test]
    fn test_monitoring_system_creation() {
        let config = AlertConfig::default();
        let system = MonitoringSystem::new(config);

        let metrics = RateLimitMetrics {
            timestamp: unix_now(),
            total_requests: 10000,
            blocked_requests: 100,
            unique_ips: 500,
            unique_endpoints: 50,
            violation_rate: 0.01,
            anomalies_detected: 5,
            active_alerts: 2,
        };

        system.record_metrics(metrics);

        let history = system.get_metrics_history(10);
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn test_alert_generation() {
        let config = AlertConfig::default();
        let system = MonitoringSystem::new(config);

        let alert = RealtimeAlert {
            id: "alert-1".to_string(),
            timestamp: unix_now(),
            severity: AlertSeverityLevel::Critical,
            alert_type: AlertType::DdosAttack,
            message: "DDoS attack detected".to_string(),
            context: AlertContext {
                source_ips: vec!["192.168.1.1".to_string()],
                target_endpoints: vec!["/api/endpoint".to_string()],
                request_count: 10000,
                time_window_seconds: 60,
                additional_data: Default::default(),
            },
            actions_taken: vec!["rate_limit_applied".to_string()],
        };

        let result = system.generate_alert(alert);
        assert!(result);
    }

    #[test]
    fn test_alert_throttling() {
        let config = AlertConfig {
            throttle_seconds: 10,
            ..Default::default()
        };
        let system = MonitoringSystem::new(config);

        let alert1 = RealtimeAlert {
            id: "alert-1".to_string(),
            timestamp: unix_now(),
            severity: AlertSeverityLevel::Warning,
            alert_type: AlertType::RateLimitViolation,
            message: "Rate limit violation".to_string(),
            context: AlertContext {
                source_ips: vec!["192.168.1.1".to_string()],
                target_endpoints: vec!["/api/endpoint".to_string()],
                request_count: 1000,
                time_window_seconds: 60,
                additional_data: Default::default(),
            },
            actions_taken: vec![],
        };

        let result1 = system.generate_alert(alert1.clone());
        assert!(result1);

        // Same alert type immediately after should be throttled
        let result2 = system.generate_alert(alert1);
        assert!(!result2);
    }

    #[test]
    fn test_severity_filtering() {
        let config = AlertConfig {
            min_severity: AlertSeverityLevel::Critical,
            ..Default::default()
        };
        let system = MonitoringSystem::new(config);

        let low_alert = RealtimeAlert {
            id: "low".to_string(),
            timestamp: unix_now(),
            severity: AlertSeverityLevel::Info,
            alert_type: AlertType::RateLimitViolation,
            message: "Minor issue".to_string(),
            context: AlertContext {
                source_ips: vec![],
                target_endpoints: vec![],
                request_count: 100,
                time_window_seconds: 60,
                additional_data: Default::default(),
            },
            actions_taken: vec![],
        };

        let result = system.generate_alert(low_alert);
        assert!(!result); // Should be filtered out
    }
}
