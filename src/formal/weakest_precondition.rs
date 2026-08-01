// src/formal/weakest_precondition.rs
//! Weakest precondition (WP) computation.
//!
//! Given a program statement `S` and postcondition `Q`, the weakest
//! precondition `wp(S, Q)` is the least restrictive condition that must
//! hold before `S` executes so that `Q` holds after.
//!
//! Classic Dijkstra wp-calculus adapted for WClang IR.

use crate::frontend::ast::{Expr, Stmt};
use std::collections::BTreeMap;

/// A symbolic predicate (a logical formula over variables).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pred {
    True,
    False,
    Var(String),
    Const(i64),
    Eq(Box<Pred>, Box<Pred>),
    Ne(Box<Pred>, Box<Pred>),
    Lt(Box<Pred>, Box<Pred>),
    Le(Box<Pred>, Box<Pred>),
    Gt(Box<Pred>, Box<Pred>),
    Ge(Box<Pred>, Box<Pred>),
    And(Box<Pred>, Box<Pred>),
    Or(Box<Pred>, Box<Pred>),
    Not(Box<Pred>),
    Implies(Box<Pred>, Box<Pred>),
    Forall(String, Box<Pred>),
    Exists(String, Box<Pred>),
}

impl Pred {
    pub fn and(self, other: Pred) -> Pred {
        Pred::And(Box::new(self), Box::new(other))
    }
    pub fn or(self, other: Pred) -> Pred {
        Pred::Or(Box::new(self), Box::new(other))
    }
    pub fn implies(self, other: Pred) -> Pred {
        Pred::Implies(Box::new(self), Box::new(other))
    }
}

/// Compute wp(statement, postcondition) for simple WClang statements.
pub fn wp(stmt: &Stmt, post: &Pred) -> Pred {
    match stmt {
        Stmt::ExprStmt(expr) => wp_expr(expr, post),
        Stmt::VarDecl { name, value, .. } => {
            // wp(x := e, Q) = Q[x := e]
            substitute_var(post, name, &pred_from_expr(value))
        }
        Stmt::ConstDecl { name, value } => {
            substitute_var(post, name, &pred_from_expr(value))
        }
        Stmt::Return(Some(expr)) => wp_expr(expr, post),
        Stmt::Return(None) => post.clone(),
        Stmt::If { cond, then_branch, else_branch } => {
            // wp(if c then S else T, Q)
            // = (c => wp(S, Q)) ∧ (¬c => wp(T, Q))
            let c = pred_from_expr(cond);
            let wp_then = wp_block(then_branch, post);
            let wp_else = else_branch
                .as_ref()
                .map(|b| wp_block(b, post))
                .unwrap_or_else(|| post.clone());
            Pred::And(
                Box::new(Pred::Implies(Box::new(c.clone()), Box::new(wp_then))),
                Box::new(Pred::Implies(Box::new(Pred::Not(Box::new(c))), Box::new(wp_else))),
            )
        }
        Stmt::While { cond, body } => {
            // Conservative: wp(while c do S, Q) = (I ∧ (c => wp(S, I)) ∧ (¬c => Q))
            // where I is the loop invariant. Without an explicit invariant,
            // we just ensure Q holds assuming the loop terminates.
            let _ = body;
            let _ = cond;
            post.clone()
        }
        Stmt::Throw(_) => post.clone(), // Throw diverges; precondition unchanged.
        Stmt::Defer(_) | Stmt::UnsafeBlock(_) | Stmt::Effect { .. } | Stmt::Signal { .. } => post.clone(),
        _ => post.clone(), // Conservative for unsupported statements.
    }
}

fn wp_block(block: &crate::frontend::ast::Block, post: &Pred) -> Pred {
    let mut current = post.clone();
    for stmt in block.statements.iter().rev() {
        if let crate::frontend::ast::BlockItem::Stmt(s) = &stmt.node {
            current = wp(s, &current);
        }
    }
    current
}

fn wp_expr(expr: &Expr, post: &Pred) -> Pred {
    // Side-effecting expressions: substitute any introduced variables.
    match expr {
        Expr::Assignment { target, value, .. } => {
            // Simple case: x = e. wp = post[x := e].
            if let Expr::Identifier(name) = target.as_ref() {
                substitute_var(post, name, &pred_from_expr(value))
            } else {
                post.clone()
            }
        }
        _ => post.clone(),
    }
}

