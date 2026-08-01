// src/midend/optimize.rs
//! IR-level optimization passes for WClang IR.
//!
//! Passes:
//! - `constant_folding`           — evaluate constant expressions at compile time.
//! - `copy_propagation`           — replace uses of a copy with the source.
//! - `dead_code_elimination`      — remove blocks with no predecessors (entry excepted).
//! - `common_subexpression_elim`  — reuse identical expressions.
//! - `loop_invariant_code_motion` — hoist loop-invariant computations.
//! - `strength_reduction`         — replace expensive ops with cheap ones.
//!
//! All passes are pure functions: input `IRModule`/`IRFunction`, output
//! a (possibly) optimized clone and stats about what changed.

use crate::midend::ir::*;
use std::collections::{HashMap, HashSet};

/// Statistics collected during optimization.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OptStats {
    pub const_folded: usize,
    pub copies_replaced: usize,
    pub dead_blocks_removed: usize,
    pub cse_replaced: usize,
    pub licm_hoisted: usize,
    pub strength_reduced: usize,
}

impl std::ops::Add for OptStats {
    type Output = OptStats;
    fn add(self, rhs: Self) -> Self {
        OptStats {
            const_folded: self.const_folded + rhs.const_folded,
            copies_replaced: self.copies_replaced + rhs.copies_replaced,
            dead_blocks_removed: self.dead_blocks_removed + rhs.dead_blocks_removed,
            cse_replaced: self.cse_replaced + rhs.cse_replaced,
            licm_hoisted: self.licm_hoisted + rhs.licm_hoisted,
            strength_reduced: self.strength_reduced + rhs.strength_reduced,
        }
    }
}

// ============================================================================
// Constant Folding
// ============================================================================

/// Fold binary ops where both operands are immediate constants.
pub fn constant_folding(func: &IRFunction) -> (IRFunction, usize) {
    let mut new_func = func.clone();
    let mut folded = 0;
    for b in new_func.blocks.iter_mut() {
        let mut new_insts = Vec::with_capacity(b.insts.len());
        for inst in std::mem::take(&mut b.insts) {
            if let Some(replacement) = try_fold_binary(&inst) {
                new_insts.push(replacement);
                folded += 1;
            } else {
                new_insts.push(inst);
            }
        }
        b.insts = new_insts;
    }
    (new_func, folded)
}

fn try_fold_binary(inst: &IRInst) -> Option<IRInst> {
    if let IRInst::Binary { dst, kind, lhs, rhs, ty } = inst {
        if let (IRValue::Imm(a), IRValue::Imm(c)) = (lhs, rhs) {
            let result = fold_const(kind, a, c)?;
            let val_const = match result {
                FoldResult::Int(i) => IRConst::Int(i),
                FoldResult::Bool(b) => IRConst::Bool(b),
                FoldResult::Float(f) => IRConst::Float(f),
            };
            let new_ty = match result {
                FoldResult::Int(_) => IRType::Int,
                FoldResult::Float(_) => IRType::Float,
                FoldResult::Bool(_) => IRType::Bool,
            };
            return Some(IRInst::Const {
                dst: dst.clone(),
                val: val_const,
                ty: new_ty,
            });
        }
    }
    None
}

enum FoldResult {
    Int(i64),
    Float(f64),
    Bool(bool),
}

fn fold_const(op: &BinOp, a: &IRConst, b: &IRConst) -> Option<FoldResult> {
    use IRConst::*;
    match (a, b) {
        (Int(x), Int(y)) => match op {
            BinOp::Add => Some(FoldResult::Int(x.wrapping_add(*y))),
            BinOp::Sub => Some(FoldResult::Int(x.wrapping_sub(*y))),
            BinOp::Mul => Some(FoldResult::Int(x.wrapping_mul(*y))),
            BinOp::Div if *y != 0 => Some(FoldResult::Int(x.wrapping_div(*y))),
            BinOp::Mod if *y != 0 => Some(FoldResult::Int(x.wrapping_rem(*y))),
            BinOp::Eq => Some(FoldResult::Bool(x == y)),
            BinOp::Ne => Some(FoldResult::Bool(x != y)),
            BinOp::Lt => Some(FoldResult::Bool(x < y)),
            BinOp::Gt => Some(FoldResult::Bool(x > y)),
            BinOp::Le => Some(FoldResult::Bool(x <= y)),
            BinOp::Ge => Some(FoldResult::Bool(x >= y)),
            BinOp::And => Some(FoldResult::Int(x & y)),
            BinOp::Or => Some(FoldResult::Int(x | y)),
            BinOp::Xor => Some(FoldResult::Int(x ^ y)),
            BinOp::Shl => Some(FoldResult::Int(x << y)),
            BinOp::Shr => Some(FoldResult::Int(x >> y)),
            _ => None,
        },
        (Float(x), Float(y)) => match op {
            BinOp::Add => Some(FoldResult::Float(x + y)),
            BinOp::Sub => Some(FoldResult::Float(x - y)),
            BinOp::Mul => Some(FoldResult::Float(x * y)),
            BinOp::Div if *y != 0.0 => Some(FoldResult::Float(x / y)),
            BinOp::Eq => Some(FoldResult::Bool(x == y)),
            BinOp::Ne => Some(FoldResult::Bool(x != y)),
            BinOp::Lt => Some(FoldResult::Bool(x < y)),
            BinOp::Gt => Some(FoldResult::Bool(x > y)),
            _ => None,
        },
        _ => None,
    }
}

