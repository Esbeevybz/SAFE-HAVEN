/// SAFE-HAVEN API Server with Comprehensive Rate Limiting and DDoS Protection
///
/// This service implements:
/// - IP-based rate limiting with configurable thresholds
/// - Behavioral rate limiting and anomaly detection
/// - Distributed rate limiting across service instances
/// - DDoS mitigation strategies
/// - Graceful degradation under load
/// - Real-time DDoS alerts

use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber;

use safe_haven_backend::config;
use safe_haven_backend::handlers;
use safe_haven_backend::middleware as app_middleware;
use safe_haven_backend::models;
use safe_haven_backend::rate_limit;
use safe_haven_backend::ddos_protection::{self, DdosProtectionState};

use config::Config;
use ddos_protection::{DdosProtectionState, init_ddos_protection};
use rate_limit::RateLimiter;

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing_subscriber::filter::LevelFilter::INFO.into()),
        )
        .init();

    let config = config::Config::from_env();
    tracing::info!("Starting SAFE-HAVEN API server with DDoS protection");

    // Initialize rate limiter
    let rate_limiter = Arc::new(RateLimiter::new(
        config.rate_limit.ip_config.clone(),
        config.rate_limit.behavioral_config.clone(),
        config.rate_limit.ddos_config.clone(),
        config.rate_limit.degradation_config.clone(),
    ));

    // Initialize DDoS protection
    let ddos_state = ddos_protection::init_ddos_protection(
        config.rate_limit.ip_config.clone(),
        config.rate_limit.behavioral_config.clone(),
        config.rate_limit.ddos_config.clone(),
        config.rate_limit.degradation_config.clone(),
        config.protection_config,
    );

    // Build router
    let app = Router::new()
        .route("/health", get(handlers::health_check))
        .route("/api/status", get(handlers::status))
        .route("/api/metrics", get(handlers::metrics))
        .route("/api/alerts", get(handlers::alerts))
        .layer(CorsLayer::permissive())
        .layer(middleware::from_fn_with_state(
            ddos_state.clone(),
            app_middleware::ddos_protection,
        ))
        .with_state(Arc::new(AppState {
            rate_limiter,
            ddos_state,
        }));

    // Run server
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind address");

    tracing::info!("Server listening on {}", addr);

    axum::serve(listener, app)
        .await
        .expect("Server error");
}

pub struct AppState {
    pub rate_limiter: Arc<RateLimiter>,
    pub ddos_state: Arc<DdosProtectionState>,
}
