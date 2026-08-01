// src/testing/assertions.rs
//! Assertion Library for WClang Tests
//! Provides various assertion functions for testing.

use std::fmt::Debug;
use std::cmp::PartialEq;
use crate::backend::values::RuntimeVal;

/// Assertion error
#[derive(Debug)]
pub struct AssertionError {
    pub message: String,
    pub left: String,
    pub right: String,
    pub operation: String,
}

impl std::fmt::Display for AssertionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Assertion failed: {} (left: {}, right: {})",
            self.message, self.left, self.right
        )
    }
}

impl std::error::Error for AssertionError {}

/// Assert two values are equal
pub fn assert_eq<T: PartialEq + Debug>(left: T, right: T) -> Result<(), AssertionError> {
    if left != right {
        Err(AssertionError {
            message: format!("{:?} != {:?}", left, right),
            left: format!("{:?}", left),
            right: format!("{:?}", right),
            operation: "==".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert two values are not equal
pub fn assert_ne<T: PartialEq + Debug>(left: T, right: T) -> Result<(), AssertionError> {
    if left == right {
        Err(AssertionError {
            message: format!("{:?} == {:?}", left, right),
            left: format!("{:?}", left),
            right: format!("{:?}", right),
            operation: "!=".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert a condition is true
pub fn assert_true(condition: bool) -> Result<(), AssertionError> {
    if !condition {
        Err(AssertionError {
            message: "Expected true but got false".to_string(),
            left: "true".to_string(),
            right: "false".to_string(),
            operation: "assert".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert a condition is false
pub fn assert_false(condition: bool) -> Result<(), AssertionError> {
    if condition {
        Err(AssertionError {
            message: "Expected false but got true".to_string(),
            left: "false".to_string(),
            right: "true".to_string(),
            operation: "assert".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert a panic occurs
pub fn assert_panic<F: FnOnce() -> T, T>(f: F) -> Result<(), AssertionError> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    if result.is_ok() {
        Err(AssertionError {
            message: "Expected panic but none occurred".to_string(),
            left: "panic".to_string(),
            right: "no panic".to_string(),
            operation: "assert_panic".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert approximate equality for floats
pub fn assert_float_eq(left: f64, right: f64, epsilon: f64) -> Result<(), AssertionError> {
    if (left - right).abs() > epsilon {
        Err(AssertionError {
            message: format!("Float difference {:.6} > epsilon {:.6}", (left - right).abs(), epsilon),
            left: format!("{:?}", left),
            right: format!("{:?}", right),
            operation: "~=".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert a RuntimeVal matches expected value
pub fn assert_runtime_val_eq(left: &RuntimeVal, right: &RuntimeVal) -> Result<(), AssertionError> {
    match (left, right) {
        (RuntimeVal::Int(l), RuntimeVal::Int(r)) if l == r => Ok(()),
        (RuntimeVal::Float(l), RuntimeVal::Float(r)) if (l - r).abs() < 1e-10 => Ok(()),
        (RuntimeVal::String(l), RuntimeVal::String(r)) if l == r => Ok(()),
        (RuntimeVal::Bool(l), RuntimeVal::Bool(r)) if l == r => Ok(()),
        (RuntimeVal::Null, RuntimeVal::Null) => Ok(()),
        _ => Err(AssertionError {
            message: format!("RuntimeVal mismatch: {:?} != {:?}", left, right),
            left: format!("{:?}", left),
            right: format!("{:?}", right),
            operation: "==".to_string(),
        }),
    }
}

/// Assert string contains a substring
pub fn assert_contains(haystack: &str, needle: &str) -> Result<(), AssertionError> {
    if haystack.contains(needle) {
        Ok(())
    } else {
        Err(AssertionError {
            message: format!("String does not contain '{}'", needle),
            left: format!("'{}'", haystack),
            right: format!("'{}'", needle),
            operation: "contains".to_string(),
        })
    }
}

/// Assert collection is empty
pub fn assert_empty<T: IntoIterator>(iter: T) -> Result<(), AssertionError> 
where
    <T as IntoIterator>::IntoIter: ExactSizeIterator,
{
    let iter = iter.into_iter();
    if iter.len() != 0 {
        Err(AssertionError {
            message: format!("Expected empty collection but got {} items", iter.len()),
            left: "empty".to_string(),
            right: format!("{} items", iter.len()),
            operation: "is_empty".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert collection is not empty
pub fn assert_not_empty<T: IntoIterator>(iter: T) -> Result<(), AssertionError> 
where
    <T as IntoIterator>::IntoIter: ExactSizeIterator,
{
    let iter = iter.into_iter();
    if iter.len() == 0 {
        Err(AssertionError {
            message: "Expected non-empty collection".to_string(),
            left: "non-empty".to_string(),
            right: "empty".to_string(),
            operation: "not_empty".to_string(),
        })
    } else {
        Ok(())
    }
}

/// Assert two vectors have same elements (order independent)
pub fn assert_same_elements<T: PartialEq + Debug + Clone + PartialOrd>(
    left: &[T], 
    right: &[T]
) -> Result<(), AssertionError> {
    if left.len() != right.len() {
        return Err(AssertionError {
            message: format!("Length mismatch: {} != {}", left.len(), right.len()),
            left: format!("{:?}", left),
            right: format!("{:?}", right),
            operation: "same_elements".to_string(),
        });
    }

    let mut left_sorted = left.to_vec();
    let mut right_sorted = right.to_vec();
    left_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    right_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    for (l, r) in left_sorted.iter().zip(right_sorted.iter()) {
        if l != r {
            return Err(AssertionError {
                message: format!("Element mismatch: {:?} != {:?}", l, r),
                left: format!("{:?}", left),
                right: format!("{:?}", right),
                operation: "same_elements".to_string(),
            });
        }
    }

    Ok(())
}
