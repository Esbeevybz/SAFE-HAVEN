# Quick Start: Synthetic Monitoring

## 5-Minute Setup

### 1. Build and Run

```bash
cd /workspaces/SAFE-HAVEN/services
cargo build --release
./target/release/api-server
```

The API server will start on `http://localhost:8000`

### 2. Verify It's Working

```bash
curl http://localhost:8000/health
```

Expected response:
```json
{
  "status": "healthy",
  "version": "1.0.0",
  "timestamp": 1705318200
}
```

### 3. Access the Monitoring Dashboard

```bash
curl http://localhost:8000/monitoring/dashboard | jq .
```

## Common Operations

### View System Health

```bash
curl http://localhost:8000/monitoring/health | jq .
```

Returns current status across all regions and test types:
- Healthy
- Degraded
- Critical

### Get Recent Test Results

```bash
# Last 50 results
curl http://localhost:8000/monitoring/results/recent?limit=50

# Results for specific region
curl http://localhost:8000/monitoring/results/region/us-east-1

# Results for specific test type
curl http://localhost:8000/monitoring/results/test-type/api_health
```

### Check Alerts

```bash
# All recent alerts
curl http://localhost:8000/monitoring/alerts/recent

# Only critical alerts
curl http://localhost:8000/monitoring/alerts/critical

# Filter by severity
curl http://localhost:8000/monitoring/alerts/recent?severity=warning
```

### View Baselines

```bash
# All baselines
curl http://localhost:8000/monitoring/baselines | jq .

# Specific baseline
curl http://localhost:8000/monitoring/baselines/api_health/us-east-1
```

### Analyze Trends

```bash
# Get trend data for specific test/region
curl http://localhost:8000/monitoring/trends/api_health/us-east-1?limit=500 | jq .

# Returns trend direction and analysis
# Improving / Stable / Degrading
```

### Trigger Incident Response

```bash
curl -X POST http://localhost:8000/monitoring/incident/trigger \
  -H "Content-Type: application/json" \
  -d '{
    "action_type": "escalate_to_pagerduty",
    "target_region": "us-east-1",
    "description": "Critical performance degradation detected"
  }'
```

## Understanding the Metrics

### Response Time

| Metric | Meaning |
|--------|---------|
| mean_duration_ms | Average response time |
| p50_duration_ms | 50th percentile (median) |
| p95_duration_ms | 95th percentile (95% of requests faster) |
| p99_duration_ms | 99th percentile (99% of requests faster) |

**Rule of thumb**: p95/p99 is what users experience at scale

### Success Rate

```
success_rate = successful_tests / total_tests
```

- 1.0 = 100% success (ideal)
- 0.99 = 99% success (1 in 100 fails)
- 0.95 = 95% success (5 in 100 fail) ← Critical threshold

### Alerts

Each alert includes:

- **Baseline Value**: Expected performance
- **Current Value**: Measured performance
- **Deviation Percent**: How much changed
- **Severity**: Info / Warning / Critical

Example: `+57% deviation from baseline (baseline: 95.5ms, current: 150ms)`

## Regions Explained

The system monitors 3 geographic regions:

1. **US East (us-east-1)** - Primary/baseline region
   - Used for performance comparisons
   - Typically lowest latency for US users

2. **EU West (eu-west-1)** - European users
   - Independent baseline
   - Monitors European infrastructure

3. **AP Southeast (ap-southeast-1)** - APAC users
   - Independent baseline
   - Monitors APAC infrastructure

Each region maintains separate:
- Performance baselines
- Alert thresholds
- Trend analysis
- Health status

## Test Types Explained

The system runs 6 different test types:

1. **API Health** - Quick endpoint check
   - Latency: ~50ms
   - Tests: Basic API responsiveness

2. **Deposit Creation** - Full deposit workflow
   - Latency: ~100ms
   - Tests: Wallet connection + contract call

3. **Withdrawal Flow** - Withdrawal execution
   - Latency: ~150ms
   - Tests: State query + transaction

4. **Batch Operations** - Batch processing
   - Latency: ~80ms
   - Tests: Multiple operations in single call

5. **Contract State Query** - RPC performance
   - Latency: ~120ms
   - Tests: Contract state retrieval

6. **RPC Performance** - Network layer
   - Latency: ~200ms
   - Tests: Multiple RPC operations

## Alert Examples

### Response Time Alert

```json
{
  "severity": "Critical",
  "metric": "response_time_ms",
  "baseline_value": 95.5,
  "current_value": 150.0,
  "deviation_percent": 57.0,
  "description": "Response time deviation: 57.0% (baseline: 95.5ms, current: 150ms)"
}
```

**Action**: Investigate API performance, check for:
- Database slowness
- External API latency
- Resource constraints
- Network issues

### Success Rate Alert

