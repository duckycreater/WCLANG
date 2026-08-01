// src/polyglot/runtime_value.rs
//! # Runtime Value Interchange (RVI)
//!
//! A universal runtime value type that can represent and convert between
//! values from any supported language. This is the foundation of the
//! WClang polyglot engine.
//!
//! ## Design Goals
//!
//! - **Zero-copy** where possible (avoid unnecessary allocations)
//! - **Type-safe** marshaling between languages
//! - **GC-safe** - works with garbage-collected languages
//! - **Async-ready** - supports coroutine bridges
//! - **Typed errors** - rich error types from each ecosystem

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Serialize, Deserialize};

/// A universal runtime value that can represent any language's value.
/// This is the core type for polyglot interoperability.
#[derive(Debug, Clone)]
pub enum RuntimeValue {
    // ─────────────────────────────────────────────────────────────
    // Primitives
    // ─────────────────────────────────────────────────────────────
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Bytes(Vec<u8>),

    // ─────────────────────────────────────────────────────────────
    // Collections
    // ─────────────────────────────────────────────────────────────
    Array(Vec<RuntimeValue>),
    Map(HashMap<String, RuntimeValue>),
    Tuple(Vec<RuntimeValue>),

    // ─────────────────────────────────────────────────────────────
    // Language-Specific Handles (opaque references)
    // ─────────────────────────────────────────────────────────────
    /// A Python object (stored as PyObject* pointer)
    Python(PyHandle),
    /// A Rust value (erased with Any)
    Rust(RustHandle),
    /// A C pointer with type info
    CPointer(CPointer),
    /// A Java/JVM object (stored as jvalue or jobject)
    Java(JavaHandle),
    /// A WASM value
    Wasm(WasmValue),
    /// A Lua value (lightuserdata or table)
    Lua(LuaHandle),
    /// A Julia object
    Julia(JuliaHandle),
    /// An R object (SEXP) - placeholder for R language interop
    R(()),
    /// A Go value (interface{})
    Go(GoHandle),
    /// A Swift value
    Swift(SwiftHandle),
    /// A Zig value
    Zig(ZigHandle),
    /// A .NET object
    DotNet(DotNetHandle),
    /// A Fortran value
    Fortran(FortranHandle),

    // ─────────────────────────────────────────────────────────────
    // Composite / Specialized
    // ─────────────────────────────────────────────────────────────
    /// A tensor (shared between Python NumPy, Rust, etc.)
    Tensor(TensorHandle),
    /// A function/callable from any language
    Function(FunctionHandle),
    /// A class/struct type
    Class(ClassHandle),
    /// A module/package reference
    Module(ModuleHandle),
    /// A coroutine/task (async)
    Coroutine(CoroutineHandle),
    /// A pointer to an opaque external object
    Opaque(OpaqueHandle),
}

impl RuntimeValue {
    /// Create a Null value
    pub fn null() -> Self { RuntimeValue::Null }

    /// Check if this is a primitive type
    pub fn is_primitive(&self) -> bool {
        matches!(
            self,
            RuntimeValue::Null
                | RuntimeValue::Bool(_)
                | RuntimeValue::Int(_)
                | RuntimeValue::Float(_)
                | RuntimeValue::String(_)
                | RuntimeValue::Bytes(_)
        )
    }

    /// Check if this is a collection type
    pub fn is_collection(&self) -> bool {
        matches!(
            self,
            RuntimeValue::Array(_)
                | RuntimeValue::Map(_)
                | RuntimeValue::Tuple(_)
        )
    }

    /// Check if this is a foreign-language handle
    pub fn is_foreign(&self) -> bool {
        !self.is_primitive() && !self.is_collection()
    }

