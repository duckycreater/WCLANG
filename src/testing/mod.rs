// src/testing/mod.rs
//! Testing Framework for WClang
//! Provides unit tests, integration tests, benchmarks, and test runner.

pub mod runner;
pub mod assertions;
pub mod macros;

pub use runner::{TestRunner, TestCase, TestResult, TestSuite, run_benchmark};
pub use assertions::*;
