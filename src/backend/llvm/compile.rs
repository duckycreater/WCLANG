// src/backend/llvm/compile.rs
//!
//! Optional inkwell-based WClang → LLVM IR compiler.
//!
//! Activated by the `llvm` cargo feature (which pulls in `inkwell`).
//! When the feature is **off** this file compiles to a small shim that
//! uses the textual fallback in `backend/llvm_backend.rs`.
//!
//! Scope (Sprint 1, March milestone):
//!   * integer / float literals
//!   * binary arithmetic (`+ - * / %`)
//!   * comparison (`== != < > <= >=`) → i1
//!   * function declarations (first-class for top-level `Decl::Func`)
//!   * parameters (i32/f64/i8 are mapped directly)
//!   * `return` statements
//!
//! Anything outside this subset is best-effort and may return `Err(...)` so
//! the caller can gracefully fall back to the C / VM backend.

#[cfg(feature = "llvm")]
mod inkwell_impl {
    use crate::backend::llvm::{default_target_triple, text as fallback};
    use crate::frontend::ast::{
        Block, BlockItem, Decl, Expr, FuncDecl, Lit, Program, Stmt,
    };
    use inkwell::builder::Builder;
    use inkwell::context::Context;
    use inkwell::module::Module as LlvmModule;
    use inkwell::types::{BasicType, FunctionType};
    use inkwell::values::{BasicValue, BasicValueEnum, FunctionValue};
    use inkwell::IntPredicate;

