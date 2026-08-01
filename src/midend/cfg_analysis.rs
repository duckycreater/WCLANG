// src/midend/cfg_analysis.rs
//! Control-flow analysis on top of the WClang IR.
//!
//! Provides:
//! - Dominator tree computation (re-exports from `ssa`).
//! - Loop detection (natural loops via back-edges).
//! - Liveness analysis (backwards dataflow).

use crate::midend::ir::*;
use crate::midend::ssa;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Result of CFG analysis on a single function.
#[derive(Debug, Clone)]
pub struct CfgAnalysis {
    /// block → set of block labels that dominate it.
    pub dominators: HashMap<String, BTreeSet<String>>,
    /// block → its immediate dominator (None for entry).
    pub idom: HashMap<String, Option<String>>,
    /// block → block labels in its dominance frontier.
    pub df: HashMap<String, BTreeSet<String>>,
    /// block → predecessor labels.
    pub preds: HashMap<String, Vec<String>>,
    /// block → successor labels (per terminator).
    pub succs: HashMap<String, Vec<String>>,
    /// Detected natural loops.
    pub loops: Vec<Loop>,
    /// block → set of SSA names live at exit.
    pub live_out: HashMap<String, BTreeSet<String>>,
}

/// A natural loop: header block + body blocks + back-edge tail.
#[derive(Debug, Clone)]
pub struct Loop {
    pub header: String,
    pub back_edge_from: String,
    pub body: Vec<String>,
}

impl CfgAnalysis {
    pub fn for_function(func: &IRFunction) -> Self {
        let preds = ssa::compute_predecessors(func);
        let succs = compute_successors(func);
        let dominators = ssa::compute_dominators(func);
        let idom = compute_idom_map(func, &dominators);
        let df = ssa::compute_dominance_frontier(func, &preds, &dominators);
        let loops = detect_loops(func, &preds);
        let live_out = liveness_analysis(func, &preds, &succs);
        Self { dominators, idom, df, preds, succs, loops, live_out }
    }
}

/// Build `block → immediate dominator` mapping.
pub fn compute_idom_map(
    func: &IRFunction,
    dominators: &HashMap<String, BTreeSet<String>>,
) -> HashMap<String, Option<String>> {
    let mut out = HashMap::new();
    for b in &func.blocks {
        out.insert(b.label.clone(), ssa::immediate_dominator(func, &b.label, dominators));
    }
    out
}

/// Compute successors of every block based on terminator.
pub fn compute_successors(func: &IRFunction) -> HashMap<String, Vec<String>> {
    let mut succs: HashMap<String, Vec<String>> = HashMap::new();
    for b in &func.blocks {
        let entry = succs.entry(b.label.clone()).or_default();
        match &b.term {
            IRTerm::Br { target } => entry.push(target.clone()),
            IRTerm::CBr { then_label, else_label, .. } => {
                entry.push(then_label.clone());
                entry.push(else_label.clone());
            }
            _ => {}
        }
    }
    succs
}

/// Detect natural loops via back-edges in the CFG.
///
/// A back-edge is an edge (a → b) where `b` dominates `a`.
/// Each back-edge defines one loop with header = b and body = nodes
/// reachable backwards from `a` without leaving the loop.
pub fn detect_loops(
    func: &IRFunction,
    preds: &HashMap<String, Vec<String>>,
) -> Vec<Loop> {
    let doms = ssa::compute_dominators(func);
    let mut loops = Vec::new();
    let mut seen_headers: HashSet<String> = HashSet::new();

    for (b, ps) in preds {
        for p in ps {
            // Back-edge if `b` dominates `p`.
            if doms.get(p).map(|s| s.contains(b)).unwrap_or(false) {
                // b is loop header, p is back-edge source.
                if seen_headers.insert(b.clone()) {
                    // Compute body: nodes reachable backwards from p (and including b) without leaving.
                    let mut body = BTreeSet::new();
                    body.insert(b.clone());
                    let mut stack = vec![p.clone()];
                    while let Some(n) = stack.pop() {
                        if !body.insert(n.clone()) {
                            continue;
                        }
                        if let Some(ns) = preds.get(&n) {
                            for x in ns {
                                stack.push(x.clone());
                            }
                        }
                    }
                    let mut body_vec: Vec<String> = body.into_iter().collect();
                    body_vec.sort();
                    loops.push(Loop {
                        header: b.clone(),
                        back_edge_from: p.clone(),
                        body: body_vec,
                    });
                }
            }
        }
    }
    let _ = func; // silence unused warning if not referenced
    loops
}

