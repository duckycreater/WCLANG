use inkwell::{
    values::{FunctionValue, BasicValueEnum, BasicMetadataValueEnum, PointerValue},
    builder::Builder,
};
use inkwell::types::BasicType;
use inkwell::IntPredicate;
use std::collections::HashMap;

use crate::backend::ast_nodes::*;
use super::codegen_module::CodegenModule;

pub struct CodegenFunction<'ctx, 'm> {
    pub module: &'m CodegenModule<'ctx, 'm>,
    pub fn_val: FunctionValue<'ctx>,
    pub builder: Builder<'ctx>,
    pub locals: Vec<HashMap<String, PointerValue<'ctx>>>,
    pub local_types: Vec<HashMap<String, WCType>>,
}

impl<'ctx, 'm> CodegenFunction<'ctx, 'm> {
    pub fn new(module: &'m CodegenModule<'ctx, 'm>, fn_val: FunctionValue<'ctx>) -> Self {
        let builder = module.context.create_builder();
        let entry = module.context.append_basic_block(fn_val, "entry");

        builder.position_at_end(entry);

        CodegenFunction {
            module,
            fn_val,
            builder,
            locals: vec![HashMap::new()],
            local_types: vec![HashMap::new()],
        }
    }

    // helpers
    fn push_scope(&mut self) { self.locals.push(HashMap::new()); self.local_types.push(HashMap::new()); }
    fn pop_scope(&mut self) { self.locals.pop(); self.local_types.pop(); }

    fn insert_local(&mut self, name: &str, ptr: PointerValue<'ctx>) {
        self.locals.last_mut().unwrap().insert(name.into(), ptr);
    }

