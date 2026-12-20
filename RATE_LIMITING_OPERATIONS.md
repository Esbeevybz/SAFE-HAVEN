# Rate Limiting and DDoS Protection - Operational Guide

## Deployment

### Prerequisites

- Rust 1.70+
- Redis 6.0+ (for distributed rate limiting)
- 2GB RAM minimum
- Network access to monitoring systems

### Deployment Steps

```bash
# 1. Build the service
cd services
cargo build --release

# 2. Configure environment
export PORT=8080
export LOG_LEVEL=info
export DEFAULT_REQUESTS_PER_MINUTE=1000
export REDIS_URL=redis://redis:6379
export SLACK_WEBHOOK=https://hooks.slack.com/...

# 3. Run service
./target/release/api-server

# 4. Verify health
curl http://localhost:8080/health
```

### Docker Deployment

```dockerfile
FROM rust:1.70 as builder
WORKDIR /app
COPY services .
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/api-server /usr/local/bin/
EXPOSE 8080
ENV RUST_LOG=info
CMD ["api-server"]
```

```bash
# Build
docker build -t safe-haven-api .

# Run with Redis
docker-compose up -d
```

### Kubernetes Deployment

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: safe-haven-api
  namespace: default
spec:
  replicas: 3
  selector:
    matchLabels:
      app: api
  template:
    metadata:
      labels:
        app: api
    spec:
      containers:
      - name: api
        image: safe-haven-api:latest
        ports:
        - containerPort: 8080
        env:
        - name: PORT
          value: "8080"
        - name: LOG_LEVEL
          value: "info"
        - name: REDIS_URL
          valueFrom:
            configMapKeyRef:
              name: api-config
              key: redis-url
        livenessProbe:
          httpGet:
            path: /health
            port: 8080
          initialDelaySeconds: 10
          periodSeconds: 10
        readinessProbe:
          httpGet:
            path: /health
            port: 8080
          initialDelaySeconds: 5
          periodSeconds: 5
        resources:
          requests:
            memory: "256Mi"
            cpu: "100m"
          limits:
            memory: "512Mi"
            cpu: "500m"
```

## Monitoring and Alerting

### Health Checks

```bash
# Basic health check
curl http://localhost:8080/health

# Response:
# {
#   "status": "healthy",
#   "version": "1.0.0",
#   "timestamp": 1234567890
# }
```

### Metrics Collection

```bash
# Get current metrics
curl http://localhost:8080/api/metrics

# Response:
# {
#   "total_requests": 1000000,
#   "blocked_requests": 5000,
#   "unique_ips": 10000,
#   "violation_rate": 0.005,
#   "anomalies_detected": 25
# }
```

### Prometheus Integration

```yaml
# prometheus.yml
global:
  scrape_interval: 15s

scrape_configs:
  - job_name: 'safe-haven-api'
    static_configs:
      - targets: ['localhost:8080']
    metrics_path: '/metrics'
```

### Grafana Dashboards

Key metrics to monitor:
- Request rate (req/sec)
- Rate limit violation rate
- Anomalies detected per hour
- System load percentage
- Alert count per severity
- Response time percentiles

## Configuration Management

### Runtime Configuration Updates

```bash
# Update rate limit for IP
curl -X POST http://localhost:8080/api/admin/rate-limit \
  -H "Content-Type: application/json" \
  -d '{
    "ip": "192.168.1.1",
    "limit": 2000,
    "window_seconds": 60
  }'

# Add IP to whitelist
curl -X POST http://localhost:8080/api/admin/whitelist \
  -H "Content-Type: application/json" \
  -d '{"ip": "10.0.0.1", "reason": "Internal service"}'

# Add IP to blacklist
curl -X POST http://localhost:8080/api/admin/blacklist \
  -H "Content-Type: application/json" \
  -d '{"ip": "192.168.1.1", "reason": "Malicious activity"}'

# Update alert thresholds
curl -X POST http://localhost:8080/api/admin/config/alerts \
  -H "Content-Type: application/json" \
  -d '{
    "min_severity": "warning",
    "throttle_seconds": 300,
    "ddos_alert_threshold": 100
  }'
```

### Configuration Validation

Before deploying config changes:

```bash
# Validate configuration file
cargo run --bin config-validator -- config.toml

