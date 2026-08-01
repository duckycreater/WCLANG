//! Top-level compile pipeline.
//!
//! Orchestrates the full WClang compilation:
//!   source → lex → parse → type-check → lower → SSA → opt → backend
//!
//! Used by the CLI and embedding APIs.

use crate::frontend::{ast::Program, lexer::Lexer, parser::Parser as WcParser};

/// Result of a full compilation pass.
#[derive(Debug, Clone)]
pub struct PipelineResult {
    pub program: Program,
    pub ir_module: crate::midend::ir::IRModule,
    pub ssa_module: crate::midend::ir::IRModule,
    pub opt_module: crate::midend::ir::IRModule,
    pub stats: CompileStats,
}

/// Aggregate stats collected during compilation.
#[derive(Debug, Default, Clone)]
pub struct CompileStats {
    pub parse_errors: usize,
    pub opt_const_folded: usize,
    pub opt_cse_replaced: usize,
    pub opt_dce_removed: usize,
    pub opt_strength_reduced: usize,
    pub opt_licm_hoisted: usize,
}

/// Run the full compile pipeline on source code.
pub fn compile_source(source: &str) -> Result<PipelineResult, String> {
    // 1. Lex + Parse.
    let mut lexer = Lexer::new(source);
    let tokens = lexer
        .tokenize()
        .map_err(|e| format!("lex error: {}", e))?;
    let mut parser = WcParser::new(tokens);
    let program = parser.parse().map_err(|e| format!("parse error: {}", e))?;

    // 2. Lower to IR.
    let ir_module = crate::midend::lowering::lower_program(&program);

    // 3. Build SSA.
    let mut ssa_module = crate::midend::ir::IRModule::new();
    for func in &ir_module.functions {
        ssa_module.functions.push(crate::midend::ssa::build_ssa(func));
    }

    // 4. Optimize.
    let mut opt_module = crate::midend::ir::IRModule::new();
    let mut stats = CompileStats::default();
    for func in &ssa_module.functions {
        let (opt, opt_stats) = crate::midend::optimize::optimize_function(func);
        stats.opt_const_folded += opt_stats.const_folded;
        stats.opt_cse_replaced += opt_stats.cse_replaced;
        stats.opt_dce_removed += opt_stats.dead_blocks_removed;
        stats.opt_strength_reduced += opt_stats.strength_reduced;
        stats.opt_licm_hoisted += opt_stats.licm_hoisted;
        opt_module.functions.push(opt);
    }

    Ok(PipelineResult {
        program,
        ir_module,
        ssa_module,
        opt_module,
        stats,
    })
}

/// Run the LLVM compile pipeline using the textual IR fallback.
pub fn compile_to_llvm_ir(source: &str, target_triple: &str) -> Result<String, String> {
    let result = compile_source(source)?;
    Ok(crate::backend::llvm::ir_codegen::emit_module(&result.opt_module, target_triple))
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_runs_on_simple_source() {
        let src = "fn main() -> int { return 42; }";
        let r = compile_source(src).expect("compile should succeed");
        assert!(!r.program.statements.is_empty(), "program should have statements");
        assert!(!r.ir_module.functions.is_empty(), "IR should have functions");
        assert!(!r.opt_module.functions.is_empty(), "Optimized IR should have functions");
    }

    #[test]
    fn pipeline_to_llvm_ir_emits_text() {
        let src = "fn k() -> int { return 1; }";
        let ir = compile_to_llvm_ir(src, "x86_64-unknown-linux-gnu").expect("emit");
        assert!(ir.contains("ModuleID"));
        assert!(ir.contains("@k"));
    }
}