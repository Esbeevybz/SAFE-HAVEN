/// Synthetic monitoring for tracking performance and functionality from an external perspective.
///
/// This module provides:
/// - Multi-region synthetic test execution
/// - Performance baseline establishment and tracking
/// - Regression detection with anomaly detection
/// - Alert generation on threshold breaches
/// - Historical trend analysis

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Geographic regions for synthetic test execution.
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq, Hash)]
pub enum Region {
    UsEast,
    EuWest,
    ApSoutheast,
}

impl Region {
    pub fn as_str(&self) -> &str {
        match self {
            Region::UsEast => "us-east-1",
            Region::EuWest => "eu-west-1",
            Region::ApSoutheast => "ap-southeast-1",
        }
    }

    pub fn all() -> Vec<Self> {
        vec![Region::UsEast, Region::EuWest, Region::ApSoutheast]
    }
}

/// Synthetic test type representing a critical user path.
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq, Hash)]
pub enum TestType {
    /// Test deposit creation workflow
    DepositCreation,
    /// Test withdrawal workflow
    WithdrawalFlow,
    /// Test batch operations
    BatchOperations,
    /// Test API health and responsiveness
    ApiHealth,
    /// Test contract state queries
    ContractStateQuery,
    /// Test RPC performance
    RpcPerformance,
}

impl TestType {
    pub fn all() -> Vec<Self> {
        vec![
            TestType::DepositCreation,
            TestType::WithdrawalFlow,
            TestType::BatchOperations,
            TestType::ApiHealth,
            TestType::ContractStateQuery,
            TestType::RpcPerformance,
        ]
    }
}

/// Result of a single synthetic test execution.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyntheticTestResult {
    pub test_id: String,
    pub test_type: TestType,
    pub region: Region,
    pub timestamp: DateTime<Utc>,
    pub duration_ms: u64,
    pub success: bool,
    pub error_message: Option<String>,
    pub metrics: TestMetrics,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestMetrics {
    /// Response time in milliseconds
    pub response_time_ms: u64,
    /// Database query time
    pub db_time_ms: u64,
    /// Number of API calls made
    pub api_calls: u32,
    /// Number of contract invocations
    pub contract_calls: u32,
    /// Memory usage in MB
    pub memory_mb: f64,
    /// CPU usage percentage
    pub cpu_percent: f64,
    /// Custom metrics
    pub custom: HashMap<String, f64>,
}

impl Default for TestMetrics {
    fn default() -> Self {
        Self {
            response_time_ms: 0,
            db_time_ms: 0,
            api_calls: 0,
            contract_calls: 0,
            memory_mb: 0.0,
            cpu_percent: 0.0,
            custom: HashMap::new(),
        }
    }
}

/// Performance baseline for a test type in a region.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerformanceBaseline {
    pub test_type: TestType,
    pub region: Region,
    pub mean_duration_ms: f64,
    pub p50_duration_ms: f64,
    pub p95_duration_ms: f64,
    pub p99_duration_ms: f64,
    pub success_rate: f64,
    pub last_updated: DateTime<Utc>,
    pub sample_count: usize,
}

/// Regression detected in synthetic tests.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegressionAlert {
    pub alert_id: String,
    pub timestamp: DateTime<Utc>,
    pub test_type: TestType,
    pub region: Region,
    pub severity: AlertSeverity,
    pub metric: String,
    pub baseline_value: f64,
    pub current_value: f64,
    pub deviation_percent: f64,
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq, Ord, PartialOrd)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

/// Historical trend data for a metric over time.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetricTrend {
    pub metric_name: String,
    pub test_type: TestType,
    pub region: Region,
    pub data_points: Vec<TrendDataPoint>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrendDataPoint {
    pub timestamp: DateTime<Utc>,
    pub value: f64,
    pub p95_value: f64,
    pub p99_value: f64,
}

/// Configuration for synthetic monitoring.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyntheticMonitoringConfig {
    /// Interval between test runs in seconds
    pub test_interval_seconds: u64,
    /// Number of samples to retain for baseline calculation
    pub baseline_sample_window: usize,
    /// Threshold for warning alerts (percent deviation from baseline)
    pub warning_threshold_percent: f64,
    /// Threshold for critical alerts (percent deviation from baseline)
    pub critical_threshold_percent: f64,
    /// Enable detailed logging
    pub verbose_logging: bool,
}

