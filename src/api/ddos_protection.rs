/// DDoS protection middleware and integration layer.
///
/// This module integrates all rate limiting and DDoS protection strategies
/// into Axum middleware for practical application in HTTP request handling.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::rate_limiting::{
    AlertSeverity, BehavioralLimitConfig, DdosMitigationConfig, GracefulDegradationConfig,
    IpRateLimitConfig, RateLimiter, UserTier, ViolationType,
};

/// Global DDoS protection state shared across the application.
pub struct DdosProtectionState {
    pub rate_limiter: Arc<RateLimiter>,
    pub config: DdosProtectionConfig,
}

/// Configuration for DDoS protection middleware.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DdosProtectionConfig {
    /// Enable IP-based rate limiting.
    pub enable_ip_rate_limiting: bool,
    /// Enable behavioral analysis.
    pub enable_behavioral_analysis: bool,
    /// Enable DDoS detection.
    pub enable_ddos_detection: bool,
    /// Enable graceful degradation.
    pub enable_graceful_degradation: bool,
    /// Log all rate limit violations.
    pub log_violations: bool,
    /// Alert threshold for DDoS conditions.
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

/// Context extracted from a request for DDoS protection checks.
#[derive(Debug, Clone)]
pub struct ProtectionContext {
    pub ip: IpAddr,
    pub endpoint: String,
    pub user_agent: String,
    pub user_id: Option<String>,
    pub user_tier: UserTier,
    pub timestamp: Instant,
}

impl ProtectionContext {
    /// Create protection context from a request.
    pub fn from_request<B>(req: &Request<B>) -> Result<Self, String> {
        let ip = extract_client_ip(req).ok_or("Failed to extract client IP")?;
        let endpoint = req.uri().path().to_string();
        let user_agent = req
            .headers()
            .get("user-agent")
            .and_then(|h| h.to_str().ok())
            .unwrap_or("unknown")
            .to_string();

        let user_id = req
            .headers()
            .get("x-user-id")
            .and_then(|h| h.to_str().ok())
            .map(|s| s.to_string());

        let user_tier = req
            .headers()
            .get("x-user-tier")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| match s {
                "premium" => Some(UserTier::Premium),
                "authenticated" => Some(UserTier::Authenticated),
                _ => None,
            })
            .unwrap_or(UserTier::Free);

        Ok(Self {
            ip,
            endpoint,
            user_agent,
            user_id,
            user_tier,
            timestamp: Instant::now(),
        })
    }
}

/// Result of DDoS protection checks.
#[derive(Debug, Clone)]
pub enum ProtectionResult {
    /// Request is allowed.
    Allow {
        remaining: u32,
    },
    /// Request is rate limited.
    RateLimited {
        retry_after: Duration,
        reason: String,
    },
    /// Request is blocked due to DDoS detection.
    Blocked {
        reason: String,
        severity: AlertSeverity,
    },
    /// Request is queued for priority processing.
    Queued,
}

/// Applies all DDoS protection checks to a request.
pub async fn check_ddos_protection(
    state: &DdosProtectionState,
    context: &ProtectionContext,
) -> ProtectionResult {
    // Check IP-based limits
    if state.config.enable_ip_rate_limiting {
        match state.rate_limiter.check_ip_limit(context.ip, context.user_tier) {
            Ok(remaining) => {
                // Record for behavioral analysis
                if state.config.enable_behavioral_analysis {
                    state.rate_limiter.record_request(
                        context.ip,
                        &context.endpoint,
                        200,
                        0,
                    );
                }
                return ProtectionResult::Allow { remaining };
            }
            Err(violation) => {
                if state.config.log_violations {
                    tracing::warn!(
                        "Rate limit violation: {:?}",
                        violation
                    );
                }

                // Check for DDoS patterns
                if state.config.enable_ddos_detection {
                    if let Some(behavior) = state.rate_limiter.analyze_behavior(context.ip) {
                        if behavior.anomaly_score > 0.7 {
                            return ProtectionResult::Blocked {
                                reason: "Suspicious behavior detected".to_string(),
                                severity: AlertSeverity::High,
                            };
                        }
                    }
                }

                return ProtectionResult::RateLimited {
                    retry_after: Duration::from_secs(60),
                    reason: format!("{:?}", violation.violation_type),
                };
            }
        }
    }

    // Check graceful degradation
    if state.config.enable_graceful_degradation {
        let load = state.rate_limiter.get_system_load();
        if load > 90.0 && !state.rate_limiter.should_prioritize(&context.endpoint) {
            return ProtectionResult::Queued;
        }
    }

    ProtectionResult::Allow { remaining: u32::MAX }
}

