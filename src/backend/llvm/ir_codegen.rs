// src/backend/llvm/ir_codegen.rs
//! WClang IR → LLVM IR textual emission.
//!
//! Connects the midend IR pipeline (SSA, optimizations) to the LLVM backend
//! by translating the IRModule into textual LLVM IR. This path is used as a
//! stable fallback when the `llvm` cargo feature is not enabled, and as a
//! reference implementation for the inkwell path.
//!
//! Format follows LLVM 14+ textual IR; should be parseable by `llvm-as`.

use crate::midend::ir::*;

/// Convert an IR module into textual LLVM IR.
pub fn emit_module(module: &IRModule, target_triple: &str) -> String {
    let mut out = String::new();

    // Module header.
    out.push_str("; ModuleID = 'wclang_module'\n");
    out.push_str("source_filename = \"wclang_module\"\n");
    out.push_str("target datalayout = \"e-m:e-i64:64-f80:128-n8:16:32:64-S128\"\n");
    out.push_str(&format!("target triple = \"{}\"\n\n", target_triple));

    // Declare runtime helpers that IR intrinsics lower to.
    out.push_str("; Runtime declarations\n");
    out.push_str("declare i32 @wclang_print_i32(i32)\n");
    out.push_str("declare void @wclang_print_f64(double)\n");
    out.push_str("declare i8* @wclang_alloc(i64)\n");
    out.push_str("declare void @wclang_free(i8*)\n");
    out.push_str("declare i32 @wclang_strlen(i8*)\n");
    out.push_str("declare i8* @wclang_str_concat(i8*, i8*)\n");
    out.push_str("\n");

    // Emit each function.
    for func in &module.functions {
        emit_function(&mut out, func);
    }

    out
}

fn emit_function(out: &mut String, func: &IRFunction) {
    // Function header.
    let ret_ty = llvm_type(&func.ret);
    let params: Vec<String> = func
        .params
        .iter()
        .map(|p| format!("{} %{}", llvm_type(&p.ty), sanitize_name(&p.name)))
        .collect();

    out.push_str(&format!("define {} @{} ({}) {{\n", ret_ty, sanitize_name(&func.name), params.join(", ")));

    // Emit each block.
    for (i, block) in func.blocks.iter().enumerate() {
        emit_block(out, block, i == 0);
    }

    out.push_str("}\n\n");
}

fn emit_block(out: &mut String, block: &IRBlock, is_entry: bool) {
    out.push_str(&format!("{}:\n", block.label));
    for inst in &block.insts {
        if let Some(s) = emit_inst(inst) {
            out.push_str(&format!("  {}\n", s));
        }
    }
    // Terminator.
    match &block.term {
        IRTerm::Br { target } => out.push_str(&format!("  br label %{}\n", sanitize_name(target))),
        IRTerm::CBr { cond, then_label, else_label } => {
            out.push_str(&format!(
                "  br i1 {}, label %{}, label %{}\n",
                value_label(cond),
                sanitize_name(then_label),
                sanitize_name(else_label),
            ));
        }
        IRTerm::Ret { value: Some(v) } => {
            out.push_str(&format!("  ret {} {}\n", value_type_label(v), value_label(v)));
        }
        IRTerm::Ret { value: None } => out.push_str("  ret void\n"),
        IRTerm::Unreachable => out.push_str("  unreachable\n"),
    }
}