impl Default for SyntheticMonitoringConfig {
    fn default() -> Self {
        Self {
            test_interval_seconds: 300,      // 5 minutes
            baseline_sample_window: 100,     // Keep 100 samples
            warning_threshold_percent: 20.0, // 20% deviation
            critical_threshold_percent: 50.0, // 50% deviation
            verbose_logging: false,
        }
    }
}

/// Synthetic monitoring system managing test execution and analysis.
pub struct SyntheticMonitoringSystem {
    config: SyntheticMonitoringConfig,
    test_results: Arc<Mutex<VecDeque<SyntheticTestResult>>>,
    baselines: Arc<Mutex<HashMap<(TestType, Region), PerformanceBaseline>>>,
    alerts: Arc<Mutex<VecDeque<RegressionAlert>>>,
    max_results_history: usize,
}

impl SyntheticMonitoringSystem {
    /// Create a new synthetic monitoring system.
    pub fn new(config: SyntheticMonitoringConfig) -> Self {
        Self {
            config,
            test_results: Arc::new(Mutex::new(VecDeque::new())),
            baselines: Arc::new(Mutex::new(HashMap::new())),
            alerts: Arc::new(Mutex::new(VecDeque::new())),
            max_results_history: 50000,
        }
    }

    /// Record a test result and check for regressions.
    pub fn record_test_result(&self, result: SyntheticTestResult) -> Vec<RegressionAlert> {
        let mut results = self.test_results.lock().unwrap();
        results.push_back(result.clone());

        // Keep history bounded
        while results.len() > self.max_results_history {
            results.pop_front();
        }

        drop(results);

        // Update baselines and check for regressions
        self.update_baseline(&result);
        self.check_regressions(&result)
    }

    /// Update baseline statistics based on recent test results.
    fn update_baseline(&self, result: &SyntheticTestResult) {
        let results = self.test_results.lock().unwrap();
        let key = (result.test_type.clone(), result.region.clone());

        // Collect recent results for this test type and region
        let recent: Vec<_> = results
            .iter()
            .filter(|r| r.test_type == result.test_type && r.region == result.region)
            .collect();

        if recent.is_empty() {
            return;
        }

        // Calculate statistics
        let window_size = self.config.baseline_sample_window.min(recent.len());
        let samples: Vec<_> = recent
            .iter()
            .rev()
            .take(window_size)
            .map(|r| r.duration_ms)
            .collect();

        let mean = samples.iter().sum::<u64>() as f64 / samples.len() as f64;
        let sorted = {
            let mut s = samples.clone();
            s.sort();
            s
        };

        let success_count = recent.iter().filter(|r| r.success).count();
        let success_rate = success_count as f64 / recent.len() as f64;

        let baseline = PerformanceBaseline {
            test_type: result.test_type.clone(),
            region: result.region.clone(),
            mean_duration_ms: mean,
            p50_duration_ms: sorted[sorted.len() / 2] as f64,
            p95_duration_ms: sorted[(sorted.len() * 95) / 100] as f64,
            p99_duration_ms: sorted[(sorted.len() * 99) / 100] as f64,
            success_rate,
            last_updated: Utc::now(),
            sample_count: sorted.len(),
        };

        let mut baselines = self.baselines.lock().unwrap();
        baselines.insert(key, baseline);
    }