# Test alert routing
curl -X POST http://localhost:8080/api/admin/test-alert \
  -H "Content-Type: application/json" \
  -d '{"channel": "slack", "severity": "warning"}'
```

## Incident Response

### Detecting Active DDoS Attack

```bash
# Check alert history
curl http://localhost:8080/api/alerts?limit=50

# Check metrics trend
curl http://localhost:8080/api/metrics/history?limit=100

# High indicators:
# - Violation rate > 10%
# - Anomalies detected > 50/min
# - Unique IPs increasing rapidly
# - Request rate > 10x baseline
```

### Immediate Actions

**Step 1: Verify the attack**
```bash
# Check current status
curl http://localhost:8080/api/status

# Analyze suspicious IPs
curl http://localhost:8080/api/suspicious-ips?limit=20
```

**Step 2: Implement emergency measures**
```bash
# Lower rate limits temporarily
curl -X POST http://localhost:8080/api/admin/emergency-mode \
  -d '{"enabled": true, "severity": "high"}'

# This triggers:
# - Reduction of all limits by 50%
# - Increased anomaly detection sensitivity
# - Priority queueing enabled
# - Alert threshold lowered
```

**Step 3: Block attack sources**
```bash
# Add attacking IP range to blacklist
curl -X POST http://localhost:8080/api/admin/blacklist \
  -H "Content-Type: application/json" \
  -d '{
    "range": "192.0.2.0/24",
    "reason": "DDoS attack - coordinated sources"
  }'

# Block entire country (if applicable)
curl -X POST http://localhost:8080/api/admin/geo-block \
  -H "Content-Type: application/json" \
  -d '{
    "countries": ["XX", "YY"],
    "reason": "DDoS mitigation"
  }'
```

**Step 4: Notify stakeholders**
```
Operations team: Slack notification
Security team: PagerDuty escalation
Leadership: Email summary
```

### Recovery Procedures

```bash
# Monitor recovery metrics
watch -n 5 'curl http://localhost:8080/api/metrics | jq'

# After attack subsides (60 minutes normal operation):

# Disable emergency mode
curl -X POST http://localhost:8080/api/admin/emergency-mode \
  -d '{"enabled": false}'

# Review and remove temporary blacklists
curl -X GET http://localhost:8080/api/admin/blacklist-history

# Keep IPs that showed sustained malicious behavior
# Remove IPs that appear to be innocent victims of spoofing
```

## Log Analysis

### Extracting Attack Patterns

```bash
# Find most aggressive IPs
grep "RATE_LIMIT_VIOLATION" api.log | \
  awk '{print $NF}' | sort | uniq -c | sort -rn | head -20

# Find targeted endpoints
grep "ANOMALY_DETECTED" api.log | \
  grep -oP 'endpoint=\K[^ ]+' | sort | uniq -c | sort -rn

# Timeline analysis
grep "VIOLATION\|ANOMALY\|ALERT" api.log | \
  awk '{print $1, $2}' | uniq -c
```

### Generating Reports

```bash
# Daily DDoS report
./scripts/generate-ddos-report.sh --date 2024-01-15

# Output:
# - Total violations: 5000
# - Unique attacking IPs: 150
# - Most targeted endpoint: /api/users (60%)
# - Peak attack time: 14:30-14:45 UTC
# - Mitigation effectiveness: 98%
```

## Performance Tuning

### Rate Limit Optimization

```
Current bottleneck: Redis latency (10-20ms)

Optimization steps:
1. Enable Redis clustering (reduces latency to 1-5ms)
2. Use Redis pipelining (batch operations)
3. Increase local cache TTL (reduces Redis hits by 50%)
4. Enable write-through caching for whitelist/blacklist
```

### Memory Optimization

```
Memory usage breakdown:
- IP tracker: 40%
- Behavioral history: 35%
- Alert queue: 15%
- Configuration: 10%

Optimization:
1. Reduce pattern_history_size from 100 to 50
2. Implement LRU eviction for old entries
3. Compress behavioral data
4. Archive old alerts to disk
```

### Throughput Scaling

```
Current: 100,000 checks/sec on single instance
Target: 1,000,000 checks/sec across cluster

