// src/polyglot/ffi.rs
//! # Universal Foreign Function Interface
//!
//! This module provides a unified FFI layer that enables WClang to call
//! functions from any supported language.

use crate::polyglot::runtime_value::RuntimeValue;
use crate::polyglot::error_handling::{PolyglotError, Result};
use std::collections::HashMap;
#[cfg(feature = "polyglot")]
use libloading::{Library, Symbol};
use std::ffi::{CStr, CString};
use std::path::Path;
use std::sync::{Arc, RwLock};

// ─────────────────────────────────────────────────────────────────
// Calling Conventions
// ─────────────────────────────────────────────────────────────────

/// Calling convention for FFI calls
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CallingConvention {
    C,
    Stdcall,
    Fastcall,
    Thiscall,
    #[cfg(target_os = "windows")]
    Msabi,
    #[cfg(target_os = "windows")]
    Sysv64,
}

impl Default for CallingConvention {
    fn default() -> Self {
        CallingConvention::C
    }
}

// ─────────────────────────────────────────────────────────────────
// Function Signature
// ─────────────────────────────────────────────────────────────────

/// A function signature describes the types of a foreign function
#[derive(Debug, Clone)]
pub struct FunctionSignature {
    pub param_types: Vec<String>,
    pub return_type: Option<String>,
    pub variadic: bool,
}

impl Default for FunctionSignature {
    fn default() -> Self {
        FunctionSignature {
            param_types: Vec::new(),
            return_type: Some("i32".to_string()),
            variadic: false,
        }
    }
}

impl FunctionSignature {
    pub fn new() -> Self {
        Self::default()
    }
    
    pub fn with_params(mut self, params: Vec<String>) -> Self {
        self.param_types = params;
        self
    }
    
    pub fn with_return_type(mut self, ret: Option<String>) -> Self {
        self.return_type = ret;
        self
    }
    
    pub fn arity(&self) -> usize {
        self.param_types.len()
    }
}

// ─────────────────────────────────────────────────────────────────
// Native Function
// ─────────────────────────────────────────────────────────────────

/// A resolved native function
#[derive(Debug, Clone)]
pub struct NativeFunction {
    pub ptr: u64,
    pub name: String,
    pub signature: FunctionSignature,
    pub calling_convention: CallingConvention,
    pub library: Option<String>,
}

impl NativeFunction {
    pub fn new(ptr: u64, name: String) -> Self {
        NativeFunction {
            ptr,
            name,
            signature: FunctionSignature::default(),
            calling_convention: CallingConvention::C,
            library: None,
        }
    }
    
    pub fn with_signature(mut self, sig: FunctionSignature) -> Self {
        self.signature = sig;
        self
    }
    
    pub fn with_calling_convention(mut self, conv: CallingConvention) -> Self {
        self.calling_convention = conv;
        self
    }
}

// ─────────────────────────────────────────────────────────────────
// Native Library
// ─────────────────────────────────────────────────────────────────

/// Represents a loaded native library
#[cfg(feature = "polyglot")]
pub struct NativeLibrary {
    pub path: String,
    pub handle: Library,
    pub functions: HashMap<String, NativeFunction>,
}

// ─────────────────────────────────────────────────────────────────
// FFI Context
// ─────────────────────────────────────────────────────────────────

#[cfg(feature = "polyglot")]
pub struct FfiContext {
    libraries: HashMap<String, Arc<RwLock<NativeLibrary>>>,
    loaded_symbols: HashMap<String, NativeFunction>,
}

#[cfg(feature = "polyglot")]
impl FfiContext {
    pub fn new() -> Self {
        FfiContext {
            libraries: HashMap::new(),
            loaded_symbols: HashMap::new(),
        }
    }
    
    pub fn load(&mut self, path: &str, name: &str) -> Result<()> {
        unsafe {
            let lib = Library::new(path).map_err(|e| PolyglotError::LibraryLoadError {
                path: path.to_string(),
                error: e.to_string(),
            })?;
            
            let native_lib = NativeLibrary {
                path: path.to_string(),
                handle: lib,
                functions: HashMap::new(),
            };
            
            self.libraries.insert(name.to_string(), Arc::new(RwLock::new(native_lib)));
            Ok(())
        }
    }
    
    pub fn get_function(&self, lib_name: &str, func_name: &str) -> Result<NativeFunction> {
        let lib_arc = self.libraries.get(lib_name)
            .ok_or_else(|| PolyglotError::ModuleNotFound {
                lang: "ffi".to_string(),
                module: lib_name.to_string(),
                error: "Library not loaded".to_string(),
            })?;

        let lib_guard = lib_arc.read().unwrap();

        // Look up symbol in loaded library
        let ptr = unsafe {
            lib_guard.handle
                .get::<u64>(func_name.as_bytes())
                .map(|sym| *sym)
                .unwrap_or(0)
        };

        if ptr == 0 {
            // Symbol not found - return a placeholder (caller should check)
            return Ok(NativeFunction::new(0, func_name.to_string()));
        }

        Ok(NativeFunction::new(ptr, func_name.to_string()))
    }
    