    /// Get the type name as a string
    pub fn type_name(&self) -> &'static str {
        match self {
            RuntimeValue::Null => "null",
            RuntimeValue::Bool(_) => "bool",
            RuntimeValue::Int(_) => "int",
            RuntimeValue::Float(_) => "float",
            RuntimeValue::String(_) => "string",
            RuntimeValue::Bytes(_) => "bytes",
            RuntimeValue::Array(_) => "array",
            RuntimeValue::Map(_) => "map",
            RuntimeValue::Tuple(_) => "tuple",
            RuntimeValue::Python(_) => "python",
            RuntimeValue::Rust(_) => "rust",
            RuntimeValue::CPointer(_) => "c_pointer",
            RuntimeValue::Java(_) => "java",
            RuntimeValue::Wasm(_) => "wasm",
            RuntimeValue::Lua(_) => "lua",
            RuntimeValue::Julia(_) => "julia",
            RuntimeValue::R(_) => "r_object",
            RuntimeValue::Go(_) => "go",
            RuntimeValue::Swift(_) => "swift",
            RuntimeValue::Zig(_) => "zig",
            RuntimeValue::DotNet(_) => "dotnet",
            RuntimeValue::Fortran(_) => "fortran",
            RuntimeValue::Tensor(_) => "tensor",
            RuntimeValue::Function(_) => "function",
            RuntimeValue::Class(_) => "class",
            RuntimeValue::Module(_) => "module",
            RuntimeValue::Coroutine(_) => "coroutine",
            RuntimeValue::Opaque(_) => "opaque",
        }
    }

    /// Convert to i64 if numeric
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            RuntimeValue::Int(n) => Some(*n),
            RuntimeValue::Float(f) => Some(*f as i64),
            _ => None,
        }
    }

    /// Convert to f64 if numeric
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            RuntimeValue::Float(f) => Some(*f),
            RuntimeValue::Int(n) => Some(*n as f64),
            _ => None,
        }
    }

    /// Convert to bool
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            RuntimeValue::Bool(b) => Some(*b),
            RuntimeValue::Int(n) => Some(*n != 0),
            _ => None,
        }
    }

    /// Convert to string
    pub fn as_str(&self) -> Option<&str> {
        match self {
            RuntimeValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// Convert to array
    pub fn as_array(&self) -> Option<&[RuntimeValue]> {
        match self {
            RuntimeValue::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Convert to map
    pub fn as_map(&self) -> Option<&HashMap<String, RuntimeValue>> {
        match self {
            RuntimeValue::Map(m) => Some(m),
            _ => None,
        }
    }

    /// Index into array or map
    pub fn index(&self, key: &RuntimeValue) -> Option<RuntimeValue> {
        match (self, key) {
            (RuntimeValue::Array(arr), RuntimeValue::Int(i)) => {
                arr.get(*i as usize).cloned()
            }
            (RuntimeValue::Map(map), RuntimeValue::String(k)) => {
                map.get(k).cloned()
            }
            _ => None,
        }
    }

    /// Create from a Rust primitive
    pub fn from_rust<T: Into<RuntimeValue>>(val: T) -> RuntimeValue {
        val.into()
    }

    /// Apply a binary operation
    pub fn binary_op(&self, op: &str, rhs: &RuntimeValue) -> Option<RuntimeValue> {
        match (self, rhs) {
            (RuntimeValue::Int(a), RuntimeValue::Int(b)) => match op {
                "+" => Some(RuntimeValue::Int(*a + *b)),
                "-" => Some(RuntimeValue::Int(*a - *b)),
                "*" => Some(RuntimeValue::Int(*a * *b)),
                "/" => b.checked_abs().and_then(|abs| if abs == 0 { None } else { Some(RuntimeValue::Int(*a / abs)) }),
                "%" => b.checked_abs().and_then(|abs| if abs == 0 { None } else { Some(RuntimeValue::Int(*a % abs)) }),
                "==" => Some(RuntimeValue::Bool(*a == *b)),
                "!=" => Some(RuntimeValue::Bool(*a != *b)),
                "<" => Some(RuntimeValue::Bool(*a < *b)),
                "<=" => Some(RuntimeValue::Bool(*a <= *b)),
                ">" => Some(RuntimeValue::Bool(*a > *b)),
                ">=" => Some(RuntimeValue::Bool(*a >= *b)),
                _ => None,
            },
            (RuntimeValue::Float(a), RuntimeValue::Float(b)) => match op {
                "+" => Some(RuntimeValue::Float(*a + *b)),
                "-" => Some(RuntimeValue::Float(*a - *b)),
                "*" => Some(RuntimeValue::Float(*a * *b)),
                "/" => Some(RuntimeValue::Float(*a / *b)),
                "==" => Some(RuntimeValue::Bool((*a - *b).abs() < 1e-10)),
                "!=" => Some(RuntimeValue::Bool((*a - *b).abs() >= 1e-10)),
                "<" => Some(RuntimeValue::Bool(*a < *b)),
                "<=" => Some(RuntimeValue::Bool(*a <= *b)),
                ">" => Some(RuntimeValue::Bool(*a > *b)),
                ">=" => Some(RuntimeValue::Bool(*a >= *b)),
                _ => None,
            },
            (RuntimeValue::Int(a), RuntimeValue::Float(b)) => {
                Self::binary_op(&RuntimeValue::Float(*a as f64), op, rhs)
            }
            (RuntimeValue::Float(a), RuntimeValue::Int(b)) => {
                Self::binary_op(self, op, &RuntimeValue::Float(*b as f64))
            }
            (RuntimeValue::String(a), RuntimeValue::String(b)) => match op {
                "+" => Some(RuntimeValue::String(format!("{}{}", a, b))),
                "==" => Some(RuntimeValue::Bool(a == b)),
                "!=" => Some(RuntimeValue::Bool(a != b)),
                _ => None,
            },
            _ => None,
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// Language-Specific Handles
// ─────────────────────────────────────────────────────────────────

/// Handle to a Python object
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PyHandle {
    pub ptr: u64,
    pub refcount: i64,
    pub type_name: Option<String>,
}

impl PyHandle {
    pub fn new(ptr: u64) -> Self {
        PyHandle {
            ptr,
            refcount: 0,
            type_name: None,
        }
    }
}

/// Handle to a Rust value (erased)
pub struct RustHandle {
    pub type_id: std::any::TypeId,
    pub boxed: Box<dyn Any + Send + Sync>,
    pub drop_fn: Option<Box<dyn Fn(&mut dyn Any) + Send + Sync>>,
}

impl RustHandle {
    pub fn new<T: 'static + Send + Sync>(val: T) -> Self {
        RustHandle {
            type_id: TypeId::of::<T>(),
            boxed: Box::new(val),
            drop_fn: None,
        }
    }

    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        self.boxed.downcast_ref::<T>()
    }

    pub fn downcast_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.boxed.downcast_mut::<T>()
    }
}

impl Clone for RustHandle {
    fn clone(&self) -> Self {
        // Cloning is not truly supported for boxed types, so we create a null handle
        RustHandle {
            type_id: self.type_id,
            boxed: Box::new(()),
            drop_fn: None,
        }
    }
}

impl std::fmt::Debug for RustHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustHandle")
            .field("type_id", &self.type_id)
            .finish()
    }
}

/// Handle to a C/C++ pointer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CPointer {
    pub ptr: u64,
    pub type_name: String,
    pub size: usize,
    pub is_owned: bool,
}

