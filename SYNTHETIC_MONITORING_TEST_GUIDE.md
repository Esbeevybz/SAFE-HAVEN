# Synthetic Monitoring Test Guide

## Overview

This guide provides comprehensive testing instructions for the synthetic monitoring system in SAFE-HAVEN, covering accuracy, regional variation, alert timing, and dashboard completeness.

## Test Environment Setup

### Prerequisites

1. **Local Development Environment**
   ```bash
   cd services
   cargo build --release
   ./target/release/api-server
   ```

2. **Docker Deployment**
   ```bash
   docker build -t safe-haven-backend .
   docker run -p 8000:8000 safe-haven-backend
   ```

3. **Kubernetes Deployment**
   ```bash
   kubectl apply -f k8s/deployment.yaml
   kubectl port-forward svc/api-server 8000:8000
   ```

## Test Categories

### 1. Synthetic Test Accuracy

#### Test: Baseline Calculation Accuracy

**Objective**: Verify baselines are calculated correctly and remain stable.

**Steps**:
1. Start the server
2. Generate 100 test results with consistent timing:
   ```bash
   for i in {1..100}; do
     curl -X POST http://localhost:8000/monitoring/test/create \
       -H "Content-Type: application/json" \
       -d '{
         "test_type": "api_health",
         "region": "us-east-1",
         "duration_ms": 100,
         "success": true
       }'
   done
   ```
3. Query baseline:
   ```bash
   curl http://localhost:8000/monitoring/baselines/api_health/us-east-1
   ```
4. Verify response:
   - `mean_duration_ms` ≈ 100
   - `p50_duration_ms` ≈ 100
   - `success_rate` = 1.0
   - `sample_count` = 100

**Expected Results**:
- Mean within ±5% of expected value
- P50/P95/P99 properly ordered
- Success rate accurate within 1%

#### Test: Latency Measurement Precision

**Objective**: Verify response time measurements are accurate.

**Steps**:
1. Create tests with known delays:
   ```bash
   curl -X POST http://localhost:8000/monitoring/test/create \
     -d '{"test_type": "api_health", "duration_ms": 500, "success": true}'
   curl -X POST http://localhost:8000/monitoring/test/create \
     -d '{"test_type": "api_health", "duration_ms": 1500, "success": true}'
   ```
2. Query results:
   ```bash
   curl http://localhost:8000/monitoring/results/recent?limit=2
   ```
3. Verify measurements ±10ms of target

**Expected Results**:
- Measurements within ±10ms of actual duration
- Percentile values properly calculated
- No anomalous spikes in latency

### 2. Regional Variation Testing

#### Test: Multi-Region Baseline Consistency

**Objective**: Verify each region maintains independent baselines.

**Setup**: Run tests in all 3 regions simultaneously

```bash
# Region 1: US East
for i in {1..25}; do
  curl -X POST http://us-east-1.localhost:8000/monitoring/test/create \
    -d '{"test_type": "api_health", "region": "us-east-1", "duration_ms": 100}'
done

# Region 2: EU West  
for i in {1..25}; do
  curl -X POST http://eu-west-1.localhost:8000/monitoring/test/create \
    -d '{"test_type": "api_health", "region": "eu-west-1", "duration_ms": 150}'
done

# Region 3: AP Southeast
for i in {1..25}; do
  curl -X POST http://ap-southeast-1.localhost:8000/monitoring/test/create \
    -d '{"test_type": "api_health", "region": "ap-southeast-1", "duration_ms": 200}'
done
```

**Verification**:
```bash
curl http://localhost:8000/monitoring/baselines
```

**Expected Results**:
- US East baseline ≈ 100ms
- EU West baseline ≈ 150ms
- AP Southeast baseline ≈ 200ms
- Each region's baseline independent
- No cross-region baseline contamination

#### Test: Regional Failure Isolation

**Objective**: Verify failures in one region don't affect others.

