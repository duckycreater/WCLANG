// src/testing/runner.rs
//! Test Runner for WClang
//! Handles test discovery, execution, and reporting.

use std::time::{Duration, Instant};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Test case definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    pub name: String,
    pub module: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub tags: Vec<String>,
    pub timeout: Option<Duration>,
}

/// Test result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub name: String,
    pub status: TestStatus,
    pub duration: Duration,
    pub error_message: Option<String>,
    pub output: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TestStatus {
    Passed,
    Failed,
    Skipped,
    TimedOut,
}

/// Test suite - collection of tests
pub struct TestSuite {
    pub name: String,
    pub tests: Vec<TestCase>,
    setup_fn: Option<Box<dyn Fn() + Send + Sync>>,
    teardown_fn: Option<Box<dyn Fn() + Send + Sync>>,
}

impl TestSuite {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            tests: Vec::new(),
            setup_fn: None,
            teardown_fn: None,
        }
    }

    pub fn with_setup<F>(mut self, setup: F) -> Self 
    where F: Fn() + Send + Sync + 'static {
        self.setup_fn = Some(Box::new(setup));
        self
    }

    pub fn with_teardown<F>(mut self, teardown: F) -> Self 
    where F: Fn() + Send + Sync + 'static {
        self.teardown_fn = Some(Box::new(teardown));
        self
    }

    pub fn add_test(&mut self, test: TestCase) {
        self.tests.push(test);
    }

    pub fn run_setup(&self) {
        if let Some(setup) = &self.setup_fn {
            setup();
        }
    }

    pub fn run_teardown(&self) {
        if let Some(teardown) = &self.teardown_fn {
            teardown();
        }
    }
}

/// Test runner
pub struct TestRunner {
    suites: HashMap<String, TestSuite>,
    results: Vec<TestResult>,
    total_passed: usize,
    total_failed: usize,
    total_skipped: usize,
}

impl TestRunner {
    pub fn new() -> Self {
        Self {
            suites: HashMap::new(),
            results: Vec::new(),
            total_passed: 0,
            total_failed: 0,
            total_skipped: 0,
        }
    }

    pub fn register_suite(&mut self, suite: TestSuite) {
        self.suites.insert(suite.name.clone(), suite);
    }

    pub fn run_all(&mut self) -> TestSummary {
        self.results.clear();
        self.total_passed = 0;
        self.total_failed = 0;
        self.total_skipped = 0;

        // Collect suite names
        let suite_names: Vec<String> = self.suites.keys().cloned().collect();
        
        for name in &suite_names {
            if let Some(suite) = self.suites.get_mut(name) {
                // Run setup
                suite.run_setup();

                for test in &suite.tests {
                    let result = run_test_internal(&test);
                    self.results.push(result);
                }

                // Run teardown
                suite.run_teardown();
            }
        }

        // Count results
        for result in &self.results {
            match result.status {
                TestStatus::Passed => self.total_passed += 1,
                TestStatus::Failed => self.total_failed += 1,
                TestStatus::Skipped => self.total_skipped += 1,
                TestStatus::TimedOut => self.total_failed += 1,
            }
        }

        TestSummary {
            total_passed: self.total_passed,
            total_failed: self.total_failed,
            total_skipped: self.total_skipped,
            total_duration: self.results.iter().map(|r| r.duration).sum(),
        }
    }

    pub fn get_results(&self) -> &[TestResult] {
        &self.results
    }

    pub fn print_summary(&self) {
        println!("\n═══════════════════════════════════════════");
        println!("                  TEST SUMMARY");
        println!("═══════════════════════════════════════════");
        
        for result in &self.results {
            let icon = match result.status {
                TestStatus::Passed => "✅",
                TestStatus::Failed => "❌",
                TestStatus::Skipped => "⏭️",
                TestStatus::TimedOut => "⏰",
            };
            println!("{} {} ({:?})", icon, result.name, result.duration);
            if let Some(ref err) = result.error_message {
                println!("   Error: {}", err);
            }
        }
        
        println!("───────────────────────────────────────────");
        println!("Passed:  {}", self.total_passed);
        println!("Failed:  {}", self.total_failed);
        println!("Skipped: {}", self.total_skipped);
        println!("═══════════════════════════════════════════");
    }
}

impl Default for TestRunner {
    fn default() -> Self {
        Self::new()
    }
}

fn run_test_internal(test: &TestCase) -> TestResult {
    let start = Instant::now();
    
    // For now, tests are marked as skipped since we need interpreter integration
    TestResult {
        name: test.name.clone(),
        status: TestStatus::Skipped,
        duration: start.elapsed(),
        error_message: Some("Test runner pending interpreter integration".to_string()),
        output: String::new(),
    }
}

/// Test summary
#[derive(Debug, Clone)]
pub struct TestSummary {
    pub total_passed: usize,
    pub total_failed: usize,
    pub total_skipped: usize,
    pub total_duration: Duration,
}

/// Benchmark result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub name: String,
    pub iterations: u32,
    pub total_duration: Duration,
    pub avg_duration: Duration,
    pub min_duration: Duration,
    pub max_duration: Duration,
}

/// Run a benchmark
pub fn run_benchmark<F>(name: &str, iterations: u32, mut f: F) -> BenchmarkResult 
where F: FnMut() {
    let start = Instant::now();
    let mut min = Duration::from_secs(u64::MAX);
    let mut max = Duration::from_secs(0);

    for _ in 0..iterations {
        let iter_start = Instant::now();
        f();
        let iter_duration = iter_start.elapsed();
        
        if iter_duration < min { min = iter_duration; }
        if iter_duration > max { max = iter_duration; }
    }

    let total_duration = start.elapsed();
    let avg_duration = total_duration / iterations;

    BenchmarkResult {
        name: name.to_string(),
        iterations,
        total_duration,
        avg_duration,
        min_duration: min,
        max_duration: max,
    }
}
