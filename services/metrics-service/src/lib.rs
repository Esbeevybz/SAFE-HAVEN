use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderValue, Method, StatusCode},
    response::sse::{Event, KeepAlive},
    response::Sse,
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    convert::Infallible,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use uuid::Uuid;

const EVENT_CAPACITY: usize = 100_000;
const ACTIVITY_DAYS: i64 = 7;

#[derive(Clone)]
pub struct MetricsState {
    events: Arc<Mutex<EventStore>>,
    updates: broadcast::Sender<DashboardSnapshot>,
}

impl MetricsState {
    pub fn new() -> Self {
        let (updates, _) = broadcast::channel(64);
        Self {
            events: Arc::new(Mutex::new(EventStore::default())),
            updates,
        }
    }

    fn snapshot(&self) -> Result<DashboardSnapshot, StoreError> {
        let store = self.events.lock().map_err(|_| StoreError::Poisoned)?;
        Ok(store.snapshot(Utc::now()))
    }

    fn record(&self, input: EventInput) -> Result<DashboardSnapshot, StoreError> {
        let snapshot = {
            let mut store = self.events.lock().map_err(|_| StoreError::Poisoned)?;
            store.record(input, Utc::now())?;
            store.snapshot(Utc::now())
        };
        let _ = self.updates.send(snapshot.clone());
        Ok(snapshot)
    }
}

impl Default for MetricsState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum BusinessEventType {
    WalletConnected,
    DepositCreated,
    WithdrawalCompleted,
}