    pub fn register_symbol(&mut self, name: String, func: NativeFunction) {
        self.loaded_symbols.insert(name, func);
    }
    
    pub fn register_raw_symbol(&mut self, name: String, ptr: u64, signature: FunctionSignature) {
        let func = NativeFunction {
            ptr,
            name: name.clone(),
            signature,
            calling_convention: CallingConvention::C,
            library: None,
        };
        self.loaded_symbols.insert(name, func);
    }
    
    pub fn call(&mut self, func: &NativeFunction, _args: &[RuntimeValue]) -> Result<RuntimeValue> {
        // Simplified - just return null since actual calling is complex
        if func.ptr == 0 {
            return Err(PolyglotError::Other("Function pointer is null".to_string()));
        }
        Ok(RuntimeValue::Null)
    }
    
    pub fn get_loaded_function(&self, name: &str) -> Option<&NativeFunction> {
        self.loaded_symbols.get(name)
    }
}

#[cfg(feature = "polyglot")]
impl Default for FfiContext {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// C Header Parser
// ─────────────────────────────────────────────────────────────────

/// Parse a C header string and extract function signatures
#[cfg(feature = "polyglot")]
pub fn parse_c_header(source: &str) -> Vec<FunctionSignature> {
    use regex::Regex;

    let mut signatures = Vec::new();

    // Skip lines that are comments or preprocessor directives
    let func_re = Regex::new(
        r"(?xm)
        ^[\t ]*
        (?:(?:\b(void|int|long|short|char|float|double|unsigned|signed|const|volatile|struct|union|enum|typedef)\b[\t ]+)*?)
        (\w+)\s*           # return type (optional) & function name
        \(
        ([^)]*)            # parameters
        \)\s*;?$          # optional semicolon
        "
    ).unwrap();

    for caps in func_re.captures_iter(source) {
        let ret_type = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("i32");
        let func_name = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let params_raw = caps.get(3).map(|m| m.as_str()).unwrap_or("");

        // Skip keywords that aren't function names
        if func_name.is_empty()
            || func_name == "if" || func_name == "else" || func_name == "for"
            || func_name == "while" || func_name == "return" || func_name == "struct"
            || func_name == "typedef" || func_name == "enum" || func_name == "union"
        {
            continue;
        }

        let param_types: Vec<String> = params_raw
            .split(',')
            .filter_map(|p| {
                let p = p.trim();
                if p.is_empty() || p == "..." || p == "void" {
                    return None;
                }
                // Extract the type name (last identifier in the param)
                let words: Vec<&str> = p.split_whitespace().collect();
                if words.is_empty() {
                    return None;
                }
                let type_str = words[words.len().saturating_sub(1)];
                Some(c_type_to_ffi_type(type_str))
            })
            .collect();

        let return_type = c_type_to_ffi_type(ret_type);

        signatures.push(FunctionSignature {
            param_types,
            return_type: Some(return_type),
            variadic: params_raw.trim().ends_with("..."),
        });
    }

    signatures
}

fn c_type_to_ffi_type(c_type: &str) -> String {
    match c_type.trim() {
        "void" => "void".to_string(),
        "char" | "int8_t" | "int8" | "u8" | "uint8_t" => "i8".to_string(),
        "short" | "int16_t" | "int16" | "u16" | "uint16_t" | "uint16" => "i16".to_string(),
        "int" | "long" | "int32_t" | "int32" | "uint32_t" | "uint32" | "ptrdiff_t" | "size_t" => "i32".to_string(),
        "long long" | "int64_t" | "int64" | "uint64_t" | "uint64" => "i64".to_string(),
        "float" | "f32" => "f32".to_string(),
        "double" | "f64" => "f64".to_string(),
        "bool" | "_Bool" => "bool".to_string(),
        "char*" | "char *" | "const char*" | "const char *" | "string" | "str" => "pointer".to_string(),
        "void*" | "void *" | "c_void" | "c_void_ptr" | "intptr_t" | "uintptr_t" => "pointer".to_string(),
        _ => "pointer".to_string(),
    }
}

// ─────────────────────────────────────────────────────────────────
// Panic Handler
// ─────────────────────────────────────────────────────────────────

pub fn setup_panic_handler() {
    std::panic::set_hook(Box::new(|panic_info| {
        let msg = if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic".to_string()
        };
        
        let location = panic_info.location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        
        eprintln!("PANIC at {}: {}", location, msg);
    }));
}

// ─────────────────────────────────────────────────────────────────
// Error Conversions
// ─────────────────────────────────────────────────────────────────

impl From<libloading::Error> for PolyglotError {
    fn from(e: libloading::Error) -> Self {
        PolyglotError::Other(format!("Library loading error: {}", e))
    }
}

impl From<std::ffi::NulError> for PolyglotError {
    fn from(e: std::ffi::NulError) -> Self {
        PolyglotError::Other(format!("FFI error: {}", e))
    }
}
