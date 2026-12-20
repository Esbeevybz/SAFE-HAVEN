# Data-Driven Testing Framework

## Module Overview

This framework provides a complete parameterized testing system for data-driven test scenarios.

### Core Modules

- **`parameters.rs`**: Type definitions for test parameters and parameter sets
- **`scenario.rs`**: Scenario execution engine with timing and error handling
- **`reporting.rs`**: Test result aggregation and reporting
- **`edge_cases.rs`**: Automated edge case parameter generation
- **`loaders.rs`**: Data source loaders (JSON, CSV, in-memory)

## Quick Example

```rust
use data_driven::*;

#[test]
fn my_parameterized_test() {
    // Load scenarios from JSON
    let loader = JsonDataLoader::new("tests/data/scenarios.json".to_string());
    let scenarios = loader.load().unwrap();
    
    let mut aggregator = ReportAggregator::new();
    
    for scenario in scenarios {
        // Create a test scenario
        let test_scenario = Scenario::new(
            scenario.id.clone(),
            scenario.description.clone(),
            scenario.clone(),
        );
        
        // Run the scenario with your test logic
        let result = ScenarioRunner::run(&test_scenario, |s| {
            // Extract parameters
            let count = s.parameters.get_integer("count")?;
            
            // Your test logic here
            if count > 100 {
                Err("Count too high".to_string())
            } else {
                Ok(())
            }
        });
        
        // Collect results
        aggregator.add_result(result, scenario.is_edge_case);
    }
    
    // Generate report
    let report = aggregator.aggregate();
    println!("{}", report.generate_summary());
    
    assert!(report.pass_rate_percent > 80.0);
}
```

## Directory Structure

```
tests/
├── data/
│   ├── rate_limit_tests.json      # Rate limiting test data
│   ├── rate_limit_tests.csv       # CSV format data
│   ├── ddos_tests.json            # DDoS protection test data
│   └── edge_cases_summary.json    # Edge case definitions
├── data_driven/
│   ├── mod.rs                     # Module exports
│   ├── parameters.rs              # Parameter types
│   ├── scenario.rs                # Scenario execution
│   ├── reporting.rs               # Report aggregation
│   ├── edge_cases.rs              # Edge case generation
│   ├── loaders.rs                 # Data loaders
│   └── README.md                  # This file
├── parameterized_tests.rs         # Main test suite
└── integration_tests.rs           # Original tests
```

## Edge Case Categories

### Rate Limiting (7 cases)
- Exact boundary (at limit)
- One over limit
- Zero limit
- Negative limit
- Very large limit
- Zero window
- Request at boundary

### DDoS Detection (7 cases)
- Exact threshold
- Uniform traffic
- Burst pattern
- Distributed sources
- Whitelist bypass
- Blacklist rejection
- Threshold boundary

### IP Handling (5 cases)
- IPv4 localhost
- IPv4 broadcast
- Private ranges
- IPv6 localhost
- Malformed addresses

### Concurrency (4 cases)
- Single request
- At limit
- High concurrency
- Rapid fire

## Test Data Format

### JSON
```json
[
  {
    "id": "test-1",
    "description": "My test",
    "parameters": {
      "key": "value"
    },
    "expected_behavior": "Should behave as...",
    "is_edge_case": false
  }
]
```

### CSV
```csv
id,param1,param2,expected
test-1,value1,100,true
```

## Running Tests

```bash
# All parameterized tests
cargo test parameterized

# Specific test
cargo test test_rate_limiting_from_json

# With output
cargo test -- --nocapture
```

## Performance

- **Target**: < 5 minutes total execution
- **Current**: ~1-2 minutes (100+ scenarios)
- **Average**: < 50ms per scenario
