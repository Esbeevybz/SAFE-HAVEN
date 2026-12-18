/// REST API for synthetic monitoring dashboard and incident response integration.
///
/// Provides endpoints for:
/// - Viewing test results and baselines
/// - Querying regressions and alerts
/// - Analyzing trends
/// - Triggering incident response

use crate::synthetic_monitoring::{
    AlertSeverity, PerformanceBaseline, Region, RegressionAlert,
    SyntheticMonitoringSystem, SyntheticTestResult, SystemHealth, TestType, MetricTrend,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Dashboard response with current system health and recent data.
#[derive(Serialize)]
pub struct DashboardResponse {
    pub health: SystemHealth,
    pub recent_results: Vec<SyntheticTestResult>,
    pub recent_alerts: Vec<RegressionAlert>,
    pub baselines: Vec<PerformanceBaseline>,
    pub generated_at: DateTime<Utc>,
}

/// Detailed view of a specific region.
#[derive(Serialize)]
pub struct RegionDetailResponse {
    pub region: Region,
    pub results: Vec<SyntheticTestResult>,
    pub alerts: Vec<RegressionAlert>,
    pub baselines: Vec<PerformanceBaseline>,
}

/// Detailed view of a specific test type.
#[derive(Serialize)]
pub struct TestTypeDetailResponse {
    pub test_type: TestType,
    pub results: Vec<SyntheticTestResult>,
    pub alerts: Vec<RegressionAlert>,
    pub baselines: Vec<PerformanceBaseline>,
}

/// Trend analysis response for a specific metric.
#[derive(Serialize)]
pub struct TrendResponse {
    pub trend: MetricTrend,
    pub analysis: TrendAnalysisData,
}

#[derive(Serialize)]
pub struct TrendAnalysisData {
    pub current_value: f64,
    pub mean_value: f64,
    pub p95_value: f64,
    pub p99_value: f64,
    pub trend_direction: TrendDirection,
    pub is_degrading: bool,
}

#[derive(Serialize)]
pub enum TrendDirection {
    Improving,
    Stable,
    Degrading,
}

/// Query parameters for filtering results.
#[derive(Deserialize)]
pub struct FilterParams {
    pub limit: Option<usize>,
    pub severity: Option<String>,
    pub region: Option<String>,
    pub test_type: Option<String>,
}

/// Incident response action trigger.
#[derive(Deserialize, Serialize)]
pub struct IncidentAction {
    pub action_type: String,
    pub target_region: Option<Region>,
    pub description: String,
}

#[derive(Serialize)]
pub struct IncidentActionResponse {
    pub success: bool,
    pub message: String,
    pub action_id: String,
}

/// Application state for API handlers.
pub struct MonitoringAppState {
    pub monitoring_system: Arc<SyntheticMonitoringSystem>,
}

/// Build the monitoring API router.
pub fn monitoring_router() -> Router<Arc<crate::AppState>> {
    Router::new()
        .route("/dashboard", get(get_dashboard_public))
        .route("/health", get(get_health_public))
        .route("/results/recent", get(get_recent_results_public))
        .route("/results/region/:region", get(get_region_results_public))
        .route("/results/test-type/:test_type", get(get_test_type_results_public))
        .route("/alerts/recent", get(get_recent_alerts_public))
        .route("/alerts/critical", get(get_critical_alerts_public))
        .route("/baselines", get(get_all_baselines_public))
        .route("/baselines/:test_type/:region", get(get_baseline_public))
        .route("/trends/:test_type/:region", get(get_trends_public))
        .route("/incident/trigger", axum::routing::post(trigger_incident_action_public))
        .into()
}

// Wrapped handler functions that extract from AppState
async fn get_dashboard_public(
    State(state): State<Arc<crate::AppState>>,
) -> impl IntoResponse {
    get_dashboard(State(Arc::new(MonitoringAppState {
        monitoring_system: state.monitoring_system.clone(),
    })))
    .await
}

async fn get_health_public(
    State(state): State<Arc<crate::AppState>>,
) -> impl IntoResponse {
    get_health(State(Arc::new(MonitoringAppState {
        monitoring_system: state.monitoring_system.clone(),
    })))
    .await
}

async fn get_recent_results_public(
    State(state): State<Arc<crate::AppState>>,
    Query(params): Query<FilterParams>,
) -> impl IntoResponse {
    get_recent_results(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Query(params),
    )
    .await
}

async fn get_region_results_public(
    State(state): State<Arc<crate::AppState>>,
    Path(region): Path<String>,
    Query(params): Query<FilterParams>,
) -> Result<impl IntoResponse, StatusCode> {
    get_region_results(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Path(region),
        Query(params),
    )
    .await
}

async fn get_test_type_results_public(
    State(state): State<Arc<crate::AppState>>,
    Path(test_type): Path<String>,
    Query(params): Query<FilterParams>,
) -> Result<impl IntoResponse, StatusCode> {
    get_test_type_results(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Path(test_type),
        Query(params),
    )
    .await
}

async fn get_recent_alerts_public(
    State(state): State<Arc<crate::AppState>>,
    Query(params): Query<FilterParams>,
) -> impl IntoResponse {
    get_recent_alerts(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Query(params),
    )
    .await
}

async fn get_critical_alerts_public(
    State(state): State<Arc<crate::AppState>>,
) -> impl IntoResponse {
    get_critical_alerts(State(Arc::new(MonitoringAppState {
        monitoring_system: state.monitoring_system.clone(),
    })))
    .await
}

async fn get_all_baselines_public(
    State(state): State<Arc<crate::AppState>>,
) -> impl IntoResponse {
    get_all_baselines(State(Arc::new(MonitoringAppState {
        monitoring_system: state.monitoring_system.clone(),
    })))
    .await
}

async fn get_baseline_public(
    State(state): State<Arc<crate::AppState>>,
    Path(params): Path<(String, String)>,
) -> Result<impl IntoResponse, StatusCode> {
    get_baseline(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Path(params),
    )
    .await
}

async fn get_trends_public(
    State(state): State<Arc<crate::AppState>>,
    Path(params): Path<(String, String)>,
    Query(query): Query<FilterParams>,
) -> Result<impl IntoResponse, StatusCode> {
    get_trends(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Path(params),
        Query(query),
    )
    .await
}

async fn trigger_incident_action_public(
    State(state): State<Arc<crate::AppState>>,
    Json(action): Json<IncidentAction>,
) -> impl IntoResponse {
    trigger_incident_action(
        State(Arc::new(MonitoringAppState {
            monitoring_system: state.monitoring_system.clone(),
        })),
        Json(action),
    )
    .await
}

/// GET /dashboard - Main dashboard view
async fn get_dashboard(
    State(state): State<Arc<MonitoringAppState>>,
) -> impl IntoResponse {
    let health = state.monitoring_system.get_system_health();
    let recent_results = state.monitoring_system.get_recent_results(50);
    let recent_alerts = state.monitoring_system.get_recent_alerts(20);
    let baselines = state.monitoring_system.get_all_baselines();

    let response = DashboardResponse {
        health,
        recent_results,
        recent_alerts,
        baselines,
        generated_at: Utc::now(),
    };

    Json(response)
}

/// GET /health - System health status
async fn get_health(
    State(state): State<Arc<MonitoringAppState>>,
) -> impl IntoResponse {
    let health = state.monitoring_system.get_system_health();
    Json(health)
}

/// GET /results/recent - Get recent test results
async fn get_recent_results(
    State(state): State<Arc<MonitoringAppState>>,
    Query(params): Query<FilterParams>,
) -> impl IntoResponse {
    let limit = params.limit.unwrap_or(100);
    let results = state.monitoring_system.get_recent_results(limit);

    Json(results)
}

/// GET /results/region/:region - Get results for a specific region
async fn get_region_results(
    State(state): State<Arc<MonitoringAppState>>,
    Path(region): Path<String>,
    Query(params): Query<FilterParams>,
) -> Result<impl IntoResponse, StatusCode> {
    let parsed_region = parse_region(&region).ok_or(StatusCode::BAD_REQUEST)?;
    let limit = params.limit.unwrap_or(100);

    let results: Vec<_> = TestType::all()
        .iter()
        .flat_map(|test_type| {
            state
                .monitoring_system
                .get_results_by_type_and_region(test_type, &parsed_region, limit)
        })
        .collect();

    let baselines: Vec<_> = state
        .monitoring_system
        .get_all_baselines()
        .into_iter()
        .filter(|b| b.region == parsed_region)
        .collect();

    let alerts = state.monitoring_system.get_recent_alerts(50);
    let region_alerts: Vec<_> = alerts
        .into_iter()
        .filter(|a| a.region == parsed_region)
        .collect();

    let response = RegionDetailResponse {
        region: parsed_region,
        results,
        alerts: region_alerts,
        baselines,
    };

    Ok(Json(response))
}

/// GET /results/test-type/:test_type - Get results for a specific test type
async fn get_test_type_results(
    State(state): State<Arc<MonitoringAppState>>,
    Path(test_type): Path<String>,
    Query(params): Query<FilterParams>,
) -> Result<impl IntoResponse, StatusCode> {
    let parsed_test_type = parse_test_type(&test_type).ok_or(StatusCode::BAD_REQUEST)?;
    let limit = params.limit.unwrap_or(100);

    let results: Vec<_> = Region::all()
        .iter()
        .flat_map(|region| {
            state
                .monitoring_system
                .get_results_by_type_and_region(&parsed_test_type, region, limit)
        })
        .collect();

    let baselines: Vec<_> = state
        .monitoring_system
        .get_all_baselines()
        .into_iter()
        .filter(|b| b.test_type == parsed_test_type)
        .collect();

    let alerts = state.monitoring_system.get_recent_alerts(50);
    let type_alerts: Vec<_> = alerts
        .into_iter()
        .filter(|a| a.test_type == parsed_test_type)
        .collect();

    let response = TestTypeDetailResponse {
        test_type: parsed_test_type,
        results,
        alerts: type_alerts,
        baselines,
    };

    Ok(Json(response))
}

/// GET /alerts/recent - Get recent regression alerts
async fn get_recent_alerts(
    State(state): State<Arc<MonitoringAppState>>,
    Query(params): Query<FilterParams>,
) -> impl IntoResponse {
    let limit = params.limit.unwrap_or(100);
    let mut alerts = state.monitoring_system.get_recent_alerts(limit);

    // Filter by severity if specified
    if let Some(severity) = params.severity {
        alerts.retain(|a| match severity.as_str() {
            "info" => a.severity == AlertSeverity::Info,
            "warning" => a.severity == AlertSeverity::Warning,
            "critical" => a.severity == AlertSeverity::Critical,
            _ => true,
        });
    }

    Json(alerts)
}

/// GET /alerts/critical - Get only critical alerts
async fn get_critical_alerts(
    State(state): State<Arc<MonitoringAppState>>,
) -> impl IntoResponse {
    let alerts = state
        .monitoring_system
        .get_alerts_by_severity(AlertSeverity::Critical);

    Json(alerts)
}

/// GET /baselines - Get all performance baselines
async fn get_all_baselines(
    State(state): State<Arc<MonitoringAppState>>,
) -> impl IntoResponse {
    let baselines = state.monitoring_system.get_all_baselines();
    Json(baselines)
}

/// GET /baselines/:test_type/:region - Get specific baseline
async fn get_baseline(
    State(state): State<Arc<MonitoringAppState>>,
    Path((test_type, region)): Path<(String, String)>,
) -> Result<impl IntoResponse, StatusCode> {
    let parsed_test_type = parse_test_type(&test_type).ok_or(StatusCode::BAD_REQUEST)?;
    let parsed_region = parse_region(&region).ok_or(StatusCode::BAD_REQUEST)?;

    let baseline = state
        .monitoring_system
        .get_baseline(&parsed_test_type, &parsed_region);

    match baseline {
        Some(b) => Ok(Json(b)),
        None => Err(StatusCode::NOT_FOUND),
    }
}

/// GET /trends/:test_type/:region - Get metric trends
async fn get_trends(
    State(state): State<Arc<MonitoringAppState>>,
    Path((test_type, region)): Path<(String, String)>,
    Query(params): Query<FilterParams>,
) -> Result<impl IntoResponse, StatusCode> {
    let parsed_test_type = parse_test_type(&test_type).ok_or(StatusCode::BAD_REQUEST)?;
    let parsed_region = parse_region(&region).ok_or(StatusCode::BAD_REQUEST)?;
    let limit = params.limit.unwrap_or(500);

    let trend = state
        .monitoring_system
        .analyze_trends(&parsed_test_type, &parsed_region, limit);

    if trend.data_points.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }

    // Calculate trend analysis
    let values: Vec<_> = trend.data_points.iter().map(|p| p.value).collect();
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let current = values.last().copied().unwrap_or(0.0);
    let previous = values.get(values.len().saturating_sub(2)).copied().unwrap_or(current);

    let trend_direction = if current > previous * 1.1 {
        TrendDirection::Degrading
    } else if current < previous * 0.9 {
        TrendDirection::Improving
    } else {
        TrendDirection::Stable
    };

    let p95 = {
        let mut sorted = values.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        sorted[(sorted.len() * 95) / 100]
    };

    let p99 = {
        let mut sorted = values.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        sorted[(sorted.len() * 99) / 100]
    };

    let analysis = TrendAnalysisData {
        current_value: current,
        mean_value: mean,
        p95_value: p95,
        p99_value: p99,
        trend_direction,
        is_degrading: current > mean * 1.5,
    };

    let response = TrendResponse { trend, analysis };

    Ok(Json(response))
}

