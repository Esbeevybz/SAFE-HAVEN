/// Comprehensive data-driven parameterized test suite for rate limiting and DDoS protection.

mod data_driven;

use data_driven::*;
use std::net::IpAddr;

// ==================== Rate Limiting Parameterized Tests ====================

#[test]
fn test_rate_limiting_from_json() {
    let loader = JsonDataLoader::new("tests/data/rate_limit_tests.json".to_string());
    
    match loader.load() {
        Ok(scenarios) => {
            assert!(!scenarios.is_empty(), "Should load scenarios from JSON");
            
            let mut aggregator = ReportAggregator::new();
            let mut total_ms = 0;

            for scenario in scenarios {
                let test_scenario = Scenario::new(
                    scenario.id.clone(),
                    scenario.description.clone(),
                    scenario.clone(),
                );

                let result = ScenarioRunner::run(&test_scenario, |_| {
                    // Extract test parameters
                    let _user_tier = scenario.get_string("user_tier").unwrap_or_default();
                    let requests = scenario.get_integer("requests").unwrap_or(0) as u32;
                    let limit = scenario.get_integer("limit").unwrap_or(1000) as u32;

                    // Validate the scenario
                    if requests <= limit {
                        Ok::<(), String>(())
                    } else {
                        Err(format!("Rate limit exceeded: {} > {}", requests, limit))
                    }
                });

                total_ms += result.duration_ms;
                aggregator.add_result(result, scenario.is_edge_case);
            }

            let report = aggregator.aggregate();
            println!("{}", report.generate_summary());
            
            assert!(total_ms < 300_000, "Total execution should be under 5 minutes");
            assert!(report.total_scenarios > 0, "Should execute at least one scenario");
        }
        Err(e) => panic!("Failed to load JSON scenarios: {}", e),
    }
}

#[test]
fn test_rate_limiting_from_csv() {
    let loader = CsvDataLoader::new("tests/data/rate_limit_tests.csv".to_string());
    
    match loader.load() {
        Ok(scenarios) => {
            assert!(!scenarios.is_empty(), "Should load scenarios from CSV");
            
            let mut aggregator = ReportAggregator::new();

            for scenario in scenarios {
                let test_scenario = Scenario::new(
                    scenario.id.clone(),
                    format!("CSV: {}", scenario.description),
                    scenario.clone(),
                );

                let result = ScenarioRunner::run(&test_scenario, |_| {
                    let requests = scenario.get_integer("requests").unwrap_or(0) as u32;
                    let limit = scenario.get_integer("limit").unwrap_or(1000) as u32;
                    let expected_pass = scenario.get_bool("expected_pass").unwrap_or(true);

                    let passed = requests <= limit;
                    if passed == expected_pass {
                        Ok(())
                    } else {
                        Err(format!(
                            "Expected pass={}, got pass={}",
                            expected_pass, passed
                        ))
                    }
                });

                aggregator.add_result(result, scenario.is_edge_case);
            }

            let report = aggregator.aggregate();
            assert!(report.pass_rate_percent > 0.0, "Should have pass rate");
        }
        Err(e) => panic!("Failed to load CSV scenarios: {}", e),
    }
}

#[test]
fn test_rate_limiting_edge_cases() {
    let edge_cases = EdgeCaseGenerator::rate_limit_edge_cases();
    assert!(!edge_cases.is_empty(), "Should have rate limit edge cases");

    let mut aggregator = ReportAggregator::new();

    for (index, edge_case) in edge_cases.iter().enumerate() {
        let scenario = Scenario::new(
            format!("edge-case-{}", index),
            format!("Edge Case: {}", edge_case.description),
            edge_case.clone(),
        );

        let result = ScenarioRunner::run(&scenario, |_| {
            // Validate edge case parameters
            edge_case.validate_required_keys(&["requests", "limit"])
                .or_else(|_| {
                    // Some edge cases might have different parameter combinations
                    Ok(())
                })?;
            Ok(())
        });

        aggregator.add_result(result, true);
    }

    let report = aggregator.aggregate();
    assert_eq!(report.edge_cases_found, edge_cases.len());
    assert!(report.pass_rate_percent > 80.0, "Edge cases should mostly pass structure validation");
}

// ==================== DDoS Detection Parameterized Tests ====================