**Steps**:
1. Establish baseline in all regions (success_rate = 1.0)
2. Inject failures in one region only:
   ```bash
   for i in {1..10}; do
     curl -X POST http://eu-west-1.localhost:8000/monitoring/test/create \
       -d '{"test_type": "api_health", "region": "eu-west-1", "success": false}'
   done
   ```
3. Query region health:
   ```bash
   curl http://localhost:8000/monitoring/health
   ```

**Expected Results**:
- EU West shows degraded health
- US East and AP Southeast remain healthy
- Failure rate localized to affected region

### 3. Regression Detection Testing

#### Test: Response Time Regression Detection

**Objective**: Verify system detects performance degradation.

**Steps**:
1. Establish baseline (100 tests @ 100ms):
   ```bash
   for i in {1..100}; do
     curl -X POST http://localhost:8000/monitoring/test/create \
       -d '{"test_type": "api_health", "duration_ms": 100, "success": true}'
   done
   ```

2. Send degraded result (60% above baseline):
   ```bash
   curl -X POST http://localhost:8000/monitoring/test/create \
     -d '{"test_type": "api_health", "duration_ms": 160, "success": true}'
   ```

3. Query alerts:
   ```bash
   curl http://localhost:8000/monitoring/alerts/recent
   ```

**Expected Results**:
- Alert generated with severity: CRITICAL
- Deviation percentage: ~60%
- Alert contains baseline and current values
- Alert type: "ResponseTimeRegression"

#### Test: Success Rate Regression Detection

**Objective**: Verify system detects availability degradation.

**Steps**:
1. Establish baseline (100 tests, 100% success):
   ```bash
   for i in {1..100}; do
     curl -X POST http://localhost:8000/monitoring/test/create \
       -d '{"test_type": "api_health", "success": true, "duration_ms": 100}'
   done
   ```

2. Inject failures (drop below 95% threshold):
   ```bash
   # Create 100 new tests: 70 passing, 30 failing
   for i in {1..70}; do
     curl -X POST http://localhost:8000/monitoring/test/create \
       -d '{"test_type": "api_health", "success": true, "duration_ms": 100}'
   done
   for i in {1..30}; do
     curl -X POST http://localhost:8000/monitoring/test/create \
       -d '{"test_type": "api_health", "success": false, "duration_ms": 100}'
   done
   ```

3. Query health and alerts:
   ```bash
   curl http://localhost:8000/monitoring/health
   curl http://localhost:8000/monitoring/alerts/critical
   ```

**Expected Results**:
- System health changes from Healthy to Degraded
- Critical alert generated
- Success rate shown as 70%
- Description mentions success rate drop

#### Test: Alert Threshold Tuning

**Objective**: Verify configurable thresholds work correctly.

**Configuration**:
```rust
SyntheticMonitoringConfig {
    warning_threshold_percent: 15.0,
    critical_threshold_percent: 40.0,
    ..Default::default()
}
```

**Steps**:
1. With baseline @ 100ms
2. Send 125ms result (25% above baseline):
   - Should trigger WARNING alert
3. Send 150ms result (50% above baseline):
   - Should trigger CRITICAL alert
4. Send 108ms result (8% above baseline):
   - Should NOT trigger alert

**Expected Results**:
- Alerts match configured thresholds
- No false positives below threshold
- No false negatives above threshold

### 4. Alert Timing and Accuracy

#### Test: Alert Generation Latency

**Objective**: Measure time from regression detection to alert availability.

**Steps**:
1. Record timestamp T0
2. Submit degraded test result
3. Query alerts in loop until result appears
4. Record timestamp T1 when alert appears
5. Calculate latency: T1 - T0

**Expected Results**:
- Alert available within 100ms of test submission
- Consistent latency across test types
- No variance > 500ms

#### Test: Alert Throttling

**Objective**: Verify duplicate alerts are throttled correctly.