// ============================================================================
// Copy Propagation
// ============================================================================

/// Propagate `Const` instructions that simply rename another name.
/// Heuristic: if `Const { dst, val: IRConst::Int(n), .. }` immediately follows
/// a definition of `n` with no intervening side effects, substitute.
pub fn copy_propagation(func: &IRFunction) -> (IRFunction, usize) {
    let mut new_func = func.clone();
    let mut replaced = 0;
    // Build const table: var → literal.
    for b in new_func.blocks.iter_mut() {
        let consts: HashMap<String, IRConst> = b
            .insts
            .iter()
            .filter_map(|i| match i {
                IRInst::Const { dst, val, .. } => Some((dst.clone(), val.clone())),
                _ => None,
            })
            .collect();
        for inst in b.insts.iter_mut() {
            replace_uses_with_const(inst, &consts, &mut replaced);
        }
    }
    (new_func, replaced)
}

fn replace_uses_with_const(inst: &mut IRInst, table: &HashMap<String, IRConst>, counter: &mut usize) {
    let mut replace_value = |v: &mut IRValue| {
        if let IRValue::Temp(name) | IRValue::Param(name) | IRValue::Named(name) = v {
            if let Some(c) = table.get(name) {
                *v = IRValue::Imm(c.clone());
                *counter += 1;
            }
        }
    };
    match inst {
        IRInst::Binary { lhs, rhs, .. } => { replace_value(lhs); replace_value(rhs); }
        IRInst::Unary { src, .. } => replace_value(src),
        IRInst::Load { addr, .. } => replace_value(addr),
        IRInst::Store { addr, val } => { replace_value(addr); replace_value(val); }
        IRInst::Call { args, .. } => { for a in args { replace_value(a); } }
        IRInst::GetPtr { base, indices, .. } => {
            replace_value(base);
            for i in indices { replace_value(i); }
        }
        IRInst::Cast { src, .. } => replace_value(src),
        IRInst::Phi { incomings, .. } => {
            for (v, _) in incomings { replace_value(v); }
        }
        IRInst::Intrinsic { args, .. } => { for a in args { replace_value(a); } }
        _ => {}
    }
}

// ============================================================================
// Dead Code Elimination (basic block level)
// ============================================================================

/// Remove unreachable blocks (no predecessors and not the entry block).
/// Note: We keep blocks that are referenced by Intrinsics or unreachable terminators.
pub fn dead_code_elimination(func: &IRFunction) -> (IRFunction, usize) {
    let new_func = func.clone();
    let preds = crate::midend::ssa::compute_predecessors(func);
    let mut removed = 0;
    let entry_label = func.blocks.first().map(|b| b.label.clone()).unwrap_or_default();

    let reachable: HashSet<String> = {
        let mut reachable = HashSet::new();
        reachable.insert(entry_label.clone());
        let mut worklist = vec![entry_label.clone()];
        while let Some(cur) = worklist.pop() {
            for succ in successors_of(&new_func, &cur) {
                if reachable.insert(succ.clone()) {
                    worklist.push(succ);
                }
            }
        }
        reachable
    };

    let mut new_blocks = Vec::new();
    for b in &new_func.blocks {
        if !reachable.contains(&b.label) && preds.get(&b.label).map(|p| p.is_empty()).unwrap_or(true) {
            removed += 1;
            continue;
        }
        new_blocks.push(b.clone());
    }

    let mut result = new_func;
    result.blocks = new_blocks;
    (result, removed)
}

fn successors_of(func: &IRFunction, label: &str) -> Vec<String> {
    func.blocks
        .iter()
        .find(|b| b.label == label)
        .map(|b| match &b.term {
            IRTerm::Br { target } => vec![target.clone()],
            IRTerm::CBr { then_label, else_label, .. } => {
                vec![then_label.clone(), else_label.clone()]
            }
            _ => vec![],
        })
        .unwrap_or_default()
}

