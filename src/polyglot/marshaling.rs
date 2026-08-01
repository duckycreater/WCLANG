// src/polyglot/marshaling.rs
//! # Type Marshaling
//!
//! Bidirectional type conversion between WClang RuntimeValue and other languages.

use crate::polyglot::runtime_value::{RuntimeValue, PyHandle, JavaHandle, WasmValue, LuaHandle};
use crate::polyglot::error_handling::{PolyglotError, Result, PolyglotResult};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

// ─────────────────────────────────────────────────────────────────
// Type Tags for Runtime Values
// ─────────────────────────────────────────────────────────────────

/// Type tag for runtime values - used for type identification
#[derive(Debug, Clone, PartialEq)]
pub enum TypeTag {
    Null,
    Bool,
    Int,
    Float,
    String,
    Bytes,
    Array,
    Map,
    Tuple,
    Python,
    Rust,
    CPointer,
    Java,
    Wasm,
    Lua,
    Julia,
    Go,
    Swift,
    R,
    DotNet,
    Fortran,
    Tensor,
    Function,
    Class,
    Module,
    Coroutine,
    Opaque,
    Custom(String),
}

impl TypeTag {
    pub fn from_runtime_value(val: &RuntimeValue) -> Self {
        match val {
            RuntimeValue::Null => TypeTag::Null,
            RuntimeValue::Bool(_) => TypeTag::Bool,
            RuntimeValue::Int(_) => TypeTag::Int,
            RuntimeValue::Float(_) => TypeTag::Float,
            RuntimeValue::String(_) => TypeTag::String,
            RuntimeValue::Bytes(_) => TypeTag::Bytes,
            RuntimeValue::Array(_) => TypeTag::Array,
            RuntimeValue::Map(_) => TypeTag::Map,
            RuntimeValue::Tuple(_) => TypeTag::Tuple,
            RuntimeValue::Python(_) => TypeTag::Python,
            RuntimeValue::Rust(_) => TypeTag::Custom("rust".to_string()),
            RuntimeValue::CPointer(_) => TypeTag::CPointer,
            RuntimeValue::Java(_) => TypeTag::Java,
            RuntimeValue::Wasm(_) => TypeTag::Wasm,
            RuntimeValue::Lua(_) => TypeTag::Lua,
            RuntimeValue::Julia(_) => TypeTag::Custom("julia".to_string()),
            RuntimeValue::R(_) => TypeTag::Custom("r".to_string()),
            RuntimeValue::Go(_) => TypeTag::Custom("go".to_string()),
            RuntimeValue::Swift(_) => TypeTag::Custom("swift".to_string()),
            RuntimeValue::Zig(_) => TypeTag::Custom("zig".to_string()),
            RuntimeValue::DotNet(_) => TypeTag::Custom("dotnet".to_string()),
            RuntimeValue::Fortran(_) => TypeTag::Custom("fortran".to_string()),
            RuntimeValue::Tensor(_) => TypeTag::Tensor,
            RuntimeValue::Function(_) => TypeTag::Function,
            RuntimeValue::Class(_) => TypeTag::Class,
            RuntimeValue::Module(_) => TypeTag::Module,
            RuntimeValue::Coroutine(_) => TypeTag::Coroutine,
            RuntimeValue::Opaque(_) => TypeTag::Opaque,
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// Type Converter
// ─────────────────────────────────────────────────────────────────

/// Type-safe converter between Rust types and RuntimeValue
pub struct TypeConverter;

impl TypeConverter {
    pub fn new() -> Self {
        TypeConverter
    }

    pub fn convert_to<T: TryFrom<RuntimeValue>>(&self, val: &RuntimeValue) -> Result<T>
    where
        T::Error: std::fmt::Display,
    {
        T::try_from(val.clone())
            .map_err(|e| PolyglotError::TypeConversionError {
                from: val.type_name().to_string(),
                to: std::any::type_name::<T>().to_string(),
                reason: e.to_string(),
            })
    }

    pub fn from_rust_type<T: Into<RuntimeValue>>(val: T) -> RuntimeValue {
        val.into()
    }

    pub fn coerce(&self, val: &RuntimeValue, target: TypeTag) -> Option<RuntimeValue> {
        let source = TypeTag::from_runtime_value(val);
        
        if source == target {
            return Some(val.clone());
        }

        // Try simple coercions
        match (&source, &target) {
            (TypeTag::Int, TypeTag::Float) => {
                if let RuntimeValue::Int(i) = val {
                    Some(RuntimeValue::Float(*i as f64))
                } else {
                    None
                }
            }
            (TypeTag::Float, TypeTag::Int) => {
                if let RuntimeValue::Float(f) = val {
                    Some(RuntimeValue::Int(*f as i64))
                } else {
                    None
                }
            }
            (TypeTag::Int, TypeTag::String) => {
                if let RuntimeValue::Int(i) = val {
                    Some(RuntimeValue::String(i.to_string()))
                } else {
                    None
                }
            }
            (TypeTag::Float, TypeTag::String) => {
                if let RuntimeValue::Float(f) = val {
                    Some(RuntimeValue::String(f.to_string()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

impl Default for TypeConverter {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// Marshaling Context
// ─────────────────────────────────────────────────────────────────

/// Context for type marshaling operations
pub struct MarshalingContext {
    type_converter: TypeConverter,
}

impl MarshalingContext {
    pub fn new() -> Self {
        MarshalingContext {
            type_converter: TypeConverter::new(),
        }
    }

    #[cfg(feature = "python")]
    pub fn to_python_type(&self, _val: &RuntimeValue) -> Result<pyo3::Py<pyo3::PyAny>> {
        Err(PolyglotError::BridgeError {
            lang: "python".to_string(),
            message: "Python marshaling not implemented".to_string(),
        })
    }

    #[cfg(not(feature = "python"))]
    pub fn to_python_type(&self, _val: &RuntimeValue) -> Result<pyo3::Py<pyo3::PyAny>> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "python".to_string(),
            reason: "Python support not enabled".to_string(),
        })
    }

    #[cfg(feature = "python")]
    pub fn from_python_type(&self, _obj: &pyo3::PyAny) -> std::result::Result<RuntimeValue, PolyglotError> {
        Err(PolyglotError::BridgeError {
            lang: "python".to_string(),
            message: "Python unmarshaling not implemented".to_string(),
        })
    }

    #[cfg(not(feature = "python"))]
    pub fn from_python_type(&self, _obj: &pyo3::PyAny) -> std::result::Result<RuntimeValue, PolyglotError> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "python".to_string(),
            reason: "Python support not enabled".to_string(),
        })
    }

    pub fn batch_from_rust(&self, values: Vec<RuntimeValue>) -> Vec<Result<RuntimeValue>> {
        values.into_iter().map(Ok).collect()
    }

    pub fn get_type_tag(&self, val: &RuntimeValue) -> TypeTag {
        TypeTag::from_runtime_value(val)
    }

    pub fn clear_cache(&mut self) {
        // No-op for now
    }
}

impl Default for MarshalingContext {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// TryFrom implementations
// ─────────────────────────────────────────────────────────────────

impl TryFrom<RuntimeValue> for bool {
    type Error = String;
    
    fn try_from(val: RuntimeValue) -> std::result::Result<Self, Self::Error> {
        match val {
            RuntimeValue::Bool(b) => Ok(b),
            RuntimeValue::Int(i) => Ok(i != 0),
            RuntimeValue::Float(f) => Ok(f != 0.0),
            RuntimeValue::String(s) => Ok(s == "true" || s == "1" || s == "yes"),
            RuntimeValue::Null => Ok(false),
            _ => Err(format!("Cannot convert {} to bool", val.type_name())),
        }
    }
}

impl TryFrom<RuntimeValue> for i64 {
    type Error = String;
    
    fn try_from(val: RuntimeValue) -> std::result::Result<Self, Self::Error> {
        match val {
            RuntimeValue::Int(i) => Ok(i),
            RuntimeValue::Float(f) => Ok(f as i64),
            RuntimeValue::String(s) => s.parse::<i64>().map_err(|e| format!("Parse error: {}", e)),
            RuntimeValue::Bool(b) => Ok(if b { 1 } else { 0 }),
            _ => Err(format!("Cannot convert {} to i64", val.type_name())),
        }
    }
}

impl TryFrom<RuntimeValue> for f64 {
    type Error = String;
    
    fn try_from(val: RuntimeValue) -> std::result::Result<Self, Self::Error> {
        match val {
            RuntimeValue::Float(f) => Ok(f),
            RuntimeValue::Int(i) => Ok(i as f64),
            RuntimeValue::String(s) => s.parse::<f64>().map_err(|e| format!("Parse error: {}", e)),
            RuntimeValue::Bool(b) => Ok(if b { 1.0 } else { 0.0 }),
            _ => Err(format!("Cannot convert {} to f64", val.type_name())),
        }
    }
}

impl TryFrom<RuntimeValue> for String {
    type Error = String;
    
    fn try_from(val: RuntimeValue) -> std::result::Result<Self, Self::Error> {
        match val {
            RuntimeValue::String(s) => Ok(s),
            RuntimeValue::Int(i) => Ok(i.to_string()),
            RuntimeValue::Float(f) => Ok(f.to_string()),
            RuntimeValue::Bool(b) => Ok(if b { "true".to_string() } else { "false".to_string() }),
            _ => Err(format!("Cannot convert {} to String", val.type_name())),
        }
    }
}

impl<T: TryFrom<RuntimeValue> + Default> TryFrom<RuntimeValue> for Vec<T>
where
    <T as TryFrom<RuntimeValue>>::Error: std::fmt::Display,
{
    type Error = String;
    
    fn try_from(val: RuntimeValue) -> std::result::Result<Self, Self::Error> {
        match val {
            RuntimeValue::Array(arr) => arr
                .into_iter()
                .map(T::try_from)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|e| e.to_string()),
            RuntimeValue::Null => Ok(Vec::new()),
            _ => Err(format!("Cannot convert {} to Vec", val.type_name())),
        }
    }
}

impl TryFrom<RuntimeValue> for HashMap<String, RuntimeValue> {
    type Error = String;
    
    fn try_from(val: RuntimeValue) -> std::result::Result<Self, Self::Error> {
        match val {
            RuntimeValue::Map(map) => {
                let mut result = HashMap::new();
                for (k, v) in map {
                    result.insert(k, v);
                }
                Ok(result)
            }
            RuntimeValue::Null => Ok(HashMap::new()),
            _ => Err(format!("Cannot convert {} to HashMap", val.type_name())),
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// Marshaling Statistics
// ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct MarshalingStats {
    pub conversions: u64,
    pub coercions: u64,
    pub coercion_successes: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
}

impl MarshalingStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_conversion(&mut self) {
        self.conversions += 1;
    }

    pub fn record_coercion(&mut self, success: bool) {
        self.coercions += 1;
        if success {
            self.coercion_successes += 1;
        }
    }

    pub fn record_cache_hit(&mut self) {
        self.cache_hits += 1;
    }

    pub fn record_cache_miss(&mut self) {
        self.cache_misses += 1;
    }

    pub fn cache_hit_rate(&self) -> f64 {
        let total = self.cache_hits + self.cache_misses;
        if total == 0 {
            0.0
        } else {
            self.cache_hits as f64 / total as f64
        }
    }
}
