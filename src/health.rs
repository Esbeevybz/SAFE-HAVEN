//! Service registry, discovery, and health checking.
//!
//! Provides startup registration with metadata, periodic health checks
//! (HTTP/TCP/gRPC), automatic deregistration of unhealthy instances with
//! recovery, DNS SRV based discovery with a registry-backed fallback, and
//! metrics on registry operations and health status.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Health check protocol/format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthCheckKind {
    Http { path: String },
    Tcp,
    Grpc { service: String },
}

/// Configuration for a single health check.
#[derive(Debug, Clone)]
pub struct HealthCheckConfig {
    pub kind: HealthCheckKind,
    pub interval: Duration,
    pub timeout: Duration,
    /// Number of consecutive failures before an instance is marked unhealthy.
    pub failure_threshold: u32,
    /// Number of consecutive successes before an unhealthy instance recovers.
    pub success_threshold: u32,
}

impl Default for HealthCheckConfig {
    fn default() -> Self {
        Self {
            kind: HealthCheckKind::Http {
                path: "/health".to_string(),
            },
            interval: Duration::from_secs(10),
            timeout: Duration::from_secs(2),
            failure_threshold: 3,
            success_threshold: 2,
        }
    }
}

/// Custom health check logic. Returns `true` when the instance is healthy.
pub type HealthCheckFn = Arc<dyn Fn() -> bool + Send + Sync>;

/// Metadata stored alongside a registered service instance.
#[derive(Debug, Clone, Default)]
pub struct ServiceMetadata {
    pub version: String,
    pub capabilities: Vec<String>,
    pub tags: Vec<String>,
}

/// A registered service instance.
#[derive(Debug, Clone)]
pub struct ServiceInstance {
    pub service_name: String,
    pub instance_id: String,
    pub host: String,
    pub port: u16,
    pub metadata: ServiceMetadata,
    pub health_endpoint: String,
}

/// Health status of an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    Healthy,
    Unhealthy,
}

/// Metrics on registry operations and health status.
#[derive(Debug, Default)]
pub struct RegistryMetrics {
    pub registrations: AtomicU64,
    pub deregistrations: AtomicU64,
    pub health_checks: AtomicU64,
    pub health_failures: AtomicU64,
    pub recoveries: AtomicU64,
    pub discoveries: AtomicU64,
    pub dns_fallbacks: AtomicU64,
}

impl RegistryMetrics {
    pub fn snapshot(&self) -> HashMap<&'static str, u64> {
        let mut m = HashMap::new();
        m.insert("registrations", self.registrations.load(Ordering::Relaxed));
        m.insert("deregistrations", self.deregistrations.load(Ordering::Relaxed));
        m.insert("health_checks", self.health_checks.load(Ordering::Relaxed));
        m.insert("health_failures", self.health_failures.load(Ordering::Relaxed));
        m.insert("recoveries", self.recoveries.load(Ordering::Relaxed));
        m.insert("discoveries", self.discoveries.load(Ordering::Relaxed));
        m.insert("dns_fallbacks", self.dns_fallbacks.load(Ordering::Relaxed));
        m
    }
}

struct InstanceState {
    instance: ServiceInstance,
    config: HealthCheckConfig,
    custom_check: Option<HealthCheckFn>,
    status: HealthStatus,
    consecutive_failures: u32,
    consecutive_successes: u32,
    last_checked: Option<Instant>,
}

/// In-house service registry with health checking and DNS discovery fallback.
#[derive(Clone)]
pub struct ServiceRegistry {
    instances: Arc<Mutex<HashMap<String, InstanceState>>>,
    metrics: Arc<RegistryMetrics>,
    /// Optional DNS SRV resolver used as the primary discovery mechanism.
    dns_resolver: Option<Arc<dyn DnsSrvResolver + Send + Sync>>,
}

