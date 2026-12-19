/// Configuration management for the API server.

use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub port: u16,
    pub log_level: String,
    pub rate_limit: RateLimitConfig,
    pub protection_config: ddos_protection::DdosProtectionConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub ip_config: IpRateLimitConfig,
    pub behavioral_config: BehavioralLimitConfig,
    pub ddos_config: DdosMitigationConfig,
    pub degradation_config: GracefulDegradationConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpRateLimitConfig {
    pub default_requests_per_minute: u32,
    pub authenticated_requests_per_minute: u32,
    pub premium_requests_per_minute: u32,
    pub window_duration: Duration,
    pub cleanup_interval: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehavioralLimitConfig {
    pub pattern_history_size: usize,
    pub anomaly_threshold: f64,
    pub burst_threshold: u32,
    pub burst_window: Duration,
    pub alert_threshold: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DdosMitigationConfig {
    pub enable_geo_blocking: bool,
    pub enable_ip_reputation: bool,
    pub blacklisted_ranges: Vec<String>,
    pub whitelisted_ips: Vec<String>,
    pub allow_vpn: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GracefulDegradationConfig {
    pub enable_priority_queue: bool,
    pub degradation_threshold: u8,
    pub critical_endpoints: Vec<String>,
    pub non_essential_features: Vec<String>,
}

use crate::ddos_protection;

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: std::env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(8080),
            log_level: std::env::var("LOG_LEVEL").unwrap_or_else(|_| "info".to_string()),
            rate_limit: RateLimitConfig::default(),
            protection_config: ddos_protection::DdosProtectionConfig::default(),
        }
    }
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            ip_config: IpRateLimitConfig::default(),
            behavioral_config: BehavioralLimitConfig::default(),
            ddos_config: DdosMitigationConfig::default(),
            degradation_config: GracefulDegradationConfig::default(),
        }
    }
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

impl Default for BehavioralLimitConfig {
    fn default() -> Self {
        Self {
            pattern_history_size: 100,
            anomaly_threshold: 2.5,
            burst_threshold: 50,
            burst_window: Duration::from_secs(1),
            alert_threshold: 0.8,
        }
    }
}

impl Default for DdosMitigationConfig {
    fn default() -> Self {
        Self {
            enable_geo_blocking: true,
            enable_ip_reputation: true,
            blacklisted_ranges: Vec::new(),
            whitelisted_ips: vec!["127.0.0.1".to_string()],
            allow_vpn: false,
        }
    }
}

impl Default for GracefulDegradationConfig {
    fn default() -> Self {
        Self {
            enable_priority_queue: true,
            degradation_threshold: 80,
            critical_endpoints: vec![
                "/health".to_string(),
                "/api/health".to_string(),
                "/api/auth/login".to_string(),
            ],
            non_essential_features: vec![
                "analytics".to_string(),
                "recommendations".to_string(),
            ],
        }
    }
}
