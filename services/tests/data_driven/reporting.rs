/// Test reporting and aggregation for parameterized tests.

use super::scenario::ScenarioResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Report for a single scenario execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioReport {
    pub timestamp: String,
    pub scenario_id: String,
    pub scenario_name: String,
    pub passed: bool,
    pub error_message: Option<String>,
    pub duration_ms: u64,
    pub assertions_passed: usize,
    pub assertions_failed: usize,
    pub is_edge_case: bool,
    pub metadata: HashMap<String, String>,
}

impl From<ScenarioResult> for ScenarioReport {
    fn from(result: ScenarioResult) -> Self {
        Self {
            timestamp: chrono::Local::now().to_rfc3339(),
            scenario_id: result.scenario_id,
            scenario_name: result.scenario_name,
            passed: result.passed,
            error_message: result.error_message,
            duration_ms: result.duration_ms,
            assertions_passed: result.assertions_passed,
            assertions_failed: result.assertions_failed,
            is_edge_case: false,
            metadata: result.metadata,
        }
    }
}

impl ScenarioReport {
    pub fn mark_edge_case(mut self) -> Self {
        self.is_edge_case = true;
        self
    }
}

/// Aggregated report for multiple scenario executions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregatedReport {
    pub total_scenarios: usize,
    pub passed_scenarios: usize,
    pub failed_scenarios: usize,
    pub total_duration_ms: u64,
    pub average_duration_ms: f64,
    pub total_assertions: usize,
    pub passed_assertions: usize,
    pub failed_assertions: usize,
    pub edge_cases_found: usize,
    pub pass_rate_percent: f64,
    pub scenarios: Vec<ScenarioReport>,
}

impl AggregatedReport {
    pub fn new() -> Self {
        Self {
            total_scenarios: 0,
            passed_scenarios: 0,
            failed_scenarios: 0,
            total_duration_ms: 0,
            average_duration_ms: 0.0,
            total_assertions: 0,
            passed_assertions: 0,
            failed_assertions: 0,
            edge_cases_found: 0,
            pass_rate_percent: 0.0,
            scenarios: Vec::new(),
        }
    }

    pub fn add_scenario(&mut self, scenario: ScenarioReport) {
        if scenario.passed {
            self.passed_scenarios += 1;
            self.passed_assertions += scenario.assertions_passed;
        } else {
            self.failed_scenarios += 1;
            self.failed_assertions += scenario.assertions_failed;
        }

        if scenario.is_edge_case {
            self.edge_cases_found += 1;
        }

        self.total_scenarios += 1;
        self.total_duration_ms += scenario.duration_ms;
        self.total_assertions += scenario.assertions_passed + scenario.assertions_failed;
        self.scenarios.push(scenario);

        // Update statistics
        self.update_statistics();
    }

    fn update_statistics(&mut self) {
        if self.total_scenarios > 0 {
            self.average_duration_ms = self.total_duration_ms as f64 / self.total_scenarios as f64;
            self.pass_rate_percent =
                (self.passed_scenarios as f64 / self.total_scenarios as f64) * 100.0;
        }
    }

    /// Get scenarios grouped by pass/fail status.
    pub fn get_failed_scenarios(&self) -> Vec<&ScenarioReport> {
        self.scenarios.iter().filter(|s| !s.passed).collect()
    }

    pub fn get_passed_scenarios(&self) -> Vec<&ScenarioReport> {
        self.scenarios.iter().filter(|s| s.passed).collect()
    }

    pub fn get_edge_case_scenarios(&self) -> Vec<&ScenarioReport> {
        self.scenarios.iter().filter(|s| s.is_edge_case).collect()
    }

    /// Generate a summary report as a string.
    pub fn generate_summary(&self) -> String {
        format!(
            r#"
=============== PARAMETERIZED TEST SUMMARY ===============
Total Scenarios:        {}
Passed:                 {} ({:.1}%)
Failed:                 {}
Total Duration:         {}ms
Average Duration:       {:.2}ms

Assertions:
  Total:                {}
  Passed:               {}
  Failed:               {}

Edge Cases Found:       {}

Performance:
  Total execution < 5m: {}
  Average < 50ms:       {}

===========================================================
"#,
            self.total_scenarios,
            self.passed_scenarios,
            self.pass_rate_percent,
            self.failed_scenarios,
            self.total_duration_ms,
            self.average_duration_ms,
            self.total_assertions,
            self.passed_assertions,
            self.failed_assertions,
            self.edge_cases_found,
            if self.total_duration_ms < 300_000 { "✓" } else { "✗" },
            if self.average_duration_ms < 50.0 { "✓" } else { "✗" }
        )
    }

    /// Generate detailed failure report.
    pub fn generate_failure_report(&self) -> String {
        let mut report = String::from("FAILED SCENARIOS:\n");
        for scenario in self.get_failed_scenarios() {
            report.push_str(&format!(
                "\n[{}] {}\n  Error: {}\n  Duration: {}ms\n",
                scenario.scenario_id,
                scenario.scenario_name,
                scenario.error_message.as_deref().unwrap_or("Unknown error"),
                scenario.duration_ms
            ));
        }
        report
    }
}

impl Default for AggregatedReport {
    fn default() -> Self {
        Self::new()
    }
}

/// Report aggregator for collecting and analyzing results.
pub struct ReportAggregator {
    reports: Vec<ScenarioReport>,
}

impl ReportAggregator {
    pub fn new() -> Self {
        Self {
            reports: Vec::new(),
        }
    }

    pub fn add_result(&mut self, result: ScenarioResult, is_edge_case: bool) {
        let mut report = ScenarioReport::from(result);
        if is_edge_case {
            report = report.mark_edge_case();
        }
        self.reports.push(report);
    }

    pub fn aggregate(self) -> AggregatedReport {
        let mut report = AggregatedReport::new();
        for scenario in self.reports {
            report.add_scenario(scenario);
        }
        report
    }

    pub fn get_reports(&self) -> &[ScenarioReport] {
        &self.reports
    }
}

impl Default for ReportAggregator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scenario_report_creation() {
        let report = ScenarioReport {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            scenario_id: "test-1".to_string(),
            scenario_name: "Test scenario".to_string(),
            passed: true,
            error_message: None,
            duration_ms: 100,
            assertions_passed: 5,
            assertions_failed: 0,
            is_edge_case: false,
            metadata: std::collections::HashMap::new(),
        };

        assert!(report.passed);
        assert_eq!(report.duration_ms, 100);
    }

    #[test]
    fn test_aggregated_report_creation() {
        let mut report = AggregatedReport::new();
        let scenario = ScenarioReport {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            scenario_id: "test-1".to_string(),
            scenario_name: "Test scenario".to_string(),
            passed: true,
            error_message: None,
            duration_ms: 100,
            assertions_passed: 5,
            assertions_failed: 0,
            is_edge_case: false,
            metadata: std::collections::HashMap::new(),
        };

        report.add_scenario(scenario);

        assert_eq!(report.total_scenarios, 1);
        assert_eq!(report.passed_scenarios, 1);
        assert_eq!(report.pass_rate_percent, 100.0);
    }

    #[test]
    fn test_report_aggregator() {
        let aggregator = ReportAggregator::new();

        // This would normally use ScenarioResult, but we'll test the aggregator flow
        assert_eq!(aggregator.get_reports().len(), 0);

        let agg_report = aggregator.aggregate();
        assert_eq!(agg_report.total_scenarios, 0);
    }
}