    /// Check if a test result indicates a regression.
    fn check_regressions(&self, result: &SyntheticTestResult) -> Vec<RegressionAlert> {
        let mut alerts = Vec::new();

        let baselines = self.baselines.lock().unwrap();
        let key = (result.test_type.clone(), result.region.clone());

        if let Some(baseline) = baselines.get(&key) {
            // Check response time regression
            if result.success {
                let deviation = ((result.duration_ms as f64 - baseline.mean_duration_ms)
                    / baseline.mean_duration_ms)
                    * 100.0;

                let severity = if deviation > self.config.critical_threshold_percent {
                    AlertSeverity::Critical
                } else if deviation > self.config.warning_threshold_percent {
                    AlertSeverity::Warning
                } else {
                    AlertSeverity::Info
                };

                if severity != AlertSeverity::Info {
                    alerts.push(RegressionAlert {
                        alert_id: Uuid::new_v4().to_string(),
                        timestamp: Utc::now(),
                        test_type: result.test_type.clone(),
                        region: result.region.clone(),
                        severity,
                        metric: "response_time_ms".to_string(),
                        baseline_value: baseline.mean_duration_ms,
                        current_value: result.duration_ms as f64,
                        deviation_percent: deviation,
                        description: format!(
                            "Response time deviation: {:.1}% (baseline: {:.0}ms, current: {}ms)",
                            deviation, baseline.mean_duration_ms, result.duration_ms
                        ),
                    });
                }
            }

            // Check success rate regression
            let recent_results: Vec<_> = {
                let results = self.test_results.lock().unwrap();
                results
                    .iter()
                    .filter(|r| {
                        r.test_type == result.test_type && r.region == result.region
                    })
                    .take(10)
                    .cloned()
                    .collect()
            };

            if !recent_results.is_empty() {
                let success_count = recent_results.iter().filter(|r| r.success).count();
                let current_success_rate = success_count as f64 / recent_results.len() as f64;

                if current_success_rate < baseline.success_rate * 0.95 {
                    alerts.push(RegressionAlert {
                        alert_id: Uuid::new_v4().to_string(),
                        timestamp: Utc::now(),
                        test_type: result.test_type.clone(),
                        region: result.region.clone(),
                        severity: AlertSeverity::Critical,
                        metric: "success_rate".to_string(),
                        baseline_value: baseline.success_rate * 100.0,
                        current_value: current_success_rate * 100.0,
                        deviation_percent: ((current_success_rate - baseline.success_rate)
                            / baseline.success_rate)
                            * 100.0,
                        description: format!(
                            "Success rate dropped: {:.1}% (baseline: {:.1}%)",
                            current_success_rate * 100.0,
                            baseline.success_rate * 100.0
                        ),
                    });
                }
            }
        }

        // Store alerts
        let mut stored_alerts = self.alerts.lock().unwrap();
        for alert in &alerts {
            stored_alerts.push_back(alert.clone());
        }
        while stored_alerts.len() > self.max_results_history {
            stored_alerts.pop_front();
        }

        alerts
    }

    /// Get performance baseline for a test type and region.
    pub fn get_baseline(&self, test_type: &TestType, region: &Region) -> Option<PerformanceBaseline> {
        self.baselines
            .lock()
            .unwrap()
            .get(&(test_type.clone(), region.clone()))
            .cloned()
    }

    /// Get all baselines.
    pub fn get_all_baselines(&self) -> Vec<PerformanceBaseline> {
        self.baselines
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect()
    }

    /// Get recent test results.
    pub fn get_recent_results(&self, limit: usize) -> Vec<SyntheticTestResult> {
        let results = self.test_results.lock().unwrap();
        results.iter().rev().take(limit).cloned().collect()
    }