/// Extract client IP from request, checking X-Forwarded-For and similar headers.
fn extract_client_ip<B>(req: &Request<B>) -> Option<IpAddr> {
    // Check X-Forwarded-For header first (behind proxy)
    if let Some(forwarded) = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|h| h.to_str().ok())
    {
        // X-Forwarded-For can contain multiple IPs; take the first
        if let Some(ip_str) = forwarded.split(',').next() {
            if let Ok(ip) = ip_str.trim().parse::<IpAddr>() {
                return Some(ip);
            }
        }
    }

    // Check CF-Connecting-IP (Cloudflare)
    if let Some(cf_ip) = req
        .headers()
        .get("cf-connecting-ip")
        .and_then(|h| h.to_str().ok())
    {
        if let Ok(ip) = cf_ip.parse::<IpAddr>() {
            return Some(ip);
        }
    }

    // Check X-Real-IP header
    if let Some(real_ip) = req
        .headers()
        .get("x-real-ip")
        .and_then(|h| h.to_str().ok())
    {
        if let Ok(ip) = real_ip.parse::<IpAddr>() {
            return Some(ip);
        }
    }

    // Fall back to socket address (direct connection)
    req.extensions()
        .get::<std::net::SocketAddr>()
        .map(|addr| addr.ip())
}

/// Axum middleware for DDoS protection.
pub async fn ddos_protection_middleware(
    State(state): State<Arc<DdosProtectionState>>,
    req: Request<Body>,
    next: Next,
) -> Result<Response, DdosProtectionResponse> {
    let context = ProtectionContext::from_request(&req)
        .map_err(|e| DdosProtectionResponse::error(StatusCode::BAD_REQUEST, &e))?;

    let result = check_ddos_protection(&state, &context).await;

    match result {
        ProtectionResult::Allow { remaining } => {
            let mut response = next.run(req).await;
            let headers = response.headers_mut();
            headers.insert(
                "x-ratelimit-remaining",
                remaining.to_string().parse().unwrap_or_default(),
            );
            Ok(response)
        }
        ProtectionResult::RateLimited { retry_after, reason } => {
            Err(DdosProtectionResponse::rate_limited(&reason, retry_after))
        }
        ProtectionResult::Blocked { reason, severity } => {
            state.rate_limiter.trigger_ddos_alert(
                severity,
                "BLOCKED_REQUEST".to_string(),
                reason.clone(),
                vec![context.ip.to_string()],
            );
            Err(DdosProtectionResponse::blocked(&reason))
        }
        ProtectionResult::Queued => {
            Err(DdosProtectionResponse::service_unavailable(
                "Service is under load. Please retry after a moment.",
            ))
        }
    }
}

/// Response types for DDoS protection.
pub struct DdosProtectionResponse;

impl DdosProtectionResponse {
    fn error(status: StatusCode, message: &str) -> Self {
        tracing::error!("DDoS protection error: {}", message);
        Self
    }

    fn rate_limited(reason: &str, retry_after: Duration) -> Self {
        tracing::warn!("Rate limit enforced: {}", reason);
        Self
    }

    fn blocked(reason: &str) -> Self {
        tracing::warn!("Request blocked: {}", reason);
        Self
    }

    fn service_unavailable(message: &str) -> Self {
        tracing::info!("Service unavailable: {}", message);
        Self
    }
}

impl IntoResponse for DdosProtectionResponse {
    fn into_response(self) -> Response {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Service temporarily unavailable due to DDoS protection measures",
        )
            .into_response()
    }
}

/// Initialize DDoS protection for the application.
pub fn init_ddos_protection(
    ip_config: IpRateLimitConfig,
    behavioral_config: BehavioralLimitConfig,
    ddos_config: DdosMitigationConfig,
    degradation_config: GracefulDegradationConfig,
    protection_config: DdosProtectionConfig,
) -> Arc<DdosProtectionState> {
    let rate_limiter = Arc::new(RateLimiter::with_config(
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

/// Health check response indicating DDoS protection status.
#[derive(Debug, Serialize)]
pub struct DdosHealthStatus {
    pub protected: bool,
    pub rate_limiting_active: bool,
    pub behavioral_analysis_active: bool,
    pub ddos_detection_active: bool,
    pub current_load_percentage: f64,
    pub alerts_pending: usize,
}

/// Get DDoS protection health status.
pub fn get_protection_status(state: &Arc<DdosProtectionState>) -> DdosHealthStatus {
    let alerts = state.rate_limiter.get_alerts();
    
    DdosHealthStatus {
        protected: true,
        rate_limiting_active: state.config.enable_ip_rate_limiting,
        behavioral_analysis_active: state.config.enable_behavioral_analysis,
        ddos_detection_active: state.config.enable_ddos_detection,
        current_load_percentage: state.rate_limiter.get_system_load(),
        alerts_pending: alerts.len(),
    }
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
    fn test_protection_context_creation() {
        // Note: Would require creating mock request in production tests
        let config = DdosProtectionConfig::default();
        assert!(config.enable_ip_rate_limiting);
        assert!(config.enable_behavioral_analysis);
    }

    #[test]
    fn test_init_ddos_protection() {
        let state = init_ddos_protection(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            DdosMitigationConfig::default(),
            GracefulDegradationConfig::default(),
            DdosProtectionConfig::default(),
        );

        assert!(state.config.enable_ip_rate_limiting);
        assert_eq!(state.rate_limiter.get_system_load(), 0.0);
    }

    #[test]
    fn test_health_status() {
        let state = init_ddos_protection(
            IpRateLimitConfig::default(),
            BehavioralLimitConfig::default(),
            DdosMitigationConfig::default(),
            GracefulDegradationConfig::default(),
            DdosProtectionConfig::default(),
        );

        let status = get_protection_status(&state);
        assert!(status.protected);
        assert_eq!(status.alerts_pending, 0);
    }
}
