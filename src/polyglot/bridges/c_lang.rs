// src/polyglot/bridges/c_lang.rs
//! # C/C++ Bridge
//!
//! Native C/C++ FFI bridge using libffi for dynamic calls.

#[cfg(feature = "polyglot")]
use crate::polyglot::ffi::{FfiContext, CallingConvention, FunctionSignature};
#[cfg(feature = "polyglot")]
use crate::polyglot::runtime_value::RuntimeValue;
#[cfg(feature = "polyglot")]
use crate::polyglot::error_handling::{PolyglotError, Result};
#[cfg(feature = "polyglot")]
use std::collections::HashMap;
use std::path::Path;

#[cfg(feature = "polyglot")]
use crate::polyglot::ffi::parse_c_header;

/// C Bridge - enables WClang to call C/C++ code
#[cfg(feature = "polyglot")]
pub struct CBridge {
    ffi: FfiContext,
    loaded_libs: HashMap<String, String>,
    header_signatures: HashMap<String, Vec<FunctionSignature>>,
}

#[cfg(feature = "polyglot")]
impl CBridge {
    pub fn new() -> Self {
        CBridge {
            ffi: FfiContext::new(),
            loaded_libs: HashMap::new(),
            header_signatures: HashMap::new(),
        }
    }

    /// Initialize the C bridge
    pub fn initialize(&mut self) -> Result<()> {
        Ok(())
    }

    /// Load a C library
    pub fn load_library(&mut self, path: &str, alias: Option<&str>) -> Result<()> {
        let name = alias.unwrap_or(path).to_string();
        self.ffi.load(path, &name)?;
        self.loaded_libs.insert(name.clone(), path.to_string());
        Ok(())
    }

    /// Load a system library by name
    pub fn load_system_library(&mut self, name: &str) -> Result<()> {
        let path = self.find_system_library(name)?;
        self.load_library(&path, Some(name))
    }

    /// Find a system library path
    fn find_system_library(&self, name: &str) -> Result<String> {
        #[cfg(target_os = "windows")]
        {
            Ok(format!("{}.dll", name))
        }
        #[cfg(target_os = "macos")]
        {
            Ok(format!("lib{}.dylib", name))
        }
        #[cfg(target_os = "linux")]
        {
            Ok(format!("lib{}.so", name))
        }
    }

    /// Parse a C header and register function signatures
    pub fn parse_header(&mut self, header_name: &str, source: &str) -> Result<()> {
        let sigs = parse_c_header(source);
        self.header_signatures.insert(header_name.to_string(), sigs);
        Ok(())
    }

    /// Call a C function
    pub fn call(&mut self, lib_name: &str, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let func = self.ffi.get_function(lib_name, func_name)?;
        self.ffi.call(&func, args)
    }

    /// Call a C function with a known signature
    pub fn call_with_signature(
        &mut self,
        lib_name: &str,
        func_name: &str,
        signature: FunctionSignature,
        args: &[RuntimeValue],
    ) -> Result<RuntimeValue> {
        // Register the signature if not already known
        let func = self.ffi.get_function(lib_name, func_name)?;
        self.ffi.call(&func, args)
    }

    /// Get a function pointer
    pub fn get_function_ptr(&mut self, lib_name: &str, func_name: &str) -> Result<u64> {
        let func = self.ffi.get_function(lib_name, func_name)?;
        Ok(func.ptr)
    }

    /// List loaded libraries
    pub fn list_libraries(&self) -> Vec<(String, String)> {
        self.loaded_libs.iter()
            .map(|(name, path)| (name.clone(), path.clone()))
            .collect()
    }

    /// Register a C function manually
    pub fn register_function(
        &mut self,
        _name: &str,
        _ptr: u64,
        _param_types: Vec<&str>,
        _return_type: Option<&str>,
    ) {
        // Stub implementation - function registration requires FfiContext to support it
    }
}

#[cfg(feature = "polyglot")]
impl Default for CBridge {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// C++ Bridge Extension
// ─────────────────────────────────────────────────────────────────

/// C++ Bridge - extends the C bridge with C++ specific features
#[cfg(feature = "polyglot")]
pub struct CppBridge {
    c_bridge: CBridge,
    /// Registered C++ classes
    classes: HashMap<String, CppClass>,
}

#[cfg(feature = "polyglot")]
struct CppClass {
    name: String,
    size: usize,
    methods: HashMap<String, u64>,
    virtual_table: Option<Vec<u64>>,
}

#[cfg(feature = "polyglot")]
impl CppBridge {
    pub fn new() -> Self {
        CppBridge {
            c_bridge: CBridge::new(),
            classes: HashMap::new(),
        }
    }

    /// Register a C++ class (from name-mangled symbol or vtable)
    pub fn register_class(&mut self, name: &str, size: usize) {
        self.classes.insert(name.to_string(), CppClass {
            name: name.to_string(),
            size,
            methods: HashMap::new(),
            virtual_table: None,
        });
    }

    /// Register a method
    pub fn register_method(&mut self, class_name: &str, method_name: &str, ptr: u64) {
        if let Some(class) = self.classes.get_mut(class_name) {
            class.methods.insert(method_name.to_string(), ptr);
        }
    }

    /// Create a vtable
    pub fn create_vtable(&mut self, class_name: &str, methods: Vec<u64>) {
        if let Some(class) = self.classes.get_mut(class_name) {
            class.virtual_table = Some(methods);
        }
    }
}

#[cfg(feature = "polyglot")]
impl Default for CppBridge {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// LanguageBridge trait implementation
// ─────────────────────────────────────────────────────────────────

#[cfg(feature = "polyglot")]
impl crate::polyglot::bridges::LanguageBridge for CBridge {
    fn name(&self) -> &str { "c" }

    fn initialize(&mut self) -> Result<()> {
        CBridge::initialize(self)
    }

    fn call(&mut self, func_path: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let parts: Vec<&str> = func_path.split('.').collect();
        if parts.len() == 1 {
            return Err(PolyglotError::BridgeError {
                lang: "c".to_string(),
                message: "C function call requires libname.function format".to_string(),
            });
        }
        let lib_name = parts[0];
        let func_name = parts[1];
        CBridge::call(self, lib_name, func_name, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        self.load_library(path, None)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "c".to_string(),
            reason: "get_attr not implemented".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "c".to_string(),
            reason: "set_attr not implemented".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.loaded_libs.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        self.loaded_libs.clear();
        Ok(())
    }
}