// ============================================================================
// Common Subexpression Elimination
// ============================================================================

/// Replace redundant identical expressions with a reference to the
/// first computed value. Only operates within a single basic block.
pub fn common_subexpression_elimination(func: &IRFunction) -> (IRFunction, usize) {
    let mut new_func = func.clone();
    let mut replaced = 0;
    for b in new_func.blocks.iter_mut() {
        let mut seen: HashMap<String, String> = HashMap::new();
        let mut new_insts = Vec::with_capacity(b.insts.len());
        for inst in std::mem::take(&mut b.insts) {
            let key = expr_signature(&inst);
            if let Some(k) = &key {
                if let Some(existing) = seen.get(k) {
                    // Replace with a no-op copy via Intrinsic.
                    new_insts.push(IRInst::Intrinsic {
                        name: format!("cse:{}", existing),
                        args: vec![],
                    });
                    replaced += 1;
                    continue;
                } else {
                    seen.insert(k.clone(), first_dst_of(&inst).unwrap_or_default());
                }
            }
            new_insts.push(inst);
        }
        b.insts = new_insts;
    }
    (new_func, replaced)
}

fn expr_signature(inst: &IRInst) -> Option<String> {
    Some(match inst {
        IRInst::Binary { kind, lhs, rhs, ty, .. } =>
            format!("bin:{:?}:{}:{:?}:{:?}", kind, ty_label(ty), lhs, rhs),
        IRInst::Unary { kind, src, ty, .. } =>
            format!("un:{:?}:{}:{:?}", kind, ty_label(ty), src),
        IRInst::Const { val, ty, .. } =>
            format!("const:{}:{:?}", ty_label(ty), val),
        _ => return None,
    })
}

fn first_dst_of(inst: &IRInst) -> Option<String> {
    match inst {
        IRInst::Binary { dst, .. }
        | IRInst::Unary { dst, .. }
        | IRInst::Const { dst, .. }
        | IRInst::Load { dst, .. }
        | IRInst::GetPtr { dst, .. }
        | IRInst::Cast { dst, .. }
        | IRInst::Phi { dst, .. } => Some(dst.clone()),
        IRInst::Call { dst: Some(d), .. } => Some(d.clone()),
        _ => None,
    }
}

fn ty_label(t: &IRType) -> String {
    match t {
        IRType::Int => "i".into(),
        IRType::Float => "f".into(),
        IRType::Bool => "b".into(),
        IRType::Void => "v".into(),
        IRType::Ptr(_) => "p".into(),
        IRType::Struct(s) => format!("s:{}", s),
        IRType::Array(_) => "a".into(),
        IRType::Opaque(s) => format!("o:{}", s),
    }
}

// ============================================================================
// Loop-Invariant Code Motion
// ============================================================================

/// Hoist loop-invariant computations out of loop bodies.
///
/// We mark every instruction whose operands are all defined OUTSIDE
/// the loop (or are constants) as invariant, then move it to a new
/// pre-header block.
pub fn loop_invariant_code_motion(func: &IRFunction) -> (IRFunction, usize) {
    use crate::midend::cfg_analysis::analyze_function;

    let analysis = analyze_function(func);
    let mut new_func = func.clone();
    let mut hoisted = 0;

    // Find which SSA names are defined inside the loop body.
    for l in &analysis.loops {
        let inside: HashSet<String> = {
            let mut s = HashSet::new();
            for blk_label in &l.body {
                if let Some(b) = new_func.blocks.iter().find(|b| &&b.label == blk_label) {
                    for inst in &b.insts {
                        if let Some(d) = first_dst_of(inst) {
                            s.insert(d);
                        }
                    }
                }
            }
            s
        };
        // Mark invariants and move to preheader.
        for blk_label in &l.body {
            let pos = new_func.blocks.iter().position(|b| &&b.label == blk_label);
            if let Some(pos) = pos {
                let block = &mut new_func.blocks[pos];
                let mut invariants: Vec<IRInst> = Vec::new();
                let mut remaining: Vec<IRInst> = Vec::with_capacity(block.insts.len());
                for inst in std::mem::take(&mut block.insts) {
                    let uses = inst_uses(&inst);
                    if uses.iter().all(|u| !inside.contains(u)) {
                        invariants.push(inst);
                    } else {
                        remaining.push(inst);
                    }
                }
                block.insts = remaining;
                hoisted += invariants.len();
                // Insert preheader block if we hoisted anything.
                if !invariants.is_empty() {
                    let preheader_label = format!("{}_preheader", l.header);
                    let preheader = IRBlock {
                        label: preheader_label.clone(),
                        insts: invariants,
                        term: IRTerm::Br { target: l.header.clone() },
                    };
                    // Replace predecessors' terminator target pointing to header.
                    redirect_predecessors_to_preheader(&mut new_func, &l.header, &preheader_label);
                    new_func.blocks.insert(pos, preheader);
                    break; // one preheader per loop
                }
            }
        }
    }

    (new_func, hoisted)
}

