# Rate Limiting and DDoS Protection - Quick Start Guide

## 5-Minute Setup

### 1. Start Redis (Required for Distributed Rate Limiting)

```bash
# Using Docker (recommended)
docker run -d --name redis -p 6379:6379 redis:7-alpine

# Or install locally
brew install redis
redis-server
```

### 2. Build and Run the Service

```bash
cd /workspaces/SAFE-HAVEN/services
cargo build --release
export REDIS_URL=redis://127.0.0.1:6379
./target/release/api-server
```

### 3. Test Health Check

```bash
curl http://localhost:8080/health
# Response:
# {"status":"healthy","version":"1.0.0","timestamp":1234567890}
```

---

## Basic Usage

### Check Service Status

```bash
curl http://localhost:8080/api/status
```

**Response:**
```json
{
  "protected": true,
  "rate_limiting_active": true,
  "behavioral_analysis_active": true,
  "ddos_detection_active": true,
  "current_load_percentage": 25.5,
  "alerts_pending": 0
}
```

### View Current Metrics

```bash
curl http://localhost:8080/api/metrics
```

**Response:**
```json
{
  "total_requests": 15000,
  "blocked_requests": 150,
  "unique_ips": 500,
  "violation_rate": 0.01,
  "anomalies_detected": 5
}
```

### Check Recent Alerts

```bash
curl http://localhost:8080/api/alerts
```

---

## Common Operations

### Add IP to Whitelist

```bash
curl -X POST http://localhost:8080/api/admin/whitelist \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "ip": "10.0.0.1",
    "reason": "Internal service"
  }'
```

### Add IP to Blacklist

```bash
curl -X POST http://localhost:8080/api/admin/blacklist \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "ip": "192.168.1.1",
    "reason": "Malicious activity"
  }'
```

### Emergency Rate Limit Reduction

```bash
curl -X POST http://localhost:8080/api/admin/emergency-mode \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -d '{"enabled": true, "severity": "high"}'
```

---

## Configuration

### Environment Variables

```bash
# Rate Limiting
export DEFAULT_REQUESTS_PER_MINUTE=1000
export AUTHENTICATED_REQUESTS_PER_MINUTE=2000
export PREMIUM_REQUESTS_PER_MINUTE=10000

# Behavioral Analysis
export ANOMALY_THRESHOLD=2.5
export BURST_THRESHOLD=50

# DDoS Detection
export ENABLE_GEO_BLOCKING=true
export ENABLE_IP_REPUTATION=true

# Alerting
export SLACK_WEBHOOK=https://hooks.slack.com/services/...
export EMAIL_RECIPIENTS=ops@example.com
```

### Adjust Rate Limits at Runtime

```bash
# Lower limits for security incident
curl -X POST http://localhost:8080/api/admin/rate-limit/update \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "default_requests_per_minute": 500,
    "authenticated_requests_per_minute": 1000,
    "premium_requests_per_minute": 5000
  }'
```

---

## Monitoring

### Real-Time Metrics Dashboard

```bash
# Watch metrics every 5 seconds
watch -n 5 'curl -s http://localhost:8080/api/metrics | jq'
```

### Check for Active Attacks

```bash
curl http://localhost:8080/api/suspicious-ips | jq '.' | head -20
```

### View Alert History

```bash
curl http://localhost:8080/api/alerts?limit=20 | jq '.'
```

---

## Troubleshooting

### Service Not Starting?

```bash
# Check Redis connection
redis-cli ping
# Should respond with: PONG

# Check logs
export RUST_LOG=debug
./target/release/api-server
```

### Rate Limits Not Working?

```bash
# Verify IP detection
curl -v http://localhost:8080/health

# Check if IP is whitelisted
curl -s http://localhost:8080/api/admin/whitelist | grep YOUR_IP

# Test rate limit manually
for i in {1..1001}; do
  curl -s http://localhost:8080/health -H "X-User-Tier: free"
done
# Should succeed 1000 times, fail on 1001
```

### High False Positive Rate?

```bash
# Increase anomaly detection threshold
curl -X POST http://localhost:8080/api/admin/config/behavioral \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -d '{
    "anomaly_threshold": 3.0,
    "alert_threshold": 0.9
  }'

# Whitelist known good IPs
curl -X POST http://localhost:8080/api/admin/whitelist \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -d '{
    "ip": "10.0.0.0/8",
    "reason": "Internal network"
  }'
```

---

## Testing Rate Limiting Locally

### Test 1: Basic Rate Limiting