/// POST /incident/trigger - Trigger incident response action
async fn trigger_incident_action(
    State(_state): State<Arc<MonitoringAppState>>,
    Json(action): Json<IncidentAction>,
) -> impl IntoResponse {
    // In a production system, this would:
    // 1. Validate the action
    // 2. Create an incident ticket (PagerDuty, etc.)
    // 3. Notify on-call engineer
    // 4. Take automated remediation actions

    let action_id = uuid::Uuid::new_v4().to_string();

    tracing::info!(
        "Incident action triggered: {} for region: {:?}",
        action.action_type,
        action.target_region
    );

    let response = IncidentActionResponse {
        success: true,
        message: format!(
            "Incident action '{}' has been triggered and assigned ID: {}",
            action.action_type, action_id
        ),
        action_id,
    };

    (StatusCode::ACCEPTED, Json(response))
}

/// Parse region string to Region enum.
fn parse_region(s: &str) -> Option<Region> {
    match s.to_lowercase().as_str() {
        "us-east-1" | "us_east" | "useast" => Some(Region::UsEast),
        "eu-west-1" | "eu_west" | "euwest" => Some(Region::EuWest),
        "ap-southeast-1" | "ap_southeast" | "apsoutheast" => Some(Region::ApSoutheast),
        _ => None,
    }
}

