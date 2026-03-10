// src/midend/ir.rs
//! WC Intermediate Representation (WC-IR)
//! - Designed to be emitted by Python midend (lowerer/monomorphize) as JSON,
//!   and consumed by the Rust backend pipeline (codegen -> LLVM).
//! - Serializable with serde (derive Serialize/Deserialize).
//!
//! Notes:
//!  - IR is deliberately simple but expressive: Module -> Functions -> Blocks -> Insts.
//!  - Values are either SSA-named temporaries or "local" refs for memory.
//!  - Instructions include all ops backend needs: binary, unary, load/store, call, branch, phi, ret.
//!  - Types are simple: Int, Float, Bool, Ptr (opaque), Void, Struct(name), Array(elem).
//!
//! To use:
//!  - Python lowerer should build this IR and `json.dump(ir_module)` to file.
//!  - Rust backend reads JSON and maps IR -> LLVM IR.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// IR Module: top-level container.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IRModule {
    /// Top-level functions in textual order
    pub functions: Vec<IRFunction>,

    /// Optional global constants (string constants etc.)
    #[serde(default)]
    pub globals: Vec<IRGlobal>,
}

/// Global constant
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IRGlobal {
    pub name: String,
    pub ty: IRType,
    /// encodes initializer (for now only string supported)
    #[serde(default)]
    pub init: Option<IRConst>,
}

/// A function in IR.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IRFunction {
    pub name: String,
    pub params: Vec<IRParam>,
    pub ret: IRType,
    /// entry block first
    pub blocks: Vec<IRBlock>,
    /// optional attributes (linkage / visibility)
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
}

/// Function parameter
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IRParam {
    pub name: String,
    pub ty: IRType,
}

/// A basic block containing a sequence of instructions and a terminating terminator.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IRBlock {
    /// Unique block label (ex: "entry", "bb1")
    pub label: String,
    /// Ordered instructions (producing temporaries or side-effects)
    #[serde(default)]
    pub insts: Vec<IRInst>,
    /// Terminator (branch/return)
    pub term: IRTerm,
}

/// Instruction: side-effecting or value-producing
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "op", content = "args")]
pub enum IRInst {
    // value-producing:
    /// %dst = add %a, %b
    Binary {
        dst: String,
        kind: BinOp,
        lhs: IRValue,
        rhs: IRValue,
        ty: IRType,
    },

    /// %dst = unary op %x
    Unary {
        dst: String,
        kind: UnOp,
        src: IRValue,
        ty: IRType,
    },

    /// %dst = const <const>
    Const {
        dst: String,
        val: IRConst,
        ty: IRType,
    },

    /// %dst = load ptr
    Load {
        dst: String,
        addr: IRValue,
        ty: IRType,
    },

    /// store val -> addr
    Store {
        addr: IRValue,
        val: IRValue,
    },

    /// %dst = call func(args...)
    Call {
        dst: Option<String>, // None for void call
        func: String,
        args: Vec<IRValue>,
        ret_ty: IRType,
    },

    /// %dst = getelementptr(base, index...)
    GetPtr {
        dst: String,
        base: IRValue,
        indices: Vec<IRValue>,
        ty: IRType,
    },

    /// pseudo: cast / bitcast
    Cast {
        dst: String,
        src: IRValue,
        from: IRType,
        to: IRType,
    },

    /// phi node: incoming is vector of (value, predecessor_label)
    Phi {
        dst: String,
        ty: IRType,
        incomings: Vec<(IRValue, String)>,
    },

    /// debug / intrinsic / placeholder for lowering-level ops
    Intrinsic {
        name: String,
        args: Vec<IRValue>,
    },
}

/// Terminator kinds (a block ends with exactly one)
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "kind", content = "data")]
pub enum IRTerm {
    /// unconditional branch to label
    Br { target: String },

    /// conditional branch: cond ? then : else
    CBr {
        cond: IRValue,
        then_label: String,
        else_label: String,
    },

    /// return maybe value
    Ret { value: Option<IRValue> },

    /// unreachable / trap
    Unreachable,
}

/// SSA-style value
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "val_kind", content = "val_data")]
pub enum IRValue {
    /// reference to a temporary/virtual register (e.g. "%0")
    Temp(String),

    /// reference to a function parameter (e.g. "$arg0" or name)
    Param(String),

    /// reference to a named global or local memory slot (pointer)
    Named(String),

    /// literal immediate (we keep internal constants typed)
    Imm(IRConst),
}

/// Constant immediate values
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "const_kind", content = "const_data")]
pub enum IRConst {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Null,
}

/// Binary operation kinds (integer/float ops unified; backend distinguishes by ty)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    Xor,
    Shl,
    Shr,
}

/// Unary ops
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum UnOp {
    Neg,
    Not,
}

/// Simplified type system for IR
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type_kind", content = "type_data")]
pub enum IRType {
    Int,                   // i64
    Float,                 // f64
    Bool,                  // i1
    Void,                  // void
    Ptr(Box<IRType>),      // pointer to type (opaque)
    Struct(String),        // named struct (lowerer must describe)
    Array(Box<IRType>),    // array[T]
    Opaque(String),        // platform-specific opaque pointer (ex: runtime object)
}

/// Convenience constructors
impl IRModule {
    pub fn new() -> Self {
        IRModule {
            functions: Vec::new(),
            globals: Vec::new(),
        }
    }
}

impl IRFunction {
    pub fn new(name: impl Into<String>, params: Vec<IRParam>, ret: IRType) -> Self {
        IRFunction {
            name: name.into(),
            params,
            ret,
            blocks: Vec::new(),
            attrs: BTreeMap::new(),
        }
    }
}

impl IRBlock {
    pub fn new(label: impl Into<String>) -> Self {
        IRBlock {
            label: label.into(),
            insts: Vec::new(),
            term: IRTerm::Unreachable,
        }
    }
}

impl IRInst {
    pub fn const_int(dst: impl Into<String>, value: i64) -> Self {
        IRInst::Const {
            dst: dst.into(),
            val: IRConst::Int(value),
            ty: IRType::Int,
        }
    }
}
