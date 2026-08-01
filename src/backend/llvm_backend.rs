// src/backend/llvm_backend.rs
//!
//! Public surface of the LLVM backend.
//!
//! Two layers live here:
//!
//! 1. The pure-text fallback path (`text::*`) — always available, used for
//!    golden-test IR generation and as a safety net when the inkwell feature
//!    is disabled.
//! 2. The inkwell path — exposed via the `llvm` cargo feature and re-exported
//!    through the same `LLVMBackend` API.
//!
//! Sprint 1 (March milestone) uses this stub for build verification. The
//! inkwell-based generator lives in `backend/llvm/compile.rs` and is
//! wired up by `LLVMBackend::compile`.

use std::path::Path;

#[cfg(feature = "llvm")]
use crate::backend::llvm::compile::compile_with_inkwell;

/// Top-level entry point for the LLVM backend.
///
/// We work over the actual WClang AST: a `Program` is just a sequence of
/// statements (which themselves may declare functions, classes, etc.).
/// For the textual fallback, we walk the program looking for top-level
/// `Decl::Func(...)` items that look like a complete function definition.
pub struct LLVMBackend {
    pub target_triple: String,
    pub opt_level: OptLevel,
    pub dump_ir: bool,
}

/// Optimization level selected for the backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptLevel {
    O0,
    O1,
    O2,
    O3,
}

impl Default for OptLevel {
    fn default() -> Self {
        OptLevel::O2
    }
}

/// Output of a successful compilation.
pub struct CompileOutput {
    pub ir: String,
    pub target: String,
}

impl LLVMBackend {
    /// Construct a backend for the current host with default opt level.
    pub fn new() -> Self {
        Self::for_target(default_target_triple())
    }

    /// Construct a backend targeting an explicit triple.
    pub fn for_target(triple: impl Into<String>) -> Self {
        Self {
            target_triple: triple.into(),
            opt_level: OptLevel::default(),
            dump_ir: false,
        }
    }

    /// Switch optimization level.
    pub fn with_opt(mut self, level: OptLevel) -> Self {
        self.opt_level = level;
        self
    }

    /// Toggle IR dumping.
    pub fn dump_ir_on(mut self) -> Self {
        self.dump_ir = true;
        self
    }

    /// Compile a WClang `Program` into textual LLVM IR.
    ///
    /// The full pipeline runs:
    ///   AST → IR → SSA → IR-level optimizations → LLVM IR
    ///
    /// * With `feature = "llvm"`, defers to the inkwell-based generator.
    /// * Without the feature, falls back to textual IR via `ir_codegen`.
    pub fn compile(&self, program: &crate::frontend::ast::Program) -> Result<CompileOutput, String> {
        // Run the midend pipeline: AST → IR → SSA → optimize.
        let ir_module = crate::midend::lowering::lower_program(program);

        // Build SSA on each function.
        let ssa_module = {
            let mut m = crate::midend::ir::IRModule::new();
            for func in ir_module.functions {
                let ssa_func = crate::midend::ssa::build_ssa(&func);
                m.functions.push(ssa_func);
            }
            m
        };

        // Run IR-level optimizations.
        let opt_module = {
            let mut m = ssa_module;
            for func in m.functions.iter_mut() {
                let (opt, _stats) = crate::midend::optimize::optimize_function(func);
                *func = opt;
            }
            m
        };

        let ir = if cfg!(feature = "llvm") {
            #[cfg(feature = "llvm")]
            {
                compile_with_inkwell(program)?
            }
            #[cfg(not(feature = "llvm"))]
            {
                crate::backend::llvm::ir_codegen::emit_module(&opt_module, &self.target_triple)
            }
        } else {
            crate::backend::llvm::ir_codegen::emit_module(&opt_module, &self.target_triple)
        };

        if self.dump_ir {
            eprintln!("--- LLVM IR (target={}) ---", self.target_triple);
            eprintln!("{}", ir);
        }

        Ok(CompileOutput {
            ir,
            target: self.target_triple.clone(),
        })
    }

    /// Convenience: write the emitted IR to `path`.
    pub fn compile_to_file(&self, program: &crate::frontend::ast::Program, path: &Path) -> Result<(), String> {
        let out = self.compile(program)?;
        std::fs::write(path, out.ir).map_err(|e| format!("failed to write {}: {}", path.display(), e))
    }
}

impl Default for LLVMBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Pick a sensible default triple for the host CI matrix (so the textual
/// fallback emits valid-looking IR no matter where we run).
pub fn default_target_triple() -> &'static str {
    if cfg!(target_os = "windows") {
        "x86_64-pc-windows-msvc"
    } else if cfg!(target_os = "macos") {
        "x86_64-apple-darwin"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64-unknown-linux-gnu"
    } else {
        "x86_64-unknown-linux-gnu"
    }
}