/// Convenience helper.
pub fn analyze_function(func: &IRFunction) -> CfgAnalysis {
    CfgAnalysis::for_function(func)
}

// ============================================================================
// Liveness analysis
// ============================================================================

/// Compute `live_out[B]` for every block: variables used after the block exits.
///
/// Approximates "variable" by SSA temp name (e.g. "%0"). Uses
/// standard backwards dataflow:
///   live_out[B] = ∪ { live_in[S] for S in successors(B) }
///   live_in[B]  = use(B) ∪ (live_out[B] − def(B))
pub fn liveness_analysis(
    func: &IRFunction,
    preds: &HashMap<String, Vec<String>>,
    succs: &HashMap<String, Vec<String>>,
) -> HashMap<String, BTreeSet<String>> {
    let mut live_in: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut live_out: HashMap<String, BTreeSet<String>> = HashMap::new();

    for b in &func.blocks {
        live_in.insert(b.label.clone(), BTreeSet::new());
        live_out.insert(b.label.clone(), BTreeSet::new());
    }

    // Iterate until fixpoint.
    let mut changed = true;
    while changed {
        changed = false;
        for b in &func.blocks {
            // use[B]: SSA names referenced by instructions before any def.
            // def[B]: SSA names defined here.
            let (uses, defs) = scan_block_uses_defs(b);

            // live_out[B] = ∪ live_in[S] for S in succs(B)
            let mut new_out: BTreeSet<String> = BTreeSet::new();
            if let Some(succ_list) = succs.get(&b.label) {
                for s in succ_list {
                    if let Some(li) = live_in.get(s) {
                        for v in li {
                            new_out.insert(v.clone());
                        }
                    }
                }
            }

            // live_in[B] = use[B] ∪ (live_out[B] − def[B])
            let mut new_in: BTreeSet<String> = uses.clone();
            for v in &new_out {
                if !defs.contains(v) {
                    new_in.insert(v.clone());
                }
            }

            if new_in != *live_in.get(&b.label).unwrap_or(&BTreeSet::new())
                || new_out != *live_out.get(&b.label).unwrap_or(&BTreeSet::new())
            {
                live_in.insert(b.label.clone(), new_in);
                live_out.insert(b.label.clone(), new_out);
                changed = true;
            }
        }
    }

    // Return live_out (also useful) plus live_in as a side dict.
    // For now we return live_out; consumers can compute live_in by re-scanning.
    live_out
}

/// Scan a block for used and defined SSA names.
fn scan_block_uses_defs(b: &IRBlock) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut uses = BTreeSet::new();
    let mut defs = BTreeSet::new();
    for inst in &b.insts {
        let defined = inst_defines(inst);
        let used = inst_uses(inst);
        for u in used {
            if !defined.contains(&u) {
                uses.insert(u);
            }
        }
        for d in defined {
            defs.insert(d);
        }
    }
    (uses, defs)
}

fn inst_defines(inst: &IRInst) -> BTreeSet<String> {
    match inst {
        IRInst::Binary { dst, .. } |
        IRInst::Unary { dst, .. } |
        IRInst::Const { dst, .. } |
        IRInst::Load { dst, .. } |
        IRInst::GetPtr { dst, .. } |
        IRInst::Cast { dst, .. } |
        IRInst::Phi { dst, .. } => BTreeSet::from([dst.clone()]),
        IRInst::Call { dst: Some(d), .. } => BTreeSet::from([d.clone()]),
        _ => BTreeSet::new(),
    }
}

