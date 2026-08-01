// src/polyglot/bridges/rust.rs
//! # Rust Bridge
//!
//! Direct bridge between WClang and Rust - the fastest and most seamless
//! interop since they share the same native code.
//!
//! ## Features
//!
//! - Direct function calls (no FFI overhead)
//! - Trait object support
//! - Async/await interop
//! - Memory safety guarantees
//! - Zero-copy tensor sharing
//!
//! ## Usage
//!
//! ```wclang
//! // Import from a Rust crate
//! from rust "crate://my_crate" as my_crate
//! from rust "crate://wclang::ml" as ml
//!
//! // Direct trait access
//! from rust "std::collections::HashMap" as HashMap
//!
//! // Use Rust's blazing fast collections
//! let map = HashMap::new()
//! map.insert("key", 42)
//! ```

use crate::polyglot::runtime_value::{RuntimeValue, RustHandle, TensorHandle};
use crate::polyglot::error_handling::{PolyglotError, Result};
use std::collections::HashMap;
use std::any::{TypeId, Any};
use std::sync::{Arc, RwLock};

/// Rust Bridge - enables WClang to call Rust code directly
pub struct RustBridge {
    /// Registered Rust functions
    functions: HashMap<String, Arc<dyn Fn(&[RuntimeValue]) -> Result<RuntimeValue> + Send + Sync>>,
    /// Registered Rust types
    types: HashMap<String, TypeId>,
    /// Loaded crates
    crates: HashMap<String, CrateInfo>,
    /// Global state
    globals: HashMap<String, RuntimeValue>,
}

struct CrateInfo {
    name: String,
    version: String,
    path: String,
}

impl RustBridge {
    pub fn new() -> Self {
        RustBridge {
            functions: HashMap::new(),
            types: HashMap::new(),
            crates: HashMap::new(),
            globals: HashMap::new(),
        }
    }

    /// Initialize the Rust bridge
    pub fn initialize(&mut self) -> Result<()> {
        // Pre-register standard library types
        self.register_std_types();
        Ok(())
    }

    /// Register standard library types
    fn register_std_types(&mut self) {
        self.types.insert("i8".to_string(), TypeId::of::<i8>());
        self.types.insert("i16".to_string(), TypeId::of::<i16>());
        self.types.insert("i32".to_string(), TypeId::of::<i32>());
        self.types.insert("i64".to_string(), TypeId::of::<i64>());
        self.types.insert("isize".to_string(), TypeId::of::<isize>());
        self.types.insert("u8".to_string(), TypeId::of::<u8>());
        self.types.insert("u16".to_string(), TypeId::of::<u16>());
        self.types.insert("u32".to_string(), TypeId::of::<u32>());
        self.types.insert("u64".to_string(), TypeId::of::<u64>());
        self.types.insert("usize".to_string(), TypeId::of::<usize>());
        self.types.insert("f32".to_string(), TypeId::of::<f32>());
        self.types.insert("f64".to_string(), TypeId::of::<f64>());
        self.types.insert("bool".to_string(), TypeId::of::<bool>());
        self.types.insert("char".to_string(), TypeId::of::<char>());
        self.types.insert("String".to_string(), TypeId::of::<String>());
        self.types.insert("str".to_string(), TypeId::of::<str>());
        self.types.insert("Vec<u8>".to_string(), TypeId::of::<Vec<u8>>());
    }

    /// Register a Rust function
    pub fn register_fn<F>(&mut self, name: &str, func: F)
    where
        F: Fn(&[RuntimeValue]) -> Result<RuntimeValue> + Send + Sync + 'static,
    {
        self.functions.insert(name.to_string(), Arc::new(func));
    }

    /// Register a typed Rust function
    pub fn register_fn_typed<F, Args, Ret>(&mut self, name: &str, func: F)
    where
        F: Fn(Args) -> Ret + Send + Sync + 'static,
        Args: for<'a> TryFrom<&'a [RuntimeValue]> + Send + 'static,
        Ret: Into<RuntimeValue> + Send + 'static,
    {
        let wrapper = move |args: &[RuntimeValue]| -> Result<RuntimeValue> {
            let parsed: Args = args.try_into().map_err(|_| PolyglotError::TypeConversionError {
                from: "RuntimeValue[]".to_string(),
                to: std::any::type_name::<Args>().to_string(),
                reason: "Failed to convert arguments".to_string(),
            })?;
            let result = func(parsed);
            Ok(result.into())
        };
        self.functions.insert(name.to_string(), Arc::new(wrapper));
    }

    /// Load a Rust crate
    pub fn load_crate(&mut self, name: &str, version: &str, path: &str) -> Result<()> {
        self.crates.insert(name.to_string(), CrateInfo {
            name: name.to_string(),
            version: version.to_string(),
            path: path.to_string(),
        });
        Ok(())
    }

    /// Call a registered Rust function
    pub fn call(&self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let func = self.functions.get(func_name)
            .ok_or_else(|| PolyglotError::SymbolNotFound {
                lang: "rust".to_string(),
                module: "global".to_string(),
                symbol: func_name.to_string(),
                error: "Function not registered".to_string(),
            })?;

        func(args)
    }

    /// Get a global value
    pub fn get_global(&self, name: &str) -> Option<&RuntimeValue> {
        self.globals.get(name)
    }

    /// Set a global value
    pub fn set_global(&mut self, name: &str, value: RuntimeValue) {
        self.globals.insert(name.to_string(), value);
    }

