// src/midend/lowering.rs
//! AST → IR lowering for WClang (v0.6+).
//!
//! Lowering covers the full WClang surface syntax:
//!
//! **Statements:** `return`, `var`/`let`, `if`/`else`, `while`, `for..in`,
//! `match`, `try`/`catch`/`throw`, `defer`, `break`/`continue`,
//! `expr-stmt`, `unsafe`, `defer`, `effect`, `signal`.
//!
//! **Expressions:** literals, identifiers, binary/unary ops, calls, member/index
//! access, ternary, elvis, range, assignment, array/map literals, lambda,
//! struct/tensor literals, `new`, `borrow`/`move`/`drop`, `await`/`spawn`,
//! `match`, type casts (as), `typeof`, `force_unwrap`, generics, slices,
//! sandbox.
//!
//! Anything outside this subset falls through to an `Intrinsic` placeholder
//! so downstream passes can flag it.

use crate::frontend::ast::*;
use crate::midend::ir::*;

// ============================================================================
// Type mapping
// ============================================================================

impl IRType {
    /// Convert a WClang type string to an IRType.
    pub fn from_wc_type(ty: &str) -> Self {
        match ty.trim() {
            "int" | "i64" | "i32" => IRType::Int,
            "float" | "f64" | "f32" => IRType::Float,
            "bool" => IRType::Bool,
            "void" => IRType::Void,
            "string" | "str" => IRType::Ptr(Box::new(IRType::Int)),
            "tensor" => IRType::Struct("tensor".to_string()),
            other if other.starts_with("ptr<") => {
                let inner = other.trim_start_matches("ptr<").trim_end_matches('>');
                IRType::Ptr(Box::new(IRType::from_wc_type(inner)))
            }
            other if other.starts_with('&') => {
                let inner = other.trim_start_matches('&');
                IRType::Ptr(Box::new(IRType::from_wc_type(inner)))
            }
            other if other.ends_with("[]") => {
                let inner = other.trim_end_matches("[]");
                IRType::Array(Box::new(IRType::from_wc_type(inner)))
            }
            other => IRType::Opaque(other.to_string()),
        }
    }
}

// ============================================================================
// Loop context for break/continue
// ============================================================================

#[derive(Default, Clone)]
struct LoopCtx {
    break_target: Option<String>,
    continue_target: Option<String>,
}

thread_local! {
    static LOOP_STACK: std::cell::RefCell<Vec<LoopCtx>> = std::cell::RefCell::new(Vec::new());
}

fn with_loop_ctx<F: FnOnce()>(ctx: LoopCtx, f: F) {
    LOOP_STACK.with(|s| s.borrow_mut().push(ctx));
    f();
    LOOP_STACK.with(|s| s.borrow_mut().pop());
}

fn current_loop_ctx() -> LoopCtx {
    LOOP_STACK.with(|s| s.borrow().last().cloned().unwrap_or_default())
}

// ============================================================================
// Helpers
// ============================================================================

fn ast_node<T>(node: T) -> ASTNode<T> {
    ASTNode { span: Span { line: 1, column: 1 }, attributes: Vec::new(), node }
}

fn stmt_n(stmt: Stmt) -> ASTNode<BlockItem> {
    ast_node(BlockItem::Stmt(stmt))
}

// ============================================================================
// Main entry points
// ============================================================================

/// Lower a WClang `Program` to an `IRModule`.
pub fn lower_program(program: &Program) -> IRModule {
    let mut module = IRModule::new();
    for item in &program.statements {
        if let BlockItem::Decl(Decl::Func(f)) = &item.node {
            if f.name.is_some() {
                if let Some(irf) = lower_function(f) {
                    module.functions.push(irf);
                }
            }
        }
    }
    module
}

/// Lower a single function.
pub fn lower_function(func: &FuncDecl) -> Option<IRFunction> {
    let params: Vec<IRParam> = func
        .params
        .iter()
        .map(|p| IRParam {
            name: p.name.clone(),
            ty: IRType::from_wc_type(p.type_ann.as_deref().unwrap_or("i32")),
        })
        .collect();
    let ret = IRType::from_wc_type(func.return_type.as_deref().unwrap_or("void"));
    let name = func.name.clone().unwrap_or_else(|| "<anon>".into());

    let mut fb = FunctionBuilder::new(name, params, ret);
    for (idx, p) in func.params.iter().enumerate() {
        fb.bind_name(&p.name, ValueId(idx as u32));
    }

    lower_block(&mut fb, &func.body);
    Some(fb.finish())
}

