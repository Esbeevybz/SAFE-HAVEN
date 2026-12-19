/// Helper utilities for property-based testing.
///
/// This module provides common utilities and fixtures used across property tests.

use proptest::prelude::*;
use std::sync::Arc;

use crate::rate_limit::RateLimiter;

/// Create a standard RateLimiter instance for testing.
pub fn default_limiter() -> Arc<RateLimiter> {
    Arc::new(RateLimiter::new(
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ))
}

/// Helper to verify an operation completes without panicking.
pub fn should_not_panic<F: FnOnce() -> R, R>(f: F) -> R {
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_limiter_creation() {
        let limiter = default_limiter();
        assert_eq!(limiter.get_system_load(), 0.0);
    }
}
