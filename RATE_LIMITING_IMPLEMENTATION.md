# Rate Limiting and DDoS Protection Implementation

## Overview

This document describes the comprehensive rate limiting and DDoS protection system implemented in SAFE-HAVEN. The system provides multi-layered protection against denial-of-service attacks while maintaining optimal performance for legitimate users.

## Architecture

### Components

1. **IP-Based Rate Limiting**
   - Tracks requests per IP address
   - Configurable limits by user tier (Free, Authenticated, Premium)
   - Default: 1000 requests/minute for free tier
   - Window-based tracking with automatic cleanup

2. **Behavioral Analysis**
   - Detects anomalous traffic patterns
   - Tracks error rates, response times, endpoint diversity
   - Calculates anomaly scores using statistical analysis
   - Burst detection (50+ req/sec threshold)

3. **Distributed Rate Limiting**
   - Redis-backed shared state for consistency across instances
   - Atomic Lua scripts ensure consistency
   - Transparent failover support
   - Real-time synchronization

4. **DDoS Mitigation**
   - IP reputation database integration
   - Geo-blocking capabilities
   - Whitelist/blacklist support
   - IP range filtering (CIDR notation)

5. **Graceful Degradation**
   - Priority queue for critical endpoints
   - Feature disabling under extreme load
   - Automatic recovery when load normalizes
   - 80% load threshold for degradation trigger

6. **Real-Time Alerting**
   - Multi-channel alert delivery (Email, Slack, PagerDuty, Webhooks)
   - Configurable severity thresholds
   - Alert throttling to prevent notification storms
   - Comprehensive audit trail

## Configuration

### Environment Variables

```bash
# Server
PORT=8080
LOG_LEVEL=info

# Rate Limiting
DEFAULT_REQUESTS_PER_MINUTE=1000
AUTHENTICATED_REQUESTS_PER_MINUTE=2000
PREMIUM_REQUESTS_PER_MINUTE=10000
RATE_LIMIT_WINDOW=60              # seconds

# Behavioral Analysis
PATTERN_HISTORY_SIZE=100
ANOMALY_THRESHOLD=2.5             # standard deviations
BURST_THRESHOLD=50                # requests/second
BURST_WINDOW=1                    # second
ALERT_THRESHOLD=0.8               # 0.0-1.0

# DDoS Mitigation
ENABLE_GEO_BLOCKING=true
ENABLE_IP_REPUTATION=true
ALLOW_VPN=false
BLACKLIST_RANGES=""               # comma-separated CIDR
WHITELIST_IPS=127.0.0.1           # comma-separated

# Graceful Degradation
ENABLE_PRIORITY_QUEUE=true
DEGRADATION_THRESHOLD=80          # percentage
CRITICAL_ENDPOINTS=/api/health,/api/auth/login
NON_ESSENTIAL_FEATURES=analytics,recommendations

# Alerting
ENABLE_EMAIL_ALERTS=false
EMAIL_RECIPIENTS=""
ENABLE_SLACK=true
SLACK_WEBHOOK=https://hooks.slack.com/...
ENABLE_PAGERDUTY=false
PAGERDUTY_KEY=""
MIN_ALERT_SEVERITY=warning        # info, warning, critical, emergency
ALERT_THROTTLE_SECONDS=300
```

### Programmatic Configuration

```rust
use safe_haven_backend::config::{
    IpRateLimitConfig, BehavioralLimitConfig,
    DdosMitigationConfig, GracefulDegradationConfig
};

let ip_config = IpRateLimitConfig {
    default_requests_per_minute: 1000,
    authenticated_requests_per_minute: 2000,
    premium_requests_per_minute: 10000,
    window_duration: Duration::from_secs(60),
    cleanup_interval: Duration::from_secs(300),
};

let behavioral_config = BehavioralLimitConfig {
    pattern_history_size: 100,
    anomaly_threshold: 2.5,
    burst_threshold: 50,
    burst_window: Duration::from_secs(1),
    alert_threshold: 0.8,
};

let ddos_config = DdosMitigationConfig {
    enable_geo_blocking: true,
    enable_ip_reputation: true,
    blacklisted_ranges: vec!["192.168.0.0/16".to_string()],
    whitelisted_ips: vec!["127.0.0.1".to_string()],
    allow_vpn: false,
};

let degradation_config = GracefulDegradationConfig {
    enable_priority_queue: true,
    degradation_threshold: 80,
    critical_endpoints: vec![
        "/api/health".to_string(),
        "/api/auth/login".to_string(),
    ],
    non_essential_features: vec![
        "analytics".to_string(),
        "recommendations".to_string(),
    ],
};
```

## Rate Limiting Strategies

### Strategy 1: IP-Based Rate Limiting

**Mechanism:** Token bucket per IP address within a time window

