// WCLANG Standard Library - Core Module
// Defines primitive types, math, and fundamental traits.

pub use std::option::Option;
pub use std::result::Result;

// Core primitives re-export (explicit)
pub type Int = i64;
pub type Float = f64;
pub type Bool = bool;
pub type Str = String;

// Math utilities
pub mod math {
    pub fn abs(x: f64) -> f64 { x.abs() }
    pub fn sqrt(x: f64) -> f64 { x.sqrt() }
    pub fn pow(base: f64, exp: f64) -> f64 { base.powf(exp) }
}

// Fundamental Traits
pub trait ToString {
    fn to_string(&self) -> String;
}

// Error Model Helpers
pub fn ok<T, E>(val: T) -> Result<T, E> {
    Ok(val)
}

pub fn err<T, E>(e: E) -> Result<T, E> {
    Err(e)
}
