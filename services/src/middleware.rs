/// Middleware for DDoS protection.

use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::Response,
};
use std::net::IpAddr;
use std::sync::Arc;

use crate::config::IpRateLimitConfig;
use crate::ddos_protection::DdosProtectionState;
use crate::models::UserTier;
use serde_json;

/// Extract client IP from request.
fn extract_client_ip<B>(req: &Request<B>) -> Option<IpAddr> {
    // Check X-Forwarded-For header first
    if let Some(forwarded) = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|h| h.to_str().ok())
    {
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

    // Fall back to socket address
    req.extensions()
        .get::<std::net::SocketAddr>()
        .map(|addr| addr.ip())
}

/// Get user tier from request headers.
fn get_user_tier(req: &Request<Body>) -> UserTier {
    req.headers()
        .get("x-user-tier")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| match s {
            "premium" => Some(UserTier::Premium),
            "authenticated" => Some(UserTier::Authenticated),
            _ => None,
        })
        .unwrap_or(UserTier::Free)
}

/// DDoS protection middleware.
pub async fn ddos_protection(
    State(state): State<Arc<DdosProtectionState>>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, (StatusCode, String)> {
    let ip = extract_client_ip(&req)
        .ok_or((StatusCode::BAD_REQUEST, "Could not extract client IP".to_string()))?;
    let endpoint = req.uri().path().to_string();
    let user_tier = get_user_tier(&req);

    if !state.config.enable_ip_rate_limiting {
        return Ok(next.run(req).await);
    }

    let limit = state.rate_limiter.ip_config.default_requests_per_minute;

    match state.rate_limiter.check_limit(ip, limit) {
        Ok(_remaining) => {
            if state.config.log_violations {
                tracing::debug!("Rate limit check passed for IP: {}", ip);
            }
            Ok(next.run(req).await)
        }
        Err(msg) => {
            if state.config.log_violations {
                tracing::warn!("Rate limit violation for IP {}: {}", ip, msg);
            }
            Err((
                StatusCode::TOO_MANY_REQUESTS,
                serde_json::json!({
                    "error": "rate_limit_exceeded",
                    "message": msg
                }).to_string(),
            ))
        }
    }
}

impl IpRateLimitConfig {
    pub fn default_requests_per_minute(&self) -> u32 {
        self.default_requests_per_minute
    }

    pub fn authenticated_requests_per_minute(&self) -> u32 {
        self.authenticated_requests_per_minute
    }

    pub fn premium_requests_per_minute(&self) -> u32 {
        self.premium_requests_per_minute
    }
}
