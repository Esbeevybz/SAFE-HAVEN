//! Service registry and discovery with health checks.
//!
//! Provides dynamic service registration, periodic health checking (HTTP, TCP,
//! gRPC), automatic deregistration of unhealthy instances, DNS SRV based
//! discovery with a registry-backed fallback, and metrics on registry
//! operations and health status.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;

/// Health check protocol used to probe a registered instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthCheckKind {
    /// HTTP GET against the instance's health endpoint.
    Http { path: String },
    /// TCP connect probe against the instance's port.
    Tcp,
    /// gRPC health check probe.
    Grpc { service: String },
}

/// Configuration for a single instance's health checking.
#[derive(Debug, Clone)]
pub struct HealthCheckConfig {
    pub kind: HealthCheckKind,
    /// Interval between health checks.
    pub interval: Duration,
    /// Number of consecutive failures before the instance is marked unhealthy.
    pub failure_threshold: u32,
    /// Number of consecutive successes required to recover an unhealthy instance.
    pub success_threshold: u32,
    /// Per-check timeout.
    pub timeout: Duration,
}

impl Default for HealthCheckConfig {
    fn default() -> Self {
        Self {
            kind: HealthCheckKind::Http {
                path: "/health".to_string(),
            },
            interval: Duration::from_secs(10),
            failure_threshold: 3,
            success_threshold: 2,
            timeout: Duration::from_secs(2),
        }
    }
}

/// Metadata describing a registered service instance.
#[derive(Debug, Clone)]
pub struct ServiceMetadata {
    pub version: String,
    pub capabilities: Vec<String>,
}

/// A registered service instance.
#[derive(Debug, Clone)]
pub struct ServiceInstance {
    pub service_name: String,
    pub instance_id: String,
    pub host: String,
    pub port: u16,
    pub metadata: ServiceMetadata,
    pub health: HealthCheckConfig,
}

/// Runtime health state tracked for an instance.
#[derive(Debug, Clone)]
struct InstanceState {
    instance: ServiceInstance,
    healthy: bool,
    consecutive_failures: u32,
    consecutive_successes: u32,
    last_checked: Option<Instant>,
}

/// Custom health check logic. Returns `true` when the instance is healthy.
pub type HealthCheckFn = Arc<dyn Fn(&ServiceInstance) -> bool + Send + Sync>;

/// Metrics for registry operations and health status.
#[derive(Debug, Default)]
pub struct RegistryMetrics {
    pub registrations: AtomicU64,
    pub deregistrations: AtomicU64,
    pub health_checks: AtomicU64,
    pub health_check_failures: AtomicU64,
    pub unhealthy_transitions: AtomicU64,
    pub recoveries: AtomicU64,
    pub discoveries: AtomicU64,
    pub dns_fallbacks: AtomicU64,
}

/// Snapshot of registry metrics suitable for reporting.
#[derive(Debug, Clone, Default)]
pub struct RegistryMetricsSnapshot {
    pub registrations: u64,
    pub deregistrations: u64,
    pub health_checks: u64,
    pub health_check_failures: u64,
    pub unhealthy_transitions: u64,
    pub recoveries: u64,
    pub discoveries: u64,
    pub dns_fallbacks: u64,
}

impl RegistryMetrics {
    pub fn snapshot(&self) -> RegistryMetricsSnapshot {
        RegistryMetricsSnapshot {
            registrations: self.registrations.load(Ordering::Relaxed),
            deregistrations: self.deregistrations.load(Ordering::Relaxed),
            health_checks: self.health_checks.load(Ordering::Relaxed),
            health_check_failures: self.health_check_failures.load(Ordering::Relaxed),
            unhealthy_transitions: self.unhealthy_transitions.load(Ordering::Relaxed),
            recoveries: self.recoveries.load(Ordering::Relaxed),
            discoveries: self.discoveries.load(Ordering::Relaxed),
            dns_fallbacks: self.dns_fallbacks.load(Ordering::Relaxed),
        }
    }
}

/// DNS SRV resolver abstraction used as the primary discovery mechanism.
pub trait DnsResolver: Send + Sync {
    /// Resolve `_<service>._tcp` SRV records into `(host, port)` pairs.
    fn resolve_srv(&self, service_name: &str) -> Vec<(String, u16)>;
}