    fn find_local(&self, name: &str) -> PointerValue<'ctx> {
        for scope in self.locals.iter().rev() {
            if let Some(x) = scope.get(name) {
                return *x;
            }
        }
        panic!("unknown variable {name}");
    }

    fn insert_local_type(&mut self, name: &str, typ: WCType) {
        self.local_types.last_mut().unwrap().insert(name.into(), typ);
    }

    fn find_local_type(&self, name: &str) -> Option<WCType> {
        for scope in self.local_types.iter().rev() {
            if let Some(t) = scope.get(name) { return Some(t.clone()); }
        }
        None
    }

    // -------------------------
    // Emit block
    // -------------------------
    pub fn emit_block(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Block(list) => {
                self.push_scope();
                for s in list {
                    self.emit_stmt(s);
                }
                self.pop_scope();
            }

            other => self.emit_stmt(other),
        }
    }

    // -------------------------
    // Emit statement
    // -------------------------
    pub fn emit_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::VarDecl { mutable: _, name, type_ann, value } => {
                // choose type: prefer annotation; else infer from value literals
                let llvm_type = match type_ann {
                    Some(t) => self.module.types.lower(t),
                    None => match value {
                        Expr::IntLiteral(_) => self.module.context.i64_type().into(),
                        Expr::FloatLiteral(_) => self.module.context.f64_type().into(),
                        Expr::BoolLiteral(_) => self.module.context.bool_type().into(),
                        Expr::StringLiteral(_) => self.module.types.lower(&WCType::String),
                        _ => self.module.context.i8_type().ptr_type(0.into()).into(),
                    }
                };
                let ptr = self.builder.build_alloca(llvm_type, name);
                let val = self.emit_expr(value);
                self.builder.build_store(ptr, val);
                self.insert_local(name, ptr);
                if let Some(t) = type_ann { self.insert_local_type(name, t.clone()); }
            }

            Stmt::Assignment { target, op, value } => {
                match op {
                    AssignOp::Assign => {
                        let ptr = match target {
                            Expr::Identifier(name) => self.find_local(name),
                            _ => panic!("unsupported assignment target"),
                        };
                        let val = self.emit_expr(value);
                        self.builder.build_store(ptr, val);
                    }
                    _ => unimplemented!("compound assignment not implemented"),
                }
            }

            Stmt::ConstDecl { name, value } => {
                let val = self.emit_expr(value);
                let llvm_type: inkwell::types::BasicTypeEnum = match val {
                    BasicValueEnum::IntValue(iv) => iv.get_type().into(),
                    BasicValueEnum::FloatValue(fv) => fv.get_type().into(),
                    BasicValueEnum::PointerValue(pv) => pv.get_type().into(),
                    BasicValueEnum::ArrayValue(av) => av.get_type().into(),
                    BasicValueEnum::StructValue(sv) => sv.get_type().into(),
                    BasicValueEnum::VectorValue(vv) => vv.get_type().into(),
                };
                let ptr = self.builder.build_alloca(llvm_type, name);
                self.builder.build_store(ptr, val);
                self.insert_local(name, ptr);
            }

            Stmt::If { cond, then_branch, else_branch } => {
                let then_bb = self.module.context.append_basic_block(self.fn_val, "then");
                let else_bb = self.module.context.append_basic_block(self.fn_val, "else");
                let cont_bb = self.module.context.append_basic_block(self.fn_val, "ifcont");

                let c = self.emit_expr(cond).into_int_value();
                let target_else = match else_branch { Some(_) => else_bb, None => cont_bb };
                self.builder.build_conditional_branch(c, then_bb, target_else);

                self.builder.position_at_end(then_bb);
                self.emit_stmt(then_branch);
                self.builder.build_unconditional_branch(cont_bb);

                if let Some(eb) = else_branch {
                    self.builder.position_at_end(else_bb);
                    self.emit_stmt(eb);
                    self.builder.build_unconditional_branch(cont_bb);
                }

                self.builder.position_at_end(cont_bb);
            }

            Stmt::While { cond, body } => {
                let cond_bb = self.module.context.append_basic_block(self.fn_val, "while.cond");
                let body_bb = self.module.context.append_basic_block(self.fn_val, "while.body");
                let cont_bb = self.module.context.append_basic_block(self.fn_val, "while.end");

                self.builder.build_unconditional_branch(cond_bb);
                self.builder.position_at_end(cond_bb);
                let c = self.emit_expr(cond).into_int_value();
                self.builder.build_conditional_branch(c, body_bb, cont_bb);

                self.builder.position_at_end(body_bb);
                self.emit_stmt(body);
                self.builder.build_unconditional_branch(cond_bb);

                self.builder.position_at_end(cont_bb);
            }

            Stmt::ForIn { var_name, iterable, body } => {
                match iterable {
                    Expr::Range { start, end } => {
                        let start_val = self.emit_expr(start).into_int_value();
                        let end_val = self.emit_expr(end).into_int_value();
                        let ptr = self.builder.build_alloca(self.module.context.i64_type(), var_name);
                        self.builder.build_store(ptr, start_val);

                        let cond_bb = self.module.context.append_basic_block(self.fn_val, "forin.cond");
                        let body_bb = self.module.context.append_basic_block(self.fn_val, "forin.body");
                        let cont_bb = self.module.context.append_basic_block(self.fn_val, "forin.end");

                        self.builder.build_unconditional_branch(cond_bb);
                        self.builder.position_at_end(cond_bb);
                        let cur = self.builder.build_load(self.module.context.i64_type(), ptr, "forin.load").into_int_value();
                        let cmp = self.builder.build_int_compare(IntPredicate::SLE, cur, end_val, "forin.cmp");
                        self.builder.build_conditional_branch(cmp, body_bb, cont_bb);

                        self.builder.position_at_end(body_bb);
                        self.insert_local(var_name, ptr);
                        self.emit_stmt(body);
                        let one = self.module.context.i64_type().const_int(1, false);
                        let inc = self.builder.build_int_add(cur, one, "forin.inc");
                        self.builder.build_store(ptr, inc);
                        self.builder.build_unconditional_branch(cond_bb);

                        self.builder.position_at_end(cont_bb);
                    }
                    _ => unimplemented!("ForIn iterable not supported"),
                }
            }

            Stmt::ExprStmt(e) => {
                self.emit_expr(e);
            }

            Stmt::Return(Some(expr)) => {
                let v = self.emit_expr(expr);
                self.builder.build_return(Some(&v));
            }

            Stmt::Return(None) => {
                self.builder.build_return(None);
            }

            Stmt::TryCatch { try_block, catch_param, catch_block } => {
                let tb = self.module.module.get_function("wc_try_begin").expect("wc_try_begin declared");
                self.builder.build_call(tb, &[], "try.begin");
                self.emit_stmt(try_block);
                let te = self.module.module.get_function("wc_try_end").expect("wc_try_end declared");
                self.builder.build_call(te, &[], "try.end");

                let has_err_f = self.module.module.get_function("wc_try_has_err").expect("wc_try_has_err declared");
                let ge_f = self.module.module.get_function("wc_try_get_err").expect("wc_try_get_err declared");
                let cond_bb = self.module.context.append_basic_block(self.fn_val, "try.haserr");
                let cont_bb = self.module.context.append_basic_block(self.fn_val, "try.cont");
                let hv = self.builder
                    .build_call(has_err_f, &[], "try.has")
                    .try_as_basic_value()
                    .left()
                    .expect("has_err returns bool")
                    .into_int_value();
                self.builder.build_conditional_branch(hv, cond_bb, cont_bb);

                self.builder.position_at_end(cond_bb);
                if let Some(param) = catch_param {
                    let err = self.builder
                        .build_call(ge_f, &[], "try.err")
                        .try_as_basic_value()
                        .left()
                        .expect("get_err returns ptr");
                    let ptr = self.builder.build_alloca(err.get_type(), &param.name);
                    self.builder.build_store(ptr, err);
                    self.insert_local(&param.name, ptr);
                    self.insert_local_type(&param.name, WCType::String);
                }
                self.emit_stmt(catch_block);
                self.builder.build_unconditional_branch(cont_bb);
                self.builder.position_at_end(cont_bb);
            }

            _ => unimplemented!("stmt not yet implemented: {:?}", stmt),
        }
    }

    // -------------------------
    // Emit expression
    // -------------------------
    pub fn emit_expr(&mut self, expr: &Expr) -> BasicValueEnum<'ctx> {
        match expr {
            Expr::IntLiteral(n) => {
                let v = self.module.context.i64_type().const_int(*n as u64, false);
                v.into()
            }

            Expr::FloatLiteral(f) => {
                let v = self.module.context.f64_type().const_float(*f);
                v.into()
            }

            Expr::BoolLiteral(b) => {
                let v = self.module.context.bool_type().const_int(if *b { 1 } else { 0 }, false);
                v.into()
            }

            Expr::StringLiteral(s) => {
                self.module.runtime.string_const(&self.builder, s)
            }

            Expr::Identifier(name) => {
                let ptr = self.find_local(name);
                let bt = self.find_local_type(name)
                    .map(|t| self.module.types.lower(&t))
                    .unwrap_or_else(|| self.module.context.i64_type().into());
                self.builder.build_load(bt, ptr, name)
            }

            Expr::Binary { left, op, right } => {
                let l = self.emit_expr(left).into_int_value();
                let r = self.emit_expr(right).into_int_value();

                match op {
                    BinOp::Add => self.builder.build_int_add(l, r, "addtmp").into(),
                    BinOp::Sub => self.builder.build_int_sub(l, r, "subtmp").into(),
                    BinOp::Mul => self.builder.build_int_mul(l, r, "multmp").into(),
                    BinOp::Div => self.builder.build_int_signed_div(l, r, "divtmp").into(),
                    BinOp::Eq => self.builder.build_int_compare(IntPredicate::EQ, l, r, "eqtmp").into(),
                    BinOp::Ne => self.builder.build_int_compare(IntPredicate::NE, l, r, "netmp").into(),
                    BinOp::Lt => self.builder.build_int_compare(IntPredicate::SLT, l, r, "lttmp").into(),
                    BinOp::Le => self.builder.build_int_compare(IntPredicate::SLE, l, r, "letmp").into(),
                    BinOp::Gt => self.builder.build_int_compare(IntPredicate::SGT, l, r, "gttmp").into(),
                    BinOp::Ge => self.builder.build_int_compare(IntPredicate::SGE, l, r, "getmp").into(),
                    _ => unimplemented!("binary op {:?}", op),
                }
            }

            Expr::Index { obj, index } => {
                let idx = self.emit_expr(index).into_int_value();
                // prefer typed array index if local type known
                if let Expr::Identifier(name) = &**obj {
                    if let Some(WCType::Array(inner)) = self.find_local_type(name) {
                        match *inner {
                            WCType::Int => {
                                let arrptr = self.find_local(name);
                                let f = self.module.module.get_function("wc_i64_array_index").expect("wc_i64_array_index declared");
                                let args: Vec<BasicMetadataValueEnum> = vec![arrptr.into(), idx.into()];
                                return self.builder
                                    .build_call(f, &args, "arr.idx")
                                    .try_as_basic_value()
                                    .left()
                                    .expect("i64 index returns value");
                            }
                            _ => {}
                        }
                    }
                }
                // fallback generic
                let arr = self.emit_expr(obj);
                let f = self.module.module.get_function("wc_array_index").expect("wc_array_index declared");
                let args: Vec<BasicMetadataValueEnum> = vec![arr.into(), idx.into()];
                self.builder
                    .build_call(f, &args, "arr.idx")
                    .try_as_basic_value()
                    .left()
                    .expect("array index returns value")
            }

            Expr::MemberAccess { obj, member, optional } => {
                let base = match &**obj {
                    Expr::Identifier(name) => {
                        let ptr = self.find_local(name);
                        let typ = self.find_local_type(name).expect("type info missing");
                        match typ {
                            WCType::Struct(ref sname, _) => {
                                let idx = self.module.types.get_field_index(sname, member).expect("unknown field");
                                let then_bb = self.module.context.append_basic_block(self.fn_val, "ma.then");
                                let cont_bb = self.module.context.append_basic_block(self.fn_val, "ma.cont");
                                if *optional {
                                    let nz = self.builder.build_is_not_null(ptr, "ma.nz");
                                    self.builder.build_conditional_branch(nz, then_bb, cont_bb);
                                    self.builder.position_at_end(then_bb);
                                }
                                let st = self.module.types.get_struct_type(sname).expect("struct type");
                                let gep = self.builder.build_struct_gep(st, ptr, idx, "field.gep").unwrap();
                                let fty = self.module.types.get_field_type(sname, idx).expect("field type");
                                let loaded = self.builder.build_load(fty, gep, "field.load");
                                if *optional {
                                    self.builder.build_unconditional_branch(cont_bb);
                                    self.builder.position_at_end(cont_bb);
                                }
                                loaded
                            }
                            _ => panic!("member access on non-struct"),
                        }
                    }
                    _ => panic!("member access requires identifier base"),
                };
                base
            }

            Expr::StructLiteral { name, type_args: _, fields } => {
                if let Some(st) = self.module.types.get_struct_type(name) {
                    let ptr = self.builder.build_alloca(st.as_basic_type_enum(), "struct.alloc");
                    for (fname, fexpr) in fields {
                        if let Some(idx) = self.module.types.get_field_index(name, fname) {
                            let gep = self.builder.build_struct_gep(st, ptr, idx, "struct.field").unwrap();
                            let val = self.emit_expr(fexpr);
                            self.builder.build_store(gep, val);
                        }
                    }
                    ptr.into()
                } else { panic!("struct not defined") }
            }

            Expr::ArrayLiteral(elems) => {
                // support int arrays for now
                let len = self.module.context.i64_type().const_int(elems.len() as u64, false);
                let fnew = self.module.module.get_function("wc_i64_array_new").expect("wc_i64_array_new declared");
                let arr = self.builder
                    .build_call(fnew, &[len.into()], "arr.new")
                    .try_as_basic_value()
                    .left()
                    .expect("array new returns ptr");
                let fpush = self.module.module.get_function("wc_i64_array_push").expect("wc_i64_array_push declared");
                for e in elems {
                    let v = self.emit_expr(e).into_int_value();
                    let args: Vec<BasicMetadataValueEnum> = vec![arr.into(), v.into()];
                    self.builder.build_call(fpush, &args, "arr.push");
                }
                arr
            }

            Expr::Index { obj, index } if matches!(&**obj, Expr::Identifier(name) if self.find_local_type(name)==Some(WCType::String)) => {
                let name = if let Expr::Identifier(n) = &**obj { n } else { unreachable!() };
                let ptr = self.find_local(name);
                let idx = self.emit_expr(index).into_int_value();
                let f = self.module.module.get_function("wc_string_index").expect("wc_string_index declared");
                let args: Vec<BasicMetadataValueEnum> = vec![ptr.into(), idx.into()];
                self.builder
                    .build_call(f, &args, "str.idx")
                    .try_as_basic_value()
                    .left()
                    .expect("string index returns i8")
            }

            Expr::Unary { op, operand } => {
                match op {
                    UnaryOp::Neg => {
                        let v = self.emit_expr(operand).into_int_value();
                        self.builder.build_int_neg(v, "negtmp").into()
                    }
                    UnaryOp::Not => {
                        let v = self.emit_expr(operand).into_int_value();
                        self.builder.build_not(v, "nottmp").into()
                    }
                    UnaryOp::ForceUnwrap => {
                        self.emit_expr(operand)
                    }
                }
            }

            Expr::Ternary { cond, then_expr, else_expr } => {
                let then_bb = self.module.context.append_basic_block(self.fn_val, "tern.then");
                let else_bb = self.module.context.append_basic_block(self.fn_val, "tern.else");
                let cont_bb = self.module.context.append_basic_block(self.fn_val, "tern.cont");

                let c = self.emit_expr(cond).into_int_value();
                self.builder.build_conditional_branch(c, then_bb, else_bb);

                self.builder.position_at_end(then_bb);
                let tv = self.emit_expr(then_expr);
                let alloc_ty: inkwell::types::BasicTypeEnum = match tv {
                    BasicValueEnum::IntValue(iv) => iv.get_type().into(),
                    BasicValueEnum::FloatValue(fv) => fv.get_type().into(),
                    BasicValueEnum::PointerValue(pv) => pv.get_type().into(),
                    BasicValueEnum::ArrayValue(av) => av.get_type().into(),
                    BasicValueEnum::StructValue(sv) => sv.get_type().into(),
                    BasicValueEnum::VectorValue(vv) => vv.get_type().into(),
                };
                let ptr = self.builder.build_alloca(alloc_ty, "tern.tmp");
                self.builder.build_store(ptr, tv);
                self.builder.build_unconditional_branch(cont_bb);

                self.builder.position_at_end(else_bb);
                let ev = self.emit_expr(else_expr);
                self.builder.build_store(ptr, ev);
                self.builder.build_unconditional_branch(cont_bb);

                self.builder.position_at_end(cont_bb);
                self.builder.build_load(alloc_ty, ptr, "tern.load")
            }

            Expr::Elvis { left, right } => {
                let lv = self.emit_expr(left);
                let alloc_ty: inkwell::types::BasicTypeEnum = match lv {
                    BasicValueEnum::IntValue(iv) => iv.get_type().into(),
                    BasicValueEnum::FloatValue(fv) => fv.get_type().into(),
                    BasicValueEnum::PointerValue(pv) => pv.get_type().into(),
                    BasicValueEnum::ArrayValue(av) => av.get_type().into(),
                    BasicValueEnum::StructValue(sv) => sv.get_type().into(),
                    BasicValueEnum::VectorValue(vv) => vv.get_type().into(),
                };
                let ptr = self.builder.build_alloca(alloc_ty, "elvis.tmp");

                match lv {
                    BasicValueEnum::PointerValue(pv) => {
                        let nz = self.builder.build_is_not_null(pv, "elvis.nz");
                        let then_bb = self.module.context.append_basic_block(self.fn_val, "elvis.then");
                        let else_bb = self.module.context.append_basic_block(self.fn_val, "elvis.else");
                        let cont_bb = self.module.context.append_basic_block(self.fn_val, "elvis.cont");
                        self.builder.build_conditional_branch(nz, then_bb, else_bb);
                        self.builder.position_at_end(then_bb);
                        self.builder.build_store(ptr, pv);
                        self.builder.build_unconditional_branch(cont_bb);
                        self.builder.position_at_end(else_bb);
                        let rv = self.emit_expr(right);
                        self.builder.build_store(ptr, rv);
                        self.builder.build_unconditional_branch(cont_bb);
                        self.builder.position_at_end(cont_bb);
                        self.builder.build_load(alloc_ty, ptr, "elvis.load")
                    }
                    _ => {
                        self.builder.build_store(ptr, lv);
                        self.builder.build_load(alloc_ty, ptr, "elvis.load")
                    }
                }
            }

            Expr::Call { callee, type_args: _, args } => {
                let fname = match &**callee {
                    Expr::Identifier(name) => name.clone(),
                    _ => panic!("call target must be identifier"),
                };

                if fname == "print" {
                    assert!(args.len() == 1, "print expects 1 arg");
                    let v = self.emit_expr(&args[0]);
                    let str_val = match v {
                        BasicValueEnum::IntValue(iv) => {
                            let f = self.module.module.get_function("wc_i64_to_string").expect("wc_i64_to_string declared");
                            self.builder
                                .build_call(f, &[iv.into()], "i64.str")
                                .try_as_basic_value()
                                .left()
                                .expect("i64 to string returns ptr")
                        }
                        BasicValueEnum::FloatValue(fv) => {
                            let f = self.module.module.get_function("wc_f64_to_string").expect("wc_f64_to_string declared");
                            self.builder
                                .build_call(f, &[fv.into()], "f64.str")
                                .try_as_basic_value()
                                .left()
                                .expect("f64 to string returns ptr")
                        }
                        BasicValueEnum::PointerValue(pv) => pv.into(),
                        BasicValueEnum::StructValue(_) | BasicValueEnum::VectorValue(_) | BasicValueEnum::ArrayValue(_) => {
                            unimplemented!("print for complex types")
                        }
                    };
                    let pf = self.module.module.get_function("wc_print").expect("wc_print declared");
                    let args: Vec<BasicMetadataValueEnum> = vec![str_val.into()];
                    self.builder.build_call(pf, &args, "print");
                    return self.module.context.i64_type().const_int(0, false).into();
                }

                let f = self.module.functions[&fname];
                let llvm_args: Vec<BasicValueEnum> = args.iter().map(|a| self.emit_expr(a)).collect();
                let llvm_args_meta: Vec<BasicMetadataValueEnum> = llvm_args.into_iter().map(|v| v.into()).collect();
                self.builder
                    .build_call(f, &llvm_args_meta, "calltmp")
                    .try_as_basic_value()
                    .left()
                    .unwrap_or_else(|| { panic!("function `{fname}` returned void") })
            }

            _ => unimplemented!("expr not implemented: {:?}", expr),
        }
    }
}
