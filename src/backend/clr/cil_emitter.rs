// src/backend/clr/cil_emitter.rs
//! CIL (Common Intermediate Language) Bytecode Emitter
//! 
//! Emits CIL opcodes for .NET compilation. Supports essential opcodes for
//! arithmetic, branching, method calls, object operations, and memory management.

use crate::backend::ast_nodes::*;
use std::collections::HashMap;

/// CIL opcode representation
#[derive(Debug, Clone, PartialEq)]
pub enum CilOpcode {
    // Base instructions
    Nop,
    Ret,
    
    // Stack management
    Dup,
    Pop,
    
    // Local variable access
    Ldarg(u16),
    LdargS(i8),
    Ldarg_0,
    Ldarg_1,
    Ldarg_2,
    Ldarg_3,
    Starg(u16),
    StargS(i8),
    
    // Local variables
    Ldloc(u16),
    LdlocS(i8),
    Ldloc_0,
    Ldloc_1,
    Ldloc_2,
    Ldloc_3,
    Stloc(u16),
    StlocS(i8),
    Stloc_0,
    Stloc_1,
    Stloc_2,
    Stloc_3,
    
    // Constants
    Ldc_I4(i32),
    Ldc_I4_0,
    Ldc_I4_1,
    Ldc_I4_2,
    Ldc_I4_3,
    Ldc_I4_4,
    Ldc_I4_5,
    Ldc_I4_6,
    Ldc_I4_7,
    Ldc_I4_8,
    Ldc_I4_M1,
    Ldc_I8(i64),
    Ldc_R4(f32),
    Ldc_R8(f64),
    Ldnull,
    
    // Arithmetic
    Add,
    Add_Ovf,
    Add_Ovf_Un,
    Sub,
    Sub_Ovf,
    Sub_Ovf_Un,
    Mul,
    Mul_Ovf,
    Mul_Ovf_Un,
    Div,
    Div_Un,
    Rem,
    Rem_Un,
    Neg,
    And,
    Or,
    Xor,
    Not,
    Shl,
    Shr,
    Shr_Un,
    
    // Comparison
    Ceq,
    Cgt,
    Cgt_Un,
    Clt,
    Clt_Un,
    Cge,
    Cge_Un,
    Cle,
    Cle_Un,
    
    // Conversion
    Conv_I1,
    Conv_I2,
    Conv_I4,
    Conv_I8,
    Conv_U1,
    Conv_U2,
    Conv_U4,
    Conv_U8,
    Conv_R4,
    Conv_R8,
    Conv_R_Un,
    
    // Branch instructions
    Br(LabelRef),
    Br_S(LabelRef),
    Brtrue(LabelRef),
    Brtrue_S(LabelRef),
    Brfalse(LabelRef),
    Brfalse_S(LabelRef),
    Beq(LabelRef),
    Beq_S(LabelRef),
    Bne_Un(LabelRef),
    Bne_Un_S(LabelRef),
    Blt(LabelRef),
    Blt_S(LabelRef),
    Blt_Un(LabelRef),
    Blt_Un_S(LabelRef),
    Bgt(LabelRef),
    Bgt_S(LabelRef),
    Bgt_Un(LabelRef),
    Bgt_Un_S(LabelRef),
    Ble(LabelRef),
    Ble_S(LabelRef),
    Ble_Un(LabelRef),
    Ble_Un_S(LabelRef),
    Bge(LabelRef),
    Bge_S(LabelRef),
    Bge_Un(LabelRef),
    Bge_Un_S(LabelRef),
    
    // Switch
    Switch(Vec<LabelRef>),
    
    // Object model
    Newobj(MethodRef, Vec<CilOperand>),
    Newarr(CilType),
    Initobj(CilType),
    Ldelem(CilType),
    Ldelem_1,
    Ldelem_I,
    Ldelem_Ref,
    Stelem(CilType),
    Stelem_1,
    Stelem_I,
    Stelem_Ref,
    Ldlen,
    
    // Object field access
    Ldfld(FieldRef),
    Ldflda(FieldRef),
    Stfld(FieldRef),
    Ldsfld(FieldRef),
    Ldsflda(FieldRef),
    Stsfld(FieldRef),
    
    // Object operations
    Ldobj(CilType),
    Stobj(CilType),
    Cpobj(CilType),
    Box(CilType),
    Unbox(CilType),
    Unbox_Any(CilType),
    Castclass(CilType),
    Isinst(CilType),
    
    // Method calls
    Call(MethodRef),
    Callvirt(MethodRef),
    Calli(MethodRef),
    
    // Object creation
    InitObj(CilType),
    
    // Strings
    Ldstr(String),
    
    // Array operations
    Mkrefany(CilType),
    Refanytype,

    // Exception handling
    Throw,
    Rethrow,
    Endfinally,
    Leave(LabelRef),
    Leave_S(LabelRef),
    
    // Memory
    Cpblk,
    Initblk,
    Localloc,
    
    // End
    Endfilter,
}

