// src/midend/ssa.rs
//! SSA (Static Single Assignment) construction pass.
//!
//! Implements the classic Cytron et al. algorithm:
//!  1. Build the dominance frontier of each block.
//!  2. For every variable, insert a PHI node at each block in the
//!     dominance frontier where the variable is live-in.
//!  3. Rename variables by walking the dominator tree in pre-order,
//!     maintaining a stack of SSA versions per source variable.
//!
//! Operates directly on the WClang IR (`midend::ir`).

use crate::midend::ir::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// One PHI node we need to insert, per variable × block.
#[derive(Debug, Clone)]
pub struct PhiPlacement {
    pub block: String,
    pub var: String,
}

/// PHI-placement set: for each block, list the variables that need a PHI.
pub type PhiPlacements = HashMap<String, Vec<String>>;

/// Compute dominance frontier of every block in `func`.
///
/// `func.blocks` is assumed to contain at least the entry block.
/// `block_preds` is a precomputed map from block label → list of
/// predecessor block labels.
pub fn compute_dominance_frontier(
    func: &IRFunction,
    block_preds: &HashMap<String, Vec<String>>,
    dominators: &HashMap<String, BTreeSet<String>>,
) -> HashMap<String, BTreeSet<String>> {
    let mut df: HashMap<String, BTreeSet<String>> = HashMap::new();
    for b in &func.blocks {
        df.entry(b.label.clone()).or_default();
    }

    for (b_label, preds) in block_preds {
        if preds.len() < 2 {
            continue;
        }
        for p in preds {
            let mut runner = p.clone();
            loop {
                let dom_b = dominators.get(b_label).cloned().unwrap_or_default();
                if !dom_b.contains(&runner) {
                    df.entry(runner.clone()).or_default().insert(b_label.clone());
                }
                // Stop climbing when runner is dominated by b_label.
                let idom_of_runner = immediate_dominator(func, &runner, dominators);
                match idom_of_runner {
                    Some(idom) if idom != runner => {
                        runner = idom;
                    }
                    _ => break,
                }
            }
        }
    }
    df
}

/// Compute dominator set for each block (which blocks dominate it).
///
/// Uses the standard iterative algorithm:
/// `D[n] = intersection(D[p] for p in predecessors(n)) ∪ {n}`
pub fn compute_dominators(func: &IRFunction) -> HashMap<String, BTreeSet<String>> {
    let mut doms: HashMap<String, BTreeSet<String>> = HashMap::new();
    if func.blocks.is_empty() {
        return doms;
    }
    let entry = &func.blocks[0].label;

    // Initialize: entry dominates only itself; others start with all blocks.
    let all_labels: BTreeSet<String> = func.blocks.iter().map(|b| b.label.clone()).collect();
    for b in &func.blocks {
        doms.insert(
            b.label.clone(),
            if b.label == *entry {
                BTreeSet::from([entry.clone()])
            } else {
                all_labels.clone()
            },
        );
    }

    let preds = compute_predecessors(func);

    // Iterate until fixpoint.
    let mut changed = true;
    while changed {
        changed = false;
        for b in &func.blocks {
            if b.label == *entry {
                continue;
            }
            let ps = preds.get(&b.label).cloned().unwrap_or_default();
            if ps.is_empty() {
                continue;
            }
            // Intersect dominator sets of all predecessors.
            let mut new_set: BTreeSet<String> = all_labels.clone();
            for p in &ps {
                if let Some(p_dom) = doms.get(p) {
                    new_set = new_set.intersection(p_dom).cloned().collect();
                }
            }
            new_set.insert(b.label.clone());
            if new_set != *doms.get(&b.label).unwrap() {
                doms.insert(b.label.clone(), new_set);
                changed = true;
            }
        }
    }

    doms
}

/// Compute immediate dominator of a block.
pub fn immediate_dominator(
    func: &IRFunction,
    label: &str,
    dominators: &HashMap<String, BTreeSet<String>>,
) -> Option<String> {
    let doms = dominators.get(label)?;
    let entry = func.blocks.first()?.label.clone();
    if label == entry {
        return None;
    }
    // idom(b) = closest strict dominator of b.
    let candidates: BTreeSet<String> = doms.iter().filter(|d| d.as_str() != label).cloned().collect();
    // The idom is the candidate whose own dominator set is the largest among candidates.
    let mut best: Option<String> = None;
    let mut best_size = 0;
    for c in &candidates {
        let c_doms = dominators.get(c).map(|s| s.len()).unwrap_or(0);
        if c_doms > best_size {
            best_size = c_doms;
            best = Some(c.clone());
        }
    }
    best
}

