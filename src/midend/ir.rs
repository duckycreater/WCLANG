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

// ============================================================================
// Newtype identifiers (preferred API for builder)
// ============================================================================

/// SSA value identifier. Monotonically increasing, scoped to a function.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueId(pub u32);

/// Basic block identifier, scoped to a function.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BasicBlockId(pub u32);

/// Function identifier, scoped to a module.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FunctionId(pub u32);

impl ValueId {
    pub fn raw(self) -> u32 {
        self.0
    }
}
impl BasicBlockId {
    pub fn raw(self) -> u32 {
        self.0
    }
}
impl FunctionId {
    pub fn raw(self) -> u32 {
        self.0
    }
}

// ============================================================================
// FunctionBuilder — fluent IR construction API
// ============================================================================

/// Helper for incrementally building IR for a single function.
/// Tracks the current block (for inst insertion) and a counter for ValueId.
pub struct FunctionBuilder {
    pub func: IRFunction,
    next_temp: u32,
    next_block: u32,
    current_block: Option<String>,
    /// Map from temp name -> last-seen ValueId (for convenience lookups)
    named: std::collections::HashMap<String, ValueId>,
}

impl FunctionBuilder {
    pub fn new(name: impl Into<String>, params: Vec<IRParam>, ret: IRType) -> Self {
        let mut fb = FunctionBuilder {
            func: IRFunction::new(name, params, ret),
            next_temp: 0,
            next_block: 0,
            current_block: None,
            named: std::collections::HashMap::new(),
        };
        // Pre-create entry block
        let entry = fb.new_block("entry");
        fb.switch_to(entry);
        fb
    }

    /// Allocate a fresh SSA value id (e.g. "%0", "%1").
    pub fn fresh_value(&mut self) -> ValueId {
        let id = ValueId(self.next_temp);
        self.next_temp += 1;
        id
    }

    /// Create a new basic block and return its label.
    pub fn new_block(&mut self, label: &str) -> String {
        let unique = format!("{}_{}", label, self.next_block);
        self.next_block += 1;
        self.func.blocks.push(IRBlock::new(unique.clone()));
        unique
    }

    /// Switch insertion to a specific block label.
    pub fn switch_to(&mut self, label: impl Into<String>) {
        self.current_block = Some(label.into());
    }

    fn cur_block_mut(&mut self) -> &mut IRBlock {
        let lbl = self
            .current_block
            .clone()
            .expect("no current block; call switch_to() first");
        self.func
            .blocks
            .iter_mut()
            .find(|b| b.label == lbl)
            .expect("current block not found in function")
    }

    /// Append an instruction to the current block.
    pub fn push(&mut self, inst: IRInst) {
        self.cur_block_mut().insts.push(inst);
    }

    /// Emit `%dst = const i64 value`.
    pub fn const_int(&mut self, dst: ValueId, value: i64) -> &mut Self {
        self.push(IRInst::Const {
            dst: format!("%{}", dst.0),
            val: IRConst::Int(value),
            ty: IRType::Int,
        });
        self
    }

    /// Emit `%dst = const f64 value`.
    pub fn const_float(&mut self, dst: ValueId, value: f64) -> &mut Self {
        self.push(IRInst::Const {
            dst: format!("%{}", dst.0),
            val: IRConst::Float(value),
            ty: IRType::Float,
        });
        self
    }

    /// Emit `%dst = const bool value`.
    pub fn const_bool(&mut self, dst: ValueId, value: bool) -> &mut Self {
        self.push(IRInst::Const {
            dst: format!("%{}", dst.0),
            val: IRConst::Bool(value),
            ty: IRType::Bool,
        });
        self
    }

    /// Emit `%dst = binop lhs rhs`.
    pub fn binop(&mut self, dst: ValueId, kind: BinOp, lhs: IRValue, rhs: IRValue, ty: IRType) -> &mut Self {
        self.push(IRInst::Binary {
            dst: format!("%{}", dst.0),
            kind,
            lhs,
            rhs,
            ty,
        });
        self
    }

    /// Emit unconditional branch terminator on current block.
    pub fn br(&mut self, target: impl Into<String>) {
        let label = target.into();
        self.cur_block_mut().term = IRTerm::Br { target: label };
    }

    /// Emit conditional branch terminator on current block.
    pub fn cbr(&mut self, cond: IRValue, then_label: impl Into<String>, else_label: impl Into<String>) {
        self.cur_block_mut().term = IRTerm::CBr {
            cond,
            then_label: then_label.into(),
            else_label: else_label.into(),
        };
    }

    /// Emit return terminator on current block.
    pub fn ret(&mut self, value: Option<IRValue>) {
        self.cur_block_mut().term = IRTerm::Ret { value };
    }