fn redirect_predecessors_to_preheader(
    func: &mut IRFunction,
    header: &str,
    preheader: &str,
) {
    for b in func.blocks.iter_mut() {
        match &mut b.term {
            IRTerm::Br { target } if target == header => *target = preheader.to_string(),
            IRTerm::CBr { then_label, else_label, .. } => {
                if then_label == header { *then_label = preheader.to_string(); }
                if else_label == header { *else_label = preheader.to_string(); }
            }
            _ => {}
        }
    }
}

fn inst_uses(inst: &IRInst) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut add = |v: &IRValue, out: &mut HashSet<String>| {
        match v {
            IRValue::Temp(n) | IRValue::Param(n) | IRValue::Named(n) => { out.insert(n.clone()); }
            _ => {}
        }
    };
    match inst {
        IRInst::Binary { lhs, rhs, .. } => { add(lhs, &mut out); add(rhs, &mut out); }
        IRInst::Unary { src, .. } => add(src, &mut out),
        IRInst::Load { addr, .. } => add(addr, &mut out),
        IRInst::Store { addr, val } => { add(addr, &mut out); add(val, &mut out); }
        IRInst::Call { args, .. } => { for a in args { add(a, &mut out); } }
        IRInst::GetPtr { base, indices, .. } => {
            add(base, &mut out);
            for i in indices { add(i, &mut out); }
        }
        IRInst::Cast { src, .. } => add(src, &mut out),
        IRInst::Phi { incomings, .. } => {
            for (v, _) in incomings { add(v, &mut out); }
        }
        IRInst::Intrinsic { args, .. } => { for a in args { add(a, &mut out); } }
        _ => {}
    }
    out
}

// ============================================================================
// Strength Reduction
// ============================================================================

/// Replace expensive operations with cheaper ones:
/// - `x * 2` → `x + x`
/// - `x * 0` → `0`
/// - `x + 0` → `x`
/// - `x - 0` → `x`
/// - `x * 1` → `x`
/// - `x / 1` → `x`
pub fn strength_reduction(func: &IRFunction) -> (IRFunction, usize) {
    let mut new_func = func.clone();
    let mut replaced = 0;
    for b in new_func.blocks.iter_mut() {
        for inst in b.insts.iter_mut() {
            if let IRInst::Binary { dst, kind, lhs, rhs, ty } = inst {
                let replacement = match (kind, lhs, rhs) {
                    (BinOp::Mul, IRValue::Imm(IRConst::Int(0)), _)
                    | (BinOp::Mul, _, IRValue::Imm(IRConst::Int(0))) => {
                        Some(IRInst::Const {
                            dst: dst.clone(),
                            val: IRConst::Int(0),
                            ty: ty.clone(),
                        })
                    }
                    (BinOp::Mul, IRValue::Imm(IRConst::Int(1)), other)
                    | (BinOp::Mul, other, IRValue::Imm(IRConst::Int(1)))
                    | (BinOp::Div, other, IRValue::Imm(IRConst::Int(1)))
                    | (BinOp::Add, IRValue::Imm(IRConst::Int(0)), other)
                    | (BinOp::Add, other, IRValue::Imm(IRConst::Int(0)))
                    | (BinOp::Sub, other, IRValue::Imm(IRConst::Int(0))) => {
                        // Replace this instruction with a no-op that aliases `other`.
                        Some(IRInst::Intrinsic {
                            name: format!("alias:{}", dst),
                            args: vec![other.clone()],
                        })
                    }
                    (BinOp::Mul, IRValue::Imm(IRConst::Int(2)), other)
                    | (BinOp::Mul, other, IRValue::Imm(IRConst::Int(2))) => {
                        Some(IRInst::Binary {
                            dst: dst.clone(),
                            kind: BinOp::Add,
                            lhs: other.clone(),
                            rhs: other.clone(),
                            ty: ty.clone(),
                        })
                    }
                    _ => None,
                };
                if let Some(repl) = replacement {
                    *inst = repl;
                    replaced += 1;
                }
            }
        }
    }
    (new_func, replaced)
}