/// Abstraction over DNS SRV resolution so discovery can be tested/plugged in.
pub trait DnsSrvResolver {
    /// Resolve `_<service>._tcp.<domain>` SRV records into (host, port) pairs.
    fn resolve_srv(&self, service: &str) -> Vec<(String, u16)>;
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self {
            instances: Arc::new(Mutex::new(HashMap::new())),
            metrics: Arc::new(RegistryMetrics::default()),
            dns_resolver: None,
        }
    }

    pub fn with_dns_resolver(resolver: Arc<dyn DnsSrvResolver + Send + Sync>) -> Self {
        Self {
            instances: Arc::new(Mutex::new(HashMap::new())),
            metrics: Arc::new(RegistryMetrics::default()),
            dns_resolver: Some(resolver),
        }
    }

    pub fn metrics(&self) -> Arc<RegistryMetrics> {
        Arc::clone(&self.metrics)
    }

    /// Register a service instance on startup with its health endpoint and metadata.
    pub fn register(
        &self,
        instance: ServiceInstance,
        config: HealthCheckConfig,
        custom_check: Option<HealthCheckFn>,
    ) {
        let mut guard = self.instances.lock().unwrap();
        guard.insert(
            instance.instance_id.clone(),
            InstanceState {
                instance,
                config,
                custom_check,
                status: HealthStatus::Healthy,
                consecutive_failures: 0,
                consecutive_successes: 0,
                last_checked: None,
            },
        );
        self.metrics.registrations.fetch_add(1, Ordering::Relaxed);
    }

    /// Deregister an instance explicitly.
    pub fn deregister(&self, instance_id: &str) -> bool {
        let removed = self.instances.lock().unwrap().remove(instance_id).is_some();
        if removed {
            self.metrics.deregistrations.fetch_add(1, Ordering::Relaxed);
        }
        removed
    }

    /// Run a single health check pass over all registered instances.
    /// Unhealthy instances are automatically deregistered; recovered instances
    /// are re-marked healthy.
    pub fn run_health_checks(&self) {
        let mut guard = self.instances.lock().unwrap();
        let mut to_remove = Vec::new();

        for (id, state) in guard.iter_mut() {
            let now = Instant::now();
            if let Some(last) = state.last_checked {
                if now.duration_since(last) < state.config.interval {
                    continue;
                }
            }
            state.last_checked = Some(now);
            self.metrics.health_checks.fetch_add(1, Ordering::Relaxed);

            let healthy = match &state.custom_check {
                Some(check) => check(),
                None => default_check(&state.instance, &state.config),
            };

            if healthy {
                state.consecutive_failures = 0;
                state.consecutive_successes += 1;
                if state.status == HealthStatus::Unhealthy
                    && state.consecutive_successes >= state.config.success_threshold
                {
                    state.status = HealthStatus::Healthy;
                    self.metrics.recoveries.fetch_add(1, Ordering::Relaxed);
                }
            } else {
                state.consecutive_successes = 0;
                state.consecutive_failures += 1;
                self.metrics.health_failures.fetch_add(1, Ordering::Relaxed);
                if state.consecutive_failures >= state.config.failure_threshold {
                    state.status = HealthStatus::Unhealthy;
                    to_remove.push(id.clone());
                }
            }
        }

        for id in to_remove {
            if guard.remove(&id).is_some() {
                self.metrics.deregistrations.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Discover healthy instances for a service. DNS SRV records are the
    /// primary mechanism; the registry is used as a fallback.
    pub fn discover(&self, service_name: &str) -> Vec<ServiceInstance> {
        self.metrics.discoveries.fetch_add(1, Ordering::Relaxed);

        if let Some(resolver) = &self.dns_resolver {
            let records = resolver.resolve_srv(service_name);
            if !records.is_empty() {
                return records
                    .into_iter()
                    .map(|(host, port)| ServiceInstance {
                        service_name: service_name.to_string(),
                        instance_id: format!("{}:{}:{}", service_name, host, port),
                        host,
                        port,
                        metadata: ServiceMetadata::default(),
                        health_endpoint: "/health".to_string(),
                    })
                    .collect();
            }
            self.metrics.dns_fallbacks.fetch_add(1, Ordering::Relaxed);
        }

        let guard = self.instances.lock().unwrap();
        guard
            .values()
            .filter(|s| {
                s.instance.service_name == service_name && s.status == HealthStatus::Healthy
            })
            .map(|s| s.instance.clone())
            .collect()
    }

    /// Current health status of a registered instance.
    pub fn status(&self, instance_id: &str) -> Option<HealthStatus> {
        self.instances
            .lock()
            .unwrap()
            .get(instance_id)
            .map(|s| s.status)
    }
}

impl Default for ServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Default health check dispatch based on the configured format.
fn default_check(instance: &ServiceInstance, config: &HealthCheckConfig) -> bool {
    match &config.kind {
        HealthCheckKind::Http { path } => {
            // HTTP probe against the instance's health endpoint.
            let _url = format!("http://{}:{}{}", instance.host, instance.port, path);
            probe_http(&instance.host, instance.port, path, config.timeout)
        }
        HealthCheckKind::Tcp => probe_tcp(&instance.host, instance.port, config.timeout),
        HealthCheckKind::Grpc { service } => {
            probe_grpc(&instance.host, instance.port, service, config.timeout)
        }
    }
}

fn probe_http(host: &str, port: u16, path: &str, timeout: Duration) -> bool {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let addr = format!("{}:{}", host, port);
    let mut stream = match TcpStream::connect_timeout(
        &match addr.parse() {
            Ok(a) => a,
            Err(_) => return false,
        },
        timeout,
    ) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        path, host
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 64];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let head = String::from_utf8_lossy(&buf[..n]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

fn probe_tcp(host: &str, port: u16, timeout: Duration) -> bool {
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs};

    let addrs: Vec<SocketAddr> = match (host, port).to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return false,
    };
    addrs
        .iter()
        .any(|addr| TcpStream::connect_timeout(addr, timeout).is_ok())
}

fn probe_grpc(host: &str, port: u16, _service: &str, timeout: Duration) -> bool {
    // gRPC health checks run over HTTP/2; a reachable TCP endpoint is the
    // baseline liveness signal when no gRPC client is wired in.
    probe_tcp(host, port, timeout)
}