fn inst_uses(inst: &IRInst) -> BTreeSet<String> {
    let mut u = BTreeSet::new();
    match inst {
        IRInst::Binary { lhs, rhs, .. } => { collect_value(u, lhs); collect_value(u, rhs); }
        IRInst::Unary { src, .. } => collect_value(u, src),
        IRInst::Load { addr, .. } => collect_value(u, addr),
        IRInst::Store { addr, val } => { collect_value(u, addr); collect_value(u, val); }
        IRInst::Call { args, .. } => { for a in args { collect_value(u, a); } }
        IRInst::GetPtr { base, indices, .. } => {
            collect_value(u, base);
            for i in indices { collect_value(u, i); }
        }
        IRInst::Cast { src, .. } => collect_value(u, src),
        IRInst::Phi { incomings, .. } => {
            for (v, _) in incomings { collect_value(u, v); }
        }
        IRInst::Intrinsic { args, .. } => { for a in args { collect_value(u, a); } }
        _ => {}
    }
    u
}

fn collect_value(mut set: BTreeSet<String>, v: &IRValue) {
    match v {
        IRValue::Temp(n) | IRValue::Param(n) | IRValue::Named(n) => { set.insert(n.clone()); }
        IRValue::Imm(_) => {}
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_block(label: &str, term: IRTerm) -> IRBlock {
        let mut b = IRBlock::new(label);
        b.term = term;
        b
    }

    #[test]
    fn successors_for_if() {
        let mut f = IRFunction::new("cfg_test", vec![], IRType::Void);
        f.blocks.clear();
        f.blocks.push(mk_block("entry", IRTerm::CBr {
            cond: IRValue::Imm(IRConst::Bool(true)),
            then_label: "then".into(),
            else_label: "else".into(),
        }));
        f.blocks.push(mk_block("then", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("else", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("end", IRTerm::Ret { value: None }));

        let analysis = CfgAnalysis::for_function(&f);
        let s = analysis.succs.get("entry").unwrap();
        assert!(s.contains(&"then".to_string()));
        assert!(s.contains(&"else".to_string()));
    }

    #[test]
    fn loop_detected_in_while() {
        let mut f = IRFunction::new("loop_test", vec![], IRType::Void);
        f.blocks.clear();
        f.blocks.push(mk_block("entry", IRTerm::Br { target: "hdr".into() }));
        f.blocks.push(mk_block("hdr", IRTerm::CBr {
            cond: IRValue::Imm(IRConst::Bool(true)),
            then_label: "body".into(),
            else_label: "exit".into(),
        }));
        f.blocks.push(mk_block("body", IRTerm::Br { target: "hdr".into() }));
        f.blocks.push(mk_block("exit", IRTerm::Ret { value: None }));

        let analysis = CfgAnalysis::for_function(&f);
        assert!(!analysis.loops.is_empty(), "Expected to detect the natural loop");
        let l = &analysis.loops[0];
        assert_eq!(l.header, "hdr");
        assert!(l.body.contains(&"body".to_string()));
        assert!(l.body.contains(&"hdr".to_string()));
    }

    #[test]
    fn liveness_propagates_across_blocks() {
        let mut f = IRFunction::new("live_test", vec![], IRType::Void);
        f.blocks.clear();
        let mut entry = mk_block("entry", IRTerm::Br { target: "end".into() });
        entry.insts.push(IRInst::Const {
            dst: "%0".into(),
            val: IRConst::Int(42),
            ty: IRType::Int,
        });
        f.blocks.push(entry);
        let mut end = mk_block("end", IRTerm::Ret { value: None });
        end.insts.push(IRInst::Binary {
            dst: "%1".into(),
            kind: BinOp::Add,
            lhs: IRValue::Temp("%0".into()),
            rhs: IRValue::Imm(IRConst::Int(1)),
            ty: IRType::Int,
        });
        f.blocks.push(end);

        let analysis = CfgAnalysis::for_function(&f);
        // %0 is used in `end`, so live_out(entry) must contain %0.
        assert!(analysis.live_out.get("entry").unwrap().contains("%0"));
    }

    #[test]
    fn analyze_function_smoke() {
        let f = IRFunction::new("a", vec![], IRType::Void);
        let _a = analyze_function(&f);
    }
}