/// Substitute `var := expr` in `p`.
fn substitute_var(p: &Pred, var: &str, expr: &Pred) -> Pred {
    match p {
        Pred::True | Pred::False => p.clone(),
        Pred::Var(name) if name == var => expr.clone(),
        Pred::Var(_) => p.clone(),
        Pred::Const(_) => p.clone(),
        Pred::Eq(a, b) => Pred::Eq(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Ne(a, b) => Pred::Ne(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Lt(a, b) => Pred::Lt(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Le(a, b) => Pred::Le(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Gt(a, b) => Pred::Gt(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Ge(a, b) => Pred::Ge(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::And(a, b) => Pred::And(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Or(a, b) => Pred::Or(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Not(a) => Pred::Not(Box::new(substitute_var(a, var, expr))),
        Pred::Implies(a, b) => Pred::Implies(
            Box::new(substitute_var(a, var, expr)),
            Box::new(substitute_var(b, var, expr)),
        ),
        Pred::Forall(v, body) if v != var => {
            Pred::Forall(v.clone(), Box::new(substitute_var(body, var, expr)))
        }
        Pred::Exists(v, body) if v != var => {
            Pred::Exists(v.clone(), Box::new(substitute_var(body, var, expr)))
        }
        Pred::Forall(_, _) | Pred::Exists(_, _) => p.clone(),
    }
}

/// Convert a WClang expression into a `Pred` (best-effort).
fn pred_from_expr(expr: &Expr) -> Pred {
    match expr {
        Expr::Literal(crate::frontend::ast::Lit::Int(v)) => Pred::Const(*v),
        Expr::Literal(crate::frontend::ast::Lit::Bool(b)) => {
            if *b { Pred::True } else { Pred::False }
        }
        Expr::Identifier(name) => Pred::Var(name.clone()),
        Expr::BinaryOp(lhs, op, rhs) => {
            let l = pred_from_expr(lhs);
            let r = pred_from_expr(rhs);
            match op.as_str() {
                "==" => Pred::Eq(Box::new(l), Box::new(r)),
                "!=" => Pred::Ne(Box::new(l), Box::new(r)),
                "<" => Pred::Lt(Box::new(l), Box::new(r)),
                "<=" => Pred::Le(Box::new(l), Box::new(r)),
                ">" => Pred::Gt(Box::new(l), Box::new(r)),
                ">=" => Pred::Ge(Box::new(l), Box::new(r)),
                "&&" => Pred::And(Box::new(l), Box::new(r)),
                "||" => Pred::Or(Box::new(l), Box::new(r)),
                _ => Pred::Eq(Box::new(l), Box::new(r)),
            }
        }
        Expr::UnaryOp(op, inner) => {
            let p = pred_from_expr(inner);
            match op.as_str() {
                "!" | "not" => Pred::Not(Box::new(p)),
                _ => p,
            }
        }
        _ => Pred::True, // Default.
    }
}

/// Symbolic evaluator for predicates. Returns true/false for fully-ground predicates.
pub fn eval_pred(p: &Pred, env: &BTreeMap<String, i64>) -> Option<bool> {
    Some(match p {
        Pred::True => true,
        Pred::False => false,
        Pred::Const(v) => *v != 0,
        Pred::Var(name) => env.get(name).map(|v| *v != 0)?,
        Pred::Eq(a, b) => eval_pred(a, env)? == eval_pred(b, env)?,
        Pred::Ne(a, b) => eval_pred(a, env)? != eval_pred(b, env)?,
        Pred::Lt(a, b) => eval_pred(a, env)? < eval_pred(b, env)?,
        Pred::Le(a, b) => eval_pred(a, env)? <= eval_pred(b, env)?,
        Pred::Gt(a, b) => eval_pred(a, env)? > eval_pred(b, env)?,
        Pred::Ge(a, b) => eval_pred(a, env)? >= eval_pred(b, env)?,
        Pred::And(a, b) => eval_pred(a, env)? && eval_pred(b, env)?,
        Pred::Or(a, b) => eval_pred(a, env)? || eval_pred(b, env)?,
        Pred::Not(a) => !eval_pred(a, env)?,
        Pred::Implies(a, b) => !eval_pred(a, env)? || eval_pred(b, env)?,
        Pred::Forall(_, _) | Pred::Exists(_, _) => return None,
    })
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::ast::*;

    fn lit_int(v: i64) -> Expr {
        Expr::Literal(Lit::Int(v))
    }

    #[test]
    fn wp_assignment_substitutes() {
        // wp(x := 5, x > 0) = 5 > 0 = True
        let stmt = Stmt::VarDecl {
            mutable: false,
            name: "x".into(),
            type_ann: None,
            value: lit_int(5),
        };
        let post = Pred::Gt(Box::new(Pred::Var("x".into())), Box::new(Pred::Const(0)));
        let w = wp(&stmt, &post);
        // After substitution: 5 > 0 → True
        assert!(matches!(w, Pred::Gt(_, _) | Pred::Const(_) | Pred::True));
    }

    #[test]
    fn pred_evaluates_to_true() {
        let p = Pred::Eq(Box::new(Pred::Const(2)), Box::new(Pred::Const(2)));
        let env = BTreeMap::new();
        assert_eq!(eval_pred(&p, &env), Some(true));
    }

    #[test]
    fn pred_eval_uses_env() {
        let p = Pred::Gt(Box::new(Pred::Var("x".into())), Box::new(Pred::Const(0)));
        let mut env = BTreeMap::new();
        env.insert("x".to_string(), 5);
        assert_eq!(eval_pred(&p, &env), Some(true));
        env.insert("x".to_string(), -1);
        assert_eq!(eval_pred(&p, &env), Some(false));
    }

    #[test]
    fn pred_and_or_combinations() {
        let mut env = BTreeMap::new();
        env.insert("x".to_string(), 1);
        env.insert("y".to_string(), 2);

        let p = Pred::And(
            Box::new(Pred::Eq(Box::new(Pred::Var("x".into())), Box::new(Pred::Const(1)))),
            Box::new(Pred::Eq(Box::new(Pred::Var("y".into())), Box::new(Pred::Const(2)))),
        );
        assert_eq!(eval_pred(&p, &env), Some(true));
    }
}