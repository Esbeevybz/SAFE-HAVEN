# Rate Limiting and DDoS Protection - Architecture

## System Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        Client Requests                          │
│                                                                 │
│  Legitimate Users  │  Potential Attackers  │  DDoS Bots       │
└────────────────────┬──────────────────────┬──────────────────┘
                     │                      │
                     ▼                      ▼
        ┌──────────────────────────────────────────┐
        │  Axum Web Server (Port 8080)             │
        │  ┌────────────────────────────────────┐  │
        │  │  Client IP Extraction Middleware   │  │
        │  │  (X-Forwarded-For, CF-IP, etc.)    │  │
        │  └────────────────────┬───────────────┘  │
        └─────────────────────┬──────────────────┘
                              │
                              ▼
        ┌──────────────────────────────────────────┐
        │  DDoS Protection Middleware              │
        │  ┌────────────────────────────────────┐  │
        │  │ 1. Whitelist Check                 │  │
        │  │    ├─ Bypass if whitelisted ✓      │  │
        │  │    └─ Continue if not              │  │
        │  └────────────────────────────────────┘  │
        │  ┌────────────────────────────────────┐  │
        │  │ 2. Blacklist Check                 │  │
        │  │    ├─ Reject if blacklisted (403)  │  │
        │  │    └─ Continue if not              │  │
        │  └────────────────────────────────────┘  │
        │  ┌────────────────────────────────────┐  │
        │  │ 3. IP-Based Rate Limiting          │  │
        │  │    ├─ Check limit for tier         │  │
        │  │    ├─ Check Redis state            │  │
        │  │    ├─ Increment counter            │  │
        │  │    ├─ Reject if exceeded (429)     │  │
        │  │    └─ Continue if OK               │  │
        │  └────────────────────────────────────┘  │
        └──────────────────┬───────────────────────┘
                           │
                           ▼
        ┌──────────────────────────────────────────┐
        │  Behavioral Analysis & Anomaly Detection│
        │  ┌────────────────────────────────────┐  │
        │  │ Request Recording                  │  │
        │  │  ├─ Timestamp                      │  │
        │  │  ├─ Endpoint                       │  │
        │  │  ├─ Status code                    │  │
        │  │  └─ Response time                  │  │
        │  └────────────────────────────────────┘  │
        │  ┌────────────────────────────────────┐  │
        │  │ Pattern Analysis                   │  │
        │  │  ├─ Error rate calculation         │  │
        │  │  ├─ Burst detection                │  │
        │  │  ├─ Endpoint diversity             │  │
        │  │  └─ Anomaly scoring                │  │
        │  └────────────────────────────────────┘  │
        │  ┌────────────────────────────────────┐  │
        │  │ Alert Generation                   │  │
        │  │  ├─ Score > 0.5: Medium alert      │  │
        │  │  ├─ Score > 0.7: High alert        │  │
        │  │  ├─ Score > 0.9: Critical alert    │  │
        │  │  └─ Continue processing            │  │
        │  └────────────────────────────────────┘  │
        └──────────────────┬───────────────────────┘
                           │
                           ▼
        ┌──────────────────────────────────────────┐
        │  Graceful Degradation Check              │
        │  ┌────────────────────────────────────┐  │
        │  │ Check System Load                  │  │
        │  │  ├─ <50%: Normal operation         │  │
        │  │  ├─ 50-80%: Monitor closely        │  │
        │  │  ├─ 80-95%: Begin degradation      │  │
        │  │  └─ >95%: Critical degradation     │  │
        │  └────────────────────────────────────┘  │
        │  ┌────────────────────────────────────┐  │
        │  │ Priority Decision                  │  │
        │  │  ├─ Critical endpoints: Priority ✓ │  │
        │  │  ├─ Normal endpoints: Queue        │  │
        │  │  ├─ Optional endpoints: Reject     │  │
        │  │  └─ Proceed with selected path     │  │
        │  └────────────────────────────────────┘  │
        └──────────────────┬───────────────────────┘
                           │
                           ▼
        ┌──────────────────────────────────────────┐
        │  API Handler                             │
        │  Process Request & Send Response         │
        └──────────────────┬───────────────────────┘
                           │
        ┌──────────────────┴──────────────────────┐
        │  Response Headers Added                 │
        │  - X-RateLimit-Limit                    │
        │  - X-RateLimit-Remaining                │
        │  - X-RateLimit-Reset                    │
        └──────────────────────────────────────────┘