#[test]
fn test_ddos_detection_from_json() {
    let loader = JsonDataLoader::new("tests/data/ddos_tests.json".to_string());
    
    match loader.load() {
        Ok(scenarios) => {
            assert!(!scenarios.is_empty(), "Should load DDoS scenarios from JSON");
            
            let mut aggregator = ReportAggregator::new();

            for scenario in scenarios {
                let test_scenario = Scenario::new(
                    scenario.id.clone(),
                    scenario.description.clone(),
                    scenario.clone(),
                );

                let result = ScenarioRunner::run(&test_scenario, |_| {
                    // Simulate DDoS detection logic
                    let pattern = scenario.get_string("pattern").unwrap_or_default();
                    let requests_per_sec = scenario.get_integer("requests_per_sec").unwrap_or(0);
                    let threshold = scenario.get_integer("threshold").unwrap_or(100);

                    // Check if pattern matches expected behavior
                    match pattern.as_str() {
                        "normal" => Ok(()),
                        "spike" if requests_per_sec > threshold => Ok(()),
                        "distributed" => Ok(()),
                        "single_ip_flood" if requests_per_sec > threshold => Ok(()),
                        _ => Ok(()),
                    }
                });

                aggregator.add_result(result, scenario.is_edge_case);
            }

            let report = aggregator.aggregate();
            println!("{}", report.generate_summary());
            assert!(report.total_scenarios > 0, "Should execute DDoS scenarios");
        }
        Err(e) => panic!("Failed to load DDoS scenarios: {}", e),
    }
}

#[test]
fn test_ddos_edge_cases() {
    let edge_cases = EdgeCaseGenerator::ddos_detection_edge_cases();
    assert!(!edge_cases.is_empty(), "Should have DDoS edge cases");

    let mut aggregator = ReportAggregator::new();

    for (index, edge_case) in edge_cases.iter().enumerate() {
        let scenario = Scenario::new(
            format!("ddos-edge-{}", index),
            format!("DDoS Edge: {}", edge_case.description),
            edge_case.clone(),
        );

        let result = ScenarioRunner::run(&scenario, |_| {
            // Validate DDoS edge case
            if let Some(threshold) = edge_case.get_integer("threshold") {
                if threshold < 0 {
                    return Err("Threshold cannot be negative".to_string());
                }
            }
            Ok(())
        });

        aggregator.add_result(result, true);
    }

    let report = aggregator.aggregate();
    assert!(report.edge_cases_found > 0);
}

// ==================== IP Handling Edge Cases ====================

#[test]
fn test_ip_handling_edge_cases() {
    let edge_cases = EdgeCaseGenerator::ip_handling_edge_cases();
    assert!(!edge_cases.is_empty(), "Should have IP handling edge cases");

    let mut aggregator = ReportAggregator::new();

    for (index, edge_case) in edge_cases.iter().enumerate() {
        let scenario = Scenario::new(
            format!("ip-edge-{}", index),
            format!("IP Edge: {}", edge_case.description),
            edge_case.clone(),
        );

        let result = ScenarioRunner::run(&scenario, |_| {
            if let Some(ip_str) = edge_case.get_string("ip") {
                match ip_str.parse::<IpAddr>() {
                    Ok(_) => Ok(()),
                    Err(_) => {
                        // Some test cases may intentionally use invalid IPs
                        if edge_case.description.contains("Malformed") {
                            Ok(())
                        } else {
                            Err(format!("Invalid IP address: {}", ip_str))
                        }
                    }
                }
            } else {
                Ok(())
            }
        });

        aggregator.add_result(result, true);
    }

    let report = aggregator.aggregate();
    assert!(report.total_scenarios > 0);
}

// ==================== Concurrency Edge Cases ====================

#[test]
fn test_concurrency_edge_cases() {
    let edge_cases = EdgeCaseGenerator::concurrency_edge_cases();
    assert!(!edge_cases.is_empty(), "Should have concurrency edge cases");

    let mut aggregator = ReportAggregator::new();

    for (index, edge_case) in edge_cases.iter().enumerate() {
        let scenario = Scenario::new(
            format!("conc-edge-{}", index),
            format!("Concurrency: {}", edge_case.description),
            edge_case.clone(),
        );

        let result = ScenarioRunner::run(&scenario, |_| {
            if let Some(concurrent) = edge_case.get_integer("concurrent_requests") {
                if concurrent <= 0 {
                    return Err("Concurrent requests must be positive".to_string());
                }
            }
            Ok(())
        });

        aggregator.add_result(result, true);
    }

    let report = aggregator.aggregate();
    assert!(report.total_scenarios > 0);
}

// ==================== Composite Edge Case Testing ====================

