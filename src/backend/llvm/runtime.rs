// src/backend/llvm/runtime.rs
//! LLVM Runtime Support
//! 
//! This module provides runtime support functions that get linked
//! with compiled WClang programs.

/// Runtime function signatures
#[derive(Debug, Clone)]
pub struct RuntimeFunc {
    pub name: String,
    pub signature: String,
    pub description: String,
}

/// WClang runtime library
pub struct WClangRuntime {
    functions: Vec<RuntimeFunc>,
}

impl WClangRuntime {
    /// Create a new runtime
    pub fn new() -> Self {
        WClangRuntime {
            functions: Self::get_builtin_funcs(),
        }
    }

    /// Get all builtin runtime functions
    fn get_builtin_funcs() -> Vec<RuntimeFunc> {
        vec![
            RuntimeFunc {
                name: "wclang_print_i32".to_string(),
                signature: "void @wclang_print_i32(i32)".to_string(),
                description: "Print i32 value".to_string(),
            },
            RuntimeFunc {
                name: "wclang_print_f64".to_string(),
                signature: "void @wclang_print_f64(double)".to_string(),
                description: "Print f64 value".to_string(),
            },
            RuntimeFunc {
                name: "wclang_print_string".to_string(),
                signature: "void @wclang_print_string(i8*)".to_string(),
                description: "Print string".to_string(),
            },
            RuntimeFunc {
                name: "wclang_alloc".to_string(),
                signature: "i8* @wclang_alloc(i64)".to_string(),
                description: "Allocate memory".to_string(),
            },
            RuntimeFunc {
                name: "wclang_free".to_string(),
                signature: "void @wclang_free(i8*)".to_string(),
                description: "Free memory".to_string(),
            },
            RuntimeFunc {
                name: "wclang_panic".to_string(),
                signature: "void @wclang_panic(i8*)".to_string(),
                description: "Panic with message".to_string(),
            },
            RuntimeFunc {
                name: "wclang_array_length".to_string(),
                signature: "i64 @wclang_array_length(i8*)".to_string(),
                description: "Get array length".to_string(),
            },
            RuntimeFunc {
                name: "wclang_string_concat".to_string(),
                signature: "i8* @wclang_string_concat(i8*, i8*)".to_string(),
                description: "Concatenate strings".to_string(),
            },
            RuntimeFunc {
                name: "wclang_tensor_create".to_string(),
                signature: "i8* @wclang_tensor_create(i64, i64, i64)".to_string(),
                description: "Create tensor".to_string(),
            },
            RuntimeFunc {
                name: "wclang_tensor_mul".to_string(),
                signature: "i8* @wclang_tensor_mul(i8*, i8*)".to_string(),
                description: "Tensor multiplication".to_string(),
            },
        ]
    }

    /// Generate runtime function implementations
    pub fn generate_ir(&self) -> String {
        let mut ir = String::new();
        ir.push_str("; WClang Runtime Library\n");
        ir.push_str("; This code is linked with compiled WClang programs\n\n");

        for func in &self.functions {
            ir.push_str(&format!("; {}\n", func.description));
            ir.push_str(&format!("declare {}\n\n", func.signature));
        }

        ir
    }

    /// Get runtime function by name
    pub fn get_function(&self, name: &str) -> Option<&RuntimeFunc> {
        self.functions.iter().find(|f| f.name == name)
    }

    /// List all available runtime functions
    pub fn list_functions(&self) -> Vec<&RuntimeFunc> {
        self.functions.iter().collect()
    }
}

impl Default for WClangRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// Initialize runtime globals
pub fn init_runtime_globals() -> String {
    r#"
@wclang_panic_msg = private constant [23 x i8] c"Runtime panic: %s\00"
@.str = private constant [4 x i8] c"%d\0A\00"
@.strf = private constant [4 x i8] c"%f\0A\00"
"#.to_string()
}

/// Runtime error codes
#[derive(Debug, Clone, Copy)]
pub enum RuntimeError {
    OutOfMemory,
    ArrayIndexOutOfBounds,
    DivisionByZero,
    NullPointer,
    TypeMismatch,
    StackOverflow,
}

impl RuntimeError {
    pub fn code(&self) -> i32 {
        match self {
            RuntimeError::OutOfMemory => 1,
            RuntimeError::ArrayIndexOutOfBounds => 2,
            RuntimeError::DivisionByZero => 3,
            RuntimeError::NullPointer => 4,
            RuntimeError::TypeMismatch => 5,
            RuntimeError::StackOverflow => 6,
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            RuntimeError::OutOfMemory => "out of memory",
            RuntimeError::ArrayIndexOutOfBounds => "array index out of bounds",
            RuntimeError::DivisionByZero => "division by zero",
            RuntimeError::NullPointer => "null pointer",
            RuntimeError::TypeMismatch => "type mismatch",
            RuntimeError::StackOverflow => "stack overflow",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_creation() {
        let runtime = WClangRuntime::new();
        assert!(!runtime.functions.is_empty());
    }

    #[test]
    fn test_get_function() {
        let runtime = WClangRuntime::new();
        let func = runtime.get_function("wclang_print_i32");
        assert!(func.is_some());
        assert_eq!(func.unwrap().name, "wclang_print_i32");
    }

    #[test]
    fn test_runtime_error() {
        assert_eq!(RuntimeError::OutOfMemory.code(), 1);
        assert_eq!(RuntimeError::DivisionByZero.message(), "division by zero");
    }

    #[test]
    fn test_generate_ir() {
        let runtime = WClangRuntime::new();
        let ir = runtime.generate_ir();
        assert!(ir.contains("declare"));
        assert!(ir.contains("wclang_print"));
    }
}