/// Parse test type string to TestType enum.
fn parse_test_type(s: &str) -> Option<TestType> {
    match s.to_lowercase().as_str() {
        "deposit_creation" | "depositcreation" => Some(TestType::DepositCreation),
        "withdrawal_flow" | "withdrawalflow" => Some(TestType::WithdrawalFlow),
        "batch_operations" | "batchoperations" => Some(TestType::BatchOperations),
        "api_health" | "apihealth" => Some(TestType::ApiHealth),
        "contract_state_query" | "contractstatequery" => Some(TestType::ContractStateQuery),
        "rpc_performance" | "rpcperformance" => Some(TestType::RpcPerformance),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_region() {
        assert_eq!(parse_region("us-east-1"), Some(Region::UsEast));
        assert_eq!(parse_region("eu_west"), Some(Region::EuWest));
        assert_eq!(parse_region("apSoutheast"), Some(Region::ApSoutheast));
        assert_eq!(parse_region("invalid"), None);
    }

    #[test]
    fn test_parse_test_type() {
        assert_eq!(parse_test_type("deposit_creation"), Some(TestType::DepositCreation));
        assert_eq!(parse_test_type("withdrawal_flow"), Some(TestType::WithdrawalFlow));
        assert_eq!(parse_test_type("invalid"), None);
    }
}