impl CPointer {
    pub fn new(ptr: u64, type_name: &str, size: usize) -> Self {
        CPointer {
            ptr,
            type_name: type_name.to_string(),
            size,
            is_owned: false,
        }
    }

    pub fn new_owned(ptr: u64, type_name: &str, size: usize) -> Self {
        CPointer {
            ptr,
            type_name: type_name.to_string(),
            size,
            is_owned: true,
        }
    }

    pub fn is_null(&self) -> bool {
        self.ptr == 0
    }
}

/// Handle to a Java/JVM object
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaHandle {
    pub env_ptr: u64,
    pub obj: u64,
    pub class_name: Option<String>,
}

impl JavaHandle {
    pub fn new(obj: u64) -> Self {
        JavaHandle {
            env_ptr: 0,
            obj,
            class_name: None,
        }
    }
}

/// WASM value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WasmValue {
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
    V128(i128),
    Ref(u64),
}

impl WasmValue {
    pub fn to_i64(&self) -> i64 {
        match self {
            WasmValue::I32(i) => *i as i64,
            WasmValue::I64(i) => *i,
            WasmValue::F32(f) => *f as i64,
            WasmValue::F64(f) => *f as i64,
            WasmValue::V128(v) => *v as i64,
            WasmValue::Ref(r) => *r as i64,
        }
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            WasmValue::I32(i) => *i as f64,
            WasmValue::I64(i) => *i as f64,
            WasmValue::F32(f) => *f as f64,
            WasmValue::F64(f) => *f,
            WasmValue::V128(v) => *v as f64,
            WasmValue::Ref(r) => *r as f64,
        }
    }
}

/// Handle to a Lua value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuaHandle {
    pub state_ptr: u64,
    pub index: i32,
    pub type_id: i32,
}

/// Handle to a Julia object
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JuliaHandle {
    pub ptr: u64,
    pub type_name: Option<String>,
}

/// Handle to an R object (SEXP)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RObject {
    pub ptr: u64,
    pub sexp_type: i32,
    pub names: Vec<String>,
}

/// Handle to a Go value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoHandle {
    pub ptr: u64,
    pub type_name: Option<String>,
}

/// Handle to a Swift value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwiftHandle {
    pub ptr: u64,
    pub type_name: Option<String>,
}

/// Handle to a Zig value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZigHandle {
    pub ptr: u64,
    pub type_name: Option<String>,
}

/// Handle to a .NET object
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DotNetHandle {
    pub ptr: u64,
    pub type_name: Option<String>,
}

/// Handle to a Fortran value
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FortranHandle {
    pub ptr: u64,
    pub type_name: Option<String>,
}