```

---

## Component Interaction Diagram

```
┌──────────────────────────────────────────────────────────────────┐
│                      API Server Instance                         │
│                                                                  │
│  ┌────────────────────────────────────────────────────────────┐ │
│  │                Rate Limiter (In-Memory)                    │ │
│  │  - IP counter tracking                                     │ │
│  │  - Window management                                       │ │
│  │  - Whitelist/blacklist                                     │ │
│  │  - Behavioral history (100 req/IP)                         │ │
│  └────────────┬─────────────────────────────────────┬─────────┘ │
│               │                                     │             │
│               │                                     │             │
│  ┌────────────▼──────────────────────────┐  ┌───────▼──────────┐│
│  │  Monitoring System                    │  │  Alert Queue      ││
│  │  - Metrics collector                  │  │  - Queue alerts   ││
│  │  - Trend analysis                     │  │  - Multi-channel  ││
│  │  - Alert generator                    │  │    routing        ││
│  └────────────┬──────────────────────────┘  └───────┬──────────┘│
│               │                                     │             │
└───────────────┼─────────────────────────────────────┼─────────────┘
                │                                     │
        ┌───────▼──────────────────────────────┬─────▼──────┐
        │                                      │            │
        ▼                                      ▼            ▼
    ┌────────────┐                      ┌──────────────┐  ┌──────┐
    │   Redis    │                      │   Slack      │  │Email │
    │   Cluster  │                      │   Webhook    │  │      │
    │            │                      │              │  │      │
    │ - Shared   │                      ├──────────────┤  └──────┘
    │   counters │                      │ PagerDuty    │
    │ - Backups  │                      │ (Critical)   │
    │ - State    │                      │              │
    │   sync     │                      └──────────────┘
    └────────────┘
```

---

## Request Flow Diagram

```
                        Client Request
                             │
                             ▼
                    ┌────────────────┐
                    │  Receive HTTP  │
                    │   Request      │
                    └────────┬───────┘
                             │
                    ┌────────▼────────┐
                    │  Extract IP:    │
                    │  - X-Forwarded- │
                    │    For          │
                    │  - CF-Connect   │
                    │  - X-Real-IP    │
                    │  - Socket Addr  │
                    └────────┬────────┘
                             │
                    ┌────────▼────────┐
                    │ Whitelist Check │
                    │  - Found?       │
                    └────────┬────────┘
                       ┌─────┴─────┐
                   YES │           │ NO
                       ▼           ▼
                    ┌──────┐  ┌────────────┐
                    │ PASS │  │ Blacklist  │
                    │      │  │   Check    │
                    └──────┘  │  - Found?  │
                              └────┬───────┘
                                 NO│
                                   ▼
                          ┌──────────────────┐
                          │ Get Rate Limit   │
                          │ Based on Tier:   │
                          │ - Free: 1000     │
                          │ - Auth: 2000     │
                          │ - Premium: 10K   │
                          └────────┬─────────┘
                                   │
                        ┌──────────▼──────────┐
                        │ Check Redis (or     │
                        │ in-memory):         │
                        │ - Get current count │
                        │ - Window expired?   │
                        │ - Below limit?      │
                        └──────────┬──────────┘
                                   │
                           ┌───────┴────────┐
                        YES│                │NO
                           ▼                ▼
                        ┌────────┐    ┌──────────┐
                        │Record  │    │ Record   │
                        │Request │    │ Violation│
                        │        │    │          │
                        │Anomaly │    │Generate  │
                        │Analysis│    │429 Error │
                        │        │    │          │
                        │Alert?  │    │Return    │
                        │        │    │429       │
                        └────┬───┘    └──────────┘
                             │
                        ┌────▼──────┐
                        │ Degrade   │
                        │ Check?    │
                        └────┬──────┘
                          ┌──┴──┐
                       YES│     │NO
                          ▼     ▼
                       ┌────┐ ┌──────┐
                       │Queue│ │Pass │
                       │or   │ │to   │
                       │Skip │ │API  │
                       └────┘ └──┬───┘
                                 │
                        ┌────────▼────────┐
                        │  Execute API    │
                        │  Handler        │
                        └────────┬────────┘
                                 │
                        ┌────────▼────────┐
                        │  Add Headers:   │
                        │  - X-RateLimit- │
                        │    Limit        │
                        │  - X-RateLimit- │
                        │    Remaining    │
                        │  - X-RateLimit- │
                        │    Reset        │
                        └────────┬────────┘
                                 │
                        ┌────────▼────────┐
                        │  Return 200 OK  │
                        │  Response       │
                        └────────┬────────┘
                                 │
                                 ▼
                          Response to Client