// ============================================================================
// Text-only fallback (always compiled)
// ============================================================================

pub(crate) mod text {
    use super::CompileOutput;
    use crate::frontend::ast::{Block, Decl, FuncDecl, Program};

    pub fn emit_stub_ir(program: &Program, target: &str) -> String {
        let mut out = String::new();
        out.push_str("; ModuleID = 'wclang_module'\n");
        out.push_str("source_filename = \"wclang_module\"\n");
        out.push_str(&format!("target triple = \"{}\"\n\n", target));
        out.push_str("declare i32 @wclang_print_i32(i32)\n");
        out.push_str("declare void @wclang_print_f64(double)\n\n");

        for item in &program.statements {
            if let crate::frontend::ast::BlockItem::Decl(Decl::Func(f)) = &item.node {
                if f.name.is_some() {
                    emit_function(&mut out, f);
                    out.push('\n');
                }
            }
        }
        out
    }

    fn emit_function(out: &mut String, func: &FuncDecl) {
        let name = func.name.clone().unwrap_or_else(|| "<anon>".into());
        let ret_str = func.return_type.clone().unwrap_or_else(|| "void".into());
        let ret = if ret_str == "void" { "void".to_string() } else { wc_llvm_type(&ret_str).to_string() };
        let params: Vec<String> = func
            .params
            .iter()
            .map(|p| format!("{} %{}", wc_llvm_type(p.type_ann.as_deref().unwrap_or("i32")), p.name))
            .collect();
        out.push_str(&format!("define {} @{}({}) {{\n", ret, name, params.join(", ")));
        out.push_str("entry:\n");
        emit_block(out, &func.body, &ret);
        if ret == "void" {
            out.push_str("  ret void\n");
        } else {
            out.push_str(&format!("  ret {} 0\n", ret));
        }
        out.push_str("}\n");
    }

    fn emit_block(out: &mut String, body: &Block, current_ret: &str) {
        for item in &body.statements {
            match &item.node {
                crate::frontend::ast::BlockItem::Stmt(stmt) => emit_stmt(out, stmt, current_ret),
                crate::frontend::ast::BlockItem::Expr(e) => {
                    let _ = expr_to_string(e);
                    out.push_str("  ; expr-stmt\n");
                }
                crate::frontend::ast::BlockItem::Decl(Decl::Func(f)) if f.name.is_some() => {
                    // nested function — emit inline for the stub
                    out.push_str(&format!("  ; nested function `{}`\n", f.name.as_deref().unwrap_or("?")));
                }
                _ => {
                    out.push_str("  ; (block item omitted in textual stub)\n");
                }
            }
        }
    }

    fn emit_stmt(out: &mut String, stmt: &crate::frontend::ast::Stmt, current_ret: &str) {
        use crate::frontend::ast::Stmt;
        match stmt {
            Stmt::Return(opt) => match opt {
                Some(expr) => {
                    let s = expr_to_string(expr);
                    out.push_str(&format!("  ret {} {}\n", current_ret, s));
                }
                None => out.push_str("  ret void\n"),
            },
            Stmt::ExprStmt(expr) => {
                let _ = expr_to_string(expr);
            }
            Stmt::VarDecl { mutable: _, name, type_ann, value } => {
                let s = expr_to_string(value);
                let ty = wc_llvm_type(type_ann.as_deref().unwrap_or("i32"));
                out.push_str(&format!("  %{} = alloca {}\n  store {} {}, {}* %{}\n", name, ty, ty, s, ty, name));
            }
            Stmt::ConstDecl { name, value } => {
                let s = expr_to_string(value);
                out.push_str(&format!("  %{} = add i32 0, {}\n", name, s));
            }
            Stmt::If { cond, then_branch, else_branch } => {
                let c = expr_to_string(cond);
                out.push_str(&format!("  ; if ({})\n", c));
                emit_block(out, then_branch, current_ret);
                if let Some(eb) = else_branch {
                    emit_block(out, eb, current_ret);
                }
            }
            Stmt::While { cond, body } => {
                let c = expr_to_string(cond);
                out.push_str(&format!("  ; while ({})\n", c));
                emit_block(out, body, current_ret);
            }
            _ => {
                out.push_str("  ; (statement omitted in textual stub)\n");
            }
        }
    }

