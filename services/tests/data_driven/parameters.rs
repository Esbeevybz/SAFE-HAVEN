/// Parameter types and utilities for data-driven testing.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;

/// Represents a single test parameter with metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TestParameter {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    IpAddress(String),
    Duration(u64), // in milliseconds
    Custom(String),
}

impl TestParameter {
    pub fn as_string(&self) -> Option<String> {
        match self {
            TestParameter::String(s) => Some(s.clone()),
            TestParameter::Custom(s) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            TestParameter::Integer(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            TestParameter::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            TestParameter::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_ip_address(&self) -> Option<IpAddr> {
        match self {
            TestParameter::IpAddress(ip) => ip.parse().ok(),
            _ => None,
        }
    }

    pub fn as_duration_ms(&self) -> Option<u64> {
        match self {
            TestParameter::Duration(d) => Some(*d),
            _ => None,
        }
    }
}

/// A set of parameters for a single test case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterSet {
    pub id: String,
    pub description: String,
    pub parameters: HashMap<String, TestParameter>,
    pub expected_behavior: String,
    pub is_edge_case: bool,
}

impl ParameterSet {
    /// Create a new parameter set.
    pub fn new(id: String, description: String) -> Self {
        Self {
            id,
            description,
            parameters: HashMap::new(),
            expected_behavior: String::new(),
            is_edge_case: false,
        }
    }

    /// Add a parameter to the set.
    pub fn with_param(mut self, key: String, value: TestParameter) -> Self {
        self.parameters.insert(key, value);
        self
    }

    /// Set the expected behavior description.
    pub fn with_expected_behavior(mut self, behavior: String) -> Self {
        self.expected_behavior = behavior;
        self
    }

    /// Mark this as an edge case.
    pub fn as_edge_case(mut self) -> Self {
        self.is_edge_case = true;
        self
    }

    /// Get a parameter by key.
    pub fn get(&self, key: &str) -> Option<&TestParameter> {
        self.parameters.get(key)
    }

    /// Get a parameter as a string.
    pub fn get_string(&self, key: &str) -> Option<String> {
        self.parameters.get(key).and_then(|p| p.as_string())
    }

    /// Get a parameter as an integer.
    pub fn get_integer(&self, key: &str) -> Option<i64> {
        self.parameters.get(key).and_then(|p| p.as_integer())
    }

    /// Get a parameter as a float.
    pub fn get_float(&self, key: &str) -> Option<f64> {
        self.parameters.get(key).and_then(|p| p.as_float())
    }

    /// Get a parameter as a boolean.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.parameters.get(key).and_then(|p| p.as_bool())
    }

    /// Validate the parameter set has required keys.
    pub fn validate_required_keys(&self, required: &[&str]) -> Result<(), String> {
        for key in required {
            if !self.parameters.contains_key(*key) {
                return Err(format!("Missing required parameter: {}", key));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parameter_string_conversion() {
        let param = TestParameter::String("test".to_string());
        assert_eq!(param.as_string(), Some("test".to_string()));
    }

    #[test]
    fn test_parameter_integer_conversion() {
        let param = TestParameter::Integer(42);
        assert_eq!(param.as_integer(), Some(42));
    }

    #[test]
    fn test_parameter_set_creation() {
        let set = ParameterSet::new("test-1".to_string(), "Test case".to_string())
            .with_param("count".to_string(), TestParameter::Integer(10))
            .with_param("enabled".to_string(), TestParameter::Boolean(true));

        assert_eq!(set.get_integer("count"), Some(10));
        assert_eq!(set.get_bool("enabled"), Some(true));
    }

    #[test]
    fn test_parameter_set_validation() {
        let set = ParameterSet::new("test-1".to_string(), "Test case".to_string())
            .with_param("count".to_string(), TestParameter::Integer(10));

        assert!(set.validate_required_keys(&["count"]).is_ok());
        assert!(set.validate_required_keys(&["count", "missing"]).is_err());
    }
}
