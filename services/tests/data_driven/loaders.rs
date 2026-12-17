/// Data source loaders for parameterized tests (CSV and JSON).

use super::parameters::{ParameterSet, TestParameter};
use std::fs;

/// Trait for loading test parameters from various sources.
pub trait DataSourceLoader {
    fn load(&self) -> Result<Vec<ParameterSet>, String>;
}

/// JSON file data source loader.
pub struct JsonDataLoader {
    file_path: String,
}

impl JsonDataLoader {
    pub fn new(file_path: String) -> Self {
        Self { file_path }
    }

    fn parse_parameter(value: &serde_json::Value) -> TestParameter {
        match value {
            serde_json::Value::String(s) => TestParameter::String(s.clone()),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    TestParameter::Integer(i)
                } else if let Some(f) = n.as_f64() {
                    TestParameter::Float(f)
                } else {
                    TestParameter::String(n.to_string())
                }
            }
            serde_json::Value::Bool(b) => TestParameter::Boolean(*b),
            _ => TestParameter::String(value.to_string()),
        }
    }
}

impl DataSourceLoader for JsonDataLoader {
    fn load(&self) -> Result<Vec<ParameterSet>, String> {
        let content = fs::read_to_string(&self.file_path)
            .map_err(|e| format!("Failed to read JSON file: {}", e))?;

        let json: serde_json::Value = serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse JSON: {}", e))?;

        let scenarios = json
            .as_array()
            .ok_or_else(|| "JSON root must be an array".to_string())?;

        let mut result = Vec::new();

        for (index, scenario) in scenarios.iter().enumerate() {
            let obj = scenario
                .as_object()
                .ok_or_else(|| format!("Scenario {} must be an object", index))?;

            let id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or(&format!("scenario-{}", index))
                .to_string();

            let description = obj
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let mut params = ParameterSet::new(id, description);

            if let Some(params_obj) = obj.get("parameters").and_then(|v| v.as_object()) {
                for (key, value) in params_obj {
                    params = params.with_param(key.clone(), Self::parse_parameter(value));
                }
            }

            if let Some(behavior) = obj.get("expected_behavior").and_then(|v| v.as_str()) {
                params = params.with_expected_behavior(behavior.to_string());
            }

            if let Some(is_edge) = obj.get("is_edge_case").and_then(|v| v.as_bool()) {
                if is_edge {
                    params = params.as_edge_case();
                }
            }

            result.push(params);
        }

        Ok(result)
    }
}

/// CSV file data source loader.
pub struct CsvDataLoader {
    file_path: String,
}

impl CsvDataLoader {
    pub fn new(file_path: String) -> Self {
        Self { file_path }
    }

    fn parse_value(value: &str) -> TestParameter {
        // Try to parse as integer
        if let Ok(i) = value.parse::<i64>() {
            return TestParameter::Integer(i);
        }

        // Try to parse as float
        if let Ok(f) = value.parse::<f64>() {
            return TestParameter::Float(f);
        }

        // Try to parse as boolean
        match value.to_lowercase().as_str() {
            "true" | "yes" | "1" => return TestParameter::Boolean(true),
            "false" | "no" | "0" => return TestParameter::Boolean(false),
            _ => {}
        }

        // Check if it looks like an IP address
        if value.contains('.') || value.contains(':') {
            if value.parse::<std::net::IpAddr>().is_ok() {
                return TestParameter::IpAddress(value.to_string());
            }
        }

        // Default to string
        TestParameter::String(value.to_string())
    }
}

impl DataSourceLoader for CsvDataLoader {
    fn load(&self) -> Result<Vec<ParameterSet>, String> {
        let content = fs::read_to_string(&self.file_path)
            .map_err(|e| format!("Failed to read CSV file: {}", e))?;

        let lines: Vec<&str> = content.lines().collect();
        if lines.is_empty() {
            return Err("CSV file is empty".to_string());
        }

        // Parse header
        let headers: Vec<&str> = lines[0].split(',').collect();

        let mut result = Vec::new();

        for (line_index, line) in lines.iter().skip(1).enumerate() {
            let values: Vec<&str> = line.split(',').map(|v| v.trim()).collect();

            if values.len() != headers.len() {
                return Err(format!(
                    "Line {} has {} columns, expected {}",
                    line_index + 2,
                    values.len(),
                    headers.len()
                ));
            }

            let id = format!("csv-scenario-{}", line_index);
            let mut params = ParameterSet::new(id, format!("CSV row {}", line_index + 1));

            for (col_index, header) in headers.iter().enumerate() {
                let value = values[col_index];
                params = params.with_param(header.to_string(), Self::parse_value(value));
            }

            result.push(params);
        }

        Ok(result)
    }
}

/// In-memory data source loader.
pub struct InMemoryDataLoader {
    scenarios: Vec<ParameterSet>,
}

impl InMemoryDataLoader {
    pub fn new(scenarios: Vec<ParameterSet>) -> Self {
        Self { scenarios }
    }
}

impl DataSourceLoader for InMemoryDataLoader {
    fn load(&self) -> Result<Vec<ParameterSet>, String> {
        Ok(self.scenarios.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_data_loader_parse_parameter() {
        let string_val = serde_json::json!("test");
        let int_val = serde_json::json!(42);
        let float_val = serde_json::json!(3.14);
        let bool_val = serde_json::json!(true);

        assert!(matches!(
            JsonDataLoader::parse_parameter(&string_val),
            TestParameter::String(_)
        ));
        assert!(matches!(
            JsonDataLoader::parse_parameter(&int_val),
            TestParameter::Integer(_)
        ));
        assert!(matches!(
            JsonDataLoader::parse_parameter(&float_val),
            TestParameter::Float(_)
        ));
        assert!(matches!(
            JsonDataLoader::parse_parameter(&bool_val),
            TestParameter::Boolean(_)
        ));
    }

    #[test]
    fn test_csv_value_parsing() {
        assert!(matches!(
            CsvDataLoader::parse_value("42"),
            TestParameter::Integer(42)
        ));
        assert!(matches!(
            CsvDataLoader::parse_value("3.14"),
            TestParameter::Float(_)
        ));
        assert!(matches!(
            CsvDataLoader::parse_value("true"),
            TestParameter::Boolean(true)
        ));
        assert!(matches!(
            CsvDataLoader::parse_value("test"),
            TestParameter::String(_)
        ));
    }

    #[test]
    fn test_in_memory_loader() {
        let scenarios = vec![ParameterSet::new("test-1".to_string(), "Test".to_string())];
        let loader = InMemoryDataLoader::new(scenarios);
        let loaded = loader.load().unwrap();
        assert_eq!(loaded.len(), 1);
    }
}
