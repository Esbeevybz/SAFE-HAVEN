/// Data-driven testing framework for parameterized test scenarios.

pub mod parameters;
pub mod scenario;
pub mod reporting;
pub mod edge_cases;
pub mod loaders;

pub use parameters::{TestParameter, ParameterSet};
pub use scenario::{Scenario, ScenarioRunner, ScenarioResult};
pub use reporting::ReportAggregator;
pub use edge_cases::EdgeCaseGenerator;
pub use loaders::{DataSourceLoader, JsonDataLoader, CsvDataLoader};
