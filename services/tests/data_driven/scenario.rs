/// Scenario execution framework for data-driven tests.

use super::parameters::ParameterSet;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Represents a test scenario with associated parameter set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    pub parameters: ParameterSet,
    pub timeout_ms: u64,
}

impl Scenario {
    pub fn new(id: String, name: String, parameters: ParameterSet) -> Self {
        Self {
            id,
            name,
            parameters,
            timeout_ms: 5000, // Default 5 second timeout
        }
    }

    pub fn with_timeout(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }
}

/// Result of executing a single scenario.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioResult {
    pub scenario_id: String,
    pub scenario_name: String,
    pub passed: bool,
    pub error_message: Option<String>,
    pub duration_ms: u64,
    pub assertions_passed: usize,
    pub assertions_failed: usize,
    pub metadata: std::collections::HashMap<String, String>,
}

impl ScenarioResult {
    pub fn success(scenario_id: String, scenario_name: String, duration_ms: u64) -> Self {
        Self {
            scenario_id,
            scenario_name,
            passed: true,
            error_message: None,
            duration_ms,
            assertions_passed: 1,
            assertions_failed: 0,
            metadata: std::collections::HashMap::new(),
        }
    }

    pub fn failure(
        scenario_id: String,
        scenario_name: String,
        error_message: String,
        duration_ms: u64,
    ) -> Self {
        Self {
            scenario_id,
            scenario_name,
            passed: false,
            error_message: Some(error_message),
            duration_ms,
            assertions_passed: 0,
            assertions_failed: 1,
            metadata: std::collections::HashMap::new(),
        }
    }

    pub fn with_assertions(
        mut self,
        passed: usize,
        failed: usize,
    ) -> Self {
        self.assertions_passed = passed;
        self.assertions_failed = failed;
        self
    }

    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }
}

/// Executor for scenarios with timing and error handling.
pub struct ScenarioRunner;

impl ScenarioRunner {
    /// Run a scenario with a closure and measure execution time.
    pub fn run<F>(scenario: &Scenario, test_fn: F) -> ScenarioResult
    where
        F: FnOnce(&Scenario) -> Result<(), String>,
    {
        let start = Instant::now();
        
        match test_fn(scenario) {
            Ok(()) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                ScenarioResult::success(
                    scenario.id.clone(),
                    scenario.name.clone(),
                    duration_ms,
                )
            }
            Err(err) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                ScenarioResult::failure(
                    scenario.id.clone(),
                    scenario.name.clone(),
                    err,
                    duration_ms,
                )
            }
        }
    }

    /// Run a scenario with timeout checking.
    pub fn run_with_timeout<F>(scenario: &Scenario, test_fn: F) -> ScenarioResult
    where
        F: FnOnce(&Scenario) -> Result<(), String>,
    {
        let start = Instant::now();
        let timeout = Duration::from_millis(scenario.timeout_ms);

        match test_fn(scenario) {
            Ok(()) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                
                if start.elapsed() > timeout {
                    ScenarioResult::failure(
                        scenario.id.clone(),
                        scenario.name.clone(),
                        format!("Scenario execution exceeded timeout of {}ms", scenario.timeout_ms),
                        duration_ms,
                    )
                } else {
                    ScenarioResult::success(
                        scenario.id.clone(),
                        scenario.name.clone(),
                        duration_ms,
                    )
                }
            }
            Err(err) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                ScenarioResult::failure(
                    scenario.id.clone(),
                    scenario.name.clone(),
                    err,
                    duration_ms,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_driven::parameters::ParameterSet;

    #[test]
    fn test_scenario_creation() {
        let params = ParameterSet::new("params-1".to_string(), "Test params".to_string());
        let scenario = Scenario::new("test-1".to_string(), "Test scenario".to_string(), params);

        assert_eq!(scenario.id, "test-1");
        assert_eq!(scenario.timeout_ms, 5000);
    }

    #[test]
    fn test_scenario_result_success() {
        let result = ScenarioResult::success("test-1".to_string(), "Test".to_string(), 100);
        assert!(result.passed);
        assert_eq!(result.duration_ms, 100);
    }

    #[test]
    fn test_scenario_result_failure() {
        let result = ScenarioResult::failure(
            "test-1".to_string(),
            "Test".to_string(),
            "Test failed".to_string(),
            150,
        );
        assert!(!result.passed);
        assert_eq!(result.error_message, Some("Test failed".to_string()));
    }

    #[test]
    fn test_scenario_runner_success() {
        let params = ParameterSet::new("params-1".to_string(), "Test params".to_string());
        let scenario = Scenario::new("test-1".to_string(), "Test scenario".to_string(), params);

        let result = ScenarioRunner::run(&scenario, |_| Ok(()));
        assert!(result.passed);
    }

    #[test]
    fn test_scenario_runner_failure() {
        let params = ParameterSet::new("params-1".to_string(), "Test params".to_string());
        let scenario = Scenario::new("test-1".to_string(), "Test scenario".to_string(), params);

        let result = ScenarioRunner::run(&scenario, |_| Err("Test error".to_string()));
        assert!(!result.passed);
    }
}
