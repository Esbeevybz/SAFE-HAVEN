use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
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
use safe_haven_backend::{
    config::Config,
    ddos_protection::init_ddos_protection,
    handlers,
    middleware::ddos_protection as ddos_protection_middleware,
    rate_limit::RateLimiter,
    synthetic_monitoring::SyntheticMonitoringSystem,
    AppState,
};
mod config;
mod handlers;
mod middleware;
mod models;
mod rate_limit;
mod ddos_protection;
pub mod key_management;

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

    // Initialize synthetic monitoring system
    let monitoring_config = SyntheticMonitoringSystem::default();
    let monitoring_system = Arc::new(monitoring_config);

    // Build router
    let app = Router::new()
        .route("/health", get(handlers::health_check))
        .route("/api/status", get(handlers::status))
        .route("/api/metrics", get(handlers::metrics))
        .route("/api/alerts", get(handlers::alerts))
        .nest(
            "/monitoring",
            safe_haven_backend::synthetic_monitoring_api::monitoring_router(),
        )
        .layer(CorsLayer::permissive())
        .layer(axum::middleware::from_fn_with_state(
            ddos_state.clone(),
            app_middleware::ddos_protection,
            ddos_protection_middleware,
        ))
        .with_state(Arc::new(AppState {
            rate_limiter,
            ddos_state,
            monitoring_system,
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
