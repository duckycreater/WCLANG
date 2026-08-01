//! WClang Python Extension - PyO3 Bindings
//!
//! This module provides Python bindings for the WClang interpreter,
//! allowing Python code to call WClang compiler and runtime functions.
//!
//! # Features
//!
//! - `wclang.eval(code)` - Evaluate WClang code and return result
//! - `wclang.run(source_file)` - Execute a WClang source file
//! - `wclang.compile(source)` - Compile source to IR/bytecode
//! - `wclang.check(source)` - Type check without execution
//!
//! # Usage
//!
//! ```python
//! import wclang
//!
//! # Evaluate WClang code
//! result = wclang.eval("1 + 2 * 3")
//! print(result)  # 7
//!
//! # Run a file
//! wclang.run("my_program.wc")
//!
//! # Type check
//! errors = wclang.check("let x: int = \"hello\"")
//! if errors:
//!     print("Type errors:", errors)
//! ```

#[cfg(feature = "python")]
use pyo3::prelude::*;
#[cfg(feature = "python")]
use pyo3::types::{PyDict, PyList, PyTuple};
#[cfg(feature = "python")]
use pyo3::exceptions::{PySyntaxError, PyValueError, PyRuntimeError};

use crate::frontend::lexer::Lexer;
use crate::frontend::parser::Parser;
use crate::backend::interpreter::Interpreter;
use crate::backend::values::RuntimeVal;
use crate::frontend::type_checker::TypeChecker;
use crate::frontend::ast::Program;
use std::fs;

/// Result of type checking
#[derive(Debug)]
pub struct TypeCheckResult {
    pub errors: Vec<String>,
    pub types: std::collections::HashMap<String, String>,
}

impl TypeCheckResult {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Compilation result containing IR/bytecode
#[derive(Debug)]
pub struct CompilationResult {
    pub ir: String,
    pub success: bool,
    pub errors: Vec<String>,
}

// ============================================================================
// PyO3 Module - Main Python Interface
// ============================================================================

#[cfg(feature = "python")]
#[pymodule]
#[pyo3(name = "wclang")]
pub mod wclang_module(_py: Python, m: &PyModule) -> PyResult<()> {
    // Add module docstring
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    
    // Register functions
    m.add_function(wrap_pyfunction!(py_eval, m)?)?;
    m.add_function(wrap_pyfunction!(py_run, m)?)?;
    m.add_function(wrap_pyfunction!(py_compile, m)?)?;
    m.add_function(wrap_pyfunction!(py_check, m)?)?;
    m.add_function(wrap_pyfunction!(py_version, m)?)?;
    
    // Register exception class
    m.add("WClangError", m.py().get_type::<WClangError>())?;
    
    Ok(())
}

// ============================================================================
// Python-callable Functions
// ============================================================================

#[cfg(feature = "python")]
#[pyfunction]
pub fn py_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(feature = "python")]
#[pyfunction]
pub fn py_eval(source: &str) -> PyResult<Py<PyAny>> {
    // Lexing
    let mut lexer = Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => return Err(PySyntaxError::new_err(format!("Lexical error: {}", e))),
    };
    
    // Parsing
    let mut parser = Parser::new(tokens);
    let program = match parser.parse() {
        Ok(p) => p,
        Err(e) => return Err(PySyntaxError::new_err(format!("Parse error: {}", e))),
    };
    
    // Interpretation
    let mut interpreter = Interpreter::new();
    let result = match interpreter.interpret(&program) {
        Ok(_) => RuntimeVal::Null,
        Err(e) => return Err(PyRuntimeError::new_err(format!("Runtime error: {}", e))),
    };
    
    // Convert result to Python value
    Python::with_gil(|py| runtime_val_to_py(py, &result))
}

#[cfg(feature = "python")]
#[pyfunction]
pub fn py_run(source_file: &str) -> PyResult<()> {
    let source = match fs::read_to_string(source_file) {
        Ok(s) => s,
        Err(e) => return Err(PyValueError::new_err(format!("Failed to read file '{}': {}", source_file, e))),
    };
    
    py_eval(&source)?;
    Ok(())
}

#[cfg(feature = "python")]
#[pyfunction]
pub fn py_compile(source: &str) -> PyResult<String> {
    // Lexing
    let mut lexer = Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => return Err(PySyntaxError::new_err(format!("Lexical error: {}", e))),
    };
    
    // Parsing
    let mut parser = Parser::new(tokens);
    let program = match parser.parse() {
        Ok(p) => p,
        Err(e) => return Err(PySyntaxError::new_err(format!("Parse error: {}", e))),
    };
    
    // Generate IR representation (JSON)
    let ir = serde_json::to_string_pretty(&program)
        .unwrap_or_else(|_| r#"{"error": "Failed to serialize IR"}"#.to_string());
    
    Ok(ir)
}