```

---

## State Machine: Request Processing

```
START
  │
  ├─► Whitelist? ──────► YES ──► PASS
  │                             │
  └─► NO                        ▼
      │
      ├─► Blacklist? ──► YES ──► REJECT (403)
      │                   │
      └─► NO              └─► Trigger Alert
          │
          ├─► Get Rate Limit
          │   (by user tier)
          │
          ├─► Check Count
          │   (Redis or Memory)
          │
          ├─► Within Limit? ─► YES ──┐
          │                          │
          └─► NO                     │
              │                      │
              ├─► Record Violation   │
              │                      │
              ├─► Trigger Alert      │
              │                      │
              └─► REJECT (429) ◄─────┘
                                      
          PASS ──► Analyze Behavior
                   │
                   ├─► Anomaly Detected?
                   │   │
                   │   ├─► YES ──► WARN/ALERT
                   │   │
                   │   └─► NO
                   │
                   ├─► Check Load
                   │   │
                   │   ├─► >90% ──► QUEUE
                   │   │
                   │   └─► <90% ──► CONTINUE
                   │
                   └─► Execute Handler
                       │
                       └─► Return 200
```

---

## Data Flow: Behavioral Analysis

```
Request Stream
     │
     ▼
┌──────────────────────┐
│ Request History      │
│ (Last 100 requests)  │
│                      │
│ ┌────────────────┐   │
│ │Request 1       │   │
│ │ - Time: T0     │   │
│ │ - Endpoint: X  │   │
│ │ - Status: 200  │   │
│ │ - Latency: 50  │   │
│ └────────────────┘   │
│ ┌────────────────┐   │
│ │Request 2       │   │
│ │ - Time: T1     │   │
│ │ - Endpoint: X  │   │
│ │ - Status: 500  │   │
│ │ - Latency: 100 │   │
│ └────────────────┘   │
│ ...                  │
└──────────────────────┘
     │
     ▼
┌──────────────────────┐
│ Calculations         │
│                      │
│ 1. Error Rate        │
│    Errors: 30/100    │
│    Rate: 30%         │
│    Score: +0.3       │
│                      │
│ 2. Burst Analysis    │
│    Last 1s: 50 req   │
│    Threshold: 50     │
│    Detected: YES     │
│    Score: +0.4       │
│                      │
│ 3. Endpoint Diversity│
│    Unique: 60        │
│    Threshold: 50     │
│    Score: +0.3       │
│                      │
│ Total Anomaly Score: │
│    0.3 + 0.4 + 0.3   │
│    = 1.0             │
└──────────────────────┘
     │
     ▼
┌──────────────────────┐
│ Decision             │
│                      │
│ Score: 1.0           │
│ Threshold: 0.5       │
│                      │
│ ANOMALY DETECTED! ✗  │
│                      │
│ Severity: HIGH       │
│ Action: ALERT        │
└──────────────────────┘
     │
     ▼
┌──────────────────────┐
│ Alert Generation     │
│                      │
│ Type: BehavioralAnom │
│ Severity: High       │
│ IP: 192.168.1.1      │
│ Time: 2024-01-15...  │
│                      │
│ Route to:            │
│ - Slack ✓            │
│ - Email ✓            │
│ - PagerDuty (if >0.9)│
└──────────────────────┘
```

---

## Scaling Architecture

```
┌──────────────────────────────────────────────────────────────┐
│                     Load Balancer                             │
│                     (Nginx / HAProxy)                         │
└───────────┬──────────────┬──────────────┬────────────────────┘
            │              │              │
       ┌────▼──┐      ┌────▼──┐     ┌────▼──┐
       │API#1  │      │API#2  │     │API#3  │
       │:8080  │      │:8080  │     │:8080  │
       └────┬──┘      └────┬──┘     └────┬──┘
            │              │              │
            └──────────────┼──────────────┘
                           │
                    ┌──────▼───────┐
                    │ Redis Cluster│
                    │ (Shared State)
                    │              │
                    │ - Key: IP    │
                    │ - Value:     │
                    │   Count,Time │
                    │              │
                    │ Replication: │
                    │ Master/Slave │
                    └──────────────┘

