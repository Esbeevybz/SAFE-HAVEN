/// SAFE-HAVEN Backend Library
///
/// Provides core modules for:
/// - Rate limiting and DDoS protection
/// - Synthetic monitoring and testing
/// - Performance tracking and regression detection

pub mod budget_tracking;
pub mod config;
pub mod ddos_protection;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod rate_limit;
pub mod sharding;

#[cfg(test)]
pub mod tests;
pub mod synthetic_monitoring;
pub mod synthetic_tests;
pub mod synthetic_monitoring_api;

use ddos_protection::DdosProtectionState;
use rate_limit::RateLimiter;
use synthetic_monitoring::SyntheticMonitoringSystem;
use std::sync::Arc;

/// Main application state shared across all handlers
pub struct AppState {
    pub rate_limiter: Arc<RateLimiter>,
    pub ddos_state: Arc<DdosProtectionState>,
    pub monitoring_system: Arc<SyntheticMonitoringSystem>,
}