```json
{
  "severity": "Critical",
  "metric": "success_rate",
  "baseline_value": 100.0,
  "current_value": 70.0,
  "deviation_percent": -30.0,
  "description": "Success rate dropped: 70.0% (baseline: 100.0%)"
}
```

**Action**: Investigate availability issues:
- Error logs
- Service health
- Dependency status
- Recent deployments

## Configuration Tuning

Default thresholds are aggressive (20% warning, 50% critical). To adjust:

**Lenient** (fewer alerts):
```rust
SyntheticMonitoringConfig {
    warning_threshold_percent: 40.0,
    critical_threshold_percent: 100.0,
    ..Default::default()
}
```

**Strict** (more alerts):
```rust
SyntheticMonitoringConfig {
    warning_threshold_percent: 10.0,
    critical_threshold_percent: 25.0,
    ..Default::default()
}
```

## Troubleshooting

### No data in dashboard

```bash
# Check if tests are running
curl http://localhost:8000/monitoring/results/recent
# Should return results with recent timestamps

# If empty, check API logs
# Tests might not have been created yet
```

### False positive alerts

**Check**:
1. Baseline stability
   ```bash
   curl http://localhost:8000/monitoring/baselines
   # Compare sample_count - should be >50 for stability
   ```

2. Test consistency
   ```bash
   curl http://localhost:8000/monitoring/results/recent?limit=100 | jq '.[] | .duration_ms'
   # Should have low variance
   ```

3. Adjust thresholds upward in config

### Stale data

```bash
# Check data freshness
curl http://localhost:8000/monitoring/dashboard | jq .generated_at
# Should be current timestamp

# If old, tests aren't running
# Check application logs
```

## Integration Examples

### Send Alerts to Slack

```python
import requests
import time

while True:
    response = requests.get('http://localhost:8000/monitoring/alerts/critical')
    for alert in response.json():
        message = f"🚨 {alert['severity']}: {alert['description']}"
        requests.post('https://hooks.slack.com/...', 
                     json={'text': message})
    time.sleep(60)
```

### Export Metrics to Prometheus

```python
from prometheus_client import Gauge, start_http_server

# Create gauges
response_time = Gauge('api_response_time_ms', 'Response time', 
                     ['region', 'test_type'])
success_rate = Gauge('api_success_rate', 'Success rate',
                    ['region', 'test_type'])

# Update from monitoring API
while True:
    for baseline in requests.get('http://localhost:8000/monitoring/baselines').json():
        response_time.labels(
            region=baseline['region'],
            test_type=baseline['test_type']
        ).set(baseline['mean_duration_ms'])
    time.sleep(60)
```

### Auto-Trigger Remediation

```bash
#!/bin/bash

# Poll for critical alerts
while true; do
  critical=$(curl -s http://localhost:8000/monitoring/alerts/critical | jq length)
  
  if [ $critical -gt 0 ]; then
    echo "Critical alert detected, triggering remediation..."
    
    # Restart service
    systemctl restart api-server
    
    # Or trigger incident
    curl -X POST http://localhost:8000/monitoring/incident/trigger \
      -H "Content-Type: application/json" \
      -d '{
        "action_type": "auto_rollback",
        "description": "Auto-triggered remediation"
      }'
  fi
  
  sleep 30
done
```

## Performance Tips

1. **Query with limits**
   ```bash
   # Instead of this (slow)
   curl http://localhost:8000/monitoring/results/recent
   
   # Do this (fast)
   curl 'http://localhost:8000/monitoring/results/recent?limit=100'
   ```

2. **Use region/type filtering**
   ```bash
   # Instead of downloading all data
   curl http://localhost:8000/monitoring/dashboard
   
   # Filter to relevant data
   curl http://localhost:8000/monitoring/results/region/us-east-1
   ```

3. **Archive old data**
   - System keeps 50,000 results max (~15 MB)
   - Export and archive older data
   - Keeps API responsive

## Next Steps

1. **Review Full Documentation**
   - [Synthetic Monitoring Guide](SYNTHETIC_MONITORING_GUIDE.md)
   - [Test Guide](SYNTHETIC_MONITORING_TEST_GUIDE.md)

2. **Set Up Alerting**
   - Configure email/Slack notifications
   - Set up incident response triggers
   - Test alert delivery

3. **Customize Tests**
   - Add application-specific test scenarios
   - Adjust test parameters
   - Add custom metrics

4. **Integrate with Infrastructure**
   - Connect to monitoring stack
   - Export metrics to Prometheus/Datadog
   - Create dashboards in Grafana

## Support Resources

- **Logs**: Check application stdout/stderr
- **Metrics**: `GET /monitoring/dashboard`
- **Health**: `GET /monitoring/health`
- **Troubleshooting**: See [Test Guide](SYNTHETIC_MONITORING_TEST_GUIDE.md)