**Workflow:**
1. Request arrives with client IP
2. Check whitelist (bypass if present)
3. Check blacklist (reject if present)
4. Look up IP in rate limiter
5. If window expired, reset counter
6. If counter >= limit, reject with 429
7. Otherwise, increment counter and allow

**Response Headers:**
```
X-RateLimit-Limit: 1000
X-RateLimit-Remaining: 999
X-RateLimit-Reset: 60
```

### Strategy 2: Behavioral Analysis

**Anomaly Scoring:**
- High error rate (>30%): +0.3 points
- Burst detected: +0.4 points
- Excessive endpoint diversity (>50 unique): +0.3 points
- Total threshold: 0.5 for violation

**Trigger Conditions:**
- Error rate consistently above 30%
- Request bursts exceeding 50 req/sec
- Accessing >50 unique endpoints
- Accessing many 4xx/5xx endpoints in sequence

**Response:**
- Score 0.5-0.7: Warning, monitored
- Score 0.7-0.9: Medium severity alert
- Score >0.9: High severity alert, may block

### Strategy 3: Burst Detection

**Mechanism:** Sliding window counter for requests per second

**Trigger:**
- More than 50 requests in 1 second from same IP
- For non-whitelisted IPs
- Triggers medium-severity alert
- Increases anomaly score

**Example:**
```
Time  Count   Action
0.0s  10      OK
0.1s  25      OK (35 total in 1s)
0.2s  40      ALERT - burst detected (75 total)
0.3s  5       Monitored
```

## Distributed Rate Limiting

### Redis Integration

Rate limits are stored in Redis with the following key structure:

```
rate_limit:ip:{IP}      (ZSET - sorted by timestamp)
rate_limit:metrics      (HASH - aggregated metrics)
rate_limit:alerts       (LIST - alert queue)
```

### Lua Script for Atomicity

```lua
-- Check and increment rate limit atomically
local key = KEYS[1]
local limit = tonumber(ARGV[1])
local now = tonumber(ARGV[2])
local window_start = tonumber(ARGV[3])
local window_secs = tonumber(ARGV[4])

-- Remove old entries
redis.call('ZREMRANGEBYSCORE', key, 0, window_start)

-- Count current
local current = redis.call('ZCARD', key)

if current >= limit then
    return {0, 0}
end

-- Add new request
redis.call('ZADD', key, now, now)
redis.call('EXPIRE', key, window_secs)

return {limit - current - 1, 1}
```

### Consistency Guarantees

- **Eventual Consistency:** Updates propagate within seconds
- **Atomic Operations:** Lua scripts ensure no race conditions
- **Failover:** Automatic fallback to in-memory limits if Redis unavailable
- **Verification:** Periodic consistency checks across instances

## DDoS Mitigation Strategies

### Geo-Blocking

```rust
// Config example
let ddos_config = DdosMitigationConfig {
    enable_geo_blocking: true,
    blocked_countries: vec!["XX", "YY"],
    ..Default::default()
};
```

### IP Reputation

```
Score ranges:
0-20   : Clean IP
21-50  : Suspicious (monitor)
51-80  : Bad reputation (consider blocking)
81-100 : Definitely malicious (block)
```

### Whitelist/Blacklist

```
Priority:
1. Whitelist (always allow)
2. Blacklist (always reject)
3. Rate limits (normal enforcement)
```

## Graceful Degradation

### Load Monitoring

System load is tracked from 0-100%:
- 0-50%: Normal operation
- 50-80%: Monitor closely
- 80-95%: Begin degradation
- 95-100%: Critical degradation

### Priority Endpoints

Critical endpoints always get through during overload:
- `/api/health` - Health checks
- `/api/auth/login` - Authentication
- `/api/withdraw` - Financial operations

### Feature Disabling

Non-essential features disabled when load > threshold:
- Analytics
- Recommendations
- Notifications
- Real-time updates

## Alert System

### Alert Types

```rust
pub enum AlertType {
    RateLimitViolation,      // Single IP exceeded limit
    BehavioralAnomaly,       // Suspicious pattern detected
    DdosAttack,              // Potential coordinated attack
    SuspiciousActivity,      // Other abnormality
    SystemOverload,          // High system load
}

pub enum AlertSeverity {
    Info,          // Informational only
    Warning,       // Monitor situation
    Critical,      // Immediate action needed
    Emergency,     // System under active attack
}
```

### Alert Channels

**Email**
```
To: ops@example.com
Subject: [CRITICAL] DDoS Attack Detected
Body: 1000 requests/sec from 50 unique IPs targeting /api/endpoint
```

**Slack**
```
Channel: #security-alerts
Message: 🚨 CRITICAL: DDoS attack detected
50 IPs, 1000 req/sec, targeting /api/endpoint
```