Each instance maintains:
- Local cache of rate limits
- Local behavior history
- Local alert queue

Redis maintains:
- Distributed counter state
- Master rate limit state
- Fallback data
```

---

## Monitoring and Observability

```
┌─────────────────────────────────────────────────────────┐
│          Rate Limiter Instance                          │
│  ┌────────────────────────────────────────────────────┐ │
│  │ Metrics Collection                                 │ │
│  │  - Total requests                                 │ │
│  │  - Blocked requests                               │ │
│  │  - Unique IPs                                     │ │
│  │  - Violation rate                                 │ │
│  │  - Anomalies detected                             │ │
│  │  - System load %                                  │ │
│  │  - Alert count by severity                        │ │
│  └────────┬───────────────────────────────────────────┘ │
└───────────┼────────────────────────────────────────────┘
            │
      ┌─────▼─────┐
      │ Prometheus│ (Scrapes every 15s)
      │ Exporter  │
      └─────┬─────┘
            │
            ▼
      ┌──────────────┐
      │  Prometheus  │
      │  (Time-series│
      │   database)  │
      └──────┬───────┘
             │
      ┌──────┴──────┐
      │             │
      ▼             ▼
  ┌────────┐   ┌─────────┐
  │Grafana │   │ Alerting│
  │Dashboard   │ Rules   │
  │           │         │
  │ - Charts  │ - Fire  │
  │ - Tables  │   alerts│
  │ - Status  │ - Webhook
  └────────┘   │ calls  │
                └─────────┘
                     │
      ┌──────────────┼──────────────┐
      │              │              │
      ▼              ▼              ▼
   ┌────┐       ┌────────┐    ┌──────────┐
   │Page│       │  Slack │    │ Webhook  │
   │Duty│       │ Channel│    │ Endpoint │
   │   │        │        │    │          │
   │   │        │  #sec- │    │ Custom   │
   │   │        │  urity │    │ system   │
   └────┘       └────────┘    └──────────┘
```

---

## Decision Tree: Rate Limiting Strategy

```
                     HTTP Request
                          │
                    ┌─────▼─────┐
                    │  Extract   │
                    │  Client IP │
                    └─────┬─────┘
                          │
                    ┌─────▼─────────┐
                    │ IP in list?   │
                    └─────┬─────┬───┘
                      YES │     │ NO
                        ┌─┴────┴──┐
                        │          │
                   ┌────▼──┐  ┌────▼──────┐
                   │WHITE  │  │ Blacklist?│
                   │LIST?  │  └────┬──────┘
                   │       │   YES │
                   │ PASS  │  ┌────▼──┐
                   └───────┘  │REJECT │
                              │(403)  │
                              └───────┘
                    
                    │ (from WHITE)
                    │
                   NO├─► Get user tier
                    │   │
                    │   ├─► Free: 1K/min
                    │   ├─► Auth: 2K/min
                    │   └─► Premium: 10K/min
                    │
                    ├─► Check Redis counter
                    │
                    ├─► Within limit?
                    │
                   YES└─► Record request
                        │
                        ├─► Analyze behavior
                        │   - Error rate?
                        │   - Burst?
                        │   - Diversity?
                        │
                        └─► Check load
                            └─► Pass to handler

                    NO ├─► Record violation
                        │
                        ├─► Generate alert
                        │
                        └─► Return 429
```

---

## Component Dependencies

```
ddos_protection.rs
  ├─ Depends on: rate_limiting.rs
  ├─ Depends on: config.rs
  └─ Used by: middleware.rs

rate_limiting.rs
  ├─ No internal dependencies
  └─ Used by: ddos_protection.rs, monitoring.rs

distributed_limiting.rs
  ├─ Depends on: (Redis client - external)
  └─ Used by: ddos_protection.rs

monitoring.rs
  ├─ Depends on: rate_limiting.rs
  └─ Used by: handlers.rs

middleware.rs
  ├─ Depends on: ddos_protection.rs
  ├─ Depends on: config.rs
  └─ Used by: main.rs

handlers.rs
  ├─ Depends on: monitoring.rs
  ├─ Depends on: models.rs
  └─ Used by: main.rs (router)
```

---

This architecture provides:
- **Scalability:** Horizontal scaling with shared Redis state
- **Reliability:** Fallback to in-memory if Redis unavailable
- **Performance:** <1ms latency per check
- **Observability:** Comprehensive metrics and alerting
- **Security:** Multi-layered DDoS protection
