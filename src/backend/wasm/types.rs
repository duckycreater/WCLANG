// src/backend/wasm/types.rs
//! WebAssembly type definitions.
//!
//! Defines types used throughout the WASM binary encoder.

/// Heap types for reference instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeapType {
    /// Untyped function (any function reference)
    Func,
    /// Any external reference
    Extern,
    /// Any reference type
    Any,
    /// Bottom type for no reference
    None,
    /// No external reference
    NoExtern,
    /// No function reference
    NoFunc,
    /// Struct type (for GC proposal)
    Struct,
    /// Array type (for GC proposal)
    Array,
    /// i31 type (for GC proposal)
    I31,
    /// Type index
    Index(u32),
}

impl HeapType {
    /// Encode the heap type to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            HeapType::Func => out.push(0x70),
            HeapType::Extern => out.push(0x6F),
            HeapType::Any => out.push(0x6C),
            HeapType::None => out.push(0x71),
            HeapType::NoExtern => out.push(0x72),
            HeapType::NoFunc => out.push(0x73),
            HeapType::Struct => out.push(0x6D),
            HeapType::Array => out.push(0x6E),
            HeapType::I31 => out.push(0x6A),
            HeapType::Index(idx) => {
                // LEB128 encoding
                let mut val = *idx;
                loop {
                    let byte = (val & 0x7F) as u8;
                    val >>= 7;
                    if val != 0 {
                        out.push(byte | 0x80);
                    } else {
                        out.push(byte);
                        break;
                    }
                }
            }
        }
    }
}

/// Reference types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefType {
    /// Function reference (0x70)
    FuncRef,
    /// External reference (0x6F)
    ExternRef,
    /// Any reference (0x6C)
    AnyRef,
    /// Null reference (0x6B)
    NullRef,
    /// No function reference (0x73)
    NoFuncRef,
    /// No external reference (0x72)
    NoExternRef,
    /// i31 reference (0x6A)
    I31Ref,
    /// Struct reference (0x6D)
    StructRef,
    /// Array reference (0x6E)
    ArrayRef,
}

impl RefType {
    /// Get the byte representation.
    pub fn to_byte(&self) -> u8 {
        match self {
            RefType::FuncRef => 0x70,
            RefType::ExternRef => 0x6F,
            RefType::AnyRef => 0x6C,
            RefType::NullRef => 0x6B,
            RefType::NoFuncRef => 0x73,
            RefType::NoExternRef => 0x72,
            RefType::I31Ref => 0x6A,
            RefType::StructRef => 0x6D,
            RefType::ArrayRef => 0x6E,
        }
    }

    /// Create from byte.
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0x70 => Some(RefType::FuncRef),
            0x6F => Some(RefType::ExternRef),
            0x6C => Some(RefType::AnyRef),
            0x6B => Some(RefType::NullRef),
            0x73 => Some(RefType::NoFuncRef),
            0x72 => Some(RefType::NoExternRef),
            0x6A => Some(RefType::I31Ref),
            0x6D => Some(RefType::StructRef),
            0x6E => Some(RefType::ArrayRef),
            _ => None,
        }
    }
}

/// Result types for function signatures.
#[derive(Debug, Clone)]
pub struct ResultType(pub Vec<super::sections::ValType>);

impl ResultType {
    /// Create a new empty result type.
    pub fn empty() -> Self {
        ResultType(vec![])
    }

    /// Create a single value result type.
    pub fn single(ty: super::sections::ValType) -> Self {
        ResultType(vec![ty])
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        encode_varuint32(self.0.len() as u32, out);
        for ty in &self.0 {
            out.push(ty.to_byte());
        }
    }
}

/// Storage types for tables and memories.
#[derive(Debug, Clone, Copy)]
pub enum StorageType {
    /// i8 storage type
    I8,
    /// i16 storage type
    I16,
    /// Value type
    ValType(super::sections::ValType),
}

impl StorageType {
    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            StorageType::I8 => out.push(0x7F),
            StorageType::I16 => out.push(0x7E),
            StorageType::ValType(ty) => out.push(ty.to_byte()),
        }
    }
}

/// Mutability flag.
#[derive(Debug, Clone, Copy)]
pub enum Mutability {
    Immutable,
    Mutable,
}

impl Mutability {
    /// Encode to byte.
    pub fn to_byte(&self) -> u8 {
        match self {
            Mutability::Immutable => 0x00,
            Mutability::Mutable => 0x01,
        }
    }
}

/// Table type with element type and limits.
#[derive(Debug, Clone)]
pub struct TableTypeV2 {
    /// Element type
    pub elem_type: RefType,
    /// Limits
    pub limits: super::sections::Limits,
}

impl TableTypeV2 {
    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.elem_type.to_byte());
        self.limits.encode(out);
    }
}

/// Memory type with limits.
#[derive(Debug, Clone)]
pub struct MemoryType {
    pub limits: super::sections::Limits,
}

impl MemoryType {
    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        self.limits.encode(out);
    }
}

// Helper function for encoding varuint32
fn encode_varuint32(mut val: u32, out: &mut Vec<u8>) {
    loop {
        let byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            out.push(byte | 0x80);
        } else {
            out.push(byte);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heap_type_encoding() {
        let mut out = Vec::new();
        HeapType::Func.encode(&mut out);
        assert_eq!(out, vec![0x70]);

        let mut out = Vec::new();
        HeapType::Extern.encode(&mut out);
        assert_eq!(out, vec![0x6F]);
    }

    #[test]
    fn test_ref_type_roundtrip() {
        for rt in &[
            RefType::FuncRef,
            RefType::ExternRef,
            RefType::AnyRef,
        ] {
            let b = rt.to_byte();
            let recovered = RefType::from_byte(b).unwrap();
            assert_eq!(*rt, recovered);
        }
    }
}
