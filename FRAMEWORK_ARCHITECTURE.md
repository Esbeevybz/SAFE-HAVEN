# Parameterized Testing Framework - Architecture

## System Design

```
┌─────────────────────────────────────────────────────────┐
│                   Test Execution Layer                   │
│  (parameterized_tests.rs - 10+ test functions)          │
└──────────────────────┬──────────────────────────────────┘
                       │
        ┌──────────────┼──────────────┐
        │              │              │
        v              v              v
   ┌─────────┐  ┌──────────┐  ┌─────────────┐
   │ JSON    │  │  CSV     │  │ In-Memory   │
   │ Loader  │  │ Loader   │  │ Loader      │
   └────┬────┘  └────┬─────┘  └──────┬──────┘
        │             │               │
        └─────────────┼───────────────┘
                      │
                      v
        ┌─────────────────────────────┐
        │  DataSourceLoader Trait     │
        │  (loaders.rs)               │
        └────────────┬────────────────┘
                     │
        ┌────────────┴──────────────────┐
        │                               │
        v                               v
   ┌─────────────┐           ┌────────────────────┐
   │ ParameterSet│           │ Scenario Execution │
   │  Creation   │           │   ScenarioRunner   │
   │             │           │   (scenario.rs)    │
   │ parameters  │◄──────────┤                    │
   │   .rs       │           │ • Timing           │
   └─────────────┘           │ • Error handling   │
        │                    │ • Timeout support  │
        │                    └────────┬───────────┘
        │                             │
        └─────────────┬───────────────┘
                      │
                      v
           ┌──────────────────────┐
           │  ScenarioResult      │
           │  • passed: bool      │
           │  • duration_ms: u64  │
           │  • error_message     │
           │  • assertions        │
           │  • metadata          │
           └──────────┬───────────┘
                      │
                      v
           ┌──────────────────────┐
           │  ReportAggregator    │
           │  (reporting.rs)      │
           │  • Collects results  │
           │  • Tracks metrics    │
           │  • Marks edge cases  │
           └──────────┬───────────┘
                      │
                      v
           ┌──────────────────────┐
           │  AggregatedReport    │
           │  • Summary stats     │
           │  • Failure details   │
           │  • Pass rate         │
           │  • Performance data  │
           └────────┬─────────────┘
                    │
         ┌──────────┴──────────┐
         │                     │
         v                     v
    ┌─────────┐           ┌───────┐
    │ Summary │           │Failure│
    │ Report  │           │Report │
    └─────────┘           └───────┘
```

## Module Dependency Graph

```
parameterized_tests.rs (Test Suite)
         │
         ├─ mod data_driven
         │   ├─ parameters.rs (Type System)
         │   │   └─ TestParameter enum
         │   │   └─ ParameterSet struct
         │   │
         │   ├─ scenario.rs (Execution Engine)
         │   │   ├─ Scenario struct
         │   │   ├─ ScenarioResult struct
         │   │   └─ ScenarioRunner (executor)
         │   │
         │   ├─ reporting.rs (Result Analysis)
         │   │   ├─ ScenarioReport struct
         │   │   ├─ AggregatedReport struct
         │   │   └─ ReportAggregator (collector)
         │   │
         │   ├─ edge_cases.rs (Test Data)
         │   │   └─ EdgeCaseGenerator (factory)
         │   │
         │   └─ loaders.rs (Data Sources)
         │       ├─ DataSourceLoader trait
         │       ├─ JsonDataLoader
         │       ├─ CsvDataLoader
         │       └─ InMemoryDataLoader
         │
         └─ data/
             ├─ rate_limit_tests.json
             ├─ rate_limit_tests.csv
             ├─ ddos_tests.json
             └─ edge_cases_comprehensive.json
```

## Data Flow

### Scenario Execution Flow