Solution:
1. Deploy 10 instances in load balanced cluster
2. Use Redis for distributed state
3. Implement geographic sharding
4. Enable connection pooling (500 connections/instance)
```

## Troubleshooting Guide

### High False Positive Rate

```
Symptoms:
- Legitimate users getting blocked
- Alert spam from known good IPs

Investigation:
1. Check anomaly_threshold setting (should be 2.5+)
2. Review whitelist - add legitimate services
3. Analyze false positives from last 24h
4. Check if baseline traffic pattern changed

Fix:
- Increase anomaly_threshold to 3.0
- Lower alert_threshold to 0.6
- Add legitimate IPs to whitelist
- Retrain baseline from recent traffic
```

### Redis Connection Issues

```
Symptoms:
- Error: "failed to connect to Redis"
- Fallback to in-memory rate limiting

Investigation:
1. Check Redis availability: redis-cli ping
2. Check network connectivity
3. Review Redis logs for errors
4. Check connection pool stats

Fix:
- Restart Redis: redis-cli shutdown && redis-server
- Increase connection timeout
- Enable connection pooling with min 10, max 50 connections
- Monitor Redis memory usage
```

### High System Load

```
Symptoms:
- CPU usage > 80%
- Response time degradation
- Graceful degradation activated

Investigation:
1. Check request rate: curl /api/metrics
2. Monitor CPU per process: top -p <pid>
3. Analyze slowest endpoints
4. Check Redis query performance

Fix:
- Scale horizontally (add more instances)
- Optimize rate limit checks (use cache)
- Reduce pattern_history_size
- Implement caching for frequently checked IPs
```

## Backup and Recovery

### Configuration Backup

```bash
# Daily backup
0 0 * * * /scripts/backup-config.sh

# Backup contents:
# - Whitelist/blacklist IPs
# - Rate limit configuration
# - Alert routing settings
# - System parameters
```

### State Recovery

```bash
# If Redis is lost, switch to emergency mode
curl -X POST http://localhost:8080/api/admin/emergency-mode \
  -d '{"enabled": true, "use_memory_only": true}'

# Restore from backup
./scripts/restore-config.sh backup-2024-01-15.tar.gz

# Verify restoration
curl http://localhost:8080/api/admin/verify-state
```

## Compliance and Auditing

### Audit Trail

All administrative actions are logged:

```json
{
  "timestamp": "2024-01-15T14:30:00Z",
  "action": "BLACKLIST_ADD",
  "admin_user": "ops@example.com",
  "target": "192.168.1.1",
  "reason": "Malicious activity",
  "result": "success"
}
```

### Retention Policies

- Logs: 90 days
- Metrics: 365 days
- Alerts: 30 days
- Audit trail: 7 years (compliance requirement)

### Compliance Reports

```bash
# Generate GDPR compliance report
./scripts/generate-gdpr-report.sh --year 2024

# Generate SOC 2 report
./scripts/generate-soc2-report.sh --period Q1-2024

# Generate incident report
./scripts/generate-incident-report.sh --incident-id INC-001
```

## Maintenance Windows

### Planned Maintenance

```bash
# 1. Enable maintenance mode (graceful degradation)
curl -X POST http://localhost:8080/api/admin/maintenance-mode \
  -d '{"enabled": true, "grace_period": 60}'

# 2. Wait for in-flight requests to complete
sleep 60

# 3. Perform maintenance
# - Update configuration
# - Upgrade dependencies
# - Migrate data

# 4. Disable maintenance mode
curl -X POST http://localhost:8080/api/admin/maintenance-mode \
  -d '{"enabled": false}'

# 5. Monitor for issues
curl http://localhost:8080/api/metrics
```

### Scheduled Backups

```
Daily:    02:00 UTC - Config backup
Weekly:   03:00 UTC - Full database backup
Monthly:  04:00 UTC - Archive backup
Yearly:   05:00 UTC - Long-term retention backup
```

## Support and Escalation

### Support Channels

- **P1 (Critical):** PagerDuty on-call + Slack #security-critical
- **P2 (High):** Slack #security-alerts + email
- **P3 (Medium):** Email + weekly review
- **P4 (Low):** Weekly digest

### Escalation Process

1. Alert triggered → Ops team notified
2. No response in 5 min → Escalate to on-call
3. No resolution in 15 min → Escalate to manager
4. No resolution in 30 min → Escalate to VP
5. Active incident > 1 hour → Executive notification