impl CilOpcode {
    /// Get the ILASM textual representation of this opcode
    pub fn to_ilasm(&self) -> String {
        match self {
            // Base
            CilOpcode::Nop => "nop".to_string(),
            CilOpcode::Ret => "ret".to_string(),
            CilOpcode::Dup => "dup".to_string(),
            CilOpcode::Pop => "pop".to_string(),
            
            // Argument loading
            CilOpcode::Ldarg(idx) => format!("ldarg {}", idx),
            CilOpcode::LdargS(v) => format!("ldarg.s {}", v),
            CilOpcode::Ldarg_0 => "ldarg.0".to_string(),
            CilOpcode::Ldarg_1 => "ldarg.1".to_string(),
            CilOpcode::Ldarg_2 => "ldarg.2".to_string(),
            CilOpcode::Ldarg_3 => "ldarg.3".to_string(),
            CilOpcode::Starg(idx) => format!("starg {}", idx),
            CilOpcode::StargS(v) => format!("starg.s {}", v),
            
            // Local variable access
            CilOpcode::Ldloc(idx) => format!("ldloc {}", idx),
            CilOpcode::LdlocS(v) => format!("ldloc.s {}", v),
            CilOpcode::Ldloc_0 => "ldloc.0".to_string(),
            CilOpcode::Ldloc_1 => "ldloc.1".to_string(),
            CilOpcode::Ldloc_2 => "ldloc.2".to_string(),
            CilOpcode::Ldloc_3 => "ldloc.3".to_string(),
            CilOpcode::Stloc(idx) => format!("stloc {}", idx),
            CilOpcode::StlocS(v) => format!("stloc.s {}", v),
            CilOpcode::Stloc_0 => "stloc.0".to_string(),
            CilOpcode::Stloc_1 => "stloc.1".to_string(),
            CilOpcode::Stloc_2 => "stloc.2".to_string(),
            CilOpcode::Stloc_3 => "stloc.3".to_string(),
            
            // Constants
            CilOpcode::Ldc_I4(v) => format!("ldc.i4 {}", v),
            CilOpcode::Ldc_I4_0 => "ldc.i4.0".to_string(),
            CilOpcode::Ldc_I4_1 => "ldc.i4.1".to_string(),
            CilOpcode::Ldc_I4_2 => "ldc.i4.2".to_string(),
            CilOpcode::Ldc_I4_3 => "ldc.i4.3".to_string(),
            CilOpcode::Ldc_I4_4 => "ldc.i4.4".to_string(),
            CilOpcode::Ldc_I4_5 => "ldc.i4.5".to_string(),
            CilOpcode::Ldc_I4_6 => "ldc.i4.6".to_string(),
            CilOpcode::Ldc_I4_7 => "ldc.i4.7".to_string(),
            CilOpcode::Ldc_I4_8 => "ldc.i4.8".to_string(),
            CilOpcode::Ldc_I4_M1 => "ldc.i4.m1".to_string(),
            CilOpcode::Ldc_I8(v) => format!("ldc.i8 {}", v),
            CilOpcode::Ldc_R4(v) => format!("ldc.r4 {}", v),
            CilOpcode::Ldc_R8(v) => format!("ldc.r8 {}", v),
            CilOpcode::Ldnull => "ldnull".to_string(),
            
            // Arithmetic
            CilOpcode::Add => "add".to_string(),
            CilOpcode::Add_Ovf => "add.ovf".to_string(),
            CilOpcode::Add_Ovf_Un => "add.ovf.un".to_string(),
            CilOpcode::Sub => "sub".to_string(),
            CilOpcode::Sub_Ovf => "sub.ovf".to_string(),
            CilOpcode::Sub_Ovf_Un => "sub.ovf.un".to_string(),
            CilOpcode::Mul => "mul".to_string(),
            CilOpcode::Mul_Ovf => "mul.ovf".to_string(),
            CilOpcode::Mul_Ovf_Un => "mul.ovf.un".to_string(),
            CilOpcode::Div => "div".to_string(),
            CilOpcode::Div_Un => "div.un".to_string(),
            CilOpcode::Rem => "rem".to_string(),
            CilOpcode::Rem_Un => "rem.un".to_string(),
            CilOpcode::Neg => "neg".to_string(),
            CilOpcode::And => "and".to_string(),
            CilOpcode::Or => "or".to_string(),
            CilOpcode::Xor => "xor".to_string(),
            CilOpcode::Not => "not".to_string(),
            CilOpcode::Shl => "shl".to_string(),
            CilOpcode::Shr => "shr".to_string(),
            CilOpcode::Shr_Un => "shr.un".to_string(),
            
            // Comparison
            CilOpcode::Ceq => "ceq".to_string(),
            CilOpcode::Cgt => "cgt".to_string(),
            CilOpcode::Cgt_Un => "cgt.un".to_string(),
            CilOpcode::Clt => "clt".to_string(),
            CilOpcode::Clt_Un => "clt.un".to_string(),
            CilOpcode::Cge => "cge".to_string(),
            CilOpcode::Cge_Un => "cge.un".to_string(),
            CilOpcode::Cle => "cle".to_string(),
            CilOpcode::Cle_Un => "cle.un".to_string(),
            
            // Conversion
            CilOpcode::Conv_I1 => "conv.i1".to_string(),
            CilOpcode::Conv_I2 => "conv.i2".to_string(),
            CilOpcode::Conv_I4 => "conv.i4".to_string(),
            CilOpcode::Conv_I8 => "conv.i8".to_string(),
            CilOpcode::Conv_U1 => "conv.u1".to_string(),
            CilOpcode::Conv_U2 => "conv.u2".to_string(),
            CilOpcode::Conv_U4 => "conv.u4".to_string(),
            CilOpcode::Conv_U8 => "conv.u8".to_string(),
            CilOpcode::Conv_R4 => "conv.r4".to_string(),
            CilOpcode::Conv_R8 => "conv.r8".to_string(),
            CilOpcode::Conv_R_Un => "conv.r.un".to_string(),
            
            // Branching
            CilOpcode::Br(l) => format!("br {}", l.name),
            CilOpcode::Br_S(l) => format!("br.s {}", l.name),
            CilOpcode::Brtrue(l) => format!("brtrue {}", l.name),
            CilOpcode::Brtrue_S(l) => format!("brtrue.s {}", l.name),
            CilOpcode::Brfalse(l) => format!("brfalse {}", l.name),
            CilOpcode::Brfalse_S(l) => format!("brfalse.s {}", l.name),
            CilOpcode::Beq(l) => format!("beq {}", l.name),
            CilOpcode::Beq_S(l) => format!("beq.s {}", l.name),
            CilOpcode::Bne_Un(l) => format!("bne.un {}", l.name),
            CilOpcode::Bne_Un_S(l) => format!("bne.un.s {}", l.name),
            CilOpcode::Blt(l) => format!("blt {}", l.name),
            CilOpcode::Blt_S(l) => format!("blt.s {}", l.name),
            CilOpcode::Blt_Un(l) => format!("blt.un {}", l.name),
            CilOpcode::Blt_Un_S(l) => format!("blt.un.s {}", l.name),
            CilOpcode::Bgt(l) => format!("bgt {}", l.name),
            CilOpcode::Bgt_S(l) => format!("bgt.s {}", l.name),
            CilOpcode::Bgt_Un(l) => format!("bgt.un {}", l.name),
            CilOpcode::Bgt_Un_S(l) => format!("bgt.un.s {}", l.name),
            CilOpcode::Ble(l) => format!("ble {}", l.name),
            CilOpcode::Ble_S(l) => format!("ble.s {}", l.name),
            CilOpcode::Ble_Un(l) => format!("ble.un {}", l.name),
            CilOpcode::Ble_Un_S(l) => format!("ble.un.s {}", l.name),
            CilOpcode::Bge(l) => format!("bge {}", l.name),
            CilOpcode::Bge_S(l) => format!("bge.s {}", l.name),
            CilOpcode::Bge_Un(l) => format!("bge.un {}", l.name),
            CilOpcode::Bge_Un_S(l) => format!("bge.un.s {}", l.name),
            CilOpcode::Switch(labels) => {
                let targets: Vec<String> = labels.iter().map(|l| l.name.clone()).collect();
                format!("switch ({})", targets.join(", "))
            }
            
            // Object model
            CilOpcode::Newobj(m, args) => {
                if args.is_empty() {
                    format!("newobj instance {}::.ctor()", m.full_name)
                } else {
                    format!("newobj instance {}::.ctor({})", m.full_name, 
                        args.iter().map(|a| a.to_ilasm()).collect::<Vec<_>>().join(", "))
                }
            }
            CilOpcode::Newarr(t) => format!("newarr {}", t.to_ilasm()),
            CilOpcode::Initobj(t) => format!("initobj {}", t.to_ilasm()),
            CilOpcode::Ldelem(t) => format!("ldelem {}", t.to_ilasm()),
            CilOpcode::Ldelem_1 => "ldelem.i1".to_string(),
            CilOpcode::Ldelem_I => "ldelem.i".to_string(),
            CilOpcode::Ldelem_Ref => "ldelem.ref".to_string(),
            CilOpcode::Stelem(t) => format!("stelem {}", t.to_ilasm()),
            CilOpcode::Stelem_1 => "stelem.i1".to_string(),
            CilOpcode::Stelem_I => "stelem.i".to_string(),
            CilOpcode::Stelem_Ref => "stelem.ref".to_string(),
            CilOpcode::Ldlen => "ldlen".to_string(),
            
            // Field access
            CilOpcode::Ldfld(f) => format!("ldfld {}::{}", f.owner_type, f.field_name),
            CilOpcode::Ldflda(f) => format!("ldflda {}::{}", f.owner_type, f.field_name),
            CilOpcode::Stfld(f) => format!("stfld {}::{}", f.owner_type, f.field_name),
            CilOpcode::Ldsfld(f) => format!("ldsfld {}::{}", f.owner_type, f.field_name),
            CilOpcode::Ldsflda(f) => format!("ldsflda {}::{}", f.owner_type, f.field_name),
            CilOpcode::Stsfld(f) => format!("stsfld {}::{}", f.owner_type, f.field_name),
            
            // Object operations
            CilOpcode::Ldobj(t) => format!("ldobj {}", t.to_ilasm()),
            CilOpcode::Stobj(t) => format!("stobj {}", t.to_ilasm()),
            CilOpcode::Cpobj(t) => format!("cpobj {}", t.to_ilasm()),
            CilOpcode::Box(t) => format!("box {}", t.to_ilasm()),
            CilOpcode::Unbox(t) => format!("unbox {}", t.to_ilasm()),
            CilOpcode::Unbox_Any(t) => format!("unbox.any {}", t.to_ilasm()),
            CilOpcode::Castclass(t) => format!("castclass {}", t.to_ilasm()),
            CilOpcode::Isinst(t) => format!("isinst {}", t.to_ilasm()),
            
            // Method calls
            CilOpcode::Call(m) => format!("call {} {}", m.ret_type.to_ilasm(), m.full_name),
            CilOpcode::Callvirt(m) => format!("callvirt {} {}", m.ret_type.to_ilasm(), m.full_name),
            CilOpcode::Calli(m) => format!("calli {} {}", m.ret_type.to_ilasm(), m.full_name),
            
            // Init
            CilOpcode::InitObj(t) => format!("initobj {}", t.to_ilasm()),
            
            // Strings
            CilOpcode::Ldstr(s) => format!("ldstr \"{}\"", s.escape_debug()),
            
            // Array
            CilOpcode::Mkrefany(t) => format!("mkrefany {}", t.to_ilasm()),
            CilOpcode::Refanyval(t) => format!("refanyval {}", t.to_ilasm()),
            CilOpcode::Refanytype => "refanytype".to_string(),
            CilOpcode::Refanyval => "refanyval".to_string(),
            
            // Exception handling
            CilOpcode::Throw => "throw".to_string(),
            CilOpcode::Rethrow => "rethrow".to_string(),
            CilOpcode::Endfinally => "endfilter".to_string(),
            CilOpcode::Leave(l) => format!("leave {}", l.name),
            CilOpcode::Leave_S(l) => format!("leave.s {}", l.name),
            
            // Memory
            CilOpcode::Cpblk => "cpblk".to_string(),
            CilOpcode::Initblk => "initblk".to_string(),
            CilOpcode::Localloc => "localloc".to_string(),
            CilOpcode::Endfilter => "endfilter".to_string(),
        }
    }
}