**Configuration**:
```rust
SyntheticMonitoringConfig {
    ..Default::default()
}
// Default throttle: 300 seconds
```

**Steps**:
1. Inject degradation that triggers critical alert
2. Wait 2 seconds
3. Inject same degradation again
4. Verify no new alert is created

**Query**:
```bash
curl http://localhost:8000/monitoring/alerts/recent?limit=100
```

**Expected Results**:
- Only 1 alert exists for this regression
- Same alert can be queried but not duplicated
- After throttle period (300s), next identical alert fires

### 5. Dashboard Completeness

#### Test: Dashboard Data Freshness

**Objective**: Verify dashboard data is current and complete.

**Steps**:
1. Create test results
2. Query dashboard:
   ```bash
   curl http://localhost:8000/monitoring/dashboard
   ```
3. Verify response includes:
   - `health`: Current system health
   - `recent_results`: Latest 50 results
   - `recent_alerts`: Latest 20 alerts  
   - `baselines`: All calculated baselines
   - `generated_at`: Current timestamp

**Expected Results**:
- Generated timestamp within 1 second of query
- Recent results match latest created tests
- Baselines match current calculations
- No missing or stale data

#### Test: Dashboard Filtering

**Objective**: Verify dashboard filters work correctly.

**Steps**:
1. Create mixed test results across regions and types
2. Query filtered dashboard:
   ```bash
   curl 'http://localhost:8000/monitoring/results/region/us-east-1'
   curl 'http://localhost:8000/monitoring/results/test-type/api_health'
   ```

**Expected Results**:
- Region query returns only specified region results
- Test-type query returns only specified test type results
- Filters don't return unrelated data

#### Test: Trend Visualization Data

**Objective**: Verify trend data is suitable for graphing.

**Steps**:
1. Create 500 test results over time with varying latencies
2. Query trends:
   ```bash
   curl 'http://localhost:8000/monitoring/trends/api_health/us-east-1?limit=500'
   ```

**Expected Results**:
```json
{
  "metric_name": "response_time_ms",
  "data_points": [
    {
      "timestamp": "2024-01-15T10:00:00Z",
      "value": 95,
      "p95_value": 115,
      "p99_value": 130
    }
  ],
  "analysis": {
    "current_value": 92,
    "mean_value": 100,
    "p95_value": 112,
    "trend_direction": "Improving",
    "is_degrading": false
  }
}
```

**Validation**:
- Data points ordered by time
- P99 ≥ P95 ≥ value
- Trend direction correctly calculated
- Degrading flag accurate

### 6. Integration Testing

#### Test: End-to-End Monitoring Workflow

**Objective**: Verify complete monitoring cycle works.

**Workflow**:
1. **Initialize**: Start clean with no data
2. **Establish Baseline**: 100 successful tests @ 100ms
3. **Monitor Normal State**: 50 tests maintaining baseline
4. **Detect Regression**: Inject 60% latency increase
5. **Alert Generation**: Verify critical alert created
6. **Trend Analysis**: Verify trend shows degradation
7. **Dashboard Display**: Verify all data visible in dashboard
8. **Recovery**: Send tests back to baseline
9. **Trend Recovery**: Verify trend shows improvement

**Success Criteria**:
- All stages complete successfully
- Alerts fire and clear as expected
- Dashboard reflects current state
- Trends accurately track changes

#### Test: Multi-Region Incident

**Objective**: Simulate incident affecting multiple regions.

**Steps**:
1. Establish baseline in all 3 regions
2. Inject failures in US East and EU West (AP Southeast OK)
3. Query system health:
   ```bash
   curl http://localhost:8000/monitoring/health
   ```
4. Verify response:
   ```json
   {
     "overall_status": "Degraded",
     "affected_regions": ["us-east-1", "eu-west-1"],
     "affected_test_types": ["api_health"],
     "by_region": {
       "us-east-1": {"status": "Critical"},
       "eu-west-1": {"status": "Critical"},
       "ap-southeast-1": {"status": "Healthy"}
     }
   }
   ```

