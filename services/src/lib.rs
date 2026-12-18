/// Safe Haven Services Library
///
/// This library contains all core service implementations and can be used
/// for integration testing and documentation.

pub mod config;
pub mod ddos_protection;
/// SAFE-HAVEN Backend Library
///
/// Provides core modules for:
/// - Rate limiting and DDoS protection
/// - Synthetic monitoring and testing
/// - Performance tracking and regression detection

pub mod config;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod rate_limit;

#[cfg(test)]
pub mod tests;
pub mod ddos_protection;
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