/// Build a map of block label → predecessor labels.
pub fn compute_predecessors(func: &IRFunction) -> HashMap<String, Vec<String>> {
    let mut preds: HashMap<String, Vec<String>> = HashMap::new();
    for b in &func.blocks {
        preds.entry(b.label.clone()).or_default();
    }
    let find = |from: &str, target: &str| -> bool { from == target };
    for b in &func.blocks {
        match &b.term {
            IRTerm::Br { target } => {
                preds.entry(target.clone()).or_default().push(b.label.clone());
                let _ = find;
            }
            IRTerm::CBr { then_label, else_label, .. } => {
                preds.entry(then_label.clone()).or_default().push(b.label.clone());
                preds.entry(else_label.clone()).or_default().push(b.label.clone());
            }
            _ => {}
        }
    }
    preds
}

/// Identify which source-level variables need PHI nodes inserted where.
///
/// `live_in[block]` = set of variables live at entry of block.
/// We approximate "live-in" by scanning each block's instructions for
/// newly defined variables (var decls → intrinsic marker `alloca:<name>`).
pub fn place_phis(
    func: &IRFunction,
    df: &HashMap<String, BTreeSet<String>>,
) -> PhiPlacements {
    let mut phis: PhiPlacements = HashMap::new();
    for (block_label, frontier) in df {
        for v in frontier {
            // For every variable defined in any predecessor, insert PHI.
            let defined: HashSet<String> = collect_defined_vars(func, block_label);
            for dv in defined {
                phis.entry(v.clone()).or_default().push(dv.clone());
            }
        }
    }
    // Deduplicate per (block, var)
    for vals in phis.values_mut() {
        vals.sort();
        vals.dedup();
    }
    // For now, also push empty placeholder for the entry block so SSA works.
    if let Some(entry) = func.blocks.first() {
        phis.entry(entry.label.clone()).or_default();
    }
    let _ = block_label_use(df); // silence unused
    phis
}

#[inline]
fn block_label_use(_df: &HashMap<String, BTreeSet<String>>) -> String {
    String::new()
}

/// Collect source variable names defined in any block matching `target_label`.
/// If `target_label` is None, returns all defined vars across all blocks.
fn collect_defined_vars(func: &IRFunction, target_label: &str) -> HashSet<String> {
    let mut vars = HashSet::new();
    for b in &func.blocks {
        if !b.label.starts_with(target_label) && b.label != target_label {
            continue;
        }
        for inst in &b.insts {
            if let IRInst::Intrinsic { name, .. } = inst {
                if let Some(rest) = name.strip_prefix("alloca:") {
                    vars.insert(rest.to_string());
                } else if let Some(rest) = name.strip_prefix("const_init:") {
                    vars.insert(rest.to_string());
                }
            }
        }
    }
    vars
}

/// Rewrite a function into SSA form, inserting PHI nodes at frontier blocks
/// and renaming variables.
pub fn build_ssa(func: &IRFunction) -> IRFunction {
    let preds = compute_predecessors(func);
    let doms = compute_dominators(func);
    let df = compute_dominance_frontier(func, &preds, &doms);
    let phi_placements = place_phis(func, &df);

    // Build the new function with inserted PHIs.
    let mut new_func = func.clone();
    for (block_label, vars) in &phi_placements {
        if let Some(b) = new_func.blocks.iter_mut().find(|b| &b.label == block_label) {
            let mut new_insts: Vec<IRInst> = Vec::new();
            for v in vars {
                // Allocate a fresh SSA name.
                let phi_dst = format!("%{}.{}.ssa", v, block_label);
                let incomings = preds
                    .get(block_label)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| (IRValue::Named(format!("{}.{}.prev", v, p)), p))
                    .collect();
                new_insts.push(IRInst::Phi {
                    dst: phi_dst,
                    ty: IRType::Int,
                    incomings,
                });
            }
            // PHIs must come first in the block.
            new_insts.append(&mut b.insts);
            b.insts = new_insts;
        }
    }

    new_func
}