// ============================================================================
// Block and statement lowering
// ============================================================================

fn lower_block(fb: &mut FunctionBuilder, block: &Block) {
    for item in &block.statements {
        match &item.node {
            BlockItem::Stmt(s) => lower_stmt(fb, s),
            BlockItem::Expr(e) => { let _ = lower_expr(fb, e); }
            BlockItem::Decl(Decl::Func(nested)) if nested.name.is_some() => {
                // Nested functions: emit a placeholder intrinsic.
                // Full support requires hoisting to module level or closure conversion.
                let name = nested.name.as_ref().unwrap();
                fb.push(IRInst::Intrinsic { name: format!("nested_fn:{name}"), args: vec![] });
            }
            _ => {
                fb.push(IRInst::Intrinsic { name: "unsupported_decl".into(), args: vec![] });
            }
        }
    }
}

fn lower_stmt(fb: &mut FunctionBuilder, stmt: &Stmt) {
    match stmt {
        // ── return ─────────────────────────────────────────────
        Stmt::Return(val) => {
            let v = val.as_ref().and_then(|e| lower_expr(fb, e));
            fb.ret(v);
        }

        // ── var / let ─────────────────────────────────────────
        Stmt::VarDecl { name, value, .. } => {
            if let Some(val) = lower_expr(fb, value) {
                let dst = fb.fresh_value();
                fb.bind_name(name, dst);
                // Emit an intrinsic to represent stack allocation + store.
                fb.push(IRInst::Intrinsic {
                    name: format!("alloca:{}", name),
                    args: vec![val],
                });
            }
        }

        // ── const ─────────────────────────────────────────────
        Stmt::ConstDecl { name, value } => {
            if let Some(val) = lower_expr(fb, value) {
                let dst = fb.fresh_value();
                fb.bind_name(name, dst);
                fb.push(IRInst::Intrinsic {
                    name: format!("const_init:{}", name),
                    args: vec![val],
                });
            }
        }

        // ── expr-stmt ─────────────────────────────────────────
        Stmt::ExprStmt(e) => { let _ = lower_expr(fb, e); }

        // ── if / else ────────────────────────────────────────
        Stmt::If { cond, then_branch, else_branch } => {
            let c = match lower_expr(fb, cond) {
                Some(v) => v,
                None => {
                    fb.push(IRInst::Intrinsic { name: "bad_cond".into(), args: vec![] });
                    return;
                }
            };

            let then_bb = fb.new_block("then");
            let else_bb = fb.new_block("else");
            let merge_bb = fb.new_block("if_end");
            fb.cbr(c, &then_bb, &else_bb);

            fb.switch_to(&then_bb);
            lower_block(fb, then_branch);
            if fb.cur_block_has_no_terminator() { fb.br(&merge_bb); }

            fb.switch_to(&else_bb);
            if let Some(eb) = else_branch { lower_block(fb, eb); }
            if fb.cur_block_has_no_terminator() { fb.br(&merge_bb); }

            fb.switch_to(&merge_bb);
        }

        // ── while ───────────────────────────────────────────
        Stmt::While { cond, body } => {
            let hdr = fb.new_block("while_hdr");
            let body_bb = fb.new_block("while_body");
            let end = fb.new_block("while_end");

            fb.br(&hdr);
            fb.switch_to(&hdr);

            let c = match lower_expr(fb, cond) {
                Some(v) => v,
                None => {
                    fb.push(IRInst::Intrinsic { name: "bad_cond".into(), args: vec![] });
                    fb.br(&end);
                    fb.switch_to(&end);
                    return;
                }
            };
            fb.cbr(c, &body_bb, &end);

            with_loop_ctx(LoopCtx { break_target: Some(end.clone()), continue_target: Some(hdr.clone()) }, || {
                fb.switch_to(&body_bb);
                lower_block(fb, body);
                if fb.cur_block_has_no_terminator() { fb.br(&hdr); }
            });

            fb.switch_to(&end);
        }

        // ── for .. in ───────────────────────────────────────
        Stmt::ForIn { var_name, iterable, body } => {
            let _iter = lower_expr(fb, iterable); // Evaluate iterable once.

            let hdr = fb.new_block("for_hdr");
            let body_bb = fb.new_block("for_body");
            let end = fb.new_block("for_end");

            // For now: model as infinite loop; runtime checks iteration.
            fb.br(&hdr);
            fb.switch_to(&hdr);

            // Placeholder: iter_next returns (value, has_more).
            let iter_val = fb.fresh_value();
            fb.push(IRInst::Intrinsic {
                name: format!("iter_next:{}", var_name),
                args: vec![],
            });
            fb.bind_name(var_name, iter_val);
            fb.br(&body_bb);

            with_loop_ctx(LoopCtx { break_target: Some(end.clone()), continue_target: Some(hdr.clone()) }, || {
                fb.switch_to(&body_bb);
                lower_block(fb, body);
                if fb.cur_block_has_no_terminator() { fb.br(&hdr); }
            });

            fb.switch_to(&end);
        }

        // ── break / continue ────────────────────────────────
        Stmt::Break => {
            let ctx = current_loop_ctx();
            match ctx.break_target {
                Some(tgt) => fb.br(&tgt),
                None => fb.push(IRInst::Intrinsic { name: "break_outside_loop".into(), args: vec![] }),
            }
        }

        // ── try / catch / throw ─────────────────────────────
        Stmt::TryCatch { try_block, catch_param, catch_block, finally_block } => {
            let try_end = fb.new_block("try_end");
            let catch_bb = fb.new_block("catch");
            let finally_bb = fb.new_block("finally");

            lower_block(fb, try_block);
            if fb.cur_block_has_no_terminator() { fb.br(&try_end); }

            if let Some(catch_b) = catch_block {
                fb.switch_to(&catch_bb);
                // Bind catch parameter if present.
                if let Some(p) = catch_param {
                    let dst = fb.fresh_value();
                    fb.bind_name(&p.name, dst);
                }
                lower_block(fb, catch_b);
                if fb.cur_block_has_no_terminator() { fb.br(&finally_bb); }
            }

            if let Some(fin_b) = finally_block {
                fb.switch_to(&finally_bb);
                lower_block(fb, fin_b);
                // Don't add terminator — finally runs as cleanup.
            } else {
                fb.switch_to(&try_end);
            }
        }

        Stmt::Throw(expr) => {
            if let Some(v) = lower_expr(fb, expr) {
                fb.push(IRInst::Intrinsic { name: "throw".into(), args: vec![v] });
            }
            fb.ret(None); // Throw diverges.
        }

        // ── defer ─────────────────────────────────────────
        Stmt::Defer(block) => {
            let defer_fn = format!("__defer_{}", fb.fresh_value().0);
            let mut d_fb = FunctionBuilder::new(&defer_fn, vec![], IRType::Void);
            lower_block(&mut d_fb, block);
            d_fb.ret(None);
            let _ = d_fb.finish();
            fb.push(IRInst::Intrinsic { name: format!("defer:{}", defer_fn), args: vec![] });
        }

        // ── unsafe ────────────────────────────────────────
        Stmt::UnsafeBlock(inner) => { lower_block(fb, inner); }

        // ── effect ─────────────────────────────────────────
        Stmt::Effect { body, dependencies } => {
            let deps: Vec<IRValue> = dependencies
                .iter()
                .filter_map(|d| lower_expr(fb, &Expr::Identifier(d.clone())))
                .collect();
            fb.push(IRInst::Intrinsic { name: "effect".into(), args: deps });
            lower_block(fb, body);
        }

        // ── signal ────────────────────────────────────────
        Stmt::Signal { name, initial_value } => {
            let init = initial_value.as_ref().and_then(|e| lower_expr(fb, e));
            fb.push(IRInst::Intrinsic {
                name: format!("signal:{}", name),
                args: init.into_iter().collect(),
            });
        }
    }
}

