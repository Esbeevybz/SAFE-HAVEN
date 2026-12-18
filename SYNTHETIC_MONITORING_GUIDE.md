# Synthetic Monitoring Implementation Guide

## Overview

This guide describes the synthetic monitoring system implemented for SAFE-HAVEN, which tracks performance and functionality from an external perspective, enabling early detection of regressions and performance degradation across multiple regions.

## Architecture

### Components

1. **SyntheticMonitoringSystem** - Core monitoring engine that:
   - Records test results and maintains history
   - Calculates performance baselines
   - Detects regressions using anomaly detection
   - Generates alerts on threshold breaches
   - Tracks historical trends

2. **SyntheticTests** - Concrete test implementations:
   - DepositCreationTest: Simulates user deposit workflows
   - WithdrawalFlowTest: Tests withdrawal execution
   - BatchOperationsTest: Validates batch operations
   - ApiHealthTest: Checks API responsiveness
   - ContractStateQueryTest: Validates contract queries
   - RpcPerformanceTest: Measures RPC latency

3. **Multi-Region Execution** - Tests run from:
   - US East (us-east-1)
   - EU West (eu-west-1)
   - Asia Pacific (ap-southeast-1)

4. **Monitoring API** - REST endpoints for:
   - Dashboard: Overall system health and recent data
   - Region-specific results and analysis
   - Test-type-specific results and analysis
   - Regression alerts and severity tracking
   - Historical trend analysis
   - Incident response triggers

## Setup

### Installation

The synthetic monitoring system is integrated into the services package. Ensure dependencies are installed:

```bash
cd services
cargo build
```

### Configuration

Configure synthetic monitoring in your environment or config file:

```rust
let config = SyntheticMonitoringConfig {
    test_interval_seconds: 300,      // Run tests every 5 minutes
    baseline_sample_window: 100,     // Keep 100 samples for baseline
    warning_threshold_percent: 20.0, // Alert on 20% deviation
    critical_threshold_percent: 50.0, // Critical on 50% deviation
    verbose_logging: true,
};

let monitoring_system = SyntheticMonitoringSystem::new(config);
```

## Usage

### Running Synthetic Tests

```rust
use safe_haven_backend::synthetic_tests::{SyntheticTestRunner, Region};

#[tokio::main]
async fn main() {
    let runner = SyntheticTestRunner::default();
    
    // Run all tests in US East region
    let results = runner.run_all(&Region::UsEast).await;
    
    for result in results {
        println!("Test: {:?}, Success: {}, Duration: {}ms", 
                 result.test_type, result.success, result.duration_ms);
    }
}
```

### Recording Results

```rust
let monitoring_system = SyntheticMonitoringSystem::new(Default::default());

for result in results {
    let alerts = monitoring_system.record_test_result(result);
    
    // Handle any regressions detected
    for alert in alerts {
        println!("Alert: {} - {}", alert.severity, alert.description);
    }
}
```

### Querying Results

```rust
// Get system health
let health = monitoring_system.get_system_health();
println!("Overall Status: {:?}", health.overall_status);

// Get baseline for a test
let baseline = monitoring_system.get_baseline(
    &TestType::ApiHealth,
    &Region::UsEast
);

// Get recent alerts
let critical_alerts = monitoring_system.get_alerts_by_severity(AlertSeverity::Critical);

// Analyze trends
let trend = monitoring_system.analyze_trends(
    &TestType::ApiHealth,
    &Region::UsEast,
    500
);
```

## REST API Endpoints

### Dashboard

```bash
# Get main dashboard with health, recent results, and alerts
GET /monitoring/dashboard

# Response includes:
# - Overall system health
# - Recent 50 test results
# - Recent 20 regression alerts
# - All performance baselines
```

### Health Status

```bash
# Get current system health
GET /monitoring/health

# Response includes:
# - Overall status (Healthy/Degraded/Critical)
# - Per-region health
# - Per-test-type health
# - Affected regions/test types
```

### Results

```bash
# Get recent results (default: 100, max configurable)
GET /monitoring/results/recent?limit=50

# Get results for specific region
GET /monitoring/results/region/us-east-1

# Get results for specific test type
GET /monitoring/results/test-type/api_health
```

### Alerts

```bash
# Get recent regression alerts
GET /monitoring/alerts/recent?limit=20

# Get critical alerts only
GET /monitoring/alerts/critical

# Filter by severity
GET /monitoring/alerts/recent?severity=warning
```