    /// Get test results by type and region.
    pub fn get_results_by_type_and_region(
        &self,
        test_type: &TestType,
        region: &Region,
        limit: usize,
    ) -> Vec<SyntheticTestResult> {
        let results = self.test_results.lock().unwrap();
        results
            .iter()
            .rev()
            .filter(|r| r.test_type == *test_type && r.region == *region)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Get recent regression alerts.
    pub fn get_recent_alerts(&self, limit: usize) -> Vec<RegressionAlert> {
        let alerts = self.alerts.lock().unwrap();
        alerts.iter().rev().take(limit).cloned().collect()
    }

    /// Get alerts by severity.
    pub fn get_alerts_by_severity(&self, severity: AlertSeverity) -> Vec<RegressionAlert> {
        let alerts = self.alerts.lock().unwrap();
        alerts
            .iter()
            .filter(|a| a.severity == severity)
            .cloned()
            .collect()
    }

    /// Analyze metric trends for a specific test type and metric.
    pub fn analyze_trends(&self, test_type: &TestType, region: &Region, limit: usize) -> MetricTrend {
        let results = self.get_results_by_type_and_region(test_type, region, limit);

        let data_points: Vec<_> = results
            .iter()
            .map(|r| {
                let mut sorted: Vec<_> = vec![r.duration_ms];
                // In a real implementation, we'd have more data points per test
                // For now, using the single result
                sorted.sort();

                TrendDataPoint {
                    timestamp: r.timestamp,
                    value: r.duration_ms as f64,
                    p95_value: r.duration_ms as f64,
                    p99_value: r.duration_ms as f64,
                }
            })
            .rev()
            .collect();

        MetricTrend {
            metric_name: "response_time_ms".to_string(),
            test_type: test_type.clone(),
            region: region.clone(),
            data_points,
        }
    }

    /// Get overall system health based on synthetic tests.
    pub fn get_system_health(&self) -> SystemHealth {
        let results = self.test_results.lock().unwrap();
        let recent: Vec<_> = results.iter().rev().take(100).collect();

        if recent.is_empty() {
            return SystemHealth {
                overall_status: HealthStatus::Unknown,
                by_region: HashMap::new(),
                by_test_type: HashMap::new(),
                affected_regions: Vec::new(),
                affected_test_types: Vec::new(),
                timestamp: Utc::now(),
            };
        }

        let mut by_region: HashMap<Region, RegionHealth> = HashMap::new();
        let mut by_test_type: HashMap<TestType, TestTypeHealth> = HashMap::new();

        for result in &recent {
            by_region
                .entry(result.region.clone())
                .or_insert_with(|| RegionHealth {
                    region: result.region.clone(),
                    success_rate: 0.0,
                    avg_response_time_ms: 0.0,
                    status: HealthStatus::Healthy,
                    success_count: 0,
                    total_count: 0,
                    total_response_time: 0,
                })
                .update(result.success, result.duration_ms);

            by_test_type
                .entry(result.test_type.clone())
                .or_insert_with(|| TestTypeHealth {
                    test_type: result.test_type.clone(),
                    success_rate: 0.0,
                    avg_response_time_ms: 0.0,
                    status: HealthStatus::Healthy,
                    success_count: 0,
                    total_count: 0,
                    total_response_time: 0,
                })
                .update(result.success, result.duration_ms);
        }

        // Finalize calculations
        for health in by_region.values_mut() {
            health.finalize();
        }
        for health in by_test_type.values_mut() {
            health.finalize();
        }

        // Determine overall status
        let all_healthy = by_region.values().all(|h| h.status == HealthStatus::Healthy)
            && by_test_type.values().all(|h| h.status == HealthStatus::Healthy);
        let any_critical = by_region.values().any(|h| h.status == HealthStatus::Critical)
            || by_test_type.values().any(|h| h.status == HealthStatus::Critical);

        let overall_status = if any_critical {
            HealthStatus::Critical
        } else if all_healthy {
            HealthStatus::Healthy
        } else {
            HealthStatus::Degraded
        };

        let affected_regions = by_region
            .iter()
            .filter(|(_, h)| h.status != HealthStatus::Healthy)
            .map(|(r, _)| r.clone())
            .collect();

        let affected_test_types = by_test_type
            .iter()
            .filter(|(_, h)| h.status != HealthStatus::Healthy)
            .map(|(t, _)| t.clone())
            .collect();

        SystemHealth {
            overall_status,
            by_region,
            by_test_type,
            affected_regions,
            affected_test_types,
            timestamp: Utc::now(),
        }
    }
}

impl Default for SyntheticMonitoringSystem {
    fn default() -> Self {
        Self::new(SyntheticMonitoringConfig::default())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Critical,
    Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegionHealth {
    pub region: Region,
    pub success_rate: f64,
    pub avg_response_time_ms: f64,
    pub status: HealthStatus,
    #[serde(skip)]
    success_count: u32,
    #[serde(skip)]
    total_count: u32,
    #[serde(skip)]
    total_response_time: u64,
}

impl RegionHealth {
    fn update(&mut self, success: bool, duration_ms: u64) {
        if success {
            self.success_count += 1;
        }
        self.total_count += 1;
        self.total_response_time += duration_ms;
    }

    fn finalize(&mut self) {
        self.success_rate = self.success_count as f64 / self.total_count as f64;
        self.avg_response_time_ms =
            self.total_response_time as f64 / self.total_count as f64;

        self.status = if self.success_rate < 0.95 {
            HealthStatus::Critical
        } else if self.success_rate < 0.99 {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestTypeHealth {
    pub test_type: TestType,
    pub success_rate: f64,
    pub avg_response_time_ms: f64,
    pub status: HealthStatus,
    #[serde(skip)]
    success_count: u32,
    #[serde(skip)]
    total_count: u32,
    #[serde(skip)]
    total_response_time: u64,
}

impl TestTypeHealth {
    fn update(&mut self, success: bool, duration_ms: u64) {
        if success {
            self.success_count += 1;
        }
        self.total_count += 1;
        self.total_response_time += duration_ms;
    }

    fn finalize(&mut self) {
        self.success_rate = self.success_count as f64 / self.total_count as f64;
        self.avg_response_time_ms =
            self.total_response_time as f64 / self.total_count as f64;

        self.status = if self.success_rate < 0.95 {
            HealthStatus::Critical
        } else if self.success_rate < 0.99 {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemHealth {
    pub overall_status: HealthStatus,
    pub by_region: HashMap<Region, RegionHealth>,
    pub by_test_type: HashMap<TestType, TestTypeHealth>,
    pub affected_regions: Vec<Region>,
    pub affected_test_types: Vec<TestType>,
    pub timestamp: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_creation() {
        let config = SyntheticMonitoringConfig::default();
        let system = SyntheticMonitoringSystem::new(config);

        let result = SyntheticTestResult {
            test_id: Uuid::new_v4().to_string(),
            test_type: TestType::ApiHealth,
            region: Region::UsEast,
            timestamp: Utc::now(),
            duration_ms: 100,
            success: true,
            error_message: None,
            metrics: TestMetrics::default(),
        };

        system.record_test_result(result);

        let recent = system.get_recent_results(10);
        assert_eq!(recent.len(), 1);
    }

    #[test]
    fn test_baseline_calculation() {
        let config = SyntheticMonitoringConfig::default();
        let system = SyntheticMonitoringSystem::new(config);

        for i in 0..10 {
            let result = SyntheticTestResult {
                test_id: Uuid::new_v4().to_string(),
                test_type: TestType::ApiHealth,
                region: Region::UsEast,
                timestamp: Utc::now(),
                duration_ms: 100 + (i * 10),
                success: true,
                error_message: None,
                metrics: TestMetrics::default(),
            };

            system.record_test_result(result);
        }

        let baseline = system.get_baseline(&TestType::ApiHealth, &Region::UsEast);
        assert!(baseline.is_some());
        let baseline = baseline.unwrap();
        assert!(baseline.mean_duration_ms > 100.0);
        assert!(baseline.success_rate > 0.99);
    }

    #[test]
    fn test_regression_detection() {
        let config = SyntheticMonitoringConfig {
            warning_threshold_percent: 20.0,
            critical_threshold_percent: 50.0,
            ..Default::default()
        };
        let system = SyntheticMonitoringSystem::new(config);

        // Establish baseline - create 10 results at 100ms
        for _ in 0..10 {
            let result = SyntheticTestResult {
                test_id: Uuid::new_v4().to_string(),
                test_type: TestType::ApiHealth,
                region: Region::UsEast,
                timestamp: Utc::now(),
                duration_ms: 100,
                success: true,
                error_message: None,
                metrics: TestMetrics::default(),
            };

            system.record_test_result(result);
        }

        // Verify baseline was created
        let baseline = system.get_baseline(&TestType::ApiHealth, &Region::UsEast);
        assert!(baseline.is_some());
        let baseline = baseline.unwrap();
        assert!(baseline.mean_duration_ms > 95.0 && baseline.mean_duration_ms < 105.0);

        // Send a slow result (160ms = 60% above baseline)
        let slow_result = SyntheticTestResult {
            test_id: Uuid::new_v4().to_string(),
            test_type: TestType::ApiHealth,
            region: Region::UsEast,
            timestamp: Utc::now(),
            duration_ms: 160,
            success: true,
            error_message: None,
            metrics: TestMetrics::default(),
        };

        let alerts = system.record_test_result(slow_result);
        
        // Should have at least one alert
        assert!(!alerts.is_empty(), "No alerts generated for 60% performance degradation");
        
        // Find the response time alert
        let response_time_alert = alerts.iter().find(|a| a.metric == "response_time_ms");
        assert!(response_time_alert.is_some(), "No response time alert generated");
        
        let alert = response_time_alert.unwrap();
        assert_eq!(alert.severity, AlertSeverity::Critical, 
                   "Alert severity should be Critical for 60% deviation, got {:?}", alert.severity);
    }

    #[test]
    fn test_system_health() {
        let system = SyntheticMonitoringSystem::default();

        for region in Region::all() {
            for test_type in TestType::all() {
                for i in 0..5 {
                    let result = SyntheticTestResult {
                        test_id: Uuid::new_v4().to_string(),
                        test_type: test_type.clone(),
                        region: region.clone(),
                        timestamp: Utc::now(),
                        duration_ms: 100,
                        success: i < 4, // 80% success rate
                        error_message: if i >= 4 {
                            Some("Test failed".to_string())
                        } else {
                            None
                        },
                        metrics: TestMetrics::default(),
                    };

                    system.record_test_result(result);
                }
            }
        }

        let health = system.get_system_health();
        assert!(health.overall_status != HealthStatus::Healthy);
        assert!(!health.affected_regions.is_empty());
    }
}