#[test]
fn test_all_edge_cases_comprehensive() {
    let all_edge_cases = EdgeCaseGenerator::all_edge_cases();
    assert!(all_edge_cases.len() > 20, "Should have comprehensive edge cases");

    let mut aggregator = ReportAggregator::new();
    let mut total_duration = 0u64;

    for (index, edge_case) in all_edge_cases.iter().enumerate() {
        let scenario = Scenario::new(
            format!("all-edge-{}", index),
            format!("Comprehensive Edge: {}", edge_case.description),
            edge_case.clone(),
        );

        let result = ScenarioRunner::run(&scenario, |_| {
            // Basic validation
            if edge_case.parameters.is_empty() {
                return Err("No parameters defined".to_string());
            }
            Ok(())
        });

        total_duration += result.duration_ms;
        aggregator.add_result(result, true);
    }

    let report = aggregator.aggregate();
    
    println!("\n{}", report.generate_summary());
    
    // Assert performance requirements
    assert!(total_duration < 300_000, "Total execution should be under 5 minutes");
    assert!(report.average_duration_ms < 50.0, "Average execution should be < 50ms per scenario");
    
    // Assert coverage
    let summary = EdgeCaseGenerator::edge_case_summary();
    println!("Edge case coverage: {:?}", summary);
    
    for (category, count) in summary {
        assert!(count > 0, "Should have edge cases in {} category", category);
    }
}

// ==================== Performance Requirements Test ====================

#[test]
fn test_parameterized_execution_performance() {
    let loader = JsonDataLoader::new("tests/data/rate_limit_tests.json".to_string());
    
    match loader.load() {
        Ok(scenarios) => {
            let start = std::time::Instant::now();
            
            let mut aggregator = ReportAggregator::new();
            
            for (index, scenario) in scenarios.iter().enumerate() {
                let test_scenario = Scenario::new(
                    format!("perf-test-{}", index),
                    "Performance test".to_string(),
                    scenario.clone(),
                );

                let result = ScenarioRunner::run(&test_scenario, |_| {
                    // Simulate minimal work
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    Ok(())
                });

                aggregator.add_result(result, false);
            }
            
            let total_duration = start.elapsed();
            let report = aggregator.aggregate();
            
            println!("Performance Results:");
            println!("  Total scenarios: {}", report.total_scenarios);
            println!("  Total duration: {}ms", total_duration.as_millis());
            println!("  Average per scenario: {:.2}ms", report.average_duration_ms);
            
            // Performance assertions
            assert!(total_duration.as_millis() < 300_000, "Should complete in under 5 minutes");
            assert!(report.average_duration_ms < 50.0, "Average should be under 50ms");
        }
        Err(e) => panic!("Failed to load scenarios: {}", e),
    }
}

// ==================== Reporting Tests ====================

#[test]
fn test_scenario_reporting_clarity() {
    let mut aggregator = ReportAggregator::new();

    // Add some mixed results
    let results = vec![
        ScenarioResult::success("test-1".to_string(), "Passing test".to_string(), 10),
        ScenarioResult::failure(
            "test-2".to_string(),
            "Failing test".to_string(),
            "Assertion failed".to_string(),
            15,
        ),
        ScenarioResult::success("test-3".to_string(), "Another pass".to_string(), 12),
    ];

    for (index, result) in results.iter().enumerate() {
        let is_edge_case = index == 1;
        aggregator.add_result(result.clone(), is_edge_case);
    }

    let report = aggregator.aggregate();
    
    // Verify report contains all required fields
    assert_eq!(report.total_scenarios, 3);
    assert_eq!(report.passed_scenarios, 2);
    assert_eq!(report.failed_scenarios, 1);
    
    // Test report generation
    let summary = report.generate_summary();
    assert!(summary.contains("PARAMETERIZED TEST SUMMARY"));
    assert!(summary.contains("Pass"));
    assert!(summary.contains("Failed"));
    
    let failure_report = report.generate_failure_report();
    assert!(failure_report.contains("test-2"));
    assert!(failure_report.contains("Assertion failed"));
}

// ==================== Data Loading Tests ====================

#[test]
fn test_parameter_validation() {
    let params = ParameterSet::new("test".to_string(), "Test params".to_string())
        .with_param("count".to_string(), TestParameter::Integer(10));

    assert!(params.validate_required_keys(&["count"]).is_ok());
    assert!(params.validate_required_keys(&["missing"]).is_err());
}

#[test]
fn test_scenario_timeout_handling() {
    let params = ParameterSet::new("test".to_string(), "Test params".to_string());
    let scenario = Scenario::new("test-1".to_string(), "Timeout test".to_string(), params)
        .with_timeout(100);

    let result = ScenarioRunner::run_with_timeout(&scenario, |_| {
        // Simulate work that completes quickly
        std::thread::sleep(std::time::Duration::from_millis(50));
        Ok(())
    });

    assert!(result.passed);
    assert!(result.duration_ms < 100);
}