/// Handle to a tensor (shared between ecosystems)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TensorHandle {
    pub ptr: u64,
    pub shape: Vec<usize>,
    pub dtype: String,
    pub source_lang: String,
}

impl TensorHandle {
    pub fn new(ptr: u64, shape: Vec<usize>, dtype: &str, source_lang: &str) -> Self {
        TensorHandle {
            ptr,
            shape,
            dtype: dtype.to_string(),
            source_lang: source_lang.to_string(),
        }
    }
}

/// Handle to a callable function
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionHandle {
    pub lang: String,
    pub ptr: u64,
    pub name: String,
    pub arity: usize,
    pub variadic: bool,
    pub unsafe_fn: bool,
}

impl FunctionHandle {
    pub fn new(lang: &str, ptr: u64, name: &str, arity: usize) -> Self {
        FunctionHandle {
            lang: lang.to_string(),
            ptr,
            name: name.to_string(),
            arity,
            variadic: false,
            unsafe_fn: false,
        }
    }

    pub fn variadic(mut self) -> Self {
        self.variadic = true;
        self
    }

    pub fn unsafe_fn(mut self) -> Self {
        self.unsafe_fn = true;
        self
    }
}

/// Handle to a class/type
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassHandle {
    pub lang: String,
    pub ptr: u64,
    pub name: String,
    pub methods: Vec<String>,
    pub fields: Vec<String>,
}

/// Handle to a module
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleHandle {
    pub lang: String,
    pub path: String,
    pub exports: Vec<String>,
}

/// Handle to a coroutine/task
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoroutineHandle {
    pub ptr: u64,
    pub lang: String,
    pub status: TaskStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Created,
    Running,
    Suspended,
    Completed,
    Failed,
}

/// Opaque handle for unknown types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpaqueHandle {
    pub ptr: u64,
    pub type_tag: String,
    pub source: String,
}

impl OpaqueHandle {
    pub fn new(ptr: u64, type_tag: &str, source: &str) -> Self {
        OpaqueHandle {
            ptr,
            type_tag: type_tag.to_string(),
            source: source.to_string(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// Conversions from Rust types
// ─────────────────────────────────────────────────────────────────

impl From<()> for RuntimeValue {
    fn from(_: ()) -> Self { RuntimeValue::Null }
}

impl From<bool> for RuntimeValue {
    fn from(v: bool) -> Self { RuntimeValue::Bool(v) }
}

impl From<i8> for RuntimeValue {
    fn from(v: i8) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<i16> for RuntimeValue {
    fn from(v: i16) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<i32> for RuntimeValue {
    fn from(v: i32) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<i64> for RuntimeValue {
    fn from(v: i64) -> Self { RuntimeValue::Int(v) }
}

impl From<isize> for RuntimeValue {
    fn from(v: isize) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<u8> for RuntimeValue {
    fn from(v: u8) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<u16> for RuntimeValue {
    fn from(v: u16) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<u32> for RuntimeValue {
    fn from(v: u32) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<u64> for RuntimeValue {
    fn from(v: u64) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<usize> for RuntimeValue {
    fn from(v: usize) -> Self { RuntimeValue::Int(v as i64) }
}

impl From<f32> for RuntimeValue {
    fn from(v: f32) -> Self { RuntimeValue::Float(v as f64) }
}

impl From<f64> for RuntimeValue {
    fn from(v: f64) -> Self { RuntimeValue::Float(v) }
}

impl From<String> for RuntimeValue {
    fn from(v: String) -> Self { RuntimeValue::String(v) }
}

impl From<&str> for RuntimeValue {
    fn from(v: &str) -> Self { RuntimeValue::String(v.to_string()) }
}

impl From<Vec<u8>> for RuntimeValue {
    fn from(v: Vec<u8>) -> Self { RuntimeValue::Bytes(v) }
}


impl<K: Into<RuntimeValue>> From<HashMap<String, K>> for RuntimeValue {
    fn from(v: HashMap<String, K>) -> Self {
        RuntimeValue::Map(v.into_iter().map(|(k, v)| (k, v.into())).collect())
    }
}

// ─────────────────────────────────────────────────────────────────
// Thread-Safe Reference Counting
// ─────────────────────────────────────────────────────────────────

/// A thread-safe, reference-counted runtime value
pub type SharedValue = Arc<RwLock<RuntimeValue>>;

/// Create a new shared value
pub fn shared(val: RuntimeValue) -> SharedValue {
    Arc::new(RwLock::new(val))
}

/// Create a shared null value
pub fn shared_null() -> SharedValue {
    shared(RuntimeValue::Null)
}
