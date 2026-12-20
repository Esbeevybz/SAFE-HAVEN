/// Property-based testing suite using Proptest.
///
/// This module contains comprehensive property tests for mathematical operations,
/// state transitions, and invariant properties of core domains.

pub mod property_generators;
pub mod property_tests;
pub mod state_machine_tests;
pub mod edge_case_documentation;

#[cfg(test)]
mod proptest_helpers;