```
1. Load Data
   │
   ├─ JsonDataLoader::load()
   │  └─ Parse JSON file
   │     └─ Create ParameterSet for each scenario
   │
   └─ CsvDataLoader::load()
      └─ Parse CSV file
         └─ Create ParameterSet for each row

2. Create Scenarios
   │
   ├─ Scenario::new(id, name, parameters)
   ├─ Set timeout: .with_timeout(ms)
   │
   └─ Store in Vec<Scenario>

3. Execute Scenarios
   │
   ├─ ScenarioRunner::run(&scenario, test_fn)
   │  ├─ Measure start time
   │  ├─ Call test_fn with scenario reference
   │  ├─ Measure end time
   │  │
   │  └─ Return ScenarioResult with:
   │     ├─ passed: bool
   │     ├─ duration_ms: u64
   │     ├─ error_message: Option<String>
   │     └─ assertions_passed/failed: usize
   │
   └─ For each result:
      └─ aggregator.add_result(result, is_edge_case)

4. Analyze Results
   │
   ├─ ReportAggregator::aggregate()
   │
   └─ Return AggregatedReport with:
      ├─ total_scenarios: usize
      ├─ passed_scenarios: usize
      ├─ failed_scenarios: usize
      ├─ pass_rate_percent: f64
      ├─ average_duration_ms: f64
      ├─ edge_cases_found: usize
      └─ scenarios: Vec<ScenarioReport>

5. Generate Reports
   │
   ├─ generate_summary()
   │  └─ Human-readable statistics
   │
   ├─ generate_failure_report()
   │  └─ Details of failed scenarios
   │
   ├─ get_failed_scenarios()
   │  └─ Filtered list by status
   │
   └─ get_edge_case_scenarios()
      └─ Filtered list by type
```

## Class Hierarchy

```
┌─────────────────────────────────────┐
│         TestParameter (enum)        │
│  ─────────────────────────────────  │
│  String(String)                     │
│  Integer(i64)                       │
│  Float(f64)                         │
│  Boolean(bool)                      │
│  IpAddress(String)                  │
│  Duration(u64)                      │
│  Custom(String)                     │
│  ─────────────────────────────────  │
│  as_string(): Option<String>        │
│  as_integer(): Option<i64>          │
│  as_bool(): Option<bool>            │
│  as_ip_address(): Option<IpAddr>    │
└─────────────────────────────────────┘
              │
              │ collected in
              v
┌─────────────────────────────────────┐
│      ParameterSet (struct)          │
│  ─────────────────────────────────  │
│  id: String                         │
│  description: String                │
│  parameters: HashMap<String, ...>   │
│  expected_behavior: String          │
│  is_edge_case: bool                 │
│  ─────────────────────────────────  │
│  with_param(key, value)             │
│  with_expected_behavior(str)        │
│  as_edge_case()                     │
│  validate_required_keys(keys)       │
└─────────────────────────────────────┘
              │
              │ used by
              v
┌─────────────────────────────────────┐
│      Scenario (struct)              │
│  ─────────────────────────────────  │
│  id: String                         │
│  name: String                       │
│  parameters: ParameterSet           │
│  timeout_ms: u64                    │
│  ─────────────────────────────────  │
│  new(id, name, params)              │
│  with_timeout(ms)                   │
└─────────────────────────────────────┘
              │
              │ executed by
              v
┌─────────────────────────────────────┐
│    ScenarioRunner (struct)          │
│  ─────────────────────────────────  │
│  run(scenario, test_fn)             │
│  run_with_timeout(scenario, fn)     │
│  ─────────────────────────────────  │
│  Returns: ScenarioResult            │
└─────────────────────────────────────┘
              │
              │ produces
              v
┌─────────────────────────────────────┐
│    ScenarioResult (struct)          │
│  ─────────────────────────────────  │
│  scenario_id: String                │
│  scenario_name: String              │
│  passed: bool                       │
│  error_message: Option<String>      │
│  duration_ms: u64                   │
│  assertions_passed: usize           │
│  assertions_failed: usize           │
│  metadata: HashMap                  │
│  ─────────────────────────────────  │
│  success()                          │
│  failure()                          │
│  with_assertions(p, f)              │
└─────────────────────────────────────┘
              │
              │ collected by
              v
┌─────────────────────────────────────┐
│    ReportAggregator (struct)        │
│  ─────────────────────────────────  │
│  reports: Vec<ScenarioReport>       │
│  ─────────────────────────────────  │
│  add_result(result, is_edge_case)   │
│  aggregate(): AggregatedReport      │
│  get_reports()                      │
└─────────────────────────────────────┘
              │
              │ produces
              v
┌─────────────────────────────────────┐
│   AggregatedReport (struct)         │
│  ─────────────────────────────────  │
│  total_scenarios: usize             │
│  passed_scenarios: usize            │
│  failed_scenarios: usize            │
│  pass_rate_percent: f64             │
│  average_duration_ms: f64           │
│  edge_cases_found: usize            │
│  scenarios: Vec<ScenarioReport>     │
│  ─────────────────────────────────  │
│  generate_summary(): String         │
│  generate_failure_report(): String  │
│  get_failed_scenarios()             │
│  get_edge_case_scenarios()          │
└─────────────────────────────────────┘
```