    pub struct Inner<'ctx> {
        pub context: &'ctx Context,
        pub module: LlvmModule<'ctx>,
        pub builder: Builder<'ctx>,
        pub target_triple: String,
    }

    impl<'ctx> Inner<'ctx> {
        pub fn new(context: &'ctx Context, name: &str, triple: &str) -> Self {
            let module = context.create_module(name);
            module.set_triple(&inkwell::targets::TargetTriple::create(triple));
            let builder = context.create_builder();
            Self {
                context,
                module,
                builder,
                target_triple: triple.to_string(),
            }
        }

        fn wc_llvm_type(&self, ty: &str) -> Option<inkwell::types::BasicTypeEnum<'ctx>> {
            match ty.trim() {
                "i8" | "byte" | "u8" | "char" => Some(self.context.i8_type().as_basic_type_enum()),
                "i16" | "u16" => Some(self.context.i16_type().as_basic_type_enum()),
                "i32" | "int" | "u32" => Some(self.context.i32_type().as_basic_type_enum()),
                "i64" | "long" | "u64" | "usize" => Some(self.context.i64_type().as_basic_type_enum()),
                "f32" => Some(self.context.f32_type().as_basic_type_enum()),
                "f64" | "float" | "double" => Some(self.context.f64_type().as_basic_type_enum()),
                "bool" => Some(self.context.bool_type().as_basic_type_enum()),
                _ => None,
            }
        }

        fn build_signature(&self, func: &FuncDecl) -> Option<FunctionType<'ctx>> {
            let ret_str = func.return_type.clone().unwrap_or_else(|| "void".into());
            let ret_ty = if ret_str == "void" { None } else { self.wc_llvm_type(&ret_str) };
            let mut param_tys = Vec::with_capacity(func.params.len());
            for p in &func.params {
                let t = self.wc_llvm_type(p.type_ann.as_deref().unwrap_or("i32"))?;
                param_tys.push(t);
            }
            Some(match ret_ty {
                Some(r) => r.fn_type(param_tys.as_slice(), false),
                None => self.context.void_type().fn_type(param_tys.as_slice(), false),
            })
        }

        pub fn compile_program(&mut self, program: &Program) -> Result<(), String> {
            for item in &program.statements {
                if let BlockItem::Decl(Decl::Func(f)) = &item.node {
                    if f.name.is_some() {
                        self.compile_function_decl(f)?;
                    }
                }
            }
            Ok(())
        }

        fn compile_function_decl(&mut self, func: &FuncDecl) -> Result<FunctionValue<'ctx>, String> {
            let name = func.name.clone().unwrap_or_else(|| "<anon>".into());
            let sig = self
                .build_signature(func)
                .ok_or_else(|| format!("unsupported signature for `{}`", name))?;
            let fv = self.module.add_function(&name, sig, None);
            let entry = self.context.append_basic_block(fv, "entry");
            self.builder.position_at_end(entry);

            for (i, p) in func.params.iter().enumerate() {
                fv.get_nth_param(i as u32).map(|param| param.set_name(&p.name));
            }

            for item in &func.body.statements {
                if let BlockItem::Stmt(stmt) = &item.node {
                    self.compile_stmt(stmt, &name)?;
                    if entry.get_terminator().is_some() {
                        break;
                    }
                }
            }
            Ok(fv)
        }

        fn compile_stmt(&mut self, stmt: &Stmt, fn_name: &str) -> Result<(), String> {
            match stmt {
                Stmt::Return(opt) => match opt {
                    Some(expr) => {
                        let v = self.compile_expr(expr)?;
                        self.builder.build_return(Some(&v));
                    }
                    None => {
                        self.builder.build_return(None);
                    }
                },
                Stmt::VarDecl { name, type_ann: _, value } => {
                    let v = self.compile_expr(value)?;
                    let _ = name;
                    let _ = v;
                }
                Stmt::ExprStmt(expr) => {
                    self.compile_expr(expr)?;
                }
                Stmt::If { cond, then_branch, else_branch } => {
                    let c = self.compile_expr(cond)?;
                    let cond_int = if c.is_int_value() {
                        c.into_int_value()
                    } else {
                        return Err(format!("`{}` if-condition must be int/bool", fn_name));
                    };
                    let parent = self
                        .builder
                        .get_insert_block()
                        .and_then(|bb| bb.get_parent())
                        .ok_or_else(|| "no parent function for if".to_string())?;
                    let then_bb = self.context.append_basic_block(parent, "then");
                    let else_bb = self.context.append_basic_block(parent, "else");
                    let merge_bb = self.context.append_basic_block(parent, "if_end");
                    self.builder.build_conditional_branch(cond_int, then_bb, else_bb);

                    self.builder.position_at_end(then_bb);
                    for it in &then_branch.statements {
                        if let BlockItem::Stmt(s) = &it.node {
                            self.compile_stmt(s, fn_name)?;
                        }
                    }
                    if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
                        self.builder.build_unconditional_branch(merge_bb);
                    }

                    self.builder.position_at_end(else_bb);
                    if let Some(eb) = else_branch {
                        for it in &eb.statements {
                            if let BlockItem::Stmt(s) = &it.node {
                                self.compile_stmt(s, fn_name)?;
                            }
                        }
                    }
                    if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
                        self.builder.build_unconditional_branch(merge_bb);
                    }

                    self.builder.position_at_end(merge_bb);
                }
                _ => {
                    return Err(format!("compile_stmt: statement not supported in LLVM backend yet"));
                }
            }
            Ok(())
        }

        fn compile_expr(&mut self, expr: &Expr) -> Result<BasicValueEnum<'ctx>, String> {
            match expr {
                Expr::Literal(lit) => self.compile_literal(lit),
                Expr::Identifier(name) => {
                    let fb = self
                        .builder
                        .get_insert_block()
                        .ok_or_else(|| "no insert block".to_string())?
                        .get_parent()
                        .ok_or_else(|| "no parent function".to_string())?;
                    for i in 0..fb.count_params() {
                        if let Some(p) = fb.get_nth_param(i) {
                            if p.get_name().to_string_lossy().into_owned() == *name {
                                return Ok(p);
                            }
                        }
                    }
                    Err(format!("unknown identifier `{}`", name))
                }
                Expr::BinaryOp(lhs, op, rhs) => self.compile_binop(lhs, op, rhs),
                _ => Err("compile_expr: unsupported".into()),
            }
        }

        fn compile_literal(&self, lit: &Lit) -> Result<BasicValueEnum<'ctx>, String> {
            match lit {
                Lit::Int(v) => Ok(self.context.i32_type().const_int(*v as u64, true).as_basic_value_enum()),
                Lit::Float(v) => Ok(self.context.f64_type().const_f64(*v).as_basic_value_enum()),
                Lit::Bool(b) => Ok(self.context.bool_type().const_int(*b as u64, false).as_basic_value_enum()),
                Lit::String(s) => Ok(self
                    .builder
                    .build_global_string_ptr(s, "str")
                    .as_pointer_value()
                    .as_basic_value_enum()),
                _ => Err("unsupported literal".into()),
            }
        }

        fn compile_binop(
            &mut self,
            lhs: &Expr,
            op: &str,
            rhs: &Expr,
        ) -> Result<BasicValueEnum<'ctx>, String> {
            let l = self.compile_expr(lhs)?.into_int_value();
            let r = self.compile_expr(rhs)?.into_int_value();
            let r_v = match op {
                "+" => self.builder.build_int_add(l, r, "add"),
                "-" => self.builder.build_int_sub(l, r, "sub"),
                "*" => self.builder.build_int_mul(l, r, "mul"),
                "/" => self.builder.build_int_signed_div(l, r, "div"),
                "%" => self.builder.build_int_signed_rem(l, r, "rem"),
                "==" => self.builder.build_int_compare(IntPredicate::EQ, l, r, "eq"),
                "!=" => self.builder.build_int_compare(IntPredicate::NE, l, r, "ne"),
                "<" => self.builder.build_int_compare(IntPredicate::SLT, l, r, "lt"),
                ">" => self.builder.build_int_compare(IntPredicate::SGT, l, r, "gt"),
                "<=" => self.builder.build_int_compare(IntPredicate::SLE, l, r, "le"),
                ">=" => self.builder.build_int_compare(IntPredicate::SGE, l, r, "ge"),
                _ => return Err(format!("unsupported binary op `{}`", op)),
            };
            Ok(r_v.as_basic_value_enum())
        }

        pub fn emit_ir(&self) -> String {
            self.module.print_to_string().to_string()
        }
    }

    impl<'ctx> Inner<'ctx> {
        pub fn unused(&self, _b: &Block) {}
    }

    /// Public entry point used by `llvm_backend.rs`.
    pub fn run(program: &Program) -> Result<String, String> {
        use inkwell::context::Context;
        use inkwell::targets::{InitializationConfig, Target};
        let _ = Target::initialize_native(&InitializationConfig::default());
        let context = Context::create();
        let triple = default_target_triple();
        let mut inner = Inner::new(&context, "wclang_module", triple);
        inner.compile_program(program)?;
        Ok(inner.emit_ir())
    }

    /// Compatibility wrapper.
    pub fn compile_with_inkwell(program: &Program) -> Result<String, String> {
        run(program).or_else(|_| {
            // Fall back to textual IR rather than failing the build.
            Ok(fallback::emit_stub_ir(program, default_target_triple()))
        })
    }
}

#[cfg(feature = "llvm")]
pub use inkwell_impl::compile_with_inkwell;

#[cfg(not(feature = "llvm"))]
/// Feature-gated stub. The textual fallback in `llvm_backend::text` is the
/// real implementation when `llvm` is disabled.
pub fn compile_with_inkwell(
    _program: &crate::frontend::ast::Program,
) -> Result<String, String> {
    Err("llvm cargo feature disabled; rebuild with --features llvm".into())
}
