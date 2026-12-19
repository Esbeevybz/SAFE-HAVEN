/// Data models for the API server.

use serde::{Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};

#[derive(Debug, Clone, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusResponse {
    pub protected: bool,
    pub rate_limiting_active: bool,
    pub behavioral_analysis_active: bool,
    pub ddos_detection_active: bool,
    pub current_load_percentage: f64,
    pub alerts_pending: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricsResponse {
    pub total_requests: u64,
    pub blocked_requests: u64,
    pub unique_ips: usize,
    pub violation_rate: f64,
    pub anomalies_detected: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlertResponse {
    pub id: String,
    pub timestamp: u64,
    pub severity: String,
    pub alert_type: String,
    pub message: String,
    pub affected_ips: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserTier {
    Free,
    Authenticated,
    Premium,
}

#[derive(Debug, Clone)]
pub struct RateLimitCheckResult {
    pub allowed: bool,
    pub remaining: u32,
    pub limit: u32,
    pub reset_after: u64,
}

/// Error response type for middleware
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
    pub message: String,
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> Response {
        (StatusCode::TOO_MANY_REQUESTS, Json(self)).into_response()
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl HealthResponse {
    pub fn ok() -> Self {
        Self {
            status: "healthy".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            timestamp: unix_now(),
        }
    }
}