/// CIL type representation
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CilType {
    Void,
    Bool,
    Char,
    I1,
    U1,
    I2,
    U2,
    I4,
    U4,
    I8,
    U8,
    R4,
    R8,
    I,
    U,
    Int,
    UInt,
    String,
    Object,
    TypedRef,
    Custom(String),
    ManagedPtr(Box<CilType>),
    ByRef(Box<CilType>),
    Array(Box<CilType>),
    ArrayType {
        element_type: Box<CilType>,
        rank: u32,
    },
    GenericInst {
        type_name: String,
        args: Vec<CilType>,
    },
    FunctionPtr {
        params: Vec<CilType>,
        ret: Box<CilType>,
        convention: String,
    },
}

impl CilType {
    /// Map WClang type to CIL type
    pub fn from_wctype(wc_type: &WCType) -> CilType {
        match wc_type {
            WCType::Int => CilType::I4,
            WCType::Float => CilType::R8,
            WCType::Bool => CilType::Boolean,
            WCType::String => CilType::String,
            WCType::Void => CilType::Void,
            WCType::Null => CilType::Object,
            WCType::Any => CilType::Object,
            WCType::Array(t) => CilType::Array(Box::new(CilType::from_wctype(t))),
            WCType::Optional(t) => CilType::from_wctype(t),
            WCType::Struct(name, _) => CilType::Custom(name.clone()),
            WCType::Class(name, _) => CilType::Custom(name.clone()),
            WCType::Enum(name) => CilType::Custom(name.clone()),
            WCType::Tensor(t, _) => CilType::from_wctype(t),
            WCType::Map(_, _) => CilType::Custom("System.Collections.Generic.Dictionary`2".to_string()),
            WCType::Generic(name) => CilType::GenericInst {
                type_name: name.clone(),
                args: vec![],
            },
            WCType::Func { params, return_type } => CilType::FunctionPtr {
                params: params.iter().map(CilType::from_wctype).collect(),
                ret: Box::new(CilType::from_wctype(return_type)),
                convention: "default".to_string(),
            },
        }
    }
    