### Baselines

```bash
# Get all performance baselines
GET /monitoring/baselines

# Get baseline for specific test and region
GET /monitoring/baselines/api_health/us-east-1
```

### Trends

```bash
# Get metric trends for analysis
GET /monitoring/trends/api_health/us-east-1?limit=500

# Response includes:
# - Historical data points
# - Current vs mean values
# - P95 and P99 percentiles
# - Trend direction (Improving/Stable/Degrading)
# - Is degrading (>150% of mean)
```

### Incident Response

```bash
# Trigger incident response action
POST /monitoring/incident/trigger

# Body:
{
  "action_type": "escalate_incident",
  "target_region": "us-east-1",
  "description": "Critical performance degradation detected"
}

# Response includes action ID for tracking
```

## Performance Baselines

### Baseline Calculation

Baselines are automatically calculated from recent test results:

- **Mean Duration**: Average response time across baseline sample window
- **P50/P95/P99**: Percentile latencies
- **Success Rate**: Percentage of successful tests
- **Sample Count**: Number of samples used in calculation

### Baseline Updates

Baselines are recalculated:
1. After each test result is recorded
2. Using the most recent N samples (configurable window)
3. Automatically stored in-memory with optional persistence

### Example Baseline

```json
{
  "test_type": "ApiHealth",
  "region": "us-east-1",
  "mean_duration_ms": 95.5,
  "p50_duration_ms": 92.0,
  "p95_duration_ms": 115.0,
  "p99_duration_ms": 125.0,
  "success_rate": 0.995,
  "last_updated": "2024-01-15T10:30:00Z",
  "sample_count": 100
}
```

## Regression Detection

### Detection Logic

Regressions are detected through:

1. **Response Time Degradation**
   - Deviation from baseline mean
   - WARNING: >20% deviation
   - CRITICAL: >50% deviation

2. **Success Rate Drop**
   - Current success rate vs baseline
   - CRITICAL if <95% of baseline

3. **Anomaly Detection**
   - Statistical analysis of recent samples
   - Trend direction evaluation
   - Contextual severity assessment

### Alert Generation

When a regression is detected:

```json
{
  "alert_id": "uuid",
  "timestamp": "2024-01-15T10:30:00Z",
  "test_type": "ApiHealth",
  "region": "us-east-1",
  "severity": "Critical",
  "metric": "response_time_ms",
  "baseline_value": 95.5,
  "current_value": 150.0,
  "deviation_percent": 57.0,
  "description": "Response time deviation: 57.0% (baseline: 95.5ms, current: 150ms)"
}
```

## Multi-Region Execution

### Supported Regions

- **US East** (us-east-1): Primary region, baseline for performance comparison
- **EU West** (eu-west-1): European operations monitoring
- **Asia Pacific** (ap-southeast-1): APAC performance tracking

### Regional Baselines

Each test type maintains independent baselines per region:

```bash
# Compare API health across regions
curl http://localhost:8000/monitoring/baselines | \
  jq '.[] | select(.test_type == "ApiHealth")'
```

### Regional Analysis

```bash
# Get region-specific health and trends
GET /monitoring/results/region/eu-west-1
```

## Historical Trend Tracking

### Trend Data

The system maintains historical data for:
- Response time trends
- Success rate trends
- Error rate trends
- Regional performance comparisons

### Trend Analysis Features

```bash
# Get 500-point trend history
GET /monitoring/trends/api_health/us-east-1?limit=500

# Response includes:
# - Current value vs mean
# - P95/P99 percentiles
# - Trend direction
# - Degradation indicator
```

### Trend Directions

- **Improving**: Current value < 90% of previous
- **Stable**: Within ±10% of recent average
- **Degrading**: Current value > 110% of previous

## Integration with Incident Response

### Alerting Workflow

1. **Detection**: Regression detected during test recording
2. **Alert Generation**: Alert created with severity level
3. **Notification**: Alert stored and available via API
4. **Action**: Incident response can be triggered

### Incident Response Actions

```bash
# Trigger escalation
POST /monitoring/incident/trigger
{
  "action_type": "escalate_to_pagerduty",
  "target_region": "us-east-1",
  "description": "Critical API latency detected"
}

# Trigger remediation
POST /monitoring/incident/trigger
{
  "action_type": "auto_rollback",
  "target_region": "us-east-1",
  "description": "Reverting recent deployment"
}
```

