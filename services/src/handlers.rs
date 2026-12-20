/// HTTP request handlers.

use axum::{extract::State, Json};
use std::sync::Arc;

use crate::models::{HealthResponse, StatusResponse, MetricsResponse, AlertResponse};
use crate::AppState;

/// Health check endpoint.
pub async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse::ok())
}

/// Status endpoint showing DDoS protection status.
pub async fn status(
    State(state): State<Arc<AppState>>,
) -> Json<StatusResponse> {
    let load = state.ddos_state.rate_limiter.get_system_load();
    
    Json(StatusResponse {
        protected: true,
        rate_limiting_active: state.ddos_state.config.enable_ip_rate_limiting,
        behavioral_analysis_active: state.ddos_state.config.enable_behavioral_analysis,
        ddos_detection_active: state.ddos_state.config.enable_ddos_detection,
        current_load_percentage: load,
        alerts_pending: 0,
    })
}

/// Metrics endpoint.
pub async fn metrics(
    State(_state): State<Arc<AppState>>,
) -> Json<MetricsResponse> {
    Json(MetricsResponse {
        total_requests: 0,
        blocked_requests: 0,
        unique_ips: 0,
        violation_rate: 0.0,
        anomalies_detected: 0,
    })
}

/// Alerts endpoint.
pub async fn alerts(
    State(_state): State<Arc<AppState>>,
) -> Json<Vec<AlertResponse>> {
    Json(vec![])
}
