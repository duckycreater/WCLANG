// src/backend/llvm/codegen.rs
//! LLVM Code Generation
//! 
//! This module handles the translation of WClang AST to LLVM IR.

use crate::frontend::ast::*;

/// Code generator state
pub struct CodeGen {
    pub locals: Vec<String>,
    pub blocks: Vec<BasicBlock>,
    pub current_block: usize,
}

/// Basic block in LLVM
pub struct BasicBlock {
    pub name: String,
    pub instructions: Vec<Instruction>,
}

impl BasicBlock {
    pub fn new(name: &str) -> Self {
        BasicBlock {
            name: name.to_string(),
            instructions: Vec::new(),
        }
    }
}

/// LLVM instruction
#[derive(Debug, Clone)]
pub enum Instruction {
    Add(String, String, String),
    Sub(String, String, String),
    Mul(String, String, String),
    Div(String, String, String),
    Load(String, String),
    Store(String, String),
    Br(String),
    CondBr { cond: String, then_block: String, else_block: String },
    Ret(Option<String>),
    Call { result: String, func: String, args: Vec<String> },
    Alloca { result: String, type_: String },
    GetElementPtr { result: String, ptr: String, indices: Vec<String> },
    Icmp { result: String, op: String, left: String, right: String },
    Select { result: String, cond: String, then_val: String, else_val: String },
}

impl CodeGen {
    /// Create a new code generator
    pub fn new() -> Self {
        let mut gen = CodeGen {
            locals: Vec::new(),
            blocks: vec![BasicBlock::new("entry")],
            current_block: 0,
        };
        gen
    }

    /// Emit an instruction to the current block
    pub fn emit(&mut self, inst: Instruction) {
        if let Some(block) = self.blocks.get_mut(self.current_block) {
            block.instructions.push(inst);
        }
    }

    /// Create a new basic block and switch to it
    pub fn create_block(&mut self, name: &str) -> usize {
        let id = self.blocks.len();
        self.blocks.push(BasicBlock::new(name));
        id
    }

    /// Switch to a different block
    pub fn switch_to_block(&mut self, id: usize) {
        if id < self.blocks.len() {
            self.current_block = id;
        }
    }

    /// Add a local variable
    pub fn add_local(&mut self, name: &str) {
        self.locals.push(name.to_string());
    }

    /// Generate code for an expression
    pub fn gen_expr(&mut self, _expr: &Expr) -> String {
        // TODO: Implement expression code generation
        format!("%tmp")
    }

    /// Generate code for a statement
    pub fn gen_stmt(&mut self, _stmt: &Stmt) {
        // TODO: Implement statement code generation
    }

    /// Generate code for a function
    pub fn gen_function(&mut self, _func: &FuncDecl) {
        // TODO: Implement function code generation
    }

    /// Generate LLVM IR from the current state
    pub fn generate_ir(&self) -> String {
        let mut ir = String::new();
        
        for block in &self.blocks {
            ir.push_str(&format!("{}:\n", block.name));
            for inst in &block.instructions {
                ir.push_str(&format!("  {}\n", inst));
            }
        }
        
        ir
    }
}

impl Default for CodeGen {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for Instruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Instruction::Add(r, a, b) => write!(f, "{} = add i32 {}, {}", r, a, b),
            Instruction::Sub(r, a, b) => write!(f, "{} = sub i32 {}, {}", r, a, b),
            Instruction::Mul(r, a, b) => write!(f, "{} = mul i32 {}, {}", r, a, b),
            Instruction::Div(r, a, b) => write!(f, "{} = sdiv i32 {}, {}", r, a, b),
            Instruction::Load(r, ptr) => write!(f, "{} = load i32, i32* {}", r, ptr),
            Instruction::Store(val, ptr) => write!(f, "store i32 {}, i32* {}", val, ptr),
            Instruction::Br(label) => write!(f, "br label %{}", label),
            Instruction::CondBr { cond, then_block, else_block } => {
                write!(f, "br i1 {}, label %{}, label %{}", cond, then_block, else_block)
            }
            Instruction::Ret(val) => {
                match val {
                    Some(v) => write!(f, "ret i32 {}", v),
                    None => write!(f, "ret void"),
                }
            }
            Instruction::Call { result, func, args } => {
                write!(f, "{} = call i32 @{}({})", result, func, args.join(", "))
            }
            Instruction::Alloca { result, type_ } => {
                write!(f, "{} = alloca {}", result, type_)
            }
            Instruction::GetElementPtr { result, ptr, indices } => {
                write!(f, "{} = getelementptr i32, i32* {}, {}",
                    result, ptr, indices.iter().map(|i| format!("i32 {}", i)).collect::<Vec<_>>().join(", "))
            }
            Instruction::Icmp { result, op, left, right } => {
                write!(f, "{} = icmp {} i32 {}, {}", result, op, left, right)
            }
            Instruction::Select { result, cond, then_val, else_val } => {
                write!(f, "{} = select i1 {}, i32 {}, i32 {}", result, cond, then_val, else_val)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_code_gen_creation() {
        let gen = CodeGen::new();
        assert_eq!(gen.blocks.len(), 1);
        assert_eq!(gen.current_block, 0);
    }

    #[test]
    fn test_basic_block() {
        let block = BasicBlock::new("test");
        assert_eq!(block.name, "test");
        assert!(block.instructions.is_empty());
    }

    #[test]
    fn test_emit_instruction() {
        let mut gen = CodeGen::new();
        gen.emit(Instruction::Add("%1".to_string(), "%a".to_string(), "%b".to_string()));
        assert_eq!(gen.blocks[0].instructions.len(), 1);
    }
}
