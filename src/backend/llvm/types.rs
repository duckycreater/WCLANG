// src/backend/llvm/types.rs
use inkwell::context::Context;
use inkwell::types::{BasicTypeEnum, StructType, BasicType};
use inkwell::AddressSpace;
use std::collections::HashMap;

use crate::backend::ast_nodes::WCType;

/// TypeLowerer handles lowering WCType -> LLVM BasicTypeEnum/StructType.
/// It keeps a registry of declared struct types so we can forward-declare (opaque)
/// and later define fields (necessary for recursive structs).
pub struct TypeLowerer<'ctx> {
    context: &'ctx Context,
    // map struct name -> LLVM StructType (opaque or defined)
    struct_types: HashMap<String, StructType<'ctx>>,
    // map struct name -> fields (name, type) in order
    struct_fields: HashMap<String, Vec<(String, WCType)>>,
}

impl<'ctx> TypeLowerer<'ctx> {
    /// Create a new TypeLowerer tied to an LLVM context.
    pub fn new(context: &'ctx Context) -> Self {
        Self {
            context,
            struct_types: HashMap::new(),
            struct_fields: HashMap::new(),
        }
    }

    // ---------------------------------------------------------
    // Lower a WCType that must be representable as a BasicTypeEnum.
    // For `void` callers should use `lower_return` instead.
    // ---------------------------------------------------------
    pub fn lower(&self, t: &WCType) -> BasicTypeEnum<'ctx> {
        match t {
            WCType::Int => self.context.i64_type().into(),
            WCType::Float => self.context.f64_type().into(),
            WCType::Bool => self.context.bool_type().into(),
            WCType::String => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Array(_) => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Struct(name, _args) => {
                // If struct was registered -> use pointer to struct (heap/stack representation).
                // We'll represent structures at codegen as i8* (opaque pointer) OR
                // we could use the actual StructType if defined. For now use pointer to struct if exists.
                if let Some(st) = self.struct_types.get(name) {
                    st.ptr_type(AddressSpace::from(0)).into()
                } else {
                    // As a fallback, create an opaque struct type and return pointer to it
                    let st = self.context.opaque_struct_type(name.as_str());
                    // We don't insert into the map here to avoid inconsistent define order.
                    // But inserting can be useful; insert now so future references reuse it.
                    // NOTE: safe to insert because name is unique.
                    // (Use interior mutability: here self is &self so cannot mutate; thus we must
                    //  assume register_struct_decl will be called earlier). To avoid panics,
                    //  create an ad-hoc pointer type (i8*) as a safe fallback.
                    self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
                }
            }
            WCType::Class(_name, _args) => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Optional(inner) => {
                let _ = inner;
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Map(_, _) => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Any => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Null => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Func { params: _, return_type: _ } => {
                self.context.i8_type().ptr_type(AddressSpace::from(0)).into()
            }
            WCType::Generic(name) => {
                panic!("Generic type `{}` must be monomorphized before codegen", name);
            }
            WCType::Void => {
                // Void is not a BasicTypeEnum; caller should use lower_return
                panic!("Use lower_return for possibly-void return types");
            }
        }
    }

    // ---------------------------------------------------------
    // Lower return type: returns None for void, Some(BasicTypeEnum) otherwise
    // ---------------------------------------------------------
    pub fn lower_return(&self, t: &WCType) -> Option<BasicTypeEnum<'ctx>> {
        match t {
            WCType::Void => None,
            _ => Some(self.lower(t)),
        }
    }

    // ---------------------------------------------------------
    // Register a struct declaration (forward-declare opaque struct)
    // Call this in the first pass when seeing `struct Name { ... }`.
    // ---------------------------------------------------------
    pub fn register_struct_decl(&mut self, name: &str) {
        if self.struct_types.contains_key(name) {
            // already declared
            return;
        }
        let st = self.context.opaque_struct_type(name);
        self.struct_types.insert(name.to_string(), st);
    }

    // ---------------------------------------------------------
    // Define struct fields (after all field types are known).
    // `fields` is Vec<(field_name, WCType)> but we only need types for lowering.
    // This finalizes an opaque struct type created earlier.
    // ---------------------------------------------------------
    pub fn define_struct_fields(&mut self, name: &str, fields: &Vec<(String, WCType)>) {
        // ensure struct was forward-declared
        if !self.struct_types.contains_key(name) {
            // If not registered, create opaque first
            let st = self.context.opaque_struct_type(name);
            self.struct_types.insert(name.to_string(), st);
        }

        // Now set body types
        let st = self.struct_types.get(name).expect("struct must exist");
        let mut llvm_field_types: Vec<BasicTypeEnum> = Vec::with_capacity(fields.len());
        for (_fname, ftype) in fields.iter() {
            match ftype {
                WCType::Void => panic!("field cannot be void"),
                WCType::Generic(g) => panic!("struct field uses Generic `{}`: monomorphize first", g),
                other => {
                    let b = self.lower(other);
                    llvm_field_types.push(b);
                }
            }
        }
        st.set_body(&llvm_field_types, false);
        self.struct_fields.insert(name.to_string(), fields.clone());
    }

    // ---------------------------------------------------------
    // Optionally provide a convenience to get the StructType (if needed)
    // ---------------------------------------------------------
    pub fn get_struct_type(&self, name: &str) -> Option<StructType<'ctx>> {
        self.struct_types.get(name).cloned()
    }

    pub fn get_field_index(&self, name: &str, field: &str) -> Option<u32> {
        self.struct_fields.get(name).and_then(|fs| {
            fs.iter().position(|(n, _)| n == field).map(|i| i as u32)
        })
    }

    /// Get lowered LLVM type for a struct field by index
    pub fn get_field_type(&self, name: &str, index: u32) -> Option<BasicTypeEnum<'ctx>> {
        self.struct_fields.get(name).and_then(|fs| {
            fs.get(index as usize).map(|(_, t)| self.lower(t))
        })
    }
}
