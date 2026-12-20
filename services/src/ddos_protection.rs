/// DDoS protection implementation.

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::config::{
    BehavioralLimitConfig, DdosMitigationConfig, GracefulDegradationConfig,
    IpRateLimitConfig,
};
use crate::rate_limit::RateLimiter;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DdosProtectionConfig {
    pub enable_ip_rate_limiting: bool,
    pub enable_behavioral_analysis: bool,
    pub enable_ddos_detection: bool,
    pub enable_graceful_degradation: bool,
    pub log_violations: bool,
    pub ddos_alert_threshold: usize,
}

impl Default for DdosProtectionConfig {
    fn default() -> Self {
        Self {
            enable_ip_rate_limiting: true,
            enable_behavioral_analysis: true,
            enable_ddos_detection: true,
            enable_graceful_degradation: true,
            log_violations: true,
            ddos_alert_threshold: 100,
        }
    }
}

pub struct DdosProtectionState {
    pub rate_limiter: Arc<RateLimiter>,
    pub config: DdosProtectionConfig,
}

pub fn init_ddos_protection(
    ip_config: IpRateLimitConfig,
    behavioral_config: BehavioralLimitConfig,
    ddos_config: DdosMitigationConfig,
    degradation_config: GracefulDegradationConfig,
    protection_config: DdosProtectionConfig,
) -> Arc<DdosProtectionState> {
    let rate_limiter = Arc::new(RateLimiter::new(
        ip_config,
        behavioral_config,
        ddos_config,
        degradation_config,
    ));

    Arc::new(DdosProtectionState {
        rate_limiter,
        config: protection_config,
    })
}

#[derive(Debug, Clone)]
pub struct ProtectionContext {
    pub ip: std::net::IpAddr,
    pub endpoint: String,
}

impl ProtectionContext {
    pub fn from_request_header(ip: std::net::IpAddr, endpoint: String) -> Self {
        Self { ip, endpoint }
    }
}