### Integration Points

The monitoring system integrates with:
- PagerDuty for critical incidents
- Slack for team notifications
- Custom webhooks for automation
- Dashboard for visibility

## Testing

### Unit Tests

The system includes comprehensive unit tests:

```bash
# Run all tests
cargo test --lib synthetic_monitoring --lib synthetic_tests

# Run with output
cargo test -- --nocapture
```

### Test Coverage

- Baseline calculation accuracy
- Regression detection thresholds
- Alert severity classification
- Trend analysis computation
- Multi-region handling
- Edge cases (empty data, single sample, etc.)

### Integration Testing

Create end-to-end tests:

```rust
#[tokio::test]
async fn test_full_monitoring_workflow() {
    let system = SyntheticMonitoringSystem::default();
    let runner = SyntheticTestRunner::default();
    
    // Run tests
    let results = runner.run_all(&Region::UsEast).await;
    
    // Record results
    for result in results {
        system.record_test_result(result);
    }
    
    // Verify baselines created
    let baseline = system.get_baseline(&TestType::ApiHealth, &Region::UsEast);
    assert!(baseline.is_some());
}
```

## Dashboard Visualization

### Recommended Dashboard Components

1. **System Health Overview**
   - Current status indicator
   - Regional health breakdown
   - Test type status

2. **Alert Center**
   - Recent alerts with severity
   - Trending alerts
   - Alert filtering and search

3. **Performance Trends**
   - Response time trends per test/region
   - Success rate trends
   - Comparative regional analysis

4. **Baseline Comparison**
   - Current vs baseline metrics
   - Deviation percentage
   - Historical progression

5. **Incident Management**
   - Recent incidents
   - Action history
   - Automatic remediation status

### Sample Dashboard Queries

```bash
# Get everything needed for dashboard
GET /monitoring/dashboard

# Focus on critical issues
GET /monitoring/alerts/critical

# Regional drill-down
GET /monitoring/results/region/us-east-1

# Trend analysis for specific test
GET /monitoring/trends/api_health/us-east-1
```

## Best Practices

### Test Configuration

1. **Frequency**: Run tests every 5 minutes (adjust for your SLA)
2. **Sample Window**: Keep 100 samples for baseline (adjust for stability)
3. **Thresholds**: 20% warning, 50% critical (tune based on acceptable degradation)

### Alert Management

1. **Severity Tuning**: Adjust thresholds based on your acceptable degradation
2. **Alert Fatigue**: Use throttling to avoid duplicate alerts
3. **Context**: Include test region and type in alerts for quick triage

### Trend Analysis

1. **Window Size**: Use 500+ points for stable trends
2. **Comparison**: Compare against baseline, not just recent values
3. **Seasonality**: Account for predictable patterns in traffic/performance

## Troubleshooting

### No Results in Dashboard

1. Verify tests are running: Check application logs
2. Verify monitoring system initialized: Check startup logs
3. Verify API accessible: `curl http://localhost:8000/monitoring/health`

### False Positive Alerts

1. Review baseline window size (too small = unstable baseline)
2. Adjust warning threshold upward
3. Add contextual filtering to alert generation

### Missing Trends

1. Ensure tests have been running for sufficient time
2. Verify trend endpoint parameters match test types
3. Check data point retention configuration

## Performance Considerations

### Memory Usage

- Each test result: ~300 bytes
- Max history (50,000): ~15 MB
- Baselines: ~1 KB per test/region
- Alerts: ~500 bytes each

### Computation Cost

- Baseline calculation: O(N log N) where N = window size
- Regression detection: O(1) for most checks
- Trend analysis: O(N) for N data points
- Dashboard queries: O(N) filtered scans

### Optimization Tips

1. Use query limits to avoid loading full history
2. Archive old test results to cold storage
3. Cache baseline calculations
4. Use indexed queries for region/type filtering

## Future Enhancements

1. **Machine Learning**: Anomaly detection using statistical models
2. **Forecasting**: Predict future performance degradation
3. **Correlation**: Detect related issues across regions
4. **Auto-Scaling**: Trigger scaling based on synthetic test results
5. **Cost Tracking**: Monitor infrastructure costs against performance
6. **Custom Metrics**: Support application-specific metrics in tests

## References

- [Performance Testing Best Practices](#)
- [SRE Monitoring Strategy](#)
- [Incident Response Automation](#)
- [Multi-Region Operations](#)