    /// Get ILASM representation
    pub fn to_ilasm(&self) -> String {
        match self {
            CilType::Void => "void".to_string(),
            CilType::Bool => "bool".to_string(),
            CilType::Char => "char".to_string(),
            CilType::I1 => "int8".to_string(),
            CilType::U1 => "unsigned int8".to_string(),
            CilType::I2 => "int16".to_string(),
            CilType::U2 => "unsigned int16".to_string(),
            CilType::I4 => "int32".to_string(),
            CilType::U4 => "unsigned int32".to_string(),
            CilType::I8 => "int64".to_string(),
            CilType::U8 => "unsigned int64".to_string(),
            CilType::R4 => "float32".to_string(),
            CilType::R8 => "float64".to_string(),
            CilType::I => "native int".to_string(),
            CilType::U => "native unsigned int".to_string(),
            CilType::Int => "int32".to_string(),
            CilType::UInt => "unsigned int32".to_string(),
            CilType::String => "string".to_string(),
            CilType::Object => "object".to_string(),
            CilType::TypedRef => "typedref".to_string(),
            CilType::Custom(name) => name.clone(),
            CilType::ManagedPtr(t) => format!("{}*", t.to_ilasm()),
            CilType::ByRef(t) => format!("{}&", t.to_ilasm()),
            CilType::Array(t) => format!("{}[]", t.to_ilasm()),
            CilType::ArrayType { element_type, rank } => {
                if *rank == 1 {
                    format!("{}[]", element_type.to_ilasm())
                } else {
                    format!("{}[{}]", element_type.to_ilasm(), ",".repeat(*rank as usize - 1))
                }
            }
            CilType::GenericInst { type_name, args } => {
                if args.is_empty() {
                    type_name.clone()
                } else {
                    format!("{}<{}>", type_name, 
                        args.iter().map(|a| a.to_ilasm()).collect::<Vec<_>>().join(", "))
                }
            }
            CilType::FunctionPtr { params, ret, convention } => {
                format!("method {} {}*{}({})", convention, ret.to_ilasm(),
                    params.iter().map(|p| p.to_ilasm()).collect::<Vec<_>>().join(", "))
            }
        }
    }
}

/// Boolean type alias for CIL
pub type Boolean = bool;

/// Label reference for branching
#[derive(Debug, Clone)]
pub struct LabelRef {
    pub name: String,
    pub offset: Option<usize>,
}

impl LabelRef {
    pub fn new(name: &str) -> Self {
        LabelRef { name: name.to_string(), offset: None }
    }
}

/// Method reference for calls
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MethodRef {
    pub owner_type: String,
    pub method_name: String,
    pub full_name: String,
    pub params: Vec<CilType>,
    pub ret_type: CilType,
    pub calling_convention: String,
    pub generic_params: usize,
}

impl MethodRef {
    pub fn new(owner: &str, name: &str, params: Vec<CilType>, ret: CilType) -> Self {
        let full = if params.is_empty() {
            format!("{}::{}()", owner, name)
        } else {
            let param_strs: Vec<String> = params.iter().map(|p| p.to_ilasm()).collect();
            format!("{}::{}({})", owner, name, param_strs.join(", "))
        };
        MethodRef {
            owner_type: owner.to_string(),
            method_name: name.to_string(),
            full_name: full,
            params,
            ret_type: ret,
            calling_convention: "default".to_string(),
            generic_params: 0,
        }
    }
}

/// Field reference
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldRef {
    pub owner_type: String,
    pub field_name: String,
    pub field_type: CilType,
}

impl FieldRef {
    pub fn new(owner: &str, name: &str, field_type: CilType) -> Self {
        FieldRef {
            owner_type: owner.to_string(),
            field_name: name.to_string(),
            field_type,
        }
    }
}

/// CIL instruction operand
#[derive(Debug, Clone)]
pub enum CilOperand {
    Int32(i32),
    Int64(i64),
    Float32(f32),
    Float64(f64),
    String(String),
    Type(CilType),
    Method(MethodRef),
    Field(FieldRef),
    Label(String),
}

impl CilOperand {
    fn to_ilasm(&self) -> String {
        match self {
            CilOperand::Int32(v) => v.to_string(),
            CilOperand::Int64(v) => v.to_string(),
            CilOperand::Float32(v) => v.to_string(),
            CilOperand::Float64(v) => v.to_string(),
            CilOperand::String(s) => format!("\"{}\"", s.escape_debug()),
            CilOperand::Type(t) => t.to_ilasm(),
            CilOperand::Method(m) => m.full_name.clone(),
            CilOperand::Field(f) => format!("{}::{}", f.owner_type, f.field_name),
            CilOperand::Label(l) => l.clone(),
        }
    }
}

/// Compiled method body
#[derive(Debug, Clone)]
pub struct CilMethodBody {
    pub instructions: Vec<CilInstruction>,
    pub max_stack: usize,
    pub local_vars: Vec<CilLocalVar>,
    pub has_this: bool,
}

impl Default for CilMethodBody {
    fn default() -> Self {
        CilMethodBody {
            instructions: Vec::new(),
            max_stack: 0,
            local_vars: Vec::new(),
            has_this: false,
        }
    }
}

impl CilMethodBody {
    pub fn new() -> Self {
        Self::default()
    }
    
    pub fn add_instruction(&mut self, op: CilOpcode) {
        self.instructions.push(CilInstruction { op });
    }
    
