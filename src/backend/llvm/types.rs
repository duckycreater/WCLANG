// src/backend/llvm/types.rs
//! LLVM Type System
//! 
//! This module provides type mapping between WClang and LLVM types.

use std::collections::HashMap;

/// LLVM type representation
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LlvmType {
    Void,
    I1,    // Boolean
    I8,    // Byte
    I16,   // Half
    I32,   // Word
    I64,   // Double word
    F16,   // Half precision float
    F32,   // Single precision float
    F64,   // Double precision float
    Ptr(Box<LlvmType>),      // Pointer
    Array(Box<LlvmType>, usize),  // Fixed size array
    Vector(Box<LlvmType>, usize), // SIMD vector
    Struct(Vec<LlvmType>),   // Structure
    Func(Box<LlvmType>, Vec<LlvmType>), // Function
}

impl LlvmType {
    /// Get the LLVM type name
    pub fn name(&self) -> String {
        match self {
            LlvmType::Void => "void".to_string(),
            LlvmType::I1 => "i1".to_string(),
            LlvmType::I8 => "i8".to_string(),
            LlvmType::I16 => "i16".to_string(),
            LlvmType::I32 => "i32".to_string(),
            LlvmType::I64 => "i64".to_string(),
            LlvmType::F16 => "half".to_string(),
            LlvmType::F32 => "float".to_string(),
            LlvmType::F64 => "double".to_string(),
            LlvmType::Ptr(inner) => format!("{}*", inner.name()),
            LlvmType::Array(inner, size) => format!("[{} x {}]", size, inner.name()),
            LlvmType::Vector(inner, size) => format!("<{} x {}>", size, inner.name()),
            LlvmType::Struct(fields) => {
                let field_names: Vec<String> = fields.iter().map(|f| f.name()).collect();
                format!("{{ {} }}", field_names.join(", "))
            }
            LlvmType::Func(ret, params) => {
                let param_names: Vec<String> = params.iter().map(|f| f.name()).collect();
                format!("{} ({})*", ret.name(), param_names.join(", "))
            }
        }
    }

    /// Get the size in bytes (if known)
    pub fn size_bytes(&self) -> Option<usize> {
        match self {
            LlvmType::Void => Some(0),
            LlvmType::I1 => Some(1),
            LlvmType::I8 => Some(1),
            LlvmType::I16 => Some(2),
            LlvmType::I32 => Some(4),
            LlvmType::I64 => Some(8),
            LlvmType::F16 => Some(2),
            LlvmType::F32 => Some(4),
            LlvmType::F64 => Some(8),
            LlvmType::Ptr(_) => Some(8), // 64-bit pointer
            LlvmType::Array(inner, size) => inner.size_bytes().map(|s| s * size),
            LlvmType::Vector(inner, size) => inner.size_bytes().map(|s| s * size),
            LlvmType::Struct(fields) => {
                let mut total: Option<usize> = Some(0);
                for f in fields {
                    match (total, f.size_bytes()) {
                        (Some(acc), Some(s)) => total = Some(acc + s),
                        _ => {
                            total = None;
                            break;
                        }
                    }
                }
                total
            }
            LlvmType::Func(_, _) => Some(8), // Function pointer
        }
    }

    /// Check if type is an integer
    pub fn is_integer(&self) -> bool {
        matches!(self, LlvmType::I1 | LlvmType::I8 | LlvmType::I16 | LlvmType::I32 | LlvmType::I64)
    }

    /// Check if type is a floating point
    pub fn is_float(&self) -> bool {
        matches!(self, LlvmType::F16 | LlvmType::F32 | LlvmType::F64)
    }

    /// Check if type is a pointer
    pub fn is_pointer(&self) -> bool {
        matches!(self, LlvmType::Ptr(_))
    }

    /// Check if type is aggregate
    pub fn is_aggregate(&self) -> bool {
        matches!(self, LlvmType::Array(_, _) | LlvmType::Struct(_) | LlvmType::Vector(_, _))
    }

    /// Get the pointer type
    pub fn ptr_type(&self) -> LlvmType {
        LlvmType::Ptr(Box::new(self.clone()))
    }

    /// Get element type for pointer/array
    pub fn element_type(&self) -> Option<LlvmType> {
        match self {
            LlvmType::Ptr(inner) => Some(*inner.clone()),
            LlvmType::Array(inner, _) => Some(*inner.clone()),
            _ => None,
        }
    }
}

/// Type context for managing named types
pub struct TypeContext {
    named_types: HashMap<String, LlvmType>,
}

impl TypeContext {
    /// Create a new type context
    pub fn new() -> Self {
        TypeContext {
            named_types: HashMap::new(),
        }
    }

