/// Rate limiting implementation.

use crate::config::{
    BehavioralLimitConfig, DdosMitigationConfig, GracefulDegradationConfig,
    IpRateLimitConfig,
};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct RateLimiter {
    pub(crate) ip_config: IpRateLimitConfig,
    behavioral_config: BehavioralLimitConfig,
    ddos_config: DdosMitigationConfig,
    degradation_config: GracefulDegradationConfig,
    
    ip_entries: Mutex<HashMap<IpAddr, (Instant, u32)>>,
    system_load: Mutex<f64>,
}

impl RateLimiter {
    pub fn new(
        ip_config: IpRateLimitConfig,
        behavioral_config: BehavioralLimitConfig,
        ddos_config: DdosMitigationConfig,
        degradation_config: GracefulDegradationConfig,
    ) -> Self {
        Self {
            ip_config,
            behavioral_config,
            ddos_config,
            degradation_config,
            ip_entries: Mutex::new(HashMap::new()),
            system_load: Mutex::new(0.0),
        }
    }

    pub fn check_limit(
        &self,
        ip: IpAddr,
        limit: u32,
    ) -> Result<u32, String> {
        // Check whitelist
        if self.is_whitelisted(ip) {
            return Ok(limit);
        }

        // Check blacklist
        if self.is_blacklisted(ip) {
            return Err("IP is blacklisted".to_string());
        }

        let mut entries = self.ip_entries.lock().unwrap();
        let now = Instant::now();
        let entry = entries.entry(ip).or_insert((now, 0));

        if now.duration_since(entry.0) >= self.ip_config.window_duration {
            *entry = (now, 0);
        }

        if entry.1 >= limit {
            return Err("Rate limit exceeded".to_string());
        }

        entry.1 += 1;
        Ok(limit - entry.1)
    }

    pub fn is_whitelisted(&self, ip: IpAddr) -> bool {
        self.ddos_config.whitelisted_ips.iter().any(|w| {
            w.parse::<IpAddr>()
                .map(|parsed| parsed == ip)
                .unwrap_or(false)
        })
    }

    pub fn is_blacklisted(&self, ip: IpAddr) -> bool {
        self.ddos_config.blacklisted_ranges.iter().any(|range| {
            ip.to_string().starts_with(range.trim_end_matches("/24").trim_end_matches("/16"))
        })
    }

    pub fn set_system_load(&self, percentage: f64) {
        let mut load = self.system_load.lock().unwrap();
        *load = percentage.clamp(0.0, 100.0);
    }

    pub fn get_system_load(&self) -> f64 {
        *self.system_load.lock().unwrap()
    }

    pub fn should_prioritize(&self, endpoint: &str) -> bool {
        if !self.degradation_config.enable_priority_queue {
            return false;
        }

        let load = self.get_system_load();
        if load < self.degradation_config.degradation_threshold as f64 {
            return false;
        }

        self.degradation_config
            .critical_endpoints
            .iter()
            .any(|e| endpoint.ends_with(e) || endpoint.contains(e))
    }
}