    pub fn to_ilasm(&self) -> String {
        let mut lines = Vec::new();
        
        // Max stack
        lines.push(format!("  .maxstack {}", self.max_stack));
        
        // Local variables
        if !self.local_vars.is_empty() {
            let locals_str = self.local_vars.iter()
                .map(|l| {
                    match &l.init_opt {
                        Some(val) => format!("{} {} = {}", l.var_type.to_ilasm(), l.name, val),
                        None => format!("{} {}", l.var_type.to_ilasm(), l.name),
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!("  .locals ({})", locals_str));
        }
        
        // Instructions
        for inst in &self.instructions {
            lines.push(format!("  {}", inst.op.to_ilasm()));
        }
        
        lines.join("\n")
    }
}

/// CIL instruction
#[derive(Debug, Clone)]
pub struct CilInstruction {
    pub op: CilOpcode,
}

/// Local variable declaration
#[derive(Debug, Clone)]
pub struct CilLocalVar {
    pub name: String,
    pub var_type: CilType,
    pub init_opt: Option<String>,
}

impl CilLocalVar {
    pub fn new(name: &str, var_type: CilType) -> Self {
        CilLocalVar {
            name: name.to_string(),
            var_type,
            init_opt: None,
        }
    }
}

/// CIL Emitter - compiles WClang AST to CIL bytecode
pub struct CilEmitter {
    /// Current instruction buffer
    instructions: Vec<CilInstruction>,
    /// Current stack depth
    stack_depth: usize,
    /// Maximum stack depth encountered
    max_stack: usize,
    /// Local variable slots
    local_vars: HashMap<String, usize>,
    /// Parameter slots
    param_slots: HashMap<String, usize>,
    /// Labels created but not yet resolved
    pending_labels: Vec<(String, usize)>,
    /// Label definitions
    labels: HashMap<String, usize>,
    /// Label name counter
    label_counter: usize,
}

impl CilEmitter {
    pub fn new() -> Self {
        CilEmitter {
            instructions: Vec::new(),
            stack_depth: 0,
            max_stack: 0,
            local_vars: HashMap::new(),
            param_slots: HashMap::new(),
            pending_labels: Vec::new(),
            labels: HashMap::new(),
            label_counter: 0,
        }
    }
    
    /// Create a new label
    pub fn create_label(&mut self) -> String {
        let name = format!("IL_{:04X}", self.label_counter);
        self.label_counter += 1;
        name
    }
    
    /// Mark a label at the current position
    pub fn mark_label(&mut self, name: &str) {
        let offset = self.instructions.len();
        self.labels.insert(name.to_string(), offset);
    }
    
    /// Emit an opcode
    pub fn emit(&mut self, op: CilOpcode) {
        self.update_stack(&op);
        self.instructions.push(CilInstruction { op });
    }
    
    /// Update stack depth tracking
    fn update_stack(&mut self, op: &CilOpcode) {
        let (push, pop) = self.stack_effect(op);
        if self.stack_depth < pop {
            self.stack_depth = 0;
        } else {
            self.stack_depth -= pop;
        }
        self.stack_depth += push;
        if self.stack_depth > self.max_stack {
            self.max_stack = self.stack_depth;
        }
    }
    
    /// Calculate stack effect (pushes, pops) for an opcode
    fn stack_effect(&self, op: &CilOpcode) -> (usize, usize) {
        match op {
            // No stack effect
            CilOpcode::Nop | CilOpcode::Br(_) | CilOpcode::Br_S(_)
            | CilOpcode::Leave(_) | CilOpcode::Leave_S(_)
            | CilOpcode::Switch(_) => (0, 0),
            
            // Pop 1
            CilOpcode::Pop => (0, 1),
            
            // Dup - push copy of top
            CilOpcode::Dup => (1, 1),
            
            // Load arg - push 1
            CilOpcode::Ldarg(_) | CilOpcode::LdargS(_) 
            | CilOpcode::Ldarg_0 | CilOpcode::Ldarg_1 
            | CilOpcode::Ldarg_2 | CilOpcode::Ldarg_3 => (1, 0),
            
            // Store arg - pop 1
            CilOpcode::Starg(_) | CilOpcode::StargS(_) => (0, 1),
            
            // Load local - push 1
            CilOpcode::Ldloc(_) | CilOpcode::LdlocS(_)
            | CilOpcode::Ldloc_0 | CilOpcode::Ldloc_1
            | CilOpcode::Ldloc_2 | CilOpcode::Ldloc_3 => (1, 0),
            
            // Store local - pop 1
            CilOpcode::Stloc(_) | CilOpcode::StlocS(_)
            | CilOpcode::Stloc_0 | CilOpcode::Stloc_1
            | CilOpcode::Stloc_2 | CilOpcode::Stloc_3 => (0, 1),
            
            // Constants - push 1
            CilOpcode::Ldc_I4(_) | CilOpcode::Ldc_I4_0 | CilOpcode::Ldc_I4_1
            | CilOpcode::Ldc_I4_2 | CilOpcode::Ldc_I4_3 | CilOpcode::Ldc_I4_4
            | CilOpcode::Ldc_I4_5 | CilOpcode::Ldc_I4_6 | CilOpcode::Ldc_I4_7
            | CilOpcode::Ldc_I4_8 | CilOpcode::Ldc_I4_M1
            | CilOpcode::Ldc_I8(_) | CilOpcode::Ldc_R4(_)
            | CilOpcode::Ldc_R8(_) | CilOpcode::Ldnull => (1, 0),
            
            // Binary ops - pop 2, push 1
            CilOpcode::Add | CilOpcode::Add_Ovf | CilOpcode::Add_Ovf_Un
            | CilOpcode::Sub | CilOpcode::Sub_Ovf | CilOpcode::Sub_Ovf_Un
            | CilOpcode::Mul | CilOpcode::Mul_Ovf | CilOpcode::Mul_Ovf_Un
            | CilOpcode::Div | CilOpcode::Div_Un
            | CilOpcode::Rem | CilOpcode::Rem_Un
            | CilOpcode::And | CilOpcode::Or | CilOpcode::Xor
            | CilOpcode::Shl | CilOpcode::Shr | CilOpcode::Shr_Un
            | CilOpcode::Ceq | CilOpcode::Cgt | CilOpcode::Cgt_Un
            | CilOpcode::Clt | CilOpcode::Clt_Un
            | CilOpcode::Cge | CilOpcode::Cge_Un
            | CilOpcode::Cle | CilOpcode::Cle_Un => (1, 2),
            
            // Unary ops - pop 1, push 1
            CilOpcode::Neg | CilOpcode::Not
            | CilOpcode::Conv_I1 | CilOpcode::Conv_I2 | CilOpcode::Conv_I4
            | CilOpcode::Conv_I8 | CilOpcode::Conv_U1 | CilOpcode::Conv_U2
            | CilOpcode::Conv_U4 | CilOpcode::Conv_U8
            | CilOpcode::Conv_R4 | CilOpcode::Conv_R8 | CilOpcode::Conv_R_Un => (1, 1),
            
            // Branch - no stack effect
            CilOpcode::Brtrue(_) | CilOpcode::Brtrue_S(_)
            | CilOpcode::Brfalse(_) | CilOpcode::Brfalse_S(_)
            | CilOpcode::Beq(_) | CilOpcode::Beq_S(_)
            | CilOpcode::Bne_Un(_) | CilOpcode::Bne_Un_S(_)
            | CilOpcode::Blt(_) | CilOpcode::Blt_S(_)
            | CilOpcode::Blt_Un(_) | CilOpcode::Blt_Un_S(_)
            | CilOpcode::Bgt(_) | CilOpcode::Bgt_S(_)
            | CilOpcode::Bgt_Un(_) | CilOpcode::Bgt_Un_S(_)
            | CilOpcode::Ble(_) | CilOpcode::Ble_S(_)
            | CilOpcode::Ble_Un(_) | CilOpcode::Ble_Un_S(_)
            | CilOpcode::Bge(_) | CilOpcode::Bge_S(_)
            | CilOpcode::Bge_Un(_) | CilOpcode::Bge_Un_S(_) => (0, 0),
            
            // Ret - pop return value or nothing
            CilOpcode::Ret => (0, 0), // Assume caller handles stack
            
            // Load string - push 1
            CilOpcode::Ldstr(_) => (1, 0),
            
            // Field access
            CilOpcode::Ldfld(_) | CilOpcode::Ldsfld(_) => (1, 0),
            CilOpcode::Stfld(_) | CilOpcode::Stsfld(_) => (0, 2),
            CilOpcode::Ldflda(_) | CilOpcode::Ldsflda(_) => (1, 0),
            
            // Array operations
            CilOpcode::Newarr(_) => (1, 1), // push size, push array ref
            CilOpcode::Ldelem_1 | CilOpcode::Ldelem_I | CilOpcode::Ldelem_Ref => (1, 2),
            CilOpcode::Ldelem(_) => (1, 2),
            CilOpcode::Stelem_1 | CilOpcode::Stelem_I | CilOpcode::Stelem_Ref => (0, 3),
            CilOpcode::Stelem(_) => (0, 3),
            CilOpcode::Ldlen => (1, 1),
            
            // Object operations
            CilOpcode::Ldobj(_) => (1, 1),
            CilOpcode::Stobj(_) => (0, 2),
            CilOpcode::Initobj(_) => (0, 1),
            CilOpcode::Box(_) | CilOpcode::Unbox(_) | CilOpcode::Unbox_Any(_)
            | CilOpcode::Castclass(_) | CilOpcode::Isinst(_) => (1, 1),
            
            // Newobj - push object ref (pops all args)
            CilOpcode::Newobj(_, args) => (1, args.len()),
            
            // Call - push return value
            CilOpcode::Call(_) | CilOpcode::Callvirt(_) | CilOpcode::Calli(_) => (1, 0),
            
            // Exception handling
            CilOpcode::Throw | CilOpcode::Rethrow => (0, 1),
            CilOpcode::Endfinally | CilOpcode::Endfilter => (0, 0),
            
            // Memory
            CilOpcode::Localloc => (1, 1),
            CilOpcode::Cpblk | CilOpcode::Initblk => (0, 3),
            
            // Misc
            CilOpcode::Mkrefany(_) | CilOpcode::Refanyval(_)
            | CilOpcode::Refanytype | CilOpcode::Refanyval => (1, 1),
            CilOpcode::Cpobj(_) => (0, 2),
        }
    }
    
    /// Register a local variable
    pub fn register_local(&mut self, name: &str) -> usize {
        let slot = self.local_vars.len();
        self.local_vars.insert(name.to_string(), slot);
        slot
    }
    
    /// Register a parameter
    pub fn register_param(&mut self, name: &str) -> usize {
        let slot = self.param_slots.len();
        self.param_slots.insert(name.to_string(), slot);
        slot
    }
    
    /// Get local variable slot
    pub fn get_local_slot(&self, name: &str) -> Option<usize> {
        self.local_vars.get(name).copied()
    }
    
    /// Get parameter slot
    pub fn get_param_slot(&self, name: &str) -> Option<usize> {
        self.param_slots.get(name).copied()
    }
    
    /// Compile expression to CIL
    pub fn compile_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::IntLiteral(v) => {
                self.load_int(*v as i32);
            }
            Expr::FloatLiteral(v) => {
                self.load_float(*v);
            }
            Expr::StringLiteral(s) => {
                self.emit(CilOpcode::Ldstr(s.clone()));
            }
            Expr::BoolLiteral(b) => {
                if *b {
                    self.emit(CilOpcode::Ldc_I4_1);
                } else {
                    self.emit(CilOpcode::Ldc_I4_0);
                }
            }
            Expr::Null => {
                self.emit(CilOpcode::Ldnull);
            }
            Expr::Identifier(name) => {
                self.load_identifier(name);
            }
            Expr::Binary { left, op, right } => {
                self.compile_expr(left);
                self.compile_expr(right);
                self.emit_binary_op(op);
            }
            Expr::Unary { op, operand } => {
                self.compile_expr(operand);
                self.emit_unary_op(op);
            }
            Expr::Call { callee, args, .. } => {
                self.compile_call(callee, args);
            }
            Expr::MemberAccess { obj, member, .. } => {
                self.compile_member_access(obj, member);
            }
            Expr::Index { obj, index } => {
                self.compile_index_access(obj, index);
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                self.compile_ternary(cond, then_expr, else_expr);
            }
            Expr::Assignment { target, op, value } => {
                self.compile_assignment(target, op, value);
            }
            _ => {
                self.emit(CilOpcode::Ldnull);
            }
        }
    }
    
