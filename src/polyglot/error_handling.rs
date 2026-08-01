// src/polyglot/error_handling.rs
//! # Polyglot Error Handling
//!
//! Rich error types that preserve information from each language ecosystem.

use std::fmt;

use crate::polyglot::runtime_value::RuntimeValue;

/// Result type for polyglot operations
pub type Result<T> = std::result::Result<T, PolyglotError>;

/// Polyglot result with source information
pub type PolyglotResult = Result<RuntimeValue>;

#[derive(Debug)]
pub enum PolyglotError {
    /// A bridge is not available (e.g., Python not enabled)
    BridgeNotAvailable {
        lang: String,
        reason: String,
    },

    /// The requested bridge failed to initialize
    BridgeError {
        lang: String,
        message: String,
    },

    /// A module could not be found or loaded
    ModuleNotFound {
        lang: String,
        module: String,
        error: String,
    },

    /// A function/symbol could not be found
    SymbolNotFound {
        lang: String,
        module: String,
        symbol: String,
        error: String,
    },

    /// A type conversion failed
    TypeConversionError {
        from: String,
        to: String,
        reason: String,
    },

    /// A function was called with wrong number of arguments
    ArityMismatch {
        expected: usize,
        actual: usize,
    },

    /// A native library could not be loaded
    LibraryLoadError {
        path: String,
        error: String,
    },

    /// A function was not found in a library
    LibraryNotFound(String),

    /// An invalid path was provided
    InvalidPath {
        path: String,
        reason: String,
    },

    /// A function call failed
    FunctionCallError {
        lang: String,
        function: String,
        error: String,
    },

    /// A runtime error from a foreign language
    ForeignError {
        lang: String,
        error: String,
        traceback: Option<String>,
    },

    /// Memory allocation failed
    OutOfMemory {
        requested: usize,
        available: usize,
    },

    /// An unsupported operation
    Unsupported {
        operation: String,
        reason: String,
    },

    /// Generic error
    Other(String),
}

impl fmt::Display for PolyglotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PolyglotError::BridgeNotAvailable { lang, reason } => {
                write!(f, "Bridge not available: {} - {}", lang, reason)
            }
            PolyglotError::BridgeError { lang, message } => {
                write!(f, "{} bridge error: {}", lang, message)
            }
            PolyglotError::ModuleNotFound { lang, module, error } => {
                write!(f, "Module not found in {}: {} - {}", lang, module, error)
            }
            PolyglotError::SymbolNotFound { lang, module, symbol, error } => {
                write!(f, "Symbol not found in {} {}: {} - {}", lang, module, symbol, error)
            }
            PolyglotError::TypeConversionError { from, to, reason } => {
                write!(f, "Cannot convert {} to {}: {}", from, to, reason)
            }
            PolyglotError::ArityMismatch { expected, actual } => {
                write!(f, "Wrong number of arguments: expected {}, got {}", expected, actual)
            }
            PolyglotError::LibraryLoadError { path, error } => {
                write!(f, "Failed to load library {}: {}", path, error)
            }
            PolyglotError::LibraryNotFound(name) => {
                write!(f, "Library not found: {}", name)
            }
            PolyglotError::InvalidPath { path, reason } => {
                write!(f, "Invalid path '{}': {}", path, reason)
            }
            PolyglotError::FunctionCallError { lang, function, error } => {
                write!(f, "{} function call error in {}: {}", lang, function, error)
            }
            PolyglotError::ForeignError { lang, error, traceback } => {
                if let Some(tb) = traceback {
                    write!(f, "{} error: {}\n{}", lang, error, tb)
                } else {
                    write!(f, "{} error: {}", lang, error)
                }
            }
            PolyglotError::OutOfMemory { requested, available } => {
                write!(f, "Out of memory: requested {} bytes, {} available", requested, available)
            }
            PolyglotError::Unsupported { operation, reason } => {
                write!(f, "Unsupported operation '{}': {}", operation, reason)
            }
            PolyglotError::Other(msg) => {
                write!(f, "Error: {}", msg)
            }
        }
    }
}

impl std::error::Error for PolyglotError {}

impl From<std::io::Error> for PolyglotError {
    fn from(e: std::io::Error) -> Self {
        PolyglotError::Other(format!("IO error: {}", e))
    }
}

impl From<std::fmt::Error> for PolyglotError {
    fn from(e: std::fmt::Error) -> Self {
        PolyglotError::Other(format!("Format error: {}", e))
    }
}

impl PolyglotError {
    /// Attempt to convert RuntimeValue to a specific type, with helpful error
    pub fn expect_type<'a, T>(val: &'a RuntimeValue, type_name: &'a str) -> Result<&'a T>
    where
        T: std::any::Any,
    {
        let _ = type_name;
        // Dynamic type checking
        if val.type_name() == std::any::type_name::<T>() {
            // This is a simplified version - real implementation would need
            // to match on the actual type
            Err(PolyglotError::Other("Dynamic type checking not fully implemented".to_string()))
        } else {
            Err(PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: type_name.to_string(),
                reason: "Type mismatch".to_string(),
            })
        }
    }
}

/// Convert a foreign error to a PolyglotError
pub fn from_python_error(e: &str) -> PolyglotError {
    PolyglotError::ForeignError {
        lang: "python".to_string(),
        error: e.to_string(),
        traceback: None,
    }
}

pub fn from_rust_error<T: std::fmt::Display>(e: T) -> PolyglotError {
    PolyglotError::Other(format!("Rust error: {}", e))
}

pub fn from_java_error(e: &str) -> PolyglotError {
    PolyglotError::ForeignError {
        lang: "java".to_string(),
        error: e.to_string(),
        traceback: None,
    }
}