    /// Bind a value id to a symbolic name for later lookup.
    pub fn bind_name(&mut self, name: impl Into<String>, value: ValueId) {
        self.named.insert(name.into(), value);
    }

    /// Look up the most recent value id for a symbolic name.
    pub fn lookup(&self, name: &str) -> Option<ValueId> {
        self.named.get(name).copied()
    }

    /// Returns true if the current block has no terminator yet.
    pub fn cur_block_has_no_terminator(&self) -> bool {
        if let Some(ref lbl) = self.current_block {
            self.func
                .blocks
                .iter()
                .find(|b| &b.label == lbl)
                .map(|b| matches!(b.term, IRTerm::Unreachable))
                .unwrap_or(false)
        } else {
            true
        }
    }

    /// Emit a function call instruction.
    pub fn call(
        &mut self,
        func: &str,
        args: Vec<IRValue>,
        ret_ty: IRType,
    ) -> Option<IRValue> {
        let dst = self.fresh_value();
        self.push(IRInst::Call {
            dst: Some(format!("%{}", dst.0)),
            func: func.to_string(),
            args,
            ret_ty,
        });
        Some(IRValue::Temp(format!("%{}", dst.0)))
    }

    /// Emit a PHI node instruction.
    pub fn phi(
        &mut self,
        dst: ValueId,
        ty: IRType,
        incomings: Vec<(IRValue, String)>,
    ) {
        self.push(IRInst::Phi {
            dst: format!("%{}", dst.0),
            ty,
            incomings,
        });
    }

    /// Emit a store to memory.
    pub fn store(&mut self, addr: IRValue, val: IRValue) {
        self.push(IRInst::Store { addr, val });
    }

    /// Emit a load from memory.
    pub fn load(&mut self, dst: ValueId, addr: IRValue, ty: IRType) -> IRValue {
        self.push(IRInst::Load {
            dst: format!("%{}", dst.0),
            addr,
            ty: ty.clone(),
        });
        IRValue::Temp(format!("%{}", dst.0))
    }

    /// Finish building and return the IRFunction.
    pub fn finish(self) -> IRFunction {
        self.func
    }
}

impl Default for IRModule {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ir_module_can_be_constructed() {
        let mut m = IRModule::new();
        let mut fb = FunctionBuilder::new("add", vec![IRParam { name: "a".into(), ty: IRType::Int }, IRParam { name: "b".into(), ty: IRType::Int }], IRType::Int);
        let r = fb.fresh_value();
        fb.binop(r, BinOp::Add, IRValue::Param("a".into()), IRValue::Param("b".into()), IRType::Int);
        fb.ret(Some(IRValue::Temp(format!("%{}", r.0))));
        let func = fb.finish();
        assert_eq!(func.name, "add");
        assert_eq!(func.blocks.len(), 1);
        m.functions.push(func);
        // Round-trip through JSON
        let json = serde_json::to_string(&m).unwrap();
        let back: IRModule = serde_json::from_str(&json).unwrap();
        assert_eq!(back.functions.len(), 1);
        assert_eq!(back.functions[0].name, "add");
    }

    #[test]
    fn function_builder_handles_if_else() {
        let mut fb = FunctionBuilder::new("max", vec![IRParam { name: "a".into(), ty: IRType::Int }, IRParam { name: "b".into(), ty: IRType::Int }], IRType::Int);

        let cmp = fb.fresh_value();
        fb.binop(cmp, BinOp::Gt, IRValue::Param("a".into()), IRValue::Param("b".into()), IRType::Bool);
        let then_bb = fb.new_block("then");
        let else_bb = fb.new_block("else");
        let end_bb = fb.new_block("end");
        fb.cbr(IRValue::Temp(format!("%{}", cmp.0)), then_bb.clone(), else_bb.clone());

        fb.switch_to(&then_bb);
        fb.ret(Some(IRValue::Param("a".into())));

        fb.switch_to(&else_bb);
        fb.ret(Some(IRValue::Param("b".into())));

        fb.switch_to(&end_bb);
        // Unreachable in this simple example; merge after real branches.
        fb.ret(None);

        let func = fb.finish();
        assert_eq!(func.blocks.len(), 4);
    }

    #[test]
    fn valueid_basicblockid_are_copy() {
        let a = ValueId(1);
        let b = a;
        assert_eq!(a, b);
        assert_eq!(BasicBlockId(5), BasicBlockId(5));
    }

    #[test]
    fn ir_const_int_roundtrip() {
        let c = IRConst::Int(42);
        let j = serde_json::to_string(&c).unwrap();
        let back: IRConst = serde_json::from_str(&j).unwrap();
        match back {
            IRConst::Int(v) => assert_eq!(v, 42),
            _ => panic!("wrong variant"),
        }
    }
}