fn emit_inst(inst: &IRInst) -> Option<String> {
    Some(match inst {
        IRInst::Binary { dst, kind, lhs, rhs, ty } => {
            let op = match kind {
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                BinOp::Mul => "mul",
                BinOp::Div => "sdiv",
                BinOp::Mod => "srem",
                BinOp::Eq => "icmp eq",
                BinOp::Ne => "icmp ne",
                BinOp::Lt => "icmp slt",
                BinOp::Gt => "icmp sgt",
                BinOp::Le => "icmp sle",
                BinOp::Ge => "icmp sge",
                BinOp::And => "and",
                BinOp::Or => "or",
                BinOp::Xor => "xor",
                BinOp::Shl => "shl",
                BinOp::Shr => "ashr",
            };
            let ty_str = llvm_type(ty);
            if op.starts_with("icmp") {
                format!("{} = {} {} {}, {}", dst, op, ty_str, value_label(lhs), value_label(rhs))
            } else if matches!(kind, BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Shl | BinOp::Shr) {
                format!("{} = {} {} {}, {}", dst, op, ty_str, value_label(lhs), value_label(rhs))
            } else {
                format!("{} = {} {} {}, {}", dst, op, ty_str, value_label(lhs), value_label(rhs))
            }
        }
        IRInst::Unary { dst, kind, src, ty } => {
            let op = match kind {
                UnOp::Neg => "sub",
                UnOp::Not => "xor",
            };
            match kind {
                UnOp::Neg => format!("{} = {} {} 0, {}", dst, op, llvm_type(ty), value_label(src)),
                UnOp::Not => format!("{} = {} {} -1, {}", dst, op, llvm_type(ty), value_label(src)),
            }
        }
        IRInst::Const { dst, val, ty } => {
            let ty_str = llvm_type(ty);
            let s = match val {
                IRConst::Int(v) => format!("{} = add {} {}, 0", dst, ty_str, *v),
                IRConst::Float(v) => {
                    let lit = format!("{:.10e}", v);
                    format!("{} = fadd {} 0.0, {}", dst, ty_str, lit)
                }
                IRConst::Bool(b) => format!("{} = add i1 0, {}", dst, if *b { 1 } else { 0 }),
                IRConst::Str(_) => {
                    // String constants: emit as a global later (placeholder).
                    format!("{} = add i8* null, 0  ; str", dst)
                }
                IRConst::Null => format!("{} = add i8* null, 0", dst),
            };
            s
        }
        IRInst::Load { dst, addr, ty } => {
            format!("{} = load {}, {}* {}", dst, llvm_type(ty), llvm_type(ty), value_label(addr))
        }
        IRInst::Store { addr, val } => {
            format!("store {} {}, {}* {}", llvm_type_infer(val), value_label(val), llvm_type_infer(val), value_label(addr))
        }
        IRInst::Call { dst, func, args, ret_ty } => {
            let arg_str: Vec<String> = args.iter().map(|a| format!("{} {}", llvm_type_infer(a), value_label(a))).collect();
            let prefix = match dst {
                Some(d) => format!("{} = ", d),
                None => String::new(),
            };
            format!("{}call {} @{}({})", prefix, llvm_type(ret_ty), sanitize_name(func), arg_str.join(", "))
        }
        IRInst::GetPtr { dst, base, indices, ty } => {
            let idx_str: Vec<String> = indices.iter().map(|i| format!("i64 {}", const_int(i).unwrap_or(0))).collect();
            format!("{} = getelementptr {}, {}* {}, {}", dst, llvm_type(ty), llvm_type(ty), value_label(base), idx_str.join(", "))
        }
        IRInst::Cast { dst, src, from, to } => {
            let instr = match (from, to) {
                (IRType::Int, IRType::Float) => "sitofp",
                (IRType::Float, IRType::Int) => "fptosi",
                (IRType::Int, IRType::Bool) => "icmp ne",
                (_, _) => "bitcast",
            };
            if instr == "icmp ne" {
                format!("{} = {} {} {}, 0", dst, instr, llvm_type(from), value_label(src))
            } else {
                format!("{} = {} {} {} to {}", dst, instr, llvm_type(from), value_label(src), llvm_type(to))
            }
        }
        IRInst::Phi { dst, ty, incomings } => {
            let inc_str: Vec<String> = incomings.iter().map(|(v, lbl)| format!("[ {}, %{} ]", value_label(v), sanitize_name(lbl))).collect();
            format!("{} = phi {} {}", dst, llvm_type(ty), inc_str.join(", "))
        }
        IRInst::Intrinsic { name, args } => {
            // Lower built-in intrinsics to runtime calls.
            if let Some(runtime_call) = lower_intrinsic(name, args) {
                runtime_call
            } else {
                format!("; unsupported intrinsic: {}({})", name, args.iter().map(|a| value_label(a)).collect::<Vec<_>>().join(", "))
            }
        }
    })
}

