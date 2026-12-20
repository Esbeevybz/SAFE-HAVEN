use axum::{routing::get, Router};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use axum::{middleware, routing::get, Router};
use safe_haven_backend::{
    config::Config,
    ddos_protection::init_ddos_protection,
    handlers,
    middleware::ddos_protection,
    rate_limit::RateLimiter,
    synthetic_monitoring::SyntheticMonitoringSystem,
    AppState,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing_subscriber::filter::LevelFilter::INFO.into()),
        )
        .init();

    let config = Config::from_env();
    tracing::info!("Starting SAFE-HAVEN API server with DDoS protection");

    let rate_limiter = Arc::new(RateLimiter::new(
        config.rate_limit.ip_config.clone(),
        config.rate_limit.behavioral_config.clone(),
        config.rate_limit.ddos_config.clone(),
        config.rate_limit.degradation_config.clone(),
    ));

    // Initialize DDoS protection
    let ddos_state = init_ddos_protection(
        config.rate_limit.ip_config.clone(),
        config.rate_limit.behavioral_config.clone(),
        config.rate_limit.ddos_config.clone(),
        config.rate_limit.degradation_config.clone(),
        config.protection_config,
    );
    let monitoring_system = Arc::new(SyntheticMonitoringSystem::default());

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
        .layer(middleware::from_fn_with_state(
            ddos_state.clone(),
            ddos_protection,
            ddos_protection_middleware,
        ))
        .with_state(Arc::new(AppState {
            rate_limiter,
            ddos_state,
            monitoring_system,
        }));

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind address");

    tracing::info!("Server listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");
    axum::serve(listener, app).await.expect("Server error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Shutdown signal received; draining requests");
}