    /// Create a new type context with common types
    pub fn with_primitives() -> Self {
        let mut ctx = Self::new();
        ctx.named_types.insert("i8".to_string(), LlvmType::I8);
        ctx.named_types.insert("i16".to_string(), LlvmType::I16);
        ctx.named_types.insert("i32".to_string(), LlvmType::I32);
        ctx.named_types.insert("i64".to_string(), LlvmType::I64);
        ctx.named_types.insert("f32".to_string(), LlvmType::F32);
        ctx.named_types.insert("f64".to_string(), LlvmType::F64);
        ctx.named_types.insert("bool".to_string(), LlvmType::I1);
        ctx.named_types.insert("void".to_string(), LlvmType::Void);
        ctx
    }

    /// Create a struct type
    pub fn create_struct(&mut self, name: &str, fields: Vec<LlvmType>) {
        let struct_type = LlvmType::Struct(fields);
        self.named_types.insert(name.to_string(), struct_type);
    }

    /// Get a named type
    pub fn get_type(&self, name: &str) -> Option<&LlvmType> {
        self.named_types.get(name)
    }

    /// Create a function type
    pub fn create_func(&self, ret: LlvmType, params: Vec<LlvmType>) -> LlvmType {
        LlvmType::Func(Box::new(ret), params)
    }
}

impl Default for TypeContext {
    fn default() -> Self {
        Self::with_primitives()
    }
}

/// WClang type to LLVM type mapping
pub struct TypeMapper;

impl TypeMapper {
    /// Map WClang type name to LLVM type
    pub fn map(type_name: &str) -> LlvmType {
        match type_name.to_lowercase().as_str() {
            "i8" | "byte" | "u8" | "char" => LlvmType::I8,
            "i16" | "short" | "u16" => LlvmType::I16,
            "i32" | "int" | "u32" => LlvmType::I32,
            "i64" | "long" | "u64" | "usize" => LlvmType::I64,
            "f16" | "half" => LlvmType::F16,
            "f32" | "float" => LlvmType::F32,
            "f64" | "double" => LlvmType::F64,
            "bool" => LlvmType::I1,
            "void" => LlvmType::Void,
            "string" => LlvmType::Ptr(Box::new(LlvmType::I8)),
            _ => LlvmType::Ptr(Box::new(LlvmType::I8)), // Default to pointer
        }
    }

    /// Get default integer type
    pub fn default_int() -> LlvmType {
        LlvmType::I32
    }

    /// Get default float type
    pub fn default_float() -> LlvmType {
        LlvmType::F64
    }

    /// Get pointer size type
    pub fn pointer_size() -> LlvmType {
        LlvmType::I64
    }

    /// Get size type (for array indices, etc.)
    pub fn size_type() -> LlvmType {
        LlvmType::I64
    }
}

/// ABI type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbiType {
    Integer,
    Float,
    Pointer,
    Aggregate,
    Memory,
}

impl LlvmType {
    /// Get ABI type classification
    pub fn abi_class(&self) -> AbiType {
        match self {
            LlvmType::I1 | LlvmType::I8 | LlvmType::I16 | LlvmType::I32 | LlvmType::I64 => AbiType::Integer,
            LlvmType::F16 | LlvmType::F32 | LlvmType::F64 => AbiType::Float,
            LlvmType::Ptr(_) => AbiType::Pointer,
            LlvmType::Array(_, _) | LlvmType::Struct(_) => AbiType::Aggregate,
            LlvmType::Vector(_, _) => AbiType::Integer, // Treated as integer for ABI
            LlvmType::Void | LlvmType::Func(_, _) => AbiType::Memory,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_llvm_type_name() {
        assert_eq!(LlvmType::I32.name(), "i32");
        assert_eq!(LlvmType::F64.name(), "double");
        assert_eq!(LlvmType::Ptr(Box::new(LlvmType::I8)).name(), "i8*");
    }

    #[test]
    fn test_llvm_type_size() {
        assert_eq!(LlvmType::I32.size_bytes(), Some(4));
        assert_eq!(LlvmType::F64.size_bytes(), Some(8));
        assert_eq!(LlvmType::Array(Box::new(LlvmType::I32), 10).size_bytes(), Some(40));
    }

    #[test]
    fn test_type_context() {
        let mut ctx = TypeContext::new();
        ctx.create_struct("Point", vec![LlvmType::F64, LlvmType::F64]);
        
        let point = ctx.get_type("Point").unwrap();
        assert!(matches!(point, LlvmType::Struct(_)));
    }

    #[test]
    fn test_type_mapper() {
        assert!(matches!(TypeMapper::map("i32"), LlvmType::I32));
        assert!(matches!(TypeMapper::map("float"), LlvmType::F32));
        assert!(matches!(TypeMapper::map("bool"), LlvmType::I1));
    }

    #[test]
    fn test_abi_class() {
        assert_eq!(LlvmType::I32.abi_class(), AbiType::Integer);
        assert_eq!(LlvmType::F64.abi_class(), AbiType::Float);
        assert_eq!(LlvmType::Ptr(Box::new(LlvmType::I8)).abi_class(), AbiType::Pointer);
    }
}
