// Midend module - IR lowering, SSA, CFG, optimizations.
// Phase 2: Midend

pub mod ir;
pub mod lowering;
pub mod ssa;
pub mod cfg_analysis;
pub mod optimize;

// Re-exports for convenience
pub use ir::{
    BasicBlockId, BinOp, FunctionBuilder, FunctionId, IRBlock, IRConst, IRFunction, IRGlobal,
    IRInst, IRModule, IRParam, IRTerm, IRType, IRValue, UnOp, ValueId,
};
pub use ssa::{
    build_ssa, compute_dominance_frontier, compute_dominators, compute_predecessors,
    dominator_tree, immediate_dominator, place_phis, PhiPlacements,
};
pub use cfg_analysis::{
    analyze_function, detect_loops, liveness_analysis, CfgAnalysis, Loop, LoopBody,
};
pub use optimize::{
    constant_folding, copy_propagation, dead_code_elimination, common_subexpression_elimination,
    loop_invariant_code_motion, strength_reduction, optimize_function, OptStats,
};