    /// Load integer constant
    fn load_int(&mut self, v: i32) {
        match v {
            -1 => self.emit(CilOpcode::Ldc_I4_M1),
            0 => self.emit(CilOpcode::Ldc_I4_0),
            1 => self.emit(CilOpcode::Ldc_I4_1),
            2 => self.emit(CilOpcode::Ldc_I4_2),
            3 => self.emit(CilOpcode::Ldc_I4_3),
            4 => self.emit(CilOpcode::Ldc_I4_4),
            5 => self.emit(CilOpcode::Ldc_I4_5),
            6 => self.emit(CilOpcode::Ldc_I4_6),
            7 => self.emit(CilOpcode::Ldc_I4_7),
            8 => self.emit(CilOpcode::Ldc_I4_8),
            _ => self.emit(CilOpcode::Ldc_I4(v)),
        }
    }
    
    /// Load float constant
    fn load_float(&mut self, v: f64) {
        if *v as f32 as f64 == v {
            self.emit(CilOpcode::Ldc_R4(*v as f32));
        } else {
            self.emit(CilOpcode::Ldc_R8(v));
        }
    }
    
    /// Load identifier (local var or param)
    fn load_identifier(&mut self, name: &str) {
        if let Some(slot) = self.get_param_slot(name) {
            self.load_arg(slot);
        } else if let Some(slot) = self.get_local_slot(name) {
            self.load_local(slot);
        } else {
            self.emit(CilOpcode::Ldnull);
        }
    }
    
    /// Load argument
    fn load_arg(&mut self, slot: usize) {
        match slot {
            0 => self.emit(CilOpcode::Ldarg_0),
            1 => self.emit(CilOpcode::Ldarg_1),
            2 => self.emit(CilOpcode::Ldarg_2),
            3 => self.emit(CilOpcode::Ldarg_3),
            _ if slot <= 255 => self.emit(CilOpcode::LdargS(slot as i8)),
            _ => self.emit(CilOpcode::Ldarg(slot as u16)),
        }
    }
    
    /// Load local variable
    fn load_local(&mut self, slot: usize) {
        match slot {
            0 => self.emit(CilOpcode::Ldloc_0),
            1 => self.emit(CilOpcode::Ldloc_1),
            2 => self.emit(CilOpcode::Ldloc_2),
            3 => self.emit(CilOpcode::Ldloc_3),
            _ if slot <= 255 => self.emit(CilOpcode::LdlocS(slot as i8)),
            _ => self.emit(CilOpcode::Ldloc(slot as u16)),
        }
    }
    
    /// Store to local variable
    fn store_local(&mut self, slot: usize) {
        match slot {
            0 => self.emit(CilOpcode::Stloc_0),
            1 => self.emit(CilOpcode::Stloc_1),
            2 => self.emit(CilOpcode::Stloc_2),
            3 => self.emit(CilOpcode::Stloc_3),
            _ if slot <= 255 => self.emit(CilOpcode::StlocS(slot as i8)),
            _ => self.emit(CilOpcode::Stloc(slot as u16)),
        }
    }
    