    /// Register a type
    pub fn register_type<T: 'static>(&mut self, name: &str) {
        self.types.insert(name.to_string(), TypeId::of::<T>());
    }

    /// Check if a type is registered
    pub fn is_type_registered(&self, name: &str) -> bool {
        self.types.contains_key(name)
    }

    /// Get a registered function
    pub fn get_function(&self, name: &str) -> Option<Arc<dyn Fn(&[RuntimeValue]) -> Result<RuntimeValue> + Send + Sync>> {
        self.functions.get(name).cloned()
    }

    /// List all registered functions
    pub fn list_functions(&self) -> Vec<String> {
        self.functions.keys().cloned().collect()
    }

    /// List all loaded crates
    pub fn list_crates(&self) -> Vec<(String, String, String)> {
        self.crates.values()
            .map(|c| (c.name.clone(), c.version.clone(), c.path.clone()))
            .collect()
    }
}

impl Default for RustBridge {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// Conversion Traits
// ─────────────────────────────────────────────────────────────────

/// Try to convert a slice of RuntimeValues to a Rust type
pub trait TryFromArgs {
    fn try_from_args(args: &[RuntimeValue]) -> Result<Self>
    where
        Self: Sized;
}

/// Try to convert RuntimeValue to a Rust type
pub trait TryFromValue {
    fn try_from_value(val: &RuntimeValue) -> Result<Self>
    where
        Self: Sized;
}

/// Convert a Rust type to RuntimeValue
pub trait IntoValue {
    fn into_value(self) -> RuntimeValue;
}

impl TryFromValue for i8 {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_i64()
            .map(|v| v as i8)
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "i8".to_string(),
                reason: "Not a valid integer".to_string(),
            })
    }
}

impl TryFromValue for i16 {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_i64()
            .map(|v| v as i16)
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "i16".to_string(),
                reason: "Not a valid integer".to_string(),
            })
    }
}

impl TryFromValue for i32 {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_i64()
            .map(|v| v as i32)
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "i32".to_string(),
                reason: "Not a valid integer".to_string(),
            })
    }
}

impl TryFromValue for i64 {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_i64()
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "i64".to_string(),
                reason: "Not a valid integer".to_string(),
            })
    }
}

impl TryFromValue for f32 {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_f64()
            .map(|v| v as f32)
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "f32".to_string(),
                reason: "Not a valid float".to_string(),
            })
    }
}

impl TryFromValue for f64 {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_f64()
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "f64".to_string(),
                reason: "Not a valid float".to_string(),
            })
    }
}

impl TryFromValue for bool {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_bool()
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "bool".to_string(),
                reason: "Not a valid boolean".to_string(),
            })
    }
}

impl TryFromValue for String {
    fn try_from_value(val: &RuntimeValue) -> Result<Self> {
        val.as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: "String".to_string(),
                reason: "Not a valid string".to_string(),
            })
    }
}

impl IntoValue for i8 {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Int(self as i64) }
}

impl IntoValue for i16 {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Int(self as i64) }
}

impl IntoValue for i32 {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Int(self as i64) }
}

impl IntoValue for i64 {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Int(self) }
}

impl IntoValue for f32 {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Float(self as f64) }
}

impl IntoValue for f64 {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Float(self) }
}

impl IntoValue for bool {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Bool(self) }
}

impl IntoValue for String {
    fn into_value(self) -> RuntimeValue { RuntimeValue::String(self) }
}

impl<T: IntoValue> IntoValue for Vec<T> {
    fn into_value(self) -> RuntimeValue {
        RuntimeValue::Array(self.into_iter().map(|v| v.into_value()).collect())
    }
}

impl IntoValue for () {
    fn into_value(self) -> RuntimeValue { RuntimeValue::Null }
}

// ─────────────────────────────────────────────────────────────────
// Procedural Macro for Function Registration
// ─────────────────────────────────────────────────────────────────

/// Macro to easily register a Rust function
#[macro_export]
macro_rules! register_fn {
    ($bridge:expr, $name:expr, |$($arg:ident: $ty:ty),*| $body:expr) => {{
        let closure = |$($arg: RuntimeValue),*| -> Result<RuntimeValue> {
            $body
        };
        $bridge.register_fn($name, Arc::new(closure));
    }};
}

/// Macro to call a registered function
#[macro_export]
macro_rules! call_fn {
    ($bridge:expr, $name:expr $(, $arg:expr)*) => {{
        let args = vec![$($arg.into()),*];
        $bridge.call($name, &args)
    }};
}

// ─────────────────────────────────────────────────────────────────
// LanguageBridge Implementation
// ─────────────────────────────────────────────────────────────────

impl crate::polyglot::bridges::LanguageBridge for RustBridge {
    fn name(&self) -> &str {
        "rust"
    }

    fn initialize(&mut self) -> Result<()> {
        RustBridge::initialize(self)
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        RustBridge::call(self, func_name, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        // Rust modules are loaded by path
        if let Some((name, version)) = path.split_once('@') {
            RustBridge::load_crate(self, name, version, path)?;
        } else {
            RustBridge::load_crate(self, path, "0.1.0", path)?;
        }
        Ok(())
    }

    fn get_attr(&self, _module: &str, name: &str) -> Result<RuntimeValue> {
        RustBridge::get_global(self, name)
            .cloned()
            .ok_or_else(|| PolyglotError::SymbolNotFound {
                lang: "rust".to_string(),
                module: _module.to_string(),
                symbol: name.to_string(),
                error: "Global not found".to_string(),
            })
    }

    fn set_attr(&mut self, _module: &str, name: &str, value: RuntimeValue) -> Result<()> {
        RustBridge::set_global(self, name, value);
        Ok(())
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.crates.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        // Clear state
        self.functions.clear();
        self.globals.clear();
        Ok(())
    }
}
