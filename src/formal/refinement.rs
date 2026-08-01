// src/formal/refinement.rs
//! Refinement type checker.
//!
//! Refinement types: `{ x : T | P(x) }` where `P` is a predicate over `x`.
//! Verifies that values flowing into a refinement type satisfy the predicate.

use crate::formal::weakest_precondition::{eval_pred, Pred};

/// A refinement type: base type + predicate that must hold.
#[derive(Debug, Clone)]
pub struct RefinementType {
    pub base: String,
    pub var: String,
    pub predicate: Pred,
}

impl RefinementType {
    /// Construct a positive integer refinement: `{ x: int | x > 0 }`.
    pub fn positive_int() -> Self {
        Self {
            base: "int".to_string(),
            var: "x".to_string(),
            predicate: Pred::Gt(
                Box::new(Pred::Var("x".into())),
                Box::new(Pred::Const(0)),
            ),
        }
    }

    /// Construct a non-negative integer refinement: `{ x: int | x >= 0 }`.
    pub fn non_negative_int() -> Self {
        Self {
            base: "int".to_string(),
            var: "x".to_string(),
            predicate: Pred::Ge(
                Box::new(Pred::Var("x".into())),
                Box::new(Pred::Const(0)),
            ),
        }
    }

    /// Construct a non-empty string: `{ s: string | len(s) > 0 }`.
    pub fn non_empty_string() -> Self {
        Self {
            base: "string".to_string(),
            var: "s".to_string(),
            predicate: Pred::Gt(
                Box::new(Pred::Var("s.len".into())),
                Box::new(Pred::Const(0)),
            ),
        }
    }

    /// Check whether a value (provided as `Pred`) satisfies this refinement.
    pub fn check(&self, value_pred: &Pred, env: &std::collections::BTreeMap<String, i64>) -> CheckResult {
        // Substitute `value_pred` for `self.var` in `self.predicate`, then evaluate.
        let substituted = substitute_for(&self.predicate, &self.var, value_pred);
        match eval_pred(&substituted, env) {
            Some(true) => CheckResult::Ok,
            Some(false) => CheckResult::Fail(format!(
                "value does not satisfy refinement: predicate `{:?}` failed",
                substituted
            )),
            None => CheckResult::Unknown,
        }
    }
}

fn substitute_for(p: &Pred, var: &str, val: &Pred) -> Pred {
    use crate::formal::weakest_precondition::Pred as P;
    match p {
        P::True | P::False | P::Const(_) => p.clone(),
        P::Var(name) if name == var => val.clone(),
        P::Var(_) => p.clone(),
        P::Eq(a, b) => P::Eq(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Ne(a, b) => P::Ne(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Lt(a, b) => P::Lt(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Le(a, b) => P::Le(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Gt(a, b) => P::Gt(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Ge(a, b) => P::Ge(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::And(a, b) => P::And(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Or(a, b) => P::Or(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Not(a) => P::Not(Box::new(substitute_for(a, var, val))),
        P::Implies(a, b) => P::Implies(Box::new(substitute_for(a, var, val)), Box::new(substitute_for(b, var, val))),
        P::Forall(v, body) if v != var => P::Forall(v.clone(), Box::new(substitute_for(body, var, val))),
        P::Exists(v, body) if v != var => P::Exists(v.clone(), Box::new(substitute_for(body, var, val))),
        P::Forall(_, _) | P::Exists(_, _) => p.clone(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    Ok,
    Fail(String),
    Unknown,
}

/// Dependent function type: `{ f: (x: T) -> U | requires(P) }`.
#[derive(Debug, Clone)]
pub struct DependentFunctionType {
    pub param_name: String,
    pub param_type: String,
    pub return_type: String,
    pub precondition: Pred,
}

impl DependentFunctionType {
    pub fn new(param: &str, param_ty: &str, ret_ty: &str, pre: Pred) -> Self {
        Self {
            param_name: param.to_string(),
            param_type: param_ty.to_string(),
            return_type: ret_ty.to_string(),
            precondition: pre,
        }
    }

    /// Check whether a call satisfies the precondition.
    pub fn check_call(&self, arg_pred: &Pred, env: &std::collections::BTreeMap<String, i64>) -> CheckResult {
        let subst = substitute_for(&self.precondition, &self.param_name, arg_pred);
        match eval_pred(&subst, env) {
            Some(true) => CheckResult::Ok,
            Some(false) => CheckResult::Fail(format!(
                "precondition violated for function call: `{:?}` failed",
                subst
            )),
            None => CheckResult::Unknown,
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::weakest_precondition::Pred as P;

    #[test]
    fn positive_int_accepts_5() {
        let r = RefinementType::positive_int();
        let v = P::Const(5);
        let env = std::collections::BTreeMap::new();
        assert_eq!(r.check(&v, &env), CheckResult::Ok);
    }

    #[test]
    fn positive_int_rejects_minus_1() {
        let r = RefinementType::positive_int();
        let v = P::Const(-1);
        let env = std::collections::BTreeMap::new();
        assert!(matches!(r.check(&v, &env), CheckResult::Fail(_)));
    }

    #[test]
    fn dependent_fn_precondition_holds() {
        let df = DependentFunctionType::new(
            "x",
            "int",
            "int",
            P::Gt(Box::new(P::Var("x".into())), Box::new(P::Const(0))),
        );
        let env = std::collections::BTreeMap::new();
        assert_eq!(df.check_call(&P::Const(5), &env), CheckResult::Ok);
    }

    #[test]
    fn dependent_fn_precondition_violated() {
        let df = DependentFunctionType::new(
            "x",
            "int",
            "int",
            P::Gt(Box::new(P::Var("x".into())), Box::new(P::Const(0))),
        );
        let env = std::collections::BTreeMap::new();
        assert!(matches!(df.check_call(&P::Const(-1), &env), CheckResult::Fail(_)));
    }
}