## Data Source Architecture

```
┌──────────────────────────────────────┐
│   DataSourceLoader (Trait)           │
│  ──────────────────────────────────  │
│  load() -> Result<Vec<ParameterSet>> │
└────────────┬─────────────────────────┘
             │
   ┌─────────┼─────────┐
   │         │         │
   v         v         v
┌──────┐ ┌──────┐ ┌──────────┐
│JSON  │ │ CSV  │ │In-Memory │
│      │ │      │ │          │
└──────┘ └──────┘ └──────────┘
   │         │         │
   │    JSON │         │
   │  File   │   CSV File
   │   │     │     │
   └───┼─────┼─────┘
       │     │
   ┌───v─────v────┐
   │ ParameterSet │
   │ (Vec)        │
   └──────────────┘
```

## Test Execution Sequence

```
Test Start
    │
    ├─ 1. Load Data Sources
    │   ├─ JsonDataLoader::load("rate_limit_tests.json")
    │   ├─ CsvDataLoader::load("rate_limit_tests.csv")
    │   └─ EdgeCaseGenerator::all_edge_cases()
    │
    ├─ 2. Create Aggregator
    │   └─ ReportAggregator::new()
    │
    ├─ 3. Iterate Scenarios
    │   │
    │   └─ For each scenario:
    │       ├─ Scenario::new(id, name, params)
    │       ├─ ScenarioRunner::run(&scenario, closure)
    │       │   ├─ Measure time
    │       │   ├─ Execute test logic
    │       │   ├─ Record result
    │       │   └─ Return ScenarioResult
    │       └─ aggregator.add_result(result, is_edge_case)
    │
    ├─ 4. Aggregate Results
    │   └─ AggregatedReport = aggregator.aggregate()
    │       ├─ Count passed/failed
    │       ├─ Calculate pass_rate
    │       ├─ Sum durations
    │       ├─ Count assertions
    │       └─ Track edge cases
    │
    ├─ 5. Generate Reports
    │   ├─ report.generate_summary()
    │   │   └─ Print statistics
    │   ├─ report.generate_failure_report()
    │   │   └─ Print failures
    │   └─ Filtered lists
    │       ├─ get_failed_scenarios()
    │       └─ get_edge_case_scenarios()
    │
    ├─ 6. Assert Results
    │   ├─ assert!(report.pass_rate_percent > 80.0)
    │   ├─ assert!(report.total_scenarios > 0)
    │   ├─ assert!(report.total_duration_ms < 300_000)
    │   └─ assert!(report.average_duration_ms < 50.0)
    │
    └─ Test Complete
```

## Edge Case Discovery Pipeline