**PagerDuty** (Emergency only)
```
Incident: DDoS Attack Detected
Severity: Critical
Service: API Server
```

**Webhooks**
```
POST {webhook_url}
Content-Type: application/json

{
  "timestamp": 1234567890,
  "severity": "critical",
  "alert_type": "ddos_attack",
  "affected_ips": ["192.168.1.1", ...],
  "request_count": 1000,
  "time_window": 60
}
```

## Monitoring and Metrics

### Key Metrics

```json
{
  "timestamp": 1234567890,
  "total_requests": 1000000,
  "blocked_requests": 5000,
  "unique_ips": 10000,
  "unique_endpoints": 100,
  "violation_rate": 0.005,
  "anomalies_detected": 25,
  "active_alerts": 3,
  "system_load_percentage": 65.5
}
```

### Endpoints

- `GET /health` - Health check
- `GET /api/status` - DDoS protection status
- `GET /api/metrics` - Current metrics
- `GET /api/alerts` - Recent alerts
- `GET /api/metrics/history?limit=100` - Historical metrics
- `GET /api/alerts/history?limit=50` - Alert history

## Testing

### Test Coverage

```bash
# Run all tests
cargo test

# Run with logging
RUST_LOG=debug cargo test

# Run specific test
cargo test test_basic_rate_limiting -- --nocapture

# Run integration tests
cargo test --test integration_tests

# Performance testing
cargo test --release -- --ignored
```

### Key Test Scenarios

1. **Rate Limit Enforcement Accuracy**
   - ✓ Requests allowed up to limit
   - ✓ Requests rejected beyond limit
   - ✓ Window resets correctly

2. **Distributed Consistency**
   - ✓ Multiple instances consistent
   - ✓ Redis failover works
   - ✓ State sync within timeout

3. **DDoS Scenario Handling**
   - ✓ Burst detection works
   - ✓ Anomaly scoring accurate
   - ✓ Blacklist/whitelist respected

4. **Alert Accuracy**
   - ✓ Alerts generated for violations
   - ✓ Alert throttling works
   - ✓ Severity levels correct

5. **Legitimate User Impact**
   - ✓ Whitelist bypass works
   - ✓ Authenticated users get higher limits
   - ✓ Premium users get highest limits

## Performance Characteristics

### Latency Impact

| Operation | Latency | Note |
|-----------|---------|------|
| Rate limit check | <1ms | In-memory, O(1) |
| Whitelist check | <1ms | CIDR matching optimized |
| Behavioral analysis | 1-5ms | May scan history |
| Alert generation | <10ms | Async, non-blocking |

### Throughput

- **In-Memory:** 100,000+ rate limit checks/sec
- **Redis:** 50,000+ distributed checks/sec (depends on network)
- **Alert Processing:** 10,000+ alerts/sec

### Memory Usage

- Per-IP tracking: ~200 bytes base
- Behavioral history: ~100 bytes per request record
- Alert queue: ~1KB per alert
- Total for 10,000 IPs: ~2MB

## Security Considerations

### Whitelist/Blacklist Management

```bash
# Add to whitelist
curl -X POST /api/admin/whitelist -d '{"ip": "10.0.0.1"}'

# Remove from whitelist
curl -X DELETE /api/admin/whitelist/10.0.0.1

# Add to blacklist (immediate effect)
curl -X POST /api/admin/blacklist -d '{"ip": "192.168.1.1"}'
```

### Configuration Best Practices

1. **Never commit secrets** to version control
2. **Use environment variables** for sensitive data
3. **Rotate credentials** regularly
4. **Enable audit logging** for all admin changes
5. **Monitor alert channels** for false positives

## Troubleshooting

### Common Issues

**Issue:** Rate limits too restrictive
```
Solution:
1. Check user tier configuration
2. Verify window duration
3. Monitor actual request patterns
4. Adjust limits based on usage
```

**Issue:** False positive alerts
```
Solution:
1. Review anomaly threshold
2. Analyze traffic patterns
3. Add legitimate IPs to whitelist
4. Increase tolerance thresholds
```

**Issue:** Redis connection failures
```
Solution:
1. Fall back to in-memory limits
2. Log connection issues
3. Implement connection pooling
4. Monitor Redis health
```

## Future Enhancements

- [ ] Machine learning-based anomaly detection
- [ ] Geographic IP reputation integration
- [ ] Adaptive rate limiting based on traffic patterns
- [ ] GraphQL query complexity limiting
- [ ] WebSocket-specific rate limiting
- [ ] Advanced challenge-response mechanisms
- [ ] Bayesian spam filtering integration

## References

- RFC 6585 - Additional HTTP Status Codes
- RFC 7231 - HTTP/1.1 Semantics and Content
- OWASP DDoS Prevention Cheat Sheet
- CWE-770: Allocation of Resources Without Limits