/// Lower an intrinsic to a runtime call when possible.
fn lower_intrinsic(name: &str, args: &[IRValue]) -> Option<String> {
    let arg_labels: Vec<String> = args.iter().map(|a| format!("{} {}", llvm_type_infer(a), value_label(a))).collect();

    Some(match name {
        "print_i32" => format!("call i32 @wclang_print_i32({})", arg_labels.join(", ")),
        "print_f64" => format!("call void @wclang_print_f64({})", arg_labels.join(", ")),
        "alloc" => format!("%{} = call i8* @wclang_alloc({})", fresh_name(), arg_labels.join(", ")),
        "free" => format!("call void @wclang_free({})", arg_labels.join(", ")),
        "borrow" => format!("; borrow({})", arg_labels.join(", ")),
        "move" => format!("; move({})", arg_labels.join(", ")),
        "drop" => format!("; drop({})", arg_labels.join(", ")),
        "await" => format!("; await({})", arg_labels.join(", ")),
        "spawn" => format!("; spawn()"),
        "select" => format!("; select({})", arg_labels.join(", ")),
        _ => return None,
    })
}

fn fresh_name() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static CTR: AtomicU32 = AtomicU32::new(0);
    format!("t{}", CTR.fetch_add(1, Ordering::SeqCst))
}

fn const_int(v: &IRValue) -> Option<i64> {
    if let IRValue::Imm(IRConst::Int(i)) = v { Some(*i) } else { None }
}

fn value_label(v: &IRValue) -> String {
    match v {
        IRValue::Temp(n) | IRValue::Param(n) | IRValue::Named(n) => n.clone(),
        IRValue::Imm(c) => match c {
            IRConst::Int(i) => i.to_string(),
            IRConst::Float(f) => format!("{:.10e}", f),
            IRConst::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
            IRConst::Str(_) => "null".to_string(),
            IRConst::Null => "null".to_string(),
        },
    }
}

fn value_type_label(v: &IRValue) -> &'static str {
    match v {
        IRValue::Imm(IRConst::Float(_)) => "double",
        IRValue::Imm(IRConst::Bool(_)) => "i1",
        _ => "i64",
    }
}

/// Best-effort type inference for a value.
fn llvm_type_infer(v: &IRValue) -> &'static str {
    match v {
        IRValue::Imm(IRConst::Float(_)) => "double",
        IRValue::Imm(IRConst::Bool(_)) => "i1",
        IRValue::Temp(n) if n.contains(".f") => "double",
        IRValue::Temp(n) if n.contains(".b") || n.starts_with("cmp") => "i1",
        _ => "i64",
    }
}

fn llvm_type(t: &IRType) -> &'static str {
    match t {
        IRType::Int => "i64",
        IRType::Float => "double",
        IRType::Bool => "i1",
        IRType::Void => "void",
        IRType::Ptr(_) => "i8*",
        IRType::Struct(_) | IRType::Array(_) | IRType::Opaque(_) => "i64",
    }
}

fn sanitize_name(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
        .collect()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_module() -> IRModule {
        let mut m = IRModule::new();
        let f = IRFunction::new("add", vec![
            IRParam { name: "a".into(), ty: IRType::Int },
            IRParam { name: "b".into(), ty: IRType::Int },
        ], IRType::Int);
        m.functions.push(f);
        m
    }

    #[test]
    fn emits_module_header() {
        let m = mk_module();
        let s = emit_module(&m, "x86_64-unknown-linux-gnu");
        assert!(s.contains("ModuleID"));
        assert!(s.contains("target triple"));
        assert!(s.contains("x86_64-unknown-linux-gnu"));
    }

    #[test]
    fn emits_function_with_params() {
        let m = mk_module();
        let s = emit_module(&m, "x86_64-pc-windows-msvc");
        assert!(s.contains("define i64 @add"));
        assert!(s.contains("i64 %a"));
        assert!(s.contains("i64 %b"));
    }

    #[test]
    fn lower_intrinsic_works() {
        let v = lower_intrinsic("print_i32", &[IRValue::Imm(IRConst::Int(42))]);
        assert!(v.is_some());
        assert!(v.unwrap().contains("wclang_print_i32"));
    }
}