    fn expr_to_string(e: &crate::frontend::ast::Expr) -> String {
        use crate::frontend::ast::Expr;
        match e {
            Expr::Literal(lit) => match lit {
                crate::frontend::ast::Lit::Int(v) => v.to_string(),
                crate::frontend::ast::Lit::Float(v) => format!("{:.6}", v),
                crate::frontend::ast::Lit::Bool(b) => if *b { "1".into() } else { "0".into() },
                crate::frontend::ast::Lit::String(s) => format!("@\"{}\"", s),
                _ => "0".into(),
            },
            Expr::Identifier(n) => format!("%{}", n),
            Expr::BinaryOp(l, op, r) => {
                let ls = expr_to_string(l);
                let rs = expr_to_string(r);
                let llvm_op = match op.as_str() {
                    "+" => "add",
                    "-" => "sub",
                    "*" => "mul",
                    "/" => "sdiv",
                    "%" => "srem",
                    "==" => "icmp eq",
                    "!=" => "icmp ne",
                    "<" => "icmp slt",
                    ">" => "icmp sgt",
                    "<=" => "icmp sle",
                    ">=" => "icmp sge",
                    _ => "add",
                };
                format!("({} {} {})", llvm_op, ls, rs)
            }
            Expr::Call { callee, args, type_args: _ } => {
                let callee_name = match callee.as_ref() {
                    Expr::Identifier(n) => n.clone(),
                    _ => "<?>".into(),
                };
                format!("call ... @{}({} args)", callee_name, args.len())
            }
            _ => "0".into(),
        }
    }

    fn wc_llvm_type(ty: &str) -> &str {
        match ty.trim() {
            "i8" | "byte" | "u8" | "char" => "i8",
            "i16" | "u16" => "i16",
            "i32" | "int" | "u32" => "i32",
            "i64" | "long" | "u64" => "i64",
            "f32" => "float",
            "f64" | "float" | "double" => "double",
            "bool" => "i1",
            _ => "i32",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::ast::*;

    fn build_top_level_func(name: &str, ret_ty: &str, body_stmts: Vec<Stmt>) -> Program {
        let mut program = Program { statements: Vec::new() };
        let func = FuncDecl {
            exported: false,
            name: Some(name.to_string()),
            params: Vec::new(),
            return_type: Some(ret_ty.to_string()),
            body: Block { statements: body_stmts.into_iter().map(|s| ASTNode { span: Span { line: 1, column: 1 }, attributes: Vec::new(), node: BlockItem::Stmt(s) }).collect() },
        };
        program.statements.push(ASTNode {
            span: Span { line: 1, column: 1 },
            attributes: Vec::new(),
            node: BlockItem::Decl(Decl::Func(func)),
        });
        program
    }

    #[test]
    fn target_triple_is_non_empty() {
        let t = default_target_triple();
        assert!(!t.is_empty());
        assert!(t.contains("x86_64") || t.contains("aarch64"));
    }

    #[test]
    fn backend_can_be_constructed() {
        let be = LLVMBackend::for_target("x86_64-unknown-linux-gnu");
        assert_eq!(be.target_triple, "x86_64-unknown-linux-gnu");
        assert_eq!(be.opt_level, OptLevel::O2);
    }

    #[test]
    fn opt_level_can_be_changed() {
        let be = LLVMBackend::new().with_opt(OptLevel::O3);
        assert_eq!(be.opt_level, OptLevel::O3);
    }

    #[test]
    fn compile_empty_program_returns_ir_with_target() {
        let program = Program { statements: Vec::new() };
        let be = LLVMBackend::for_target("x86_64-unknown-linux-gnu");
        let out = be.compile(&program).expect("compile empty program");
        assert!(out.ir.contains("target triple"));
        assert!(out.ir.contains("x86_64-unknown-linux-gnu"));
        assert!(!out.target.is_empty());
    }

    #[test]
    fn compile_simple_function_appears_in_ir() {
        let program = build_top_level_func(
            "main",
            "i32",
            vec![Stmt::Return(Some(Expr::Literal(Lit::Int(42))))],
        );
        let be = LLVMBackend::for_target("x86_64-unknown-linux-gnu");
        let out = be.compile(&program).expect("compile main");
        assert!(out.ir.contains("define"));
        assert!(out.ir.contains("@main"));
    }

    #[test]
    fn compile_to_file_writes_ir() {
        let program = build_top_level_func(
            "k",
            "i32",
            vec![Stmt::Return(Some(Expr::Literal(Lit::Int(1))))],
        );
        let dir = std::env::temp_dir();
        let path = dir.join("wclang_llvm_stub.ll");
        let be = LLVMBackend::for_target("x86_64-unknown-linux-gnu");
        be.compile_to_file(&program, &path).expect("write");
        let written = std::fs::read_to_string(&path).expect("read back");
        assert!(written.contains("@k"));
        let _ = std::fs::remove_file(path);
    }
}
