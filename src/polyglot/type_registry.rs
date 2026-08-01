// src/polyglot/type_registry.rs
//! # Type Registry
//!
//! Central registry for all cross-language type mappings.
//!
//! Maps between WClang types and types from other languages.
//!
//! ## Type Mapping Matrix
//!
//! | WClang | Python | Rust | C | Java | JS | Julia |
//! |---------|--------|-------|----|-------|----|-------|


use crate::polyglot::runtime_value::RuntimeValue;
use std::collections::HashMap;
use std::any::{TypeId, Any};

/// A type mapping entry
#[derive(Debug, Clone)]
pub struct TypeMapping {
    pub wclang_type: String,
    pub python_type: Option<String>,
    pub rust_type: Option<String>,
    pub c_type: Option<String>,
    pub java_type: Option<String>,
    pub js_type: Option<String>,
    pub julia_type: Option<String>,
    pub wasm_type: Option<String>,
    pub size_bytes: Option<usize>,
    pub alignment: Option<usize>,
    pub is_primitive: bool,
    pub is_copyable: bool,
}

impl TypeMapping {
    pub fn new_primitive(wclang_type: &str, c_type: &str, size: usize) -> Self {
        TypeMapping {
            wclang_type: wclang_type.to_string(),
            python_type: None,
            rust_type: None,
            c_type: Some(c_type.to_string()),
            java_type: None,
            js_type: None,
            julia_type: None,
            wasm_type: None,
            size_bytes: Some(size),
            alignment: Some(size),
            is_primitive: true,
            is_copyable: true,
        }
    }
}

/// Global type registry
pub struct TypeRegistry {
    /// All registered type mappings
    mappings: HashMap<String, TypeMapping>,
    /// Reverse lookup: language type -> WClang type
    python_to_wclang: HashMap<String, String>,
    rust_to_wclang: HashMap<TypeId, String>,
    c_to_wclang: HashMap<String, String>,
}

impl TypeRegistry {
    pub fn new() -> Self {
        let mut registry = TypeRegistry {
            mappings: HashMap::new(),
            python_to_wclang: HashMap::new(),
            rust_to_wclang: HashMap::new(),
            c_to_wclang: HashMap::new(),
        };
        registry.register_primitives();
        registry
    }