```
EdgeCaseGenerator
    │
    ├─ rate_limit_edge_cases() ──────────┐
    │   ├─ Exact boundary                │
    │   ├─ One over limit                │
    │   ├─ Zero limit                    │  23 Total
    │   ├─ Negative limit                │  Edge Cases
    │   ├─ Very large limit              │
    │   ├─ Zero window                   │
    │   └─ Window boundary               │
    │                                    ├─► all_edge_cases()
    ├─ ddos_detection_edge_cases() ──────┤
    │   ├─ Exact threshold               │
    │   ├─ Uniform traffic               │
    │   ├─ Burst pattern                 │
    │   ├─ Distributed sources           │
    │   ├─ Whitelist bypass              │
    │   ├─ Blacklist rejection           │
    │   └─ Threshold boundary            │
    │                                    ├─► Returns Vec<ParameterSet>
    ├─ ip_handling_edge_cases() ─────────┤   with is_edge_case=true
    │   ├─ IPv4 localhost                │
    │   ├─ IPv4 broadcast                │
    │   ├─ IPv4 private ranges           │
    │   ├─ IPv6 localhost                │
    │   └─ Malformed IPs                 │
    │                                    │
    └─ concurrency_edge_cases() ─────────┤
        ├─ Single request                │
        ├─ At limit                      │
        ├─ High concurrency              │
        └─ Rapid fire                    │
                                         │
                                         v
                                  edge_case_summary()
                                  Returns HashMap
```

## Performance Monitoring

```
Per-Scenario Metrics:
    │
    ├─ duration_ms: u64         ◄─ ScenarioRunner measures
    ├─ assertions_passed: usize ◄─ Recorded in ScenarioResult
    ├─ assertions_failed: usize ◄─ Recorded in ScenarioResult
    └─ timestamp: String        ◄─ Added in ScenarioReport

Aggregate Metrics:
    │
    ├─ total_duration_ms          (sum of all durations)
    ├─ average_duration_ms         (total / count)
    ├─ pass_rate_percent           ((passed / total) * 100)
    ├─ total_assertions            (sum of all assertions)
    ├─ passed_assertions           (sum of passed)
    └─ failed_assertions           (sum of failed)

Performance Verification:
    │
    ├─ Total execution < 5m       (< 300,000ms)
    ├─ Average per scenario < 50ms
    └─ Automatic in report
```

## Error Handling Strategy

```
Test Execution Errors:
    │
    ├─ Parameter Validation
    │   └─ validate_required_keys(["key1", "key2"])
    │       └─ Returns Err if missing
    │
    ├─ Scenario Execution
    │   └─ ScenarioRunner catches panics
    │       └─ Converts to ScenarioResult::failure
    │
    ├─ Timeout Detection
    │   └─ run_with_timeout() checks elapsed time
    │       └─ Returns error if exceeded
    │
    ├─ Data Loading
    │   ├─ JsonDataLoader validates JSON syntax
    │   ├─ CsvDataLoader validates format
    │   └─ Both return Err(String) on failure
    │
    └─ Report Generation
        └─ Captured in ScenarioReport::error_message
           └─ Included in failure_report()
```

## Extension Points

```
Framework Extensibility:
    │
    ├─ Add New TestParameter Variants
    │   └─ Extend TestParameter enum
    │
    ├─ Add Custom Data Loaders
    │   └─ Implement DataSourceLoader trait
    │
    ├─ Add New Edge Cases
    │   └─ Extend EdgeCaseGenerator
    │
    ├─ Add Custom Reporting
    │   └─ Extend AggregatedReport
    │
    └─ Add Custom Metadata
        └─ Extend ScenarioResult metadata HashMap
```

---

## Summary

The framework follows a **Pipeline Architecture**:

1. **Data Loading**: Multiple sources (JSON, CSV, in-memory)
2. **Scenario Creation**: Type-safe parameter packaging
3. **Test Execution**: Timed scenario runner with error handling
4. **Result Collection**: Aggregated metrics and statistics
5. **Report Generation**: Summary and detailed analysis

**Key Design Patterns:**
- Builder pattern for ParameterSet and Scenario
- Trait-based extensibility for DataSourceLoader
- Pipeline-based data flow
- Functional composition for test logic
- HashMap-based flexible metadata storage

**Performance Characteristics:**
- O(n) for loading and aggregation
- O(1) per scenario execution
- O(n log n) for report generation (sorting)
- Linear space complexity
- Memory-efficient with lazy evaluation