    /// Emit binary operation
    fn emit_binary_op(&mut self, op: &BinOp) {
        match op {
            BinOp::Add => self.emit(CilOpcode::Add),
            BinOp::Sub => self.emit(CilOpcode::Sub),
            BinOp::Mul => self.emit(CilOpcode::Mul),
            BinOp::Div => self.emit(CilOpcode::Div),
            BinOp::Mod => self.emit(CilOpcode::Rem),
            BinOp::Eq => self.emit(CilOpcode::Ceq),
            BinOp::Ne => {
                self.emit(CilOpcode::Ceq);
                self.emit(CilOpcode::Ldc_I4_0);
                self.emit(CilOpcode::Ceq);
            }
            BinOp::Lt => self.emit(CilOpcode::Clt),
            BinOp::Le => self.emit(CilOpcode::Cle),
            BinOp::Gt => self.emit(CilOpcode::Cgt),
            BinOp::Ge => self.emit(CilOpcode::Cge),
            BinOp::And => self.emit(CilOpcode::And),
            BinOp::Or => self.emit(CilOpcode::Or),
            BinOp::Range => {
                // For range, we emit a pair
                self.emit(CilOpcode::Mkrefany(CilType::I4));
            }
            BinOp::MatMul => {
                // Matrix multiplication - complex, emit placeholder
                self.emit(CilOpcode::Pop);
                self.emit(CilOpcode::Ldnull);
            }
        }
    }
    
    /// Emit unary operation
    fn emit_unary_op(&mut self, op: &UnaryOp) {
        match op {
            UnaryOp::Neg => self.emit(CilOpcode::Neg),
            UnaryOp::Not => self.emit(CilOpcode::Not),
            UnaryOp::ForceUnwrap => {
                // For force unwrap, check for null and throw
                let end = self.create_label();
                self.emit(CilOpcode::Dup);
                let null_label = self.create_label();
                self.emit(CilOpcode::Brfalse(null_label.clone()));
                self.emit(CilOpcode::Br(end.clone()));
                self.mark_label(&null_label);
                self.emit(CilOpcode::Pop);
                self.emit(CilOpcode::Newobj(
                    MethodRef::new("System.Exception", ".ctor", vec![], CilType::Void),
                    vec![]
                ));
                self.emit(CilOpcode::Throw);
                self.mark_label(&end);
            }
        }
    }
    
    /// Compile function call
    fn compile_call(&mut self, callee: &Expr, args: &[Expr]) {
        // Load arguments in order
        for arg in args {
            self.compile_expr(arg);
        }
        
        // Get method reference
        let method_name = match callee.as_ref() {
            Expr::Identifier(name) => name.clone(),
            Expr::MemberAccess { obj, member, .. } => {
                self.compile_expr(obj);
                member.clone()
            }
            _ => "Unknown".to_string(),
        };
        
        // Emit call
        let method_ref = MethodRef::new(
            "WClang",
            &method_name,
            vec![],
            CilType::Object,
        );
        
        self.emit(CilOpcode::Call(method_ref));
    }
    
    /// Compile member access
    fn compile_member_access(&mut self, obj: &Expr, member: &str) {
        self.compile_expr(obj);
        let field_ref = FieldRef::new("WClang", member, CilType::Object);
        self.emit(CilOpcode::Ldfld(field_ref));
    }
    
    /// Compile index access
    fn compile_index_access(&mut self, obj: &Expr, index: &Expr) {
        self.compile_expr(obj);
        self.compile_expr(index);
        self.emit(CilOpcode::Ldelem_1);
    }
    
    /// Compile ternary expression
    fn compile_ternary(&mut self, cond: &Expr, then_expr: &Expr, else_expr: &Expr) {
        let else_label = self.create_label();
        let end_label = self.create_label();
        
        self.compile_expr(cond);
        self.emit(CilOpcode::Brfalse(else_label.clone()));
        
        self.compile_expr(then_expr);
        self.emit(CilOpcode::Br(end_label.clone()));
        
        self.mark_label(&else_label);
        self.compile_expr(else_expr);
        
        self.mark_label(&end_label);
    }
    
    /// Compile assignment
    fn compile_assignment(&mut self, target: &Expr, op: &AssignOp, value: &Expr) {
        self.compile_expr(value);
        
        match op {
            AssignOp::Assign => {
                // Just store the value
                if let Expr::Identifier(name) = target {
                    if let Some(slot) = self.get_local_slot(name) {
                        self.store_local(slot);
                    }
                }
            }
            AssignOp::AddAssign | AssignOp::SubAssign 
            | AssignOp::MulAssign | AssignOp::DivAssign => {
                // Load current value, apply operation, store result
                if let Expr::Identifier(name) = target {
                    if let Some(slot) = self.get_local_slot(name) {
                        self.load_identifier(name);
                        match op {
                            AssignOp::AddAssign => self.emit(CilOpcode::Add),
                            AssignOp::SubAssign => self.emit(CilOpcode::Sub),
                            AssignOp::MulAssign => self.emit(CilOpcode::Mul),
                            AssignOp::DivAssign => self.emit(CilOpcode::Div),
                            _ => {}
                        }
                        self.store_local(slot);
                    }
                }
            }
        }
    }
    