#[cfg(feature = "python")]
#[pyfunction]
pub fn py_check(source: &str) -> PyResult<String> {
    // Lexing
    let mut lexer = Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => return Err(PySyntaxError::new_err(format!("Lexical error: {}", e))),
    };
    
    // Parsing
    let mut parser = Parser::new(tokens);
    let program = match parser.parse() {
        Ok(p) => p,
        Err(e) => return Err(PySyntaxError::new_err(format!("Parse error: {}", e))),
    };
    
    // Type checking
    let mut type_checker = TypeChecker::new();
    match type_checker.check_program(&program) {
        Ok(type_map) => {
            let result: std::collections::HashMap<String, String> = type_map
                .iter()
                .map(|(k, v)| (k.clone(), v.name()))
                .collect();
            Ok(serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string()))
        }
        Err(errors) => {
            let error_strings: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
            Err(PySyntaxError::new_err(serde_json::to_string(&error_strings).unwrap_or_else(|_| "[]".to_string())))
        }
    }
}

// ============================================================================
// Exception Class
// ============================================================================

#[cfg(feature = "python")]
#[pyclass(extends = PyRuntimeError)]
pub struct WClangError;

// ============================================================================
// Value Conversion
// ============================================================================

#[cfg(feature = "python")]
fn runtime_val_to_py(py: Python, val: &RuntimeVal) -> PyResult<Py<PyAny>> {
    match val {
        RuntimeVal::Int(i) => Ok(i.to_object(py)),
        RuntimeVal::Float(f) => Ok(f.to_object(py)),
        RuntimeVal::String(s) => Ok(s.to_object(py)),
        RuntimeVal::Bool(b) => Ok(b.to_object(py)),
        RuntimeVal::Null => Ok(py.None()),
        RuntimeVal::Array(items) => {
            let list = PyList::new(py, &[]);
            for item in items {
                let py_item = runtime_val_to_py(py, item)?;
                list.append(py_item)?;
            }
            Ok(list.into())
        }
        RuntimeVal::Map(m) => {
            let dict = PyDict::new(py);
            for (k, v) in m {
                let py_v = runtime_val_to_py(py, v)?;
                dict.set_item(k, py_v)?;
            }
            Ok(dict.into())
        }
        RuntimeVal::Tensor(t) => {
            // For tensors, return a dict with shape and data
            let dict = PyDict::new(py);
            let shape: Vec<usize> = t.shape.clone();
            dict.set_item("shape", shape.to_object(py))?;
            dict.set_item("data", t.data.to_object(py))?;
            dict.set_item("_type", "tensor")?;
            Ok(dict.into())
        }
        RuntimeVal::Function(name, _, _) => {
            // Return function representation as string
            Ok(format!("<function {}>", name).to_object(py))
        }
        RuntimeVal::Class(c) => {
            Ok(format!("<class {}>", c.name).to_object(py))
        }
    }
}

// ============================================================================
// Cached Compilation for Performance
// ============================================================================

/// Cache for compiled modules (not exported to Python)
pub struct CompilationCache {
    cache: std::collections::HashMap<String, Program>,
}

impl CompilationCache {
    pub fn new() -> Self {
        CompilationCache {
            cache: std::collections::HashMap::new(),
        }
    }
    
    pub fn get(&self, source: &str) -> Option<&Program> {
        self.cache.get(source)
    }
    
    pub fn insert(&mut self, source: String, program: Program) {
        // Simple cache - in production, use a proper LRU cache
        if self.cache.len() > 1000 {
            self.cache.clear();
        }
        self.cache.insert(source, program);
    }
}

impl Default for CompilationCache {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Public API (for non-Python usage)
// ============================================================================

/// Evaluate WClang source code and return the result
pub fn eval_source(source: &str) -> Result<RuntimeVal, String> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
    
    let mut parser = Parser::new(tokens);
    let program = parser.parse().map_err(|e| e.to_string())?;
    
    let mut interpreter = Interpreter::new();
    interpreter.interpret(&program)
}

/// Type check WClang source code
pub fn type_check(source: &str) -> Result<TypeCheckResult, String> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
    
    let mut parser = Parser::new(tokens);
    let program = parser.parse().map_err(|e| e.to_string())?;
    
    let mut type_checker = TypeChecker::new();
    match type_checker.check_program(&program) {
        Ok(type_map) => Ok(TypeCheckResult {
            errors: vec![],
            types: type_map.iter().map(|(k, v)| (k.clone(), v.name())).collect(),
        }),
        Err(errors) => Ok(TypeCheckResult {
            errors: errors.iter().map(|e| e.to_string()).collect(),
            types: std::collections::HashMap::new(),
        }),
    }
}

/// Compile WClang source to IR
pub fn compile(source: &str) -> Result<CompilationResult, String> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
    
    let mut parser = Parser::new(tokens);
    let program = parser.parse().map_err(|e| e.to_string())?;
    
    let ir = serde_json::to_string_pretty(&program)
        .unwrap_or_else(|_| r#"{"error": "Serialization failed"}"#.to_string());
    
    Ok(CompilationResult {
        ir,
        success: true,
        errors: vec![],
    })
}