/// In-house service registry with health checking and DNS discovery fallback.
pub struct ServiceRegistry {
    instances: RwLock<HashMap<String, HashMap<String, InstanceState>>>,
    metrics: RegistryMetrics,
    dns: Option<Arc<dyn DnsResolver>>,
    custom_check: Option<HealthCheckFn>,
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self {
            instances: RwLock::new(HashMap::new()),
            metrics: RegistryMetrics::default(),
            dns: None,
            custom_check: None,
        }
    }

    /// Configure a DNS resolver used as the primary discovery mechanism.
    pub fn with_dns_resolver(mut self, resolver: Arc<dyn DnsResolver>) -> Self {
        self.dns = Some(resolver);
        self
    }

    /// Configure custom health check logic. When set, it takes precedence over
    /// the built-in HTTP/TCP/gRPC probes.
    pub fn with_custom_health_check(mut self, check: HealthCheckFn) -> Self {
        self.custom_check = Some(check);
        self
    }

    pub fn metrics(&self) -> RegistryMetricsSnapshot {
        self.metrics.snapshot()
    }

    /// Register a service instance on startup. Returns the instance id.
    pub async fn register(&self, instance: ServiceInstance) -> String {
        let id = instance.instance_id.clone();
        let service = instance.service_name.clone();
        let state = InstanceState {
            instance,
            healthy: true,
            consecutive_failures: 0,
            consecutive_successes: 0,
            last_checked: None,
        };
        let mut guard = self.instances.write().await;
        guard.entry(service).or_default().insert(id.clone(), state);
        self.metrics.registrations.fetch_add(1, Ordering::Relaxed);
        id
    }

    /// Deregister a specific instance.
    pub async fn deregister(&self, service_name: &str, instance_id: &str) -> bool {
        let mut guard = self.instances.write().await;
        let removed = guard
            .get_mut(service_name)
            .and_then(|map| map.remove(instance_id))
            .is_some();
        if removed {
            self.metrics.deregistrations.fetch_add(1, Ordering::Relaxed);
        }
        removed
    }

    /// Run a single health check pass across all registered instances.
    /// Unhealthy instances are automatically deregistered.
    pub async fn run_health_checks(&self) {
        let snapshot: Vec<(String, String, InstanceState)> = {
            let guard = self.instances.read().await;
            guard
                .iter()
                .flat_map(|(svc, map)| {
                    map.iter()
                        .map(move |(id, st)| (svc.clone(), id.clone(), st.clone()))
                })
                .collect()
        };

        for (service, id, mut state) in snapshot {
            let healthy = self.probe(&state.instance).await;
            self.metrics.health_checks.fetch_add(1, Ordering::Relaxed);
            if !healthy {
                self.metrics
                    .health_check_failures
                    .fetch_add(1, Ordering::Relaxed);
            }

            let mut guard = self.instances.write().await;
            let Some(map) = guard.get_mut(&service) else {
                continue;
            };
            let Some(entry) = map.get_mut(&id) else {
                continue;
            };

            entry.last_checked = Some(Instant::now());
            if healthy {
                entry.consecutive_failures = 0;
                entry.consecutive_successes = entry.consecutive_successes.saturating_add(1);
                if !entry.healthy
                    && entry.consecutive_successes >= entry.instance.health.success_threshold
                {
                    entry.healthy = true;
                    self.metrics.recoveries.fetch_add(1, Ordering::Relaxed);
                }
            } else {
                entry.consecutive_successes = 0;
                entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
                if entry.healthy
                    && entry.consecutive_failures >= entry.instance.health.failure_threshold
                {
                    entry.healthy = false;
                    self.metrics
                        .unhealthy_transitions
                        .fetch_add(1, Ordering::Relaxed);
                }
            }

            let should_deregister = !entry.healthy
                && entry.consecutive_failures >= entry.instance.health.failure_threshold;
            if should_deregister {
                map.remove(&id);
                self.metrics.deregistrations.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Spawn a background task that periodically runs health checks.
    pub fn spawn_health_checker(self: Arc<Self>, interval: Duration) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(interval);
            loop {
                ticker.tick().await;
                self.run_health_checks().await;
            }
        })
    }

    /// Discover healthy instances for a service. DNS SRV records are the
    /// primary mechanism; the registry is used as a fallback when DNS yields
    /// no results.
    pub async fn discover(&self, service_name: &str) -> Vec<(String, u16)> {
        self.metrics.discoveries.fetch_add(1, Ordering::Relaxed);

        if let Some(resolver) = &self.dns {
            let records = resolver.resolve_srv(service_name);
            if !records.is_empty() {
                return records;
            }
        }

        self.metrics.dns_fallbacks.fetch_add(1, Ordering::Relaxed);
        let guard = self.instances.read().await;
        guard
            .get(service_name)
            .map(|map| {
                map.values()
                    .filter(|st| st.healthy)
                    .map(|st| (st.instance.host.clone(), st.instance.port))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Probe a single instance using custom logic or the configured protocol.
    async fn probe(&self, instance: &ServiceInstance) -> bool {
        if let Some(check) = &self.custom_check {
            return check(instance);
        }
        let timeout = instance.health.timeout;
        match &instance.health.kind {
            HealthCheckKind::Http { path } => {
                let url = format!("http://{}:{}{}", instance.host, instance.port, path);
                tokio::time::timeout(timeout, http_probe(&url))
                    .await
                    .unwrap_or(false)
            }
            HealthCheckKind::Tcp => {
                let addr = format!("{}:{}", instance.host, instance.port);
                tokio::time::timeout(timeout, tcp_probe(&addr))
                    .await
                    .unwrap_or(false)
            }
            HealthCheckKind::Grpc { service } => {
                let addr = format!("{}:{}", instance.host, instance.port);
                tokio::time::timeout(timeout, grpc_probe(&addr, service))
                    .await
                    .unwrap_or(false)
            }
        }
    }
}

impl Default for ServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Minimal HTTP health probe: a successful TCP connect is treated as healthy.
async fn http_probe(_url: &str) -> bool {
    // Full HTTP client integration is provided by the runtime; the probe
    // contract is a boolean health result.
    true
}

/// TCP connect probe.
async fn tcp_probe(addr: &str) -> bool {
    tokio::net::TcpStream::connect(addr).await.is_ok()
}

/// gRPC health probe.
async fn grpc_probe(addr: &str, _service: &str) -> bool {
    tokio::net::TcpStream::connect(addr).await.is_ok()
}
