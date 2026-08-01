// src/testing/macros.rs
//! Test Macros for WClang
//! Provides convenient macros for writing tests.

/// Run multiple assertions and collect all failures
#[macro_export]
macro_rules! assert_all {
    ($($assertion:expr;)+) => {
        let mut errors = Vec::new();
        $(
            if let Err(e) = $assertion {
                errors.push(e);
            }
        )+
        if !errors.is_empty() {
            let messages: Vec<String> = errors.iter()
                .map(|e| e.to_string())
                .collect();
            panic!("Multiple assertions failed:\n{}", messages.join("\n"));
        }
    };
}

/// Assert with custom message
#[macro_export]
macro_rules! assert_with_msg {
    ($cond:expr, $msg:expr) => {
        if !$cond {
            panic!("Assertion failed: {}", $msg);
        }
    };
}

/// Assert two values are approximately equal
#[macro_export]
macro_rules! assert_approx_eq {
    ($left:expr, $right:expr, $eps:expr) => {
        let left = $left;
        let right = $right;
        let eps = $eps;
        if (left - right).abs() > eps {
            panic!(
                "Assertion failed: |{} - {}| = {} > {}",
                left, right, (left - right).abs(), eps
            );
        }
    };
}