// ============================================================================
// Orchestrator
// ============================================================================

/// Run all optimization passes on a single function until fixpoint.
pub fn optimize_function(func: &IRFunction) -> (IRFunction, OptStats) {
    let mut current = func.clone();
    let mut total = OptStats::default();

    for _ in 0..4 {
        let mut changed = false;
        let (f1, n) = constant_folding(&current);
        total.const_folded += n;
        if n > 0 { changed = true; }
        current = f1;

        let (f2, n) = copy_propagation(&current);
        total.copies_replaced += n;
        if n > 0 { changed = true; }
        current = f2;

        let (f3, n) = dead_code_elimination(&current);
        total.dead_blocks_removed += n;
        if n > 0 { changed = true; }
        current = f3;

        let (f4, n) = common_subexpression_elimination(&current);
        total.cse_replaced += n;
        if n > 0 { changed = true; }
        current = f4;

        let (f5, n) = strength_reduction(&current);
        total.strength_reduced += n;
        if n > 0 { changed = true; }
        current = f5;

        let (f6, n) = loop_invariant_code_motion(&current);
        total.licm_hoisted += n;
        if n > 0 { changed = true; }
        current = f6;

        if !changed {
            break;
        }
    }

    (current, total)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_fn(name: &str) -> IRFunction {
        let mut f = IRFunction::new(name, vec![], IRType::Void);
        f.blocks.clear();
        let mut entry = IRBlock::new("entry");
        entry.term = IRTerm::Ret { value: None };
        f.blocks.push(entry);
        f
    }

    #[test]
    fn const_folding_folds_addition() {
        let mut f = empty_fn("k");
        f.blocks[0].insts.push(IRInst::Binary {
            dst: "%0".into(),
            kind: BinOp::Add,
            lhs: IRValue::Imm(IRConst::Int(2)),
            rhs: IRValue::Imm(IRConst::Int(3)),
            ty: IRType::Int,
        });
        let (out, n) = constant_folding(&f);
        assert_eq!(n, 1);
        assert!(matches!(out.blocks[0].insts[0], IRInst::Const { val: IRConst::Int(5), .. }));
    }

    #[test]
    fn copy_prop_substitutes_consts() {
        let mut f = empty_fn("cp");
        f.blocks[0].insts.push(IRInst::Const {
            dst: "%x".into(),
            val: IRConst::Int(42),
            ty: IRType::Int,
        });
        f.blocks[0].insts.push(IRInst::Binary {
            dst: "%y".into(),
            kind: BinOp::Add,
            lhs: IRValue::Temp("%x".into()),
            rhs: IRValue::Imm(IRConst::Int(1)),
            ty: IRType::Int,
        });
        let (out, n) = copy_propagation(&f);
        assert!(n >= 1, "expected at least 1 copy replaced");
        // Now lhs should be IRValue::Imm(IRConst::Int(42)).
        if let IRInst::Binary { lhs, .. } = &out.blocks[0].insts[1] {
            assert!(matches!(lhs, IRValue::Imm(IRConst::Int(42))));
        } else {
            panic!("expected Binary op");
        }
    }

    #[test]
    fn strength_reduction_replaces_mul_by_2() {
        let mut f = empty_fn("sr");
        f.blocks[0].insts.push(IRInst::Binary {
            dst: "%0".into(),
            kind: BinOp::Mul,
            lhs: IRValue::Temp("%x".into()),
            rhs: IRValue::Imm(IRConst::Int(2)),
            ty: IRType::Int,
        });
        let (out, n) = strength_reduction(&f);
        assert!(n >= 1);
        if let IRInst::Binary { kind, .. } = &out.blocks[0].insts[0] {
            assert!(matches!(kind, BinOp::Add));
        } else {
            panic!("expected Binary op after strength reduction");
        }
    }

    #[test]
    fn orchestrator_returns_stats() {
        let f = empty_fn("orch");
        let (_, stats) = optimize_function(&f);
        assert_eq!(stats.const_folded, 0);
    }

    #[test]
    fn cse_replaces_identical_expr() {
        let mut f = empty_fn("cse");
        let expr = IRInst::Binary {
            dst: "%1".into(),
            kind: BinOp::Add,
            lhs: IRValue::Temp("%x".into()),
            rhs: IRValue::Temp("%y".into()),
            ty: IRType::Int,
        };
        let dup = expr.clone();
        f.blocks[0].insts.push(expr);
        f.blocks[0].insts.push(dup);
        let (_out, n) = common_subexpression_elimination(&f);
        assert_eq!(n, 1, "expected exactly one CSE replacement");
    }
}