**Expected Results**:
- Overall status shows aggregated problem
- Affected regions listed correctly
- Unaffected regions show Healthy
- Incident response can be triggered

### 7. Performance Testing

#### Test: Large Dataset Handling

**Objective**: Verify system handles large volumes of data.

**Setup**:
```bash
# Create 10,000 test results
for i in {1..10000}; do
  curl -X POST http://localhost:8000/monitoring/test/create \
    -d '{"test_type": "api_health", "region": "us-east-1", "duration_ms": 100}'
done
```

**Tests**:
1. Query recent results (should be fast):
   ```bash
   time curl http://localhost:8000/monitoring/results/recent?limit=100
   ```
   Expected: < 100ms response time

2. Query trends (should handle large datasets):
   ```bash
   time curl http://localhost:8000/monitoring/trends/api_health/us-east-1?limit=10000
   ```
   Expected: < 1s response time

3. Memory usage should not exceed 100MB

**Expected Results**:
- Queries remain fast with large datasets
- Memory usage stable and bounded
- No performance degradation over time

## Automated Test Suite

### Running Unit Tests

```bash
cd services
cargo test --lib synthetic_monitoring --lib synthetic_tests
```

Expected output:
```
test synthetic_monitoring::tests::test_baseline_calculation ... ok
test synthetic_monitoring::tests::test_regression_detection ... ok
test synthetic_monitoring::tests::test_system_health ... ok
test synthetic_tests::tests::test_deposit_creation_test ... ok
test synthetic_tests::tests::test_runner_all_tests ... ok
```

### Running Integration Tests

```bash
cargo test --test synthetic_monitoring_integration -- --nocapture
```

## Performance Benchmarks

### Expected Latencies

| Operation | Baseline | Target |
|-----------|----------|--------|
| Test execution | 50-200ms | <300ms |
| Baseline calculation | 10-50ms | <100ms |
| Alert generation | 1-5ms | <10ms |
| Dashboard query | 10-50ms | <100ms |
| Trend query (500pts) | 20-100ms | <200ms |

### Expected Memory

| Scenario | Memory |
|----------|--------|
| 1,000 results | ~300KB |
| 10,000 results | ~3MB |
| 50,000 results (max) | ~15MB |
| All baselines (18) | ~18KB |

## Troubleshooting

### No Alerts Generated

1. Check baseline calculation:
   ```bash
   curl http://localhost:8000/monitoring/baselines/api_health/us-east-1
   ```
2. Verify test results recorded:
   ```bash
   curl http://localhost:8000/monitoring/results/recent
   ```
3. Check alert thresholds in config

### Inaccurate Baselines

1. Increase baseline_sample_window (currently 100)
2. Ensure consistent test timing
3. Remove outliers before baseline calculation

### False Positive Alerts

1. Increase warning_threshold_percent
2. Verify baseline is stable
3. Check for test timing inconsistencies

## Reporting Issues

When reporting test failures, include:

1. **Environment Info**
   - OS and version
   - Rust version (`rustc --version`)
   - Deploy method (local/Docker/K8s)

2. **Test Details**
   - Exact test steps
   - Expected vs actual results
   - Response timestamps

3. **Logs**
   - API server logs
   - curl output
   - Dashboard screenshots if applicable

4. **Data Export**
   ```bash
   # Export test results
   curl http://localhost:8000/monitoring/results/recent?limit=1000 > results.json
   
   # Export alerts
   curl http://localhost:8000/monitoring/alerts/recent?limit=1000 > alerts.json
   ```

## References

- [Synthetic Monitoring Guide](SYNTHETIC_MONITORING_GUIDE.md)
- [Architecture Documentation](ARCHITECTURE.md)
- [Testing Guide](TESTING_GUIDE.md)