    /// Compile statement
    pub fn compile_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::VarDecl { name, value, .. } => {
                self.compile_expr(value);
                let slot = self.register_local(name);
                self.store_local(slot);
            }
            Stmt::ConstDecl { value, .. } => {
                self.compile_expr(value);
                self.emit(CilOpcode::Pop);
            }
            Stmt::ExprStmt(expr) => {
                self.compile_expr(expr);
                self.emit(CilOpcode::Pop);
            }
            Stmt::Assignment { target, op, value } => {
                self.compile_assignment(target, op, value);
            }
            Stmt::Block(stmts) => {
                for s in stmts {
                    self.compile_stmt(s);
                }
            }
            Stmt::If { cond, then_branch, else_branch } => {
                self.compile_if(cond, then_branch, else_branch.as_deref());
            }
            Stmt::While { cond, body } => {
                self.compile_while(cond, body);
            }
            Stmt::ForIn { var_name, iterable, body } => {
                self.compile_for_in(var_name, iterable, body);
            }
            Stmt::Return(expr) => {
                if let Some(e) = expr {
                    self.compile_expr(e);
                }
                self.emit(CilOpcode::Ret);
            }
            Stmt::TryCatch { try_block, catch_param, catch_block } => {
                self.compile_try_catch(try_block, catch_param.as_ref(), catch_block);
            }
            Stmt::UnsafeBlock(body) => {
                self.compile_stmt(body);
            }
            Stmt::NoAllocBlock(body) => {
                self.compile_stmt(body);
            }
            Stmt::DeferStmt(body) => {
                // Defer is complex - for now just compile normally
                self.compile_stmt(body);
            }
            Stmt::EffectStmt { body, .. } => {
                self.compile_stmt(body);
            }
        }
    }
    
    /// Compile if statement
    fn compile_if(&mut self, cond: &Expr, then_branch: &Stmt, else_branch: Option<&Stmt>) {
        let else_label = self.create_label();
        let end_label = self.create_label();
        
        self.compile_expr(cond);
        self.emit(CilOpcode::Brfalse(else_label.clone()));
        
        self.compile_stmt(then_branch);
        self.emit(CilOpcode::Br(end_label.clone()));
        
        self.mark_label(&else_label);
        
        if let Some(else_stmt) = else_branch {
            self.compile_stmt(else_stmt);
        }
        
        self.mark_label(&end_label);
    }
    
    /// Compile while loop
    fn compile_while(&mut self, cond: &Expr, body: &Stmt) {
        let start_label = self.create_label();
        let end_label = self.create_label();
        
        self.mark_label(&start_label);
        self.compile_expr(cond);
        self.emit(CilOpcode::Brfalse(end_label.clone()));
        
        self.compile_stmt(body);
        self.emit(CilOpcode::Br(start_label.clone()));
        
        self.mark_label(&end_label);
    }
    
    /// Compile for-in loop
    fn compile_for_in(&mut self, var_name: &str, iterable: &Expr, body: &Stmt) {
        // For-in requires iterator support - emit simplified version
        self.compile_expr(iterable);
        
        let loop_label = self.create_label();
        let end_label = self.create_label();
        
        self.mark_label(&loop_label);
        
        // Get enumerator (simplified)
        let get_enum = MethodRef::new("System.Collections.IEnumerable", 
            "GetEnumerator", vec![], CilType::Object);
        self.emit(CilOpcode::Call(get_enum));
        
        // Check MoveNext
        let move_next = MethodRef::new("System.Collections.IEnumerator",
            "MoveNext", vec![], CilType::Bool);
        
        self.emit(CilOpcode::Dup);
        self.emit(CilOpcode::Call(move_next));
        self.emit(CilOpcode::Brfalse(end_label.clone()));
        
        // Get Current
        let current = MethodRef::new("System.Collections.IEnumerator",
            "get_Current", vec![], CilType::Object);
        self.emit(CilOpcode::Call(current));
        
        // Store in local
        let slot = self.register_local(var_name);
        self.store_local(slot);
        
        // Compile body
        self.compile_stmt(body);
        
        self.emit(CilOpcode::Br(loop_label.clone()));
        self.mark_label(&end_label);
        
        self.emit(CilOpcode::Pop);
    }
    
    /// Compile try-catch
    fn compile_try_catch(&mut self, try_block: &Stmt, catch_param: Option<&Param>, catch_block: &Stmt) {
        let catch_label = self.create_label();
        let end_label = self.create_label();
        
        // Try block
        self.compile_stmt(try_block);
        self.emit(CilOpcode::Br(end_label.clone()));
        
        // Catch
        self.mark_label(&catch_label);
        if let Some(param) = catch_param {
            // Store exception in local
            let slot = self.register_local(&param.name);
            self.store_local(slot);
        }
        
        self.compile_stmt(catch_block);
        self.mark_label(&end_label);
    }
    
    /// Finish and get compiled method body
    pub fn finalize(mut self) -> CilMethodBody {
        // Ensure we end with ret if not already present
        if self.instructions.is_empty() || !matches!(self.instructions.last(), Some(i) if matches!(i.op, CilOpcode::Ret)) {
            self.emit(CilOpcode::Ret);
        }
        
        CilMethodBody {
            instructions: self.instructions,
            max_stack: self.max_stack,
            local_vars: self.local_vars.iter()
                .map(|(name, _)| CilLocalVar::new(name, CilType::Object))
                .collect(),
            has_this: self.param_slots.contains_key("this"),
        }
    }
    
    /// Compile a function declaration
    pub fn compile_func_decl(&mut self, func: &FuncDecl) -> CilMethodBody {
        // Register parameters
        for param in &func.params {
            self.register_param(&param.name);
        }
        
        // Compile body
        self.compile_stmt(&func.body);
        
        self.finalize()
    }
    
    /// Compile an entire program
    pub fn compile_program(&mut self, program: &Program) {
        match program {
            Program::Program(decls) => {
                for decl in decls {
                    self.compile_decl(decl);
                }
            }
        }
    }
    
    /// Compile a declaration
    fn compile_decl(&mut self, decl: &TopLevelDecl) {
        match decl {
            TopLevelDecl::FuncDecl(func) => {
                self.compile_func_decl(func);
            }
            TopLevelDecl::StructDecl(_) | TopLevelDecl::ClassDecl(_)
            | TopLevelDecl::EnumDecl(_) | TopLevelDecl::TraitDecl(_)
            | TopLevelDecl::ImplDecl(_) | TopLevelDecl::ModuleDecl(_)
            | TopLevelDecl::ImportDecl(_) | TopLevelDecl::UseDecl(_)
            | TopLevelDecl::ServerDecl(_) | TopLevelDecl::MacroDecl(_)
            | TopLevelDecl::CapabilityDecl(_) | TopLevelDecl::ComponentDecl(_)
            | TopLevelDecl::SignalDecl(_) | TopLevelDecl::AsyncFuncDecl(_)
            | TopLevelDecl::Stmt(_) => {
                // These are type-level declarations - handled by assembly builder
            }
        }
    }
}

impl Default for CilEmitter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_type_mapping() {
        assert_eq!(CilType::from_wctype(&WCType::Int), CilType::I4);
        assert_eq!(CilType::from_wctype(&WCType::Float), CilType::R8);
        assert_eq!(CilType::from_wctype(&WCType::Bool), CilType::Boolean);
        assert_eq!(CilType::from_wctype(&WCType::String), CilType::String);
    }
    
    #[test]
    fn test_opcode_ilasm() {
        assert_eq!(CilOpcode::Add.to_ilasm(), "add");
        assert_eq!(CilOpcode::Ldc_I4(42).to_ilasm(), "ldc.i4 42");
        assert_eq!(CilOpcode::Ret.to_ilasm(), "ret");
    }
    
    #[test]
    fn test_label_creation() {
        let mut emitter = CilEmitter::new();
        let label1 = emitter.create_label();
        let label2 = emitter.create_label();
        assert_eq!(label1, "IL_0000");
        assert_eq!(label2, "IL_0001");
    }
    
    #[test]
    fn test_local_registration() {
        let mut emitter = CilEmitter::new();
        let slot1 = emitter.register_local("x");
        let slot2 = emitter.register_local("y");
        assert_eq!(slot1, 0);
        assert_eq!(slot2, 1);
        assert_eq!(emitter.get_local_slot("x"), Some(0));
        assert_eq!(emitter.get_local_slot("y"), Some(1));
    }
}