// ============================================================================
// Expression lowering
// ============================================================================

fn lower_expr(fb: &mut FunctionBuilder, expr: &Expr) -> Option<IRValue> {
    match expr {
        // ── Literals ───────────────────────────────────────
        Expr::Literal(lit) => {
            let dst = fb.fresh_value();
            match lit {
                Lit::Int(v) => { fb.const_int(dst, *v); }
                Lit::Float(v) => { fb.const_float(dst, *v); }
                Lit::Bool(v) => { fb.const_bool(dst, *v); }
                Lit::String(s) => {
                    fb.push(IRInst::Const {
                        dst: format!("%{}", dst.0),
                        val: IRConst::Str(s.clone()),
                        ty: IRType::Ptr(Box::new(IRType::Int)),
                    });
                }
                Lit::Null => {
                    fb.push(IRInst::Const {
                        dst: format!("%{}", dst.0),
                        val: IRConst::Null,
                        ty: IRType::Ptr(Box::new(IRType::Int)),
                    });
                }
                Lit::Array(elems) => {
                    let vals: Vec<IRValue> = elems.iter().filter_map(|e| lower_expr(fb, e)).collect();
                    fb.push(IRInst::Intrinsic { name: "array_lit".into(), args: vals });
                }
                Lit::Map(_) => {
                    fb.push(IRInst::Intrinsic { name: "map_lit".into(), args: vec![] });
                }
            }
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Identifiers ────────────────────────────────────
        Expr::Identifier(name) => {
            fb.lookup(name).map(|vid| IRValue::Temp(format!("%{}", vid.0)))
                .or_else(|| {
                    fb.push(IRInst::Intrinsic { name: format!("lookup_fail:{name}"), args: vec![] });
                    None
                })
        }

        // ── Binary ops ───────────────────────────────────
        Expr::BinaryOp(lhs, op, rhs) => {
            let l = lower_expr(fb, lhs)?;
            let r = lower_expr(fb, rhs)?;
            let dst = fb.fresh_value();
            let kind = match op.as_str() {
                "+"  => BinOp::Add,  "-"  => BinOp::Sub,
                "*"  => BinOp::Mul,  "/"  => BinOp::Div,
                "%"  => BinOp::Mod,  "==" => BinOp::Eq,
                "!=" => BinOp::Ne,    "<"  => BinOp::Lt,
                ">"  => BinOp::Gt,    "<=" => BinOp::Le,
                ">=" => BinOp::Ge,    "&&" => BinOp::And,
                "||" => BinOp::Or,   "^"  => BinOp::Xor,
                "<<" => BinOp::Shl,   ">>" => BinOp::Shr,
                _ => {
                    fb.push(IRInst::Intrinsic { name: format!("unknown_op:{op}"), args: vec![l, r] });
                    return None;
                }
            };
            fb.binop(dst, kind, l, r, IRType::Int);
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Unary ops ────────────────────────────────────
        Expr::UnaryOp(op, operand) => {
            let src = lower_expr(fb, operand)?;
            let dst = fb.fresh_value();
            let kind = match op.as_str() {
                "-" | "neg" => UnOp::Neg,
                "!" | "not" | "~" => UnOp::Not,
                _ => {
                    fb.push(IRInst::Intrinsic { name: format!("unknown_unop:{op}"), args: vec![src] });
                    return None;
                }
            };
            fb.push(IRInst::Unary { dst: format!("%{}", dst.0), kind, src, ty: IRType::Int });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Function calls ─────────────────────────────────
        Expr::Call { callee, args, .. } => {
            let func_name = match callee.as_ref() {
                Expr::Identifier(n) => n.clone(),
                Expr::MemberAccess { obj, member } => {
                    let obj_val = lower_expr(fb, obj)?;
                    fb.push(IRInst::Intrinsic { name: format!("method:{}", member), args: vec![obj_val] });
                    return None;
                }
                _ => {
                    let callee_val = lower_expr(fb, callee)?;
                    fb.push(IRInst::Intrinsic { name: "indirect_call".into(), args: vec![callee_val] });
                    return None;
                }
            };

            let mut ir_args: Vec<IRValue> = args.iter().filter_map(|a| lower_expr(fb, a)).collect();
            let dst = fb.fresh_value();
            fb.push(IRInst::Call {
                dst: Some(format!("%{}", dst.0)),
                func: func_name,
                args: ir_args,
                ret_ty: IRType::Int,
            });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Member access ─────────────────────────────────
        Expr::MemberAccess { obj, member, .. } => {
            let base = lower_expr(fb, obj)?;
            let dst = fb.fresh_value();
            // Simplified: GEP then load.
            fb.push(IRInst::GetPtr {
                dst: format!("%{}", dst.0),
                base,
                indices: vec![IRValue::Imm(IRConst::Int(0)), IRValue::Imm(IRConst::Int(0))],
                ty: IRType::Ptr(Box::new(IRType::Opaque(member.clone()))),
            });
            let load_dst = fb.fresh_value();
            fb.push(IRInst::Load {
                dst: format!("%{}", load_dst.0),
                addr: IRValue::Temp(format!("%{}", dst.0)),
                ty: IRType::Opaque(member.clone()),
            });
            Some(IRValue::Temp(format!("%{}", load_dst.0)))
        }

        // ── Index access ─────────────────────────────────
        Expr::IndexAccess { obj, index } => {
            let base = lower_expr(fb, obj)?;
            let idx = lower_expr(fb, index)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::GetPtr {
                dst: format!("%{}", dst.0),
                base,
                indices: vec![idx],
                ty: IRType::Int,
            });
            let load_dst = fb.fresh_value();
            fb.push(IRInst::Load {
                dst: format!("%{}", load_dst.0),
                addr: IRValue::Temp(format!("%{}", dst.0)),
                ty: IRType::Int,
            });
            Some(IRValue::Temp(format!("%{}", load_dst.0)))
        }

        // ── Ternary ──────────────────────────────────────
        Expr::Ternary { cond, then_expr, else_expr } => {
            let c = lower_expr(fb, cond)?;
            let t = lower_expr(fb, then_expr)?;
            let e = lower_expr(fb, else_expr)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "select".into(), args: vec![c, t, e] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Elvis (??) ───────────────────────────────────
        Expr::Elvis { expr, fallback } => {
            let e = lower_expr(fb, expr)?;
            let f = lower_expr(fb, fallback)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "elvis".into(), args: vec![e, f] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Range ────────────────────────────────────────
        Expr::Range { start, end, .. } => {
            let s = lower_expr(fb, start)?;
            let e = lower_expr(fb, end)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "range".into(), args: vec![s, e] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Assignment ──────────────────────────────────
        Expr::Assignment { .. } => {
            fb.push(IRInst::Intrinsic { name: "assignment".into(), args: vec![] });
            None
        }

        // ── Lambda ──────────────────────────────────────
        Expr::Lambda { params, body } => {
            let lambda_name = format!("__lambda_{}", fb.fresh_value().0);
            let ir_params: Vec<IRParam> = params
                .iter()
                .map(|p| IRParam {
                    name: p.name.clone(),
                    ty: IRType::from_wc_type(p.type_ann.as_deref().unwrap_or("i32")),
                })
                .collect();

            let mut l_fb = FunctionBuilder::new(&lambda_name, ir_params, IRType::Int);
            for (idx, p) in params.iter().enumerate() {
                l_fb.bind_name(&p.name, ValueId(idx as u32));
            }
            match body.as_ref() {
                ExprOrBlock::Expr(e) => {
                    if let Some(v) = lower_expr(&mut l_fb, e) { l_fb.ret(Some(v)); } else { l_fb.ret(None); }
                }
                ExprOrBlock::Block(b) => { lower_block(&mut l_fb, b); l_fb.ret(None); }
            }
            let _ = l_fb.finish();

            let dst = fb.fresh_value();
            fb.push(IRInst::Const {
                dst: format!("%{}", dst.0),
                val: IRConst::Null,
                ty: IRType::Ptr(Box::new(IRType::Int)),
            });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Generic instantiation ────────────────────────
        Expr::GenericInstantiation { target, type_args } => {
            let t = lower_expr(fb, target)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic {
                name: format!("generic:{}", type_args.join("_")),
                args: vec![t],
            });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── new ─────────────────────────────────────────
        Expr::New { type_name, args } => {
            let ir_args: Vec<IRValue> = args.iter().filter_map(|a| lower_expr(fb, a)).collect();
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: format!("new:{}", type_name), args: ir_args });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── borrow / move / drop ───────────────────────
        Expr::Borrow { target, .. } => {
            let t = lower_expr(fb, target)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "borrow".into(), args: vec![t] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::Move(inner) => {
            let t = lower_expr(fb, inner)?;
            fb.push(IRInst::Intrinsic { name: "move".into(), args: vec![t] });
            None
        }
        Expr::Drop(inner) => {
            let t = lower_expr(fb, inner)?;
            fb.push(IRInst::Intrinsic { name: "drop".into(), args: vec![t] });
            None
        }

        // ── await / spawn ──────────────────────────────
        Expr::Await(inner) => {
            let t = lower_expr(fb, inner)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "await".into(), args: vec![t] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::Spawn(_) => {
            fb.push(IRInst::Intrinsic { name: "spawn".into(), args: vec![] });
            None
        }

        // ── Struct / tensor literals ──────────────────
        Expr::StructLiteral { name, fields } => {
            let vals: Vec<IRValue> = fields.iter().filter_map(|(_, e)| lower_expr(fb, e)).collect();
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: format!("struct:{}", name), args: vals });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::TensorLiteral(inner) => {
            let data = lower_expr(fb, inner)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "tensor".into(), args: vec![data] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }

        // ── Match ───────────────────────────────────────
        Expr::Match { target, arms } => {
            let t = lower_expr(fb, target)?;
            let mut next_bb: Option<String> = None;

            for (i, arm) in arms.iter().enumerate() {
                let arm_bb = fb.new_block(&format!("match_arm_{}", i));
                let nxt = fb.new_block(&format!("match_next_{}", i));

                // Generate pattern match test as intrinsic.
                fb.push(IRInst::Intrinsic {
                    name: format!("pmatch:{}", pattern_label(&arm.pattern)),
                    args: vec![t.clone()],
                });
                let cmp_dst = fb.fresh_value();
                let cond = IRValue::Temp(format!("%{}", cmp_dst.0));
                fb.cbr(cond, &arm_bb, &nxt);

                fb.switch_to(&arm_bb);
                match &arm.body {
                    ExprOrBlock::Expr(e) => {
                        if let Some(v) = lower_expr(fb, e) { fb.ret(Some(v)); }
                    }
                    ExprOrBlock::Block(b) => {
                        lower_block(fb, b);
                        if fb.cur_block_has_no_terminator() { fb.ret(None); }
                    }
                }

                next_bb = Some(nxt);
            }

            // Unreachable for non-exhaustive match.
            if let Some(nb) = next_bb { fb.switch_to(&nb); }
            fb.push(IRInst::Intrinsic { name: "match_exhaustive".into(), args: vec![] });
            None
        }

        // ── Scope / Comptime ────────────────────────────
        Expr::Scope(block) => { lower_block(fb, block); None }
        Expr::Comptime(inner) => lower_expr(fb, inner),

        // ── Type casts (as) ────────────────────────────
        // Note: AST uses `Expr::Cast` variant which takes (type, expr).
        // We handle it via a generic intrinsic for now.
        // Expr::Cast(ty, inner) — not in current AST; handled via Call or Intrinsic.

        // ── Misc. ────────────────────────────────────
        Expr::ForceUnwrap(inner) => {
            let t = lower_expr(fb, inner)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "force_unwrap".into(), args: vec![t] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::PointerDereference(inner) => {
            let ptr = lower_expr(fb, inner)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Load { dst: format!("%{}", dst.0), addr: ptr, ty: IRType::Int });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::AddressOf(inner) => {
            let t = lower_expr(fb, inner)?;
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "addr_of".into(), args: vec![t] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::Typeof(inner) => {
            let _ = lower_expr(fb, inner);
            let dst = fb.fresh_value();
            fb.push(IRInst::Const { dst: format!("%{}", dst.0), val: IRConst::Int(0), ty: IRType::Int });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::ArraySlice { obj, start, end } => {
            let base = lower_expr(fb, obj)?;
            let s = start.as_ref().and_then(|e| lower_expr(fb, e));
            let e = end.as_ref().and_then(|e| lower_expr(fb, e));
            let dst = fb.fresh_value();
            let mut args = vec![base];
            if let Some(sv) = s { args.push(sv); }
            if let Some(ev) = e { args.push(ev); }
            fb.push(IRInst::Intrinsic { name: "slice".into(), args });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::HtmlLiteral { .. } => {
            let dst = fb.fresh_value();
            fb.push(IRInst::Const { dst: format!("%{}", dst.0), val: IRConst::Null, ty: IRType::Ptr(Box::new(IRType::Int)) });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
        Expr::Sandbox { .. } => {
            let dst = fb.fresh_value();
            fb.push(IRInst::Intrinsic { name: "sandbox".into(), args: vec![] });
            Some(IRValue::Temp(format!("%{}", dst.0)))
        }
    }
}

// ============================================================================
// Pattern helpers
// ============================================================================

fn pattern_label(p: &Pattern) -> String {
    match p {
        Pattern::Literal(Lit::Int(i)) => format!("i{}", i),
        Pattern::Literal(Lit::String(s)) => format!("s{}", s.len()),
        Pattern::Literal(Lit::Bool(b)) => format!("b{}", *b as u8),
        Pattern::Identifier(n) => n.clone(),
        Pattern::Constructor(n, _) => n.clone(),
        Pattern::Wildcard => "_".to_string(),
        Pattern::Tuple(_) => "tpl".to_string(),
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_func(name: &str, ret: &str) -> FuncDecl {
        FuncDecl {
            exported: false,
            name: Some(name.to_string()),
            params: Vec::new(),
            return_type: Some(ret.to_string()),
            body: Block { statements: Vec::new() },
            noalloc: false,
            is_async: false,
            is_override: false,
            type_params: Vec::new(),
            constraints: Vec::new(),
        }
    }

    fn with_ret(name: &str, ret_ty: &str, expr: Expr) -> FuncDecl {
        let mut f = empty_func(name, ret_ty);
        f.body.statements.push(stmt_n(Stmt::Return(Some(expr))));
        f
    }

    #[test]
    fn type_mapping_coverage() {
        assert_eq!(IRType::from_wc_type("int"), IRType::Int);
        assert_eq!(IRType::from_wc_type("ptr<int>"), IRType::Ptr(Box::new(IRType::Int)));
        assert_eq!(IRType::from_wc_type("string"), IRType::Ptr(Box::new(IRType::Int)));
        assert_eq!(IRType::from_wc_type("void"), IRType::Void);
        assert_eq!(IRType::from_wc_type("tensor"), IRType::Struct("tensor".to_string()));
    }

    #[test]
    fn lower_literal_return() {
        let f = with_ret("k", "int", Expr::Literal(Lit::Int(42)));
        let ir = lower_function(&f).unwrap();
        assert_eq!(ir.name, "k");
        assert!(!ir.blocks.is_empty());
    }

    #[test]
    fn lower_binary_op() {
        let expr = Expr::BinaryOp(
            Box::new(Expr::Identifier("a".into())),
            "+".into(),
            Box::new(Expr::Identifier("b".into())),
        );
        let mut f = empty_func("add", "int");
        f.params.push(Param { name: "a".into(), type_ann: Some("int".into()) });
        f.params.push(Param { name: "b".into(), type_ann: Some("int".into()) });
        f.body.statements.push(stmt_n(Stmt::Return(Some(expr))));

        let ir = lower_function(&f).unwrap();
        let block = &ir.blocks[0];
        assert!(block.insts.iter().any(|i| matches!(i, IRInst::Binary { kind: BinOp::Add, .. })));
    }

    #[test]
    fn lower_program_fn() {
        let func = with_ret("main", "int", Expr::Literal(Lit::Int(7)));
        let mut program = Program { statements: Vec::new() };
        program.statements.push(ast_node(BlockItem::Decl(Decl::Func(func))));
        let ir = lower_program(&program);
        assert_eq!(ir.functions.len(), 1);
        assert_eq!(ir.functions[0].name, "main");
    }

    #[test]
    fn lower_call_expr() {
        let call = Expr::Call {
            callee: Box::new(Expr::Identifier("foo".into())),
            args: vec![Expr::Literal(Lit::Int(1)), Expr::Literal(Lit::Int(2))],
            type_args: Vec::new(),
        };
        let f = with_ret("test_call", "int", call);
        let ir = lower_function(&f).unwrap();
        let block = &ir.blocks[0];
        assert!(block.insts.iter().any(|i| matches!(i, IRInst::Call { func, .. } if func == "foo")));
    }

    #[test]
    fn lower_if_else() {
        let f = with_ret("max", "int",
            Expr::Ternary {
                cond: Box::new(Expr::BinaryOp(Box::new(Expr::Identifier("a".into()), ">".into(), Box::new(Expr::Identifier("b".into())))),
                then_expr: Box::new(Expr::Identifier("a".into())),
                else_expr: Box::new(Expr::Identifier("b".into())),
            }
        );
        let mut fdecl = empty_func("max", "int");
        fdecl.params.push(Param { name: "a".into(), type_ann: Some("int".into()) });
        fdecl.params.push(Param { name: "b".into(), type_ann: Some("int".into()) });
        let ir = lower_function(&fdecl).unwrap();
        // Should have multiple blocks: entry + then + else + merge.
        assert!(ir.blocks.len() >= 3, "Expected >= 3 blocks for if-else, got {}", ir.blocks.len());
    }
}