    fn register_primitives(&mut self) {
        // Integer types
        let int_types = [
            ("i8", "int8_t", 1),
            ("i16", "int16_t", 2),
            ("i32", "int32_t", 4),
            ("i64", "int64_t", 8),
            ("u8", "uint8_t", 1),
            ("u16", "uint16_t", 2),
            ("u32", "uint32_t", 4),
            ("u64", "uint64_t", 8),
        ];

        for (wc, c, size) in int_types {
            let mapping = TypeMapping {
                wclang_type: wc.to_string(),
                python_type: Some("int".to_string()),
                rust_type: Some(wc.to_string()),
                c_type: Some(c.to_string()),
                java_type: None,
                js_type: None,
                julia_type: None,
                wasm_type: None,
                size_bytes: Some(size),
                alignment: Some(size),
                is_primitive: true,
                is_copyable: true,
            };
            self.mappings.insert(wc.to_string(), mapping);
        }

        // Float types
        let float_types = [
            ("f32", "float", 4),
            ("f64", "double", 8),
        ];

        for (wc, c, size) in float_types {
            let mapping = TypeMapping {
                wclang_type: wc.to_string(),
                python_type: Some("float".to_string()),
                rust_type: Some(wc.to_string()),
                c_type: Some(c.to_string()),
                java_type: None,
                js_type: None,
                julia_type: None,
                wasm_type: None,
                size_bytes: Some(size),
                alignment: Some(size),
                is_primitive: true,
                is_copyable: true,
            };
            self.mappings.insert(wc.to_string(), mapping);
        }

        // Bool
        self.mappings.insert("bool".to_string(), TypeMapping {
            wclang_type: "bool".to_string(),
            python_type: Some("bool".to_string()),
            rust_type: Some("bool".to_string()),
            c_type: Some("_Bool".to_string()),
            java_type: Some("boolean".to_string()),
            js_type: Some("boolean".to_string()),
            julia_type: Some("Bool".to_string()),
            wasm_type: Some("i32".to_string()),
            size_bytes: Some(1),
            alignment: Some(1),
            is_primitive: true,
            is_copyable: true,
        });

        // String
        self.mappings.insert("string".to_string(), TypeMapping {
            wclang_type: "string".to_string(),
            python_type: Some("str".to_string()),
            rust_type: Some("String".to_string()),
            c_type: Some("char*".to_string()),
            java_type: Some("String".to_string()),
            js_type: Some("string".to_string()),
            julia_type: Some("String".to_string()),
            wasm_type: Some("(i32, i32)".to_string()),
            size_bytes: None,
            alignment: None,
            is_primitive: false,
            is_copyable: false,
        });

        // Array/Vec
        self.mappings.insert("array".to_string(), TypeMapping {
            wclang_type: "array".to_string(),
            python_type: Some("list".to_string()),
            rust_type: Some("Vec<T>".to_string()),
            c_type: Some("T*".to_string()),
            java_type: Some("Object[]".to_string()),
            js_type: Some("Array".to_string()),
            julia_type: Some("Vector".to_string()),
            wasm_type: Some("(i32, i32)".to_string()),
            size_bytes: None,
            alignment: None,
            is_primitive: false,
            is_copyable: false,
        });

        // Map/HashMap
        self.mappings.insert("map".to_string(), TypeMapping {
            wclang_type: "map".to_string(),
            python_type: Some("dict".to_string()),
            rust_type: Some("HashMap<K,V>".to_string()),
            c_type: Some("struct _ht*".to_string()),
            java_type: Some("HashMap".to_string()),
            js_type: Some("Map".to_string()),
            julia_type: Some("Dict".to_string()),
            wasm_type: None,
            size_bytes: None,
            alignment: None,
            is_primitive: false,
            is_copyable: false,
        });

        // Tensor
        self.mappings.insert("tensor".to_string(), TypeMapping {
            wclang_type: "tensor".to_string(),
            python_type: Some("numpy.ndarray".to_string()),
            rust_type: Some("crate::runtime::tensor::Tensor".to_string()),
            c_type: Some("struct Tensor*".to_string()),
            java_type: Some("INDArray".to_string()),
            js_type: Some("Tensor".to_string()),
            julia_type: Some("CuArray".to_string()),
            wasm_type: None,
            size_bytes: None,
            alignment: None,
            is_primitive: false,
            is_copyable: false,
        });
    }

    /// Register a custom type mapping
    pub fn register(&mut self, mapping: TypeMapping) {
        self.mappings.insert(mapping.wclang_type.clone(), mapping);
    }

    /// Get type mapping for a WClang type
    pub fn get(&self, wclang_type: &str) -> Option<&TypeMapping> {
        self.mappings.get(wclang_type)
    }

    /// Convert a WClang type to C type
    pub fn to_c(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.c_type.clone())
    }

    /// Convert a WClang type to Python type
    pub fn to_python(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.python_type.clone())
    }

    /// Convert a WClang type to Rust type
    pub fn to_rust(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.rust_type.clone())
    }

    /// Convert a WClang type to Java type
    pub fn to_java(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.java_type.clone())
    }

    /// Convert a WClang type to JavaScript type
    pub fn to_js(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.js_type.clone())
    }

    /// Convert a WClang type to Julia type
    pub fn to_julia(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.julia_type.clone())
    }

    /// Convert a WClang type to WASM type
    pub fn to_wasm(&self, wclang_type: &str) -> Option<String> {
        self.mappings.get(wclang_type).and_then(|m| m.wasm_type.clone())
    }

    /// Check if a type is primitive
    pub fn is_primitive(&self, wclang_type: &str) -> bool {
        self.mappings.get(wclang_type).map(|m| m.is_primitive).unwrap_or(false)
    }

    /// Check if a type is copyable (memcpy-able)
    pub fn is_copyable(&self, wclang_type: &str) -> bool {
        self.mappings.get(wclang_type).map(|m| m.is_copyable).unwrap_or(false)
    }

    /// Get size of a type in bytes
    pub fn size_of(&self, wclang_type: &str) -> Option<usize> {
        self.mappings.get(wclang_type).and_then(|m| m.size_bytes)
    }

    /// List all registered types
    pub fn list_types(&self) -> Vec<String> {
        self.mappings.keys().cloned().collect()
    }
}

impl Default for TypeRegistry {
    fn default() -> Self { Self::new() }
}