impl BusinessEventType {
    fn all() -> [Self; 3] {
        [
            Self::WalletConnected,
            Self::DepositCreated,
            Self::WithdrawalCompleted,
        ]
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Cohort {
    NewUser,
    ReturningUser,
    Unknown,
}

impl Cohort {
    fn all() -> [Self; 3] {
        [Self::NewUser, Self::ReturningUser, Self::Unknown]
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventInput {
    pub id: Uuid,
    pub event_type: BusinessEventType,
    pub cohort: Cohort,
}

#[derive(Debug, Clone)]
struct BusinessEvent {
    id: Uuid,
    event_type: BusinessEventType,
    cohort: Cohort,
    recorded_at: DateTime<Utc>,
}

#[derive(Default)]
struct EventStore {
    events: VecDeque<BusinessEvent>,
    ids: HashSet<Uuid>,
}

impl EventStore {
    fn record(&mut self, input: EventInput, recorded_at: DateTime<Utc>) -> Result<(), StoreError> {
        if self.ids.contains(&input.id) {
            return Err(StoreError::Duplicate);
        }

        if self.events.len() == EVENT_CAPACITY {
            if let Some(expired) = self.events.pop_front() {
                self.ids.remove(&expired.id);
            }
        }

        self.ids.insert(input.id);
        self.events.push_back(BusinessEvent {
            id: input.id,
            event_type: input.event_type,
            cohort: input.cohort,
            recorded_at,
        });
        Ok(())
    }

    fn snapshot(&self, now: DateTime<Utc>) -> DashboardSnapshot {
        let start = now.date_naive() - Duration::days(ACTIVITY_DAYS - 1);
        let mut event_counts: HashMap<BusinessEventType, u64> = HashMap::new();
        let mut cohort_counts: HashMap<Cohort, u64> = HashMap::new();
        let mut daily_activity: HashMap<NaiveDate, u64> = HashMap::new();
        let mut cohort_daily: HashMap<(Cohort, NaiveDate), u64> = HashMap::new();
        let mut recent_counts: HashMap<BusinessEventType, u64> = HashMap::new();

        for event in &self.events {
            *event_counts.entry(event.event_type).or_default() += 1;
            *cohort_counts.entry(event.cohort).or_default() += 1;

            let date = event.recorded_at.date_naive();
            if date >= start && date <= now.date_naive() {
                *daily_activity.entry(date).or_default() += 1;
                *cohort_daily.entry((event.cohort, date)).or_default() += 1;
                *recent_counts.entry(event.event_type).or_default() += 1;
            }
        }

        let wallet_connections = event_counts
            .get(&BusinessEventType::WalletConnected)
            .copied()
            .unwrap_or_default();
        let deposits = event_counts
            .get(&BusinessEventType::DepositCreated)
            .copied()
            .unwrap_or_default();
        let conversion_rate_percent = (wallet_connections > 0)
            .then(|| (deposits as f64 / wallet_connections as f64 * 100.0).min(100.0));

        let daily_activity = (0..ACTIVITY_DAYS)
            .map(|offset| {
                let date = start + Duration::days(offset);
                DailyActivity {
                    date,
                    events: daily_activity.get(&date).copied().unwrap_or_default(),
                }
            })
            .collect();

        let predictions = Cohort::all()
            .into_iter()
            .map(|cohort| {
                let observations: Vec<f64> = (0..ACTIVITY_DAYS)
                    .map(|offset| {
                        let date = start + Duration::days(offset);
                        cohort_daily
                            .get(&(cohort, date))
                            .copied()
                            .unwrap_or_default() as f64
                    })
                    .collect();
                let projected_events_next_7_days =
                    project_next_week(&observations).round().max(0.0) as u64;
                BehaviorPrediction {
                    cohort,
                    observed_events_last_7_days: observations.iter().sum::<f64>() as u64,
                    projected_events_next_7_days,
                }
            })
            .collect();

        DashboardSnapshot {
            generated_at: now,
            metrics: BusinessMetrics {
                events_retained: self.events.len() as u64,
                wallet_connections,
                deposits,
                withdrawals: event_counts
                    .get(&BusinessEventType::WithdrawalCompleted)
                    .copied()
                    .unwrap_or_default(),
                conversion_rate_percent,
            },
            event_counts: BusinessEventType::all()
                .into_iter()
                .map(|event_type| EventCount {
                    event_type,
                    count: event_counts.get(&event_type).copied().unwrap_or_default(),
                    last_7_days: recent_counts.get(&event_type).copied().unwrap_or_default(),
                })
                .collect(),
            cohort_counts: Cohort::all()
                .into_iter()
                .map(|cohort| CohortCount {
                    cohort,
                    count: cohort_counts.get(&cohort).copied().unwrap_or_default(),
                })
                .collect(),
            daily_activity,
            predictions,
        }
    }
}

fn project_next_week(observations: &[f64]) -> f64 {
    if observations.is_empty() {
        return 0.0;
    }

    let count = observations.len() as f64;
    let mean_x = (count - 1.0) / 2.0;
    let mean_y = observations.iter().sum::<f64>() / count;
    let numerator: f64 = observations
        .iter()
        .enumerate()
        .map(|(index, value)| (index as f64 - mean_x) * (value - mean_y))
        .sum();
    let denominator: f64 = (0..observations.len())
        .map(|index| (index as f64 - mean_x).powi(2))
        .sum();

    let slope = if denominator == 0.0 {
        0.0
    } else {
        numerator / denominator
    };

    (0..7)
        .map(|offset| (mean_y + slope * (count + offset as f64 - mean_x)).max(0.0))
        .sum()
}

#[derive(Debug, Clone, Serialize)]
pub struct DashboardSnapshot {
    pub generated_at: DateTime<Utc>,
    pub metrics: BusinessMetrics,
    pub event_counts: Vec<EventCount>,
    pub cohort_counts: Vec<CohortCount>,
    pub daily_activity: Vec<DailyActivity>,
    pub predictions: Vec<BehaviorPrediction>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusinessMetrics {
    pub events_retained: u64,
    pub wallet_connections: u64,
    pub deposits: u64,
    pub withdrawals: u64,
    pub conversion_rate_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EventCount {
    pub event_type: BusinessEventType,
    pub count: u64,
    pub last_7_days: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CohortCount {
    pub cohort: Cohort,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailyActivity {
    pub date: NaiveDate,
    pub events: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BehaviorPrediction {
    pub cohort: Cohort,
    pub observed_events_last_7_days: u64,
    pub projected_events_next_7_days: u64,
}

#[derive(Debug)]
enum StoreError {
    Duplicate,
    Poisoned,
}

pub fn app(cors_origin: HeaderValue) -> Router {
    let state = MetricsState::new();
    Router::new()
        .route("/healthz", get(health))
        .route("/v1/events", post(ingest_event))
        .route("/v1/dashboard", get(get_dashboard))
        .route("/v1/predictions", get(get_predictions))
        .route("/v1/stream", get(stream_dashboard))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(
            CorsLayer::new()
                .allow_origin(cors_origin)
                .allow_methods([Method::GET, Method::POST])
                .allow_headers([header::CONTENT_TYPE]),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok", "service": "metrics-service" }))
}

async fn get_dashboard(
    State(state): State<MetricsState>,
) -> Result<Json<DashboardSnapshot>, (StatusCode, Json<serde_json::Value>)> {
    state.snapshot().map(Json).map_err(|_| internal_error())
}

async fn get_predictions(
    State(state): State<MetricsState>,
) -> Result<Json<Vec<BehaviorPrediction>>, (StatusCode, Json<serde_json::Value>)> {
    state
        .snapshot()
        .map(|snapshot| Json(snapshot.predictions))
        .map_err(|_| internal_error())
}

async fn ingest_event(
    State(state): State<MetricsState>,
    Json(input): Json<EventInput>,
) -> Result<(StatusCode, Json<DashboardSnapshot>), (StatusCode, Json<serde_json::Value>)> {
    match state.record(input) {
        Ok(snapshot) => Ok((StatusCode::ACCEPTED, Json(snapshot))),
        Err(StoreError::Duplicate) => Err((
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": {
                    "code": "duplicate_event",
                    "message": "An event with this id has already been accepted."
                }
            })),
        )),
        Err(StoreError::Poisoned) => Err(internal_error()),
    }
}

async fn stream_dashboard(
    State(state): State<MetricsState>,
) -> Result<
    Sse<impl futures_core::Stream<Item = Result<Event, Infallible>>>,
    (StatusCode, Json<serde_json::Value>),
> {
    let receiver = state.updates.subscribe();
    let initial = state.snapshot().map_err(|_| internal_error())?;
    let updates = BroadcastStream::new(receiver).filter_map(|result| match result {
        Ok(snapshot) => Some(Ok(Event::default().data(
            serde_json::to_string(&snapshot).expect("dashboard snapshot serializes"),
        ))),
        Err(_) => Some(Ok(
            Event::default().comment("update skipped; latest snapshot will follow")
        )),
    });
    let initial = tokio_stream::once(Ok(Event::default()
        .data(serde_json::to_string(&initial).expect("dashboard snapshot serializes"))));

    Ok(Sse::new(initial.chain(updates)).keep_alive(KeepAlive::default()))
}

fn internal_error() -> (StatusCode, Json<serde_json::Value>) {
    tracing::error!("Metrics service state lock is unavailable");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "error": {
                "code": "internal_error",
                "message": "The metrics service could not process the request."
            }
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{HeaderValue, Request},
    };
    use tower::ServiceExt;

    fn input(id: Uuid, event_type: BusinessEventType, cohort: Cohort) -> EventInput {
        EventInput {
            id,
            event_type,
            cohort,
        }
    }

    #[test]
    fn records_events_and_calculates_conversion_rate() {
        let now = Utc::now();
        let mut store = EventStore::default();
        store
            .record(
                input(
                    Uuid::from_u128(1),
                    BusinessEventType::WalletConnected,
                    Cohort::NewUser,
                ),
                now,
            )
            .unwrap();
        store
            .record(
                input(
                    Uuid::from_u128(2),
                    BusinessEventType::DepositCreated,
                    Cohort::NewUser,
                ),
                now,
            )
            .unwrap();

        let snapshot = store.snapshot(now);
        assert_eq!(snapshot.metrics.events_retained, 2);
        assert_eq!(snapshot.metrics.conversion_rate_percent, Some(100.0));
        assert_eq!(snapshot.daily_activity.last().unwrap().events, 2);
        assert_eq!(
            snapshot
                .predictions
                .iter()
                .find(|prediction| prediction.cohort == Cohort::NewUser)
                .unwrap()
                .observed_events_last_7_days,
            2
        );
    }

    #[test]
    fn duplicate_event_ids_are_rejected() {
        let mut store = EventStore::default();
        let id = Uuid::from_u128(1);
        let now = Utc::now();
        store
            .record(
                input(id, BusinessEventType::WalletConnected, Cohort::Unknown),
                now,
            )
            .unwrap();

        assert!(matches!(
            store.record(
                input(id, BusinessEventType::DepositCreated, Cohort::Unknown),
                now
            ),
            Err(StoreError::Duplicate)
        ));
        assert_eq!(store.events.len(), 1);
    }

    #[test]
    fn predictions_never_project_negative_activity() {
        assert_eq!(project_next_week(&[7.0, 4.0, 1.0, 0.0, 0.0, 0.0, 0.0]), 0.0);
        assert!(project_next_week(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]) > 0.0);
        assert_eq!(project_next_week(&[0.0; 7]), 0.0);
    }

    #[test]
    fn events_outside_the_window_do_not_affect_recent_activity() {
        let now = Utc::now();
        let old = now - Duration::days(ACTIVITY_DAYS + 1);
        let mut store = EventStore::default();
        store
            .record(
                input(
                    Uuid::from_u128(3),
                    BusinessEventType::DepositCreated,
                    Cohort::ReturningUser,
                ),
                old,
            )
            .unwrap();

        let snapshot = store.snapshot(now);
        assert_eq!(snapshot.metrics.deposits, 1);
        assert_eq!(snapshot.event_counts[1].last_7_days, 0);
        assert_eq!(
            snapshot
                .daily_activity
                .iter()
                .map(|day| day.events)
                .sum::<u64>(),
            0
        );
    }

    #[test]
    fn event_input_rejects_unapproved_fields() {
        let payload = serde_json::json!({
            "id": Uuid::from_u128(4),
            "event_type": "wallet_connected",
            "cohort": "new_user",
            "user_id": "not-retained"
        });

        assert!(serde_json::from_value::<EventInput>(payload).is_err());
    }

    #[tokio::test]
    async fn ingestion_endpoint_is_idempotent_and_updates_dashboard() {
        let app = app(HeaderValue::from_static("http://localhost:5173"));
        let id = Uuid::from_u128(5);
        let request = || {
            Request::builder()
                .method("POST")
                .uri("/v1/events")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "id": id,
                        "event_type": "wallet_connected",
                        "cohort": "new_user"
                    })
                    .to_string(),
                ))
                .unwrap()
        };

        let accepted = app.clone().oneshot(request()).await.unwrap();
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);

        let duplicate = app.clone().oneshot(request()).await.unwrap();
        assert_eq!(duplicate.status(), StatusCode::CONFLICT);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/dashboard")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 16 * 1024).await.unwrap();
        let snapshot: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(snapshot["metrics"]["wallet_connections"].as_u64(), Some(1));
    }
}