```bash
#!/bin/bash
IP="192.168.1.100"
echo "Testing rate limit for IP: $IP"

for i in {1..1001}; do
  response=$(curl -s -w "%{http_code}" http://localhost:8080/health \
    -H "X-Forwarded-For: $IP")
  code="${response: -3}"
  
  if [ "$code" = "429" ]; then
    echo "Rate limited at request $i (expected: 1001)"
    break
  fi
  
  if [ $((i % 100)) -eq 0 ]; then
    echo "Request $i: $code"
  fi
done
```

### Test 2: Multiple IPs

```bash
#!/bin/bash
echo "Testing different IPs"

for ip_octet in {1..10}; do
  IP="192.168.1.$ip_octet"
  response=$(curl -s -w "%{http_code}" http://localhost:8080/health \
    -H "X-Forwarded-For: $IP")
  code="${response: -3}"
  echo "IP $IP: $code"
done
```

### Test 3: User Tier Limits

```bash
#!/bin/bash
echo "Testing user tier limits"

for tier in "free" "authenticated" "premium"; do
  echo "=== Testing $tier tier ==="
  for i in {1..50}; do
    curl -s http://localhost:8080/health \
      -H "X-User-Tier: $tier" > /dev/null
  done
  echo "$tier tier: OK (50 requests)"
done
```

---

## Docker Compose Setup

```yaml
version: '3.8'
services:
  redis:
    image: redis:7-alpine
    ports:
      - "6379:6379"
    volumes:
      - redis_data:/data

  api:
    build: .
    ports:
      - "8080:8080"
    environment:
      - REDIS_URL=redis://redis:6379
      - LOG_LEVEL=info
      - DEFAULT_REQUESTS_PER_MINUTE=1000
    depends_on:
      - redis
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 10s
      retries: 3

volumes:
  redis_data:
```

```bash
# Run the stack
docker-compose up -d

# View logs
docker-compose logs -f api

# Stop the stack
docker-compose down
```

---

## Key Endpoints

| Endpoint | Method | Purpose |
|----------|--------|---------|
| `/health` | GET | Health check |
| `/api/status` | GET | DDoS protection status |
| `/api/metrics` | GET | Current metrics |
| `/api/alerts` | GET | Recent alerts |
| `/api/admin/whitelist` | POST | Add to whitelist |
| `/api/admin/blacklist` | POST | Add to blacklist |
| `/api/admin/config/update` | POST | Update config |
| `/api/admin/emergency-mode` | POST | Enable/disable emergency mode |

---

## Default Rate Limits

| Tier | Limit | Window |
|------|-------|--------|
| Free | 1,000 req/min | 60 seconds |
| Authenticated | 2,000 req/min | 60 seconds |
| Premium | 10,000 req/min | 60 seconds |

---

## Common Issues and Solutions

| Issue | Solution |
|-------|----------|
| "Connection refused" | Make sure service is running: `ps aux \| grep api-server` |
| "Redis connection failed" | Start Redis: `redis-server` or `docker run -d -p 6379:6379 redis` |
| "Rate limit too strict" | Increase limits in env or use tier headers |
| "Too many alerts" | Enable throttling: `ALERT_THROTTLE_SECONDS=600` |
| "High latency" | Check Redis latency: `redis-cli --latency` |

---

## Next Steps

1. **Review Full Documentation:** Read [RATE_LIMITING_IMPLEMENTATION.md](./RATE_LIMITING_IMPLEMENTATION.md)
2. **Operational Guide:** Check [RATE_LIMITING_OPERATIONS.md](./RATE_LIMITING_OPERATIONS.md)
3. **Test Results:** See [RATE_LIMITING_TEST_REPORT.md](./RATE_LIMITING_TEST_REPORT.md)
4. **Deployment:** Follow deployment procedures for your environment
5. **Monitoring:** Set up Grafana dashboards for metrics
6. **Alerting:** Configure alert channels (Slack, email, PagerDuty)

---

## Support

For issues or questions:

1. Check the troubleshooting section above
2. Review logs: `docker-compose logs api`
3. Enable debug logging: `export RUST_LOG=debug`
4. Check Redis: `redis-cli monitor`
5. Report issues with: Time, error message, and reproduction steps

---

## Performance Expectations

| Metric | Value |
|--------|-------|
| Rate limit check latency | <1ms |
| Throughput | 100K+ req/sec |
| Memory per 10K IPs | ~200MB |
| Alert delivery latency | <2 seconds |
| Redis consistency | <1ms |

---

**You're all set! Start protecting your API from DDoS attacks.** 🛡️