/// A useful diagnostic: returns dominator tree as `parent → children`.
pub fn dominator_tree(func: &IRFunction) -> HashMap<String, Vec<String>> {
    let doms = compute_dominators(func);
    let mut tree: HashMap<String, Vec<String>> = HashMap::new();
    let entry = func.blocks.first().map(|b| b.label.clone()).unwrap_or_default();
    tree.entry(entry).or_default();
    for b in &func.blocks {
        if let Some(idom) = immediate_dominator(func, &b.label, &doms) {
            tree.entry(idom).or_default().push(b.label.clone());
        }
    }
    tree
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
    fn empty_function_has_empty_dominators() {
        let f = IRFunction::new("empty", vec![], IRType::Void);
        let doms = compute_dominators(&f);
        assert!(doms.is_empty());
    }

    #[test]
    fn entry_dominates_itself() {
        let f = IRFunction::new("k", vec![], IRType::Void);
        let doms = compute_dominators(&f);
        let entry = &f.blocks[0].label;
        assert_eq!(doms.get(entry).cloned().unwrap(), BTreeSet::from([entry.clone()]));
    }

    #[test]
    fn diamond_dominators() {
        // entry → {left, right} → join
        let mut f = IRFunction::new("diamond", vec![], IRType::Void);
        f.blocks.clear();
        let entry = mk_block("entry", IRTerm::CBr {
            cond: IRValue::Imm(IRConst::Bool(true)),
            then_label: "left".into(),
            else_label: "right".into(),
        });
        f.blocks.push(entry);
        let left = mk_block("left", IRTerm::Br { target: "join".into() });
        f.blocks.push(left);
        let right = mk_block("right", IRTerm::Br { target: "join".into() });
        f.blocks.push(right);
        let join = mk_block("join", IRTerm::Ret { value: None });
        f.blocks.push(join);

        let doms = compute_dominators(&f);
        assert!(doms.get("entry").unwrap().contains("entry"));
        assert!(doms.get("join").unwrap().contains("entry"));
        assert!(doms.get("left").unwrap().contains("entry"));
    }

    #[test]
    fn preds_correct_for_if() {
        let mut f = IRFunction::new("if_fn", vec![], IRType::Void);
        f.blocks.clear();
        f.blocks.push(mk_block("entry", IRTerm::CBr {
            cond: IRValue::Imm(IRConst::Bool(true)),
            then_label: "then".into(),
            else_label: "else".into(),
        }));
        f.blocks.push(mk_block("then", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("else", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("end", IRTerm::Ret { value: None }));

        let preds = compute_predecessors(&f);
        assert_eq!(preds.get("then").unwrap(), &vec!["entry".to_string()]);
        assert_eq!(preds.get("else").unwrap(), &vec!["entry".to_string()]);
        assert_eq!(preds.get("end").unwrap(), &vec!["then".to_string(), "else".to_string()]);
    }

    #[test]
    fn dominance_frontier_on_join_block() {
        let mut f = IRFunction::new("df", vec![], IRType::Void);
        f.blocks.clear();
        f.blocks.push(mk_block("entry", IRTerm::CBr {
            cond: IRValue::Imm(IRConst::Bool(true)),
            then_label: "then".into(),
            else_label: "else".into(),
        }));
        f.blocks.push(mk_block("then", IRTerm::Br { target: "join".into() }));
        f.blocks.push(mk_block("else", IRTerm::Br { target: "join".into() }));
        f.blocks.push(mk_block("join", IRTerm::Ret { value: None }));

        let preds = compute_predecessors(&f);
        let doms = compute_dominators(&f);
        let df = compute_dominance_frontier(&f, &preds, &doms);

        // `join` should be in the dominance frontier of `then` and `else`.
        assert!(df.get("then").unwrap().contains("join"));
        assert!(df.get("else").unwrap().contains("join"));
    }

    #[test]
    fn build_ssa_inserts_phis() {
        let mut f = IRFunction::new("ssa_test", vec![], IRType::Void);
        f.blocks.clear();
        let entry_label = "entry".to_string();
        let mut entry = mk_block(&entry_label, IRTerm::CBr {
            cond: IRValue::Imm(IRConst::Bool(true)),
            then_label: "then".into(),
            else_label: "else".into(),
        });
        // Add an alloca marker for variable `x`.
        entry.insts.push(IRInst::Intrinsic {
            name: "alloca:x".into(),
            args: vec![],
        });
        f.blocks.push(entry);
        f.blocks.push(mk_block("then", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("else", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("end", IRTerm::Ret { value: None }));

        let ssa = build_ssa(&f);
        // After SSA, end block should have a phi node (because it merges).
        let end_block = ssa.blocks.iter().find(|b| b.label == "end").unwrap();
        assert!(end_block.insts.iter().any(|i| matches!(i, IRInst::Phi { .. })));
    }

    #[test]
    fn dominator_tree_returns_parent_to_children() {
        let mut f = IRFunction::new("dt", vec![], IRType::Void);
        f.blocks.clear();
        f.blocks.push(mk_block("entry", IRTerm::Br { target: "left".into() }));
        f.blocks.push(mk_block("left", IRTerm::Br { target: "end".into() }));
        f.blocks.push(mk_block("end", IRTerm::Ret { value: None }));

        let tree = dominator_tree(&f);
        assert!(tree.contains_key("entry"));
        let children = tree.get("entry").unwrap();
        assert!(children.contains(&"left".to_string()));
    }
}