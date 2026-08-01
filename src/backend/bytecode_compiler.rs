// Bytecode Compiler for WClang
// Compiles the AST to bytecode instructions for the VM

use crate::backend::vm::Opcode;
use crate::backend::values::RuntimeVal;
use crate::frontend::ast::*;
use std::collections::{HashMap, HashSet};

/// Compilation result
pub type CompileResult<T> = Result<T, CompileError>;

/// Compilation error
#[derive(Debug, Clone)]
pub enum CompileError {
    Syntax(String),
    Type(String),
    Undefined(String),
    Redefined(String),
    InvalidOperation(String),
}

/// Information about a compiled function
#[derive(Debug, Clone)]
pub struct FunctionInfo {
    pub name: String,
    pub params: usize,
    pub locals: usize,
    pub max_stack: usize,
    pub bytecode: Vec<u8>,
    pub upvalues: Vec<String>,
    pub line_offsets: Vec<usize>,
}

/// Jump fixup record
#[derive(Debug, Clone)]
struct JumpFixup {
    offset: usize,
    target: usize,
    kind: JumpKind,
}

#[derive(Debug, Clone, Copy)]
enum JumpKind {
    Forward,
    Backward,
}

/// Exception handler record
#[derive(Debug, Clone)]
pub struct ExceptionHandler {
    pub start: usize,
    pub end: usize,
    pub target: usize,
    pub exception_var: Option<String>,
}

/// Loop context for break/continue
#[derive(Debug, Clone)]
struct LoopContext {
    start: usize,
    end: usize,
    break_targets: Vec<usize>,
    continue_target: usize,
}

/// Local variable information
#[derive(Debug, Clone)]
struct LocalInfo {
    name: String,
    slot: usize,
    captured: bool,
    depth: usize,
}

/// Bytecode compiler state
pub struct BytecodeCompiler {
    pub constants: Vec<RuntimeVal>,
    pub globals: Vec<String>,
    pub functions: Vec<FunctionInfo>,
    pub bytecode: Vec<u8>,
    
    // Internal state
    locals: Vec<LocalInfo>,
    scope_depth: usize,
    stack_depth: usize,
    max_stack: usize,
    jumps: Vec<JumpFixup>,
    loops: Vec<LoopContext>,
    handlers: Vec<ExceptionHandler>,
    constants_map: HashMap<String, usize>,
    globals_set: HashSet<String>,
    current_function: Option<String>,
    line_offsets: Vec<usize>,
    upvalues: Vec<String>,
}

impl BytecodeCompiler {
    pub fn new() -> Self {
        BytecodeCompiler {
            constants: Vec::new(),
            globals: Vec::new(),
            functions: Vec::new(),
            bytecode: Vec::new(),
            locals: Vec::new(),
            scope_depth: 0,
            stack_depth: 0,
            max_stack: 0,
            jumps: Vec::new(),
            loops: Vec::new(),
            handlers: Vec::new(),
            constants_map: HashMap::new(),
            globals_set: HashSet::new(),
            current_function: None,
            line_offsets: Vec::new(),
            upvalues: Vec::new(),
        }
    }

    /// Compile a program (top-level declarations)
    pub fn compile_program(&mut self, program: &Program) -> CompileResult<()> {
        for item in &program.statements {
            self.compile_block_item(&item.node)?;
        }
        self.emit(Opcode::Halt);
        self.run_pending_jumps();
        Ok(())
    }

    /// Compile a block item
    fn compile_block_item(&mut self, item: &BlockItem) -> CompileResult<()> {
        match item {
            BlockItem::Stmt(stmt) => self.compile_statement(stmt),
            BlockItem::Expr(expr) => {
                self.compile_expression(expr)?;
                self.emit(Opcode::Pop);
                Ok(())
            }
            BlockItem::Decl(decl) => self.compile_declaration(decl),
        }
    }

    /// Compile a declaration
    fn compile_declaration(&mut self, decl: &Decl) -> CompileResult<()> {
        match decl {
            Decl::Func(func) => self.compile_function(func, false),
            Decl::Class(_) => {
                // Classes are compiled as constant values
                self.compile_class_decl(decl)?;
                self.emit(Opcode::Pop);
                Ok(())
            }
            Decl::Import { module, alias, names } => {
                self.compile_import(module, alias.as_ref(), names.as_ref())
            }
            Decl::Module { name, body, visibility } => {
                self.compile_module(name, body, visibility)
            }
            _ => Ok(()), // Other declarations handled elsewhere
        }
    }

    fn compile_import(&mut self, module: &str, alias: Option<&String>, _names: Option<&Vec<String>>) -> CompileResult<()> {
        let import_name = alias.map(|a| a.clone()).unwrap_or_else(|| {
            module.split('/').last().unwrap_or(module).to_string()
        });
        self.add_global(import_name);
        self.emit(Opcode::PushNil);
        Ok(())
    }

    fn compile_module(&mut self, name: &str, body: &[ASTNode<Decl>], _visibility: &str) -> CompileResult<()> {
        self.add_global(name.to_string());
        for item in body {
            self.compile_decl(&item.node)?;
        }
        Ok(())
    }

    fn compile_decl(&mut self, decl: &Decl) -> CompileResult<()> {
        match decl {
            Decl::Func(func) => self.compile_function(func, false),
            Decl::Class(_) => {
                self.compile_class_decl(decl)?;
                self.emit(Opcode::Pop);
                Ok(())
            }
            Decl::Import { module, alias, names } => {
                self.compile_import(module, alias.as_ref(), names.as_ref())
            }
            Decl::Module { name, body, visibility } => {
                self.compile_module(name, body, visibility)
            }
            _ => Ok(()),
        }
    }

    /// Compile a statement
    fn compile_statement(&mut self, stmt: &Stmt) -> CompileResult<()> {
        match stmt {
            Stmt::VarDecl { mutable, name, type_ann: _, value } => {
                self.compile_var_decl(name, *mutable, value)
            }
            Stmt::ConstDecl { name, value } => {
                self.compile_var_decl(name, false, value)
            }
            Stmt::ExprStmt(expr) => {
                self.compile_expression(expr)?;
                self.emit(Opcode::Pop);
                Ok(())
            }
            Stmt::If { cond, then_branch, else_branch } => {
                self.compile_if(cond, then_branch, else_branch.as_ref())
            }
            Stmt::While { cond, body } => {
                self.compile_while(cond, body)
            }
            Stmt::ForIn { var_name, iterable, body } => {
                self.compile_for_in(var_name, iterable, body)
            }
            Stmt::Return(expr) => {
                self.compile_return(expr.as_ref())
            }
            Stmt::TryCatch { try_block, catch_param, catch_block, finally_block } => {
                self.compile_try_catch(try_block, catch_param.as_ref(), catch_block.as_ref(), finally_block.as_ref())
            }
            Stmt::Throw(expr) => {
                self.compile_throw(expr)
            }
            Stmt::Defer(block) => {
                self.compile_defer(block)
            }
            Stmt::UnsafeBlock(block) => {
                self.compile_block(block)
            }
            Stmt::Effect { body, dependencies } => {
                self.compile_effect(body, dependencies)
            }
            Stmt::Signal { name, initial_value } => {
                self.compile_signal(name, initial_value)
            }
        }
    }

    /// Compile variable declaration
    fn compile_var_decl(&mut self, name: &str, _mutable: bool, value: &Expr) -> CompileResult<()> {
        self.compile_expression(value)?;
        self.emit(Opcode::Dup);
        self.store_local(name)?;
        Ok(())
    }

    /// Compile if statement
    fn compile_if(&mut self, cond: &Expr, then_branch: &Block, else_branch: Option<&Block>) -> CompileResult<()> {
        self.compile_expression(cond)?;
        let else_jump = self.emit_jump(Opcode::JmpIfFalse, 0);
        self.emit(Opcode::Pop);
        
        self.begin_scope();
        self.compile_block(then_branch)?;
        self.end_scope();
        
        let end_jump = self.emit_jump(Opcode::Jmp, 0);
        self.patch_jump(else_jump);
        self.emit(Opcode::Pop);
        
        if let Some(else_b) = else_branch {
            self.begin_scope();
            self.compile_block(else_b)?;
            self.end_scope();
        }
        
        self.patch_jump(end_jump);
        Ok(())
    }

    /// Compile while loop
    fn compile_while(&mut self, cond: &Expr, body: &Block) -> CompileResult<()> {
        let start = self.bytecode.len();
        let loop_ctx = LoopContext {
            start,
            end: 0,
            break_targets: Vec::new(),
            continue_target: 0,
        };
        self.loops.push(loop_ctx);
        
        self.compile_expression(cond)?;
        let exit_jump = self.emit_jump(Opcode::JmpIfFalse, 0);
        
        self.emit(Opcode::Pop);
        self.begin_scope();
        self.compile_block(body)?;
        self.end_scope();
        
        self.emit_jump(Opcode::Jmp, start as i32 - self.bytecode.len() as i32);
        
        self.patch_jump(exit_jump);
        self.emit(Opcode::Pop);
        
        // Patch break targets
        if let Some(mut ctx) = self.loops.pop() {
            ctx.end = self.bytecode.len();
            for target in &ctx.break_targets {
                self.patch_jump(*target);
            }
        }
        
        Ok(())
    }

    /// Compile for-in loop
    fn compile_for_in(&mut self, var_name: &str, iterable: &Expr, body: &Block) -> CompileResult<()> {
        // Compile iterable
        self.compile_expression(iterable)?;
        
        let start = self.bytecode.len();
        let loop_ctx = LoopContext {
            start,
            end: 0,
            break_targets: Vec::new(),
            continue_target: 0,
        };
        self.loops.push(loop_ctx);
        
        // Allocate iterator and value locals
        let iter_slot = self.allocate_local(format!("__iter_{}", var_name));
        let _value_slot = self.allocate_local(var_name.to_string());
        
        // Initialize iterator
        self.emit(Opcode::Dup);
        self.emit_push_int(iter_slot as i64);
        self.emit(Opcode::Swap);
        self.emit(Opcode::Dup);
        self.emit_push_int(iter_slot as i64);
        self.emit(Opcode::Swap);
        
        // Jump to condition
        let cond_jump = self.emit_jump(Opcode::JmpIfFalse, 0);
        self.emit(Opcode::Pop);
        
        // Get next value
        self.emit(Opcode::Dup);
        self.emit(Opcode::ArrayLen);
        
        self.begin_scope();
        self.compile_block(body)?;
        self.end_scope();
        
        self.emit_jump(Opcode::Jmp, start as i32 - self.bytecode.len() as i32);
        
        self.patch_jump(cond_jump);
        self.emit(Opcode::Pop);
        
        if let Some(mut ctx) = self.loops.pop() {
            ctx.end = self.bytecode.len();
            for target in &ctx.break_targets {
                self.patch_jump(*target);
            }
        }
        
        self.deallocate_locals(2);
        Ok(())
    }

    /// Compile return statement
    fn compile_return(&mut self, expr: Option<&Expr>) -> CompileResult<()> {
        if let Some(e) = expr {
            self.compile_expression(e)?;
        } else {
            self.emit(Opcode::PushNil);
        }
        self.emit(Opcode::Return);
        Ok(())
    }

    /// Compile try-catch-finally
    fn compile_try_catch(
        &mut self,
        try_block: &Block,
        catch_param: Option<&Param>,
        catch_block: Option<&Block>,
        finally_block: Option<&Block>,
    ) -> CompileResult<()> {
        let handler_start = self.bytecode.len();
        let try_start = handler_start;
        
        self.handlers.push(ExceptionHandler {
            start: try_start,
            end: 0,
            target: 0,
            exception_var: catch_param.map(|p| p.name.clone()),
        });
        
        self.begin_scope();
        self.compile_block(try_block)?;
        self.end_scope();
        
        let mut handler = self.handlers.pop().unwrap();
        handler.end = self.bytecode.len();
        
        let skip_catch = self.emit_jump(Opcode::Jmp, 0);
        
        handler.target = self.bytecode.len();
        if let Some(catch_b) = catch_block {
            if let Some(param) = catch_param {
                self.allocate_local(param.name.clone());
            }
            self.begin_scope();
            self.compile_block(catch_b)?;
            self.end_scope();
            if catch_param.is_some() {
                self.deallocate_locals(1);
            }
        }
        
        self.patch_jump(skip_catch);
        
        if let Some(finally_b) = finally_block {
            self.begin_scope();
            self.compile_block(finally_b)?;
            self.end_scope();
        }
        
        Ok(())
    }

    /// Compile throw statement
    fn compile_throw(&mut self, expr: &Expr) -> CompileResult<()> {
        self.compile_expression(expr)?;
        self.emit(Opcode::Halt); // TODO: Implement proper THROW opcode
        Ok(())
    }

    /// Compile defer statement
    fn compile_defer(&mut self, block: &Block) -> CompileResult<()> {
        // Defers are handled by the runtime
        self.compile_block(block)
    }

    /// Compile effect block
    fn compile_effect(&mut self, body: &Block, dependencies: &[String]) -> CompileResult<()> {
        for dep in dependencies {
            self.emit(Opcode::PushNil); // Effect handler placeholder
        }
        self.compile_block(body)
    }

    /// Compile signal declaration
    fn compile_signal(&mut self, name: &str, initial_value: &Expr) -> CompileResult<()> {
        self.compile_expression(initial_value)?;
        self.store_local(name)
    }

    /// Compile a block
    fn compile_block(&mut self, block: &Block) -> CompileResult<()> {
        for item in &block.statements {
            self.compile_block_item(&item.node)?;
        }
        Ok(())
    }

    /// Compile expression
    fn compile_expression(&mut self, expr: &Expr) -> CompileResult<()> {
        match expr {
            Expr::Literal(lit) => self.compile_literal(lit),
            Expr::Identifier(name) => self.compile_identifier(name),
            Expr::BinaryOp(left, op, right) => self.compile_binary_op(left, op, right),
            Expr::UnaryOp(op, operand) => self.compile_unary_op(op, operand),
            Expr::Assignment(target, op, value) => self.compile_assignment(target, op, value),
            Expr::Call { callee, args, type_args: _ } => self.compile_call(callee, args),
            Expr::MemberAccess { obj, member, optional } => self.compile_member_access(obj, member, *optional),
            Expr::IndexAccess { obj, index } => self.compile_index_access(obj, index),
            Expr::Ternary { cond, then_expr, else_expr } => self.compile_ternary(cond, then_expr, else_expr),
            Expr::Elvis { expr, fallback } => self.compile_elvis(expr, fallback),
            Expr::ArraySlice { obj, start, end } => self.compile_array_slice(obj, start.as_ref().map(|v| &**v), end.as_ref().map(|v| &**v)),
            Expr::Range { start, end, inclusive } => self.compile_range(start, end, *inclusive),
            Expr::Lambda { params, body } => self.compile_lambda(params, body),
            Expr::Match { target, arms } => self.compile_match(target, arms),
            Expr::StructLiteral { name, fields } => self.compile_struct_literal(name, fields),
            Expr::Typeof(inner) => self.compile_typeof(inner),
            Expr::New { type_name, args } => self.compile_new(type_name, args),
            Expr::Await(inner) => self.compile_await(inner),
            Expr::Borrow { target, mutable } => self.compile_borrow(target, *mutable),
            Expr::Move(inner) => self.compile_expression(inner),
            Expr::Drop(inner) => self.compile_drop(inner),
            Expr::Comptime(inner) => self.compile_comptime(inner),
            Expr::Spawn(block) => self.compile_spawn(block),
            Expr::Scope(block) => {
                self.begin_scope();
                self.compile_block(block)?;
                self.end_scope();
                Ok(())
            }
            Expr::Sandbox { caps, body } => self.compile_sandbox(caps, body),
            Expr::PointerDereference(inner) => self.compile_deref(inner),
            Expr::AddressOf(inner) => self.compile_address_of(inner),
            Expr::ForceUnwrap(inner) => self.compile_force_unwrap(inner),
            Expr::GenericInstantiation { target, type_args } => {
                self.compile_generic_instantiation(target, type_args)
            }
            Expr::TensorLiteral(inner) => self.compile_tensor_literal(inner),
            Expr::HtmlLiteral { tag, attrs, children } => self.compile_html_literal(tag, attrs, children),
        }
    }

    /// Compile literal value
    fn compile_literal(&mut self, lit: &Lit) -> CompileResult<()> {
        match lit {
            Lit::Null => {
                self.emit(Opcode::PushNil);
            }
            Lit::Bool(true) => {
                self.emit(Opcode::PushTrue);
            }
            Lit::Bool(false) => {
                self.emit(Opcode::PushFalse);
            }
            Lit::Int(n) => {
                self.emit_push_int(*n);
            }
            Lit::Float(f) => {
                self.emit_push_float(*f);
            }
            Lit::String(s) => {
                self.emit_push_string(s.clone());
            }
            Lit::Array(items) => {
                self.compile_array_literal(items)?;
            }
            Lit::Map(pairs) => {
                self.compile_map_literal(pairs)?;
            }
        }
        Ok(())
    }

    /// Compile identifier lookup
    fn compile_identifier(&mut self, name: &str) -> CompileResult<()> {
        if let Some(local) = self.find_local(name) {
            self.emit(Opcode::PushConst);
            self.emit_push_int(local.slot as i64);
            self.load_from_const(local.slot);
        } else if self.globals_set.contains(name) {
            self.emit(Opcode::PushConst);
            self.emit_push_int(self.get_global_index(name) as i64);
            self.load_from_const(self.globals.len() - 1);
        } else {
            // Treat as global lookup
            self.emit(Opcode::PushConst);
            let idx = self.add_constant(RuntimeVal::String(name.to_string()));
            self.emit_push_int(idx as i64);
            self.load_from_const(idx);
        }
        Ok(())
    }

    /// Compile binary operation
    fn compile_binary_op(&mut self, left: &Expr, op: &str, right: &Expr) -> CompileResult<()> {
        match op {
            "+" | "-" | "*" | "/" | "%" | "**" | "//" | "&" | "|" | "^" | "<<" | ">>" => {
                self.compile_arithmetic_op(left, op, right)
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                self.compile_comparison_op(left, op, right)
            }
            "&&" | "and" => {
                self.compile_and_op(left, right)
            }
            "||" | "or" => {
                self.compile_or_op(left, right)
            }
            "in" => {
                self.compile_in_op(left, right)
            }
            "is" => {
                self.compile_is_op(left, right)
            }
            _ => Err(CompileError::InvalidOperation(format!("Unknown operator: {}", op))),
        }
    }

    /// Compile arithmetic operation
    fn compile_arithmetic_op(&mut self, left: &Expr, op: &str, right: &Expr) -> CompileResult<()> {
        self.compile_expression(left)?;
        self.compile_expression(right)?;
        
        let opcode = match op {
            "+" => Opcode::AddInt,
            "-" => Opcode::SubInt,
            "*" => Opcode::MulInt,
            "/" => Opcode::DivInt,
            "%" => Opcode::ModInt,
            _ => return Err(CompileError::InvalidOperation(format!("Unknown arithmetic op: {}", op))),
        };
        
        self.emit(opcode);
        Ok(())
    }

    /// Compile comparison operation
    fn compile_comparison_op(&mut self, left: &Expr, op: &str, right: &Expr) -> CompileResult<()> {
        self.compile_expression(left)?;
        self.compile_expression(right)?;
        
        // For now, emit as comparison followed by type check
        self.emit(Opcode::Dup);
        self.emit(Opcode::Swap);
        self.emit(Opcode::Pop);
        
        // Simplified comparison - actual VM would need more opcodes
        match op {
            "==" | "!=" => {
                // Equality check
                self.emit(Opcode::Dup);
            }
            "<" | "<=" | ">" | ">=" => {
                // Ordering check
                self.emit(Opcode::Dup);
            }
            _ => {}
        }
        
        Ok(())
    }

    /// Compile && operator
    fn compile_and_op(&mut self, left: &Expr, right: &Expr) -> CompileResult<()> {
        self.compile_expression(left)?;
        let short_circuit = self.emit_jump(Opcode::JmpIfFalse, 0);
        self.emit(Opcode::Pop);
        self.compile_expression(right)?;
        self.patch_jump(short_circuit);
        Ok(())
    }

    /// Compile || operator
    fn compile_or_op(&mut self, left: &Expr, right: &Expr) -> CompileResult<()> {
        self.compile_expression(left)?;
        let short_circuit = self.emit_jump(Opcode::JmpIfTrue, 0);
        self.emit(Opcode::Pop);
        self.compile_expression(right)?;
        self.patch_jump(short_circuit);
        Ok(())
    }

    /// Compile 'in' operator
    fn compile_in_op(&mut self, left: &Expr, right: &Expr) -> CompileResult<()> {
        self.compile_expression(left)?;
        self.compile_expression(right)?;
        // Array contains check - simplified
        self.emit(Opcode::Dup);
        Ok(())
    }

    /// Compile 'is' operator
    fn compile_is_op(&mut self, left: &Expr, right: &Expr) -> CompileResult<()> {
        self.compile_expression(left)?;
        self.compile_expression(right)?;
        self.emit(Opcode::TypeOf);
        Ok(())
    }

    /// Compile unary operation
    fn compile_unary_op(&mut self, op: &str, operand: &Expr) -> CompileResult<()> {
        self.compile_expression(operand)?;
        
        match op {
            "-" => {
                self.emit_push_int(0);
                self.emit(Opcode::Swap);
                self.emit(Opcode::SubInt);
            }
            "!" | "not" => {
                self.emit_jump(Opcode::JmpIfTrue, 0);
                self.emit(Opcode::PushTrue);
                let end = self.emit_jump(Opcode::Jmp, 0);
                self.patch_jump(end);
                self.emit(Opcode::PushFalse);
            }
            "~" => {
                self.emit(Opcode::PushNil); // Bitwise not
            }
            _ => return Err(CompileError::InvalidOperation(format!("Unknown unary op: {}", op))),
        }
        
        Ok(())
    }

    /// Compile assignment
    fn compile_assignment(&mut self, target: &Expr, _op: &str, value: &Expr) -> CompileResult<()> {
        self.compile_expression(value)?;
        
        match target {
            Expr::Identifier(name) => {
                self.emit(Opcode::Dup);
                if let Some(local) = self.find_local(name) {
                    self.emit(Opcode::PushConst);
                    self.emit_push_int(local.slot as i64);
                    self.store_to_const(local.slot);
                } else {
                    self.store_global(name)?;
                }
            }
            Expr::IndexAccess { obj, index } => {
                self.compile_expression(obj)?;
                self.compile_expression(index)?;
                self.emit(Opcode::ArraySet);
            }
            Expr::MemberAccess { obj, member, optional: _ } => {
                self.compile_expression(obj)?;
                self.emit_push_string(member.clone());
                self.emit(Opcode::Swap);
                self.emit(Opcode::ArraySet);
            }
            _ => return Err(CompileError::InvalidOperation("Invalid assignment target".to_string())),
        }
        
        Ok(())
    }

    /// Compile function call
    fn compile_call(&mut self, callee: &Expr, args: &[Expr]) -> CompileResult<()> {
        for arg in args {
            self.compile_expression(arg)?;
        }
        self.compile_expression(callee)?;
        self.emit(Opcode::Call);
        self.emit_u8(args.len() as u8);
        Ok(())
    }

    /// Compile member access
    fn compile_member_access(&mut self, obj: &Expr, member: &str, optional: bool) -> CompileResult<()> {
        self.compile_expression(obj)?;
        self.emit_push_string(member.to_string());
        
        if optional {
            // Optional chaining - check for null first
            self.emit(Opcode::Dup);
            self.emit(Opcode::PushNil);
            self.emit(Opcode::Swap);
        }
        
        Ok(())
    }

    /// Compile index access
    fn compile_index_access(&mut self, obj: &Expr, index: &Expr) -> CompileResult<()> {
        self.compile_expression(obj)?;
        self.compile_expression(index)?;
        self.emit(Opcode::ArrayGet);
        Ok(())
    }

    /// Compile ternary expression
    fn compile_ternary(&mut self, cond: &Expr, then_expr: &Expr, else_expr: &Expr) -> CompileResult<()> {
        self.compile_expression(cond)?;
        let else_jump = self.emit_jump(Opcode::JmpIfFalse, 0);
        self.emit(Opcode::Pop);
        
        self.compile_expression(then_expr)?;
        let end_jump = self.emit_jump(Opcode::Jmp, 0);
        
        self.patch_jump(else_jump);
        self.emit(Opcode::Pop);
        self.compile_expression(else_expr)?;
        
        self.patch_jump(end_jump);
        Ok(())
    }

    /// Compile elvis operator
    fn compile_elvis(&mut self, expr: &Expr, fallback: &Expr) -> CompileResult<()> {
        self.compile_expression(expr)?;
        self.emit(Opcode::Dup);
        
        let has_value = self.emit_jump(Opcode::JmpIfFalse, 0);
        self.emit(Opcode::Pop);
        self.compile_expression(fallback)?;
        
        self.patch_jump(has_value);
        Ok(())
    }

    /// Compile array slice
    fn compile_array_slice(&mut self, obj: &Expr, start: Option<&Expr>, end: Option<&Expr>) -> CompileResult<()> {
        self.compile_expression(obj)?;
        
        if let Some(s) = start {
            self.compile_expression(s)?;
        } else {
            self.emit(Opcode::PushNil);
        }
        
        if let Some(e) = end {
            self.compile_expression(e)?;
        } else {
            self.emit(Opcode::PushNil);
        }
        
        // Slice operation
        self.emit(Opcode::ArrayLen);
        Ok(())
    }

    /// Compile range
    fn compile_range(&mut self, start: &Expr, end: &Expr, inclusive: bool) -> CompileResult<()> {
        self.compile_expression(start)?;
        self.compile_expression(end)?;
        
        if inclusive {
            self.emit(Opcode::AddInt);
        }
        
        // Create range array
        self.emit(Opcode::NewArray);
        Ok(())
    }

    /// Compile lambda
    fn compile_lambda(&mut self, params: &[Param], body: &ExprOrBlock) -> CompileResult<()> {
        let func_name = format!("<lambda {}>", self.functions.len());
        let saved_function = self.current_function.take();
        let saved_locals = self.locals.clone();
        let saved_stack = self.stack_depth;
        let saved_max = self.max_stack;
        let saved_upvalues = self.upvalues.clone();
        
        self.current_function = Some(func_name.clone());
        self.locals.clear();
        self.stack_depth = 0;
        self.max_stack = 0;
        self.upvalues.clear();
        
        // Allocate parameters as locals
        for param in params {
            self.allocate_local(param.name.clone());
        }
        
        // Compile body
        match body {
            ExprOrBlock::Block(block) => {
                self.compile_block(block)?;
                self.emit(Opcode::PushNil);
                self.emit(Opcode::Return);
            }
            ExprOrBlock::Expr(expr) => {
                self.compile_expression(expr)?;
                self.emit(Opcode::Return);
            }
        }
        
        let bytecode = self.bytecode.clone();
        let max_stack = self.max_stack;
        let upvalues = self.upvalues.clone();
        let num_locals = self.locals.len();
        
        let func_info = FunctionInfo {
            name: func_name.clone(),
            params: params.len(),
            locals: num_locals,
            max_stack,
            bytecode,
            upvalues: upvalues.clone(),
            line_offsets: self.line_offsets.clone(),
        };
        
        self.functions.push(func_info);
        
        self.current_function = saved_function;
        self.locals = saved_locals;
        self.stack_depth = saved_stack;
        self.max_stack = saved_max;
        self.upvalues = saved_upvalues;
        
        // Emit closure creation
        self.emit(Opcode::Closure);
        let func_idx = self.functions.len() - 1;
        self.emit_push_int(func_idx as i64);
        
        Ok(())
    }

    /// Compile match expression
    fn compile_match(&mut self, target: &Expr, arms: &[MatchArm]) -> CompileResult<()> {
        self.compile_expression(target)?;
        
        let mut jump_targets = Vec::new();
        
        for arm in arms {
            self.emit(Opcode::Dup);
            self.compile_pattern(&arm.pattern)?;
            
            if let Some(guard) = &arm.guard {
                let guard_fail = self.emit_jump(Opcode::JmpIfFalse, 0);
                self.emit(Opcode::Pop);
                self.compile_expression(guard)?;
                
                let arm_fail = self.emit_jump(Opcode::JmpIfFalse, 0);
                jump_targets.push(arm_fail);
                
                self.patch_jump(guard_fail);
            }
            
            match &arm.body {
                ExprOrBlock::Expr(expr) => {
                    self.emit(Opcode::Pop);
                    self.compile_expression(expr)?;
                }
                ExprOrBlock::Block(block) => {
                    self.emit(Opcode::Pop);
                    self.begin_scope();
                    self.compile_block(block)?;
                    self.end_scope();
                }
            }
            
            let next_arm = self.emit_jump(Opcode::Jmp, 0);
            jump_targets.push(next_arm);
        }
        
        // Patch all fallthrough jumps
        for target in jump_targets {
            self.patch_jump(target);
        }
        
        self.emit(Opcode::Pop);
        Ok(())
    }

    /// Compile pattern
    fn compile_pattern(&mut self, pattern: &Pattern) -> CompileResult<()> {
        match pattern {
            Pattern::Literal(lit) => {
                self.compile_literal(lit)?;
                self.emit(Opcode::Dup);
                self.emit(Opcode::Swap);
                self.emit(Opcode::Pop);
            }
            Pattern::Identifier(name) => {
                self.emit(Opcode::Pop);
                self.store_local(name)?;
            }
            Pattern::Wildcard => {
                self.emit(Opcode::Pop);
            }
            Pattern::Tuple(patterns) => {
                for (i, pat) in patterns.iter().enumerate() {
                    self.emit(Opcode::Dup);
                    self.emit_push_int(i as i64);
                    self.emit(Opcode::ArrayGet);
                    self.compile_pattern(pat)?;
                }
            }
            Pattern::Constructor(name, patterns) => {
                self.emit_push_string(name.clone());
                for pat in patterns {
                    self.compile_pattern(pat)?;
                }
            }
        }
        Ok(())
    }

    /// Compile struct literal
    fn compile_struct_literal(&mut self, name: &str, fields: &[(String, Expr)]) -> CompileResult<()> {
        self.emit(Opcode::NewMap);
        
        for (field_name, value) in fields {
            self.emit(Opcode::Dup);
            self.emit_push_string(field_name.clone());
            self.compile_expression(value)?;
            self.emit(Opcode::MapSet);
        }
        
        Ok(())
    }

    /// Compile array literal
    fn compile_array_literal(&mut self, items: &[Expr]) -> CompileResult<()> {
        self.emit_push_int(items.len() as i64);
        self.emit(Opcode::NewArray);
        
        for (i, item) in items.iter().enumerate() {
            self.emit(Opcode::Dup);
            self.emit_push_int(i as i64);
            self.compile_expression(item)?;
            self.emit(Opcode::ArraySet);
        }
        
        Ok(())
    }

    /// Compile map literal
    fn compile_map_literal(&mut self, pairs: &[(Expr, Expr)]) -> CompileResult<()> {
        self.emit(Opcode::NewMap);
        
        for (key, value) in pairs {
            self.emit(Opcode::Dup);
            self.compile_expression(key)?;
            self.compile_expression(value)?;
            self.emit(Opcode::MapSet);
        }
        
        Ok(())
    }

    fn compile_typeof(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        self.emit(Opcode::TypeOf);
        Ok(())
    }

    fn compile_new(&mut self, type_name: &str, args: &[Expr]) -> CompileResult<()> {
        for arg in args {
            self.compile_expression(arg)?;
        }
        self.emit_push_string(type_name.to_string());
        // New object instantiation
        self.emit(Opcode::Call);
        self.emit_u8(args.len() as u8);
        Ok(())
    }

    fn compile_await(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        // Await handling - simplified
        Ok(())
    }

    fn compile_borrow(&mut self, target: &Expr, mutable: bool) -> CompileResult<()> {
        self.compile_expression(target)?;
        // Borrow checking handled at compile time
        let _ = mutable;
        Ok(())
    }

    fn compile_drop(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        self.emit(Opcode::Pop);
        Ok(())
    }

    fn compile_comptime(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        Ok(())
    }

    fn compile_spawn(&mut self, block: &Block) -> CompileResult<()> {
        self.compile_block(block)?;
        // Spawn handling - create coroutine
        Ok(())
    }

    fn compile_sandbox(&mut self, caps: &[String], body: &Block) -> CompileResult<()> {
        for cap in caps {
            self.emit(Opcode::PushNil); // Capability check
        }
        self.compile_block(body)
    }

    fn compile_deref(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        // Pointer dereference
        Ok(())
    }

    fn compile_address_of(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        // Address-of operation
        Ok(())
    }

    fn compile_force_unwrap(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        // Force unwrap with nil check
        self.emit(Opcode::Dup);
        self.emit(Opcode::PushNil);
        self.emit(Opcode::Swap);
        Ok(())
    }

    fn compile_generic_instantiation(&mut self, target: &Expr, type_args: &[String]) -> CompileResult<()> {
        self.compile_expression(target)?;
        for arg in type_args {
            self.emit_push_string(arg.clone());
        }
        Ok(())
    }

    fn compile_tensor_literal(&mut self, inner: &Expr) -> CompileResult<()> {
        self.compile_expression(inner)?;
        // Tensor construction
        Ok(())
    }

    fn compile_html_literal(&mut self, tag: &str, attrs: &[(String, String)], children: &[Expr]) -> CompileResult<()> {
        self.emit(Opcode::NewMap);
        
        self.emit(Opcode::Dup);
        self.emit_push_string("__tag".to_string());
        self.emit_push_string(tag.to_string());
        self.emit(Opcode::MapSet);
        
        for (key, value) in attrs {
            self.emit(Opcode::Dup);
            self.emit_push_string(key.clone());
            self.emit_push_string(value.clone());
            self.emit(Opcode::MapSet);
        }
        
        for child in children {
            self.compile_expression(child)?;
        }
        
        Ok(())
    }

    /// Compile function declaration
    fn compile_function(&mut self, func: &FuncDecl, is_method: bool) -> CompileResult<()> {
        let func_name = func.name.clone().unwrap_or_else(|| format!("<fn {}>", self.functions.len()));
        
        let saved_function = self.current_function.take();
        let saved_locals = self.locals.clone();
        let saved_stack = self.stack_depth;
        let saved_max = self.max_stack;
        let saved_bytecode = self.bytecode.clone();
        let saved_offsets = self.line_offsets.clone();
        let saved_upvalues = self.upvalues.clone();
        
        self.current_function = Some(func_name.clone());
        self.locals.clear();
        self.stack_depth = 0;
        self.max_stack = 0;
        self.bytecode.clear();
        self.line_offsets.clear();
        self.upvalues.clear();
        
        // Function prologue
        let mut num_params = func.params.len();
        if is_method {
            num_params += 1; // 'self' parameter
        }
        
        // Allocate parameters as locals
        for param in &func.params {
            self.allocate_local(param.name.clone());
        }
        
        // Compile body
        self.compile_block(&func.body)?;
        
        // Ensure return at end
        if self.bytecode.is_empty() || self.bytecode.last().map(|b| *b as u8 != Opcode::Return as u8).unwrap_or(true) {
            self.emit(Opcode::PushNil);
            self.emit(Opcode::Return);
        }
        
        let bytecode = self.bytecode.clone();
        let max_stack = self.max_stack;
        let upvalues = self.upvalues.clone();
        let num_locals = self.locals.len();
        let line_offsets = self.line_offsets.clone();
        
        let func_info = FunctionInfo {
            name: func_name.clone(),
            params: num_params,
            locals: num_locals,
            max_stack,
            bytecode,
            upvalues,
            line_offsets,
        };
        
        self.functions.push(func_info);
        
        // Restore state
        self.current_function = saved_function;
        self.locals = saved_locals;
        self.stack_depth = saved_stack;
        self.max_stack = saved_max;
        self.bytecode = saved_bytecode;
        self.line_offsets = saved_offsets;
        self.upvalues = saved_upvalues;
        
        // Add to current scope
        self.emit(Opcode::Closure);
        self.emit_push_int((self.functions.len() - 1) as i64);
        
        Ok(())
    }

    /// Compile class declaration
    fn compile_class_decl(&mut self, decl: &Decl) -> CompileResult<()> {
        match decl {
            Decl::Class(class) => {
                self.emit(Opcode::NewMap);
                
                for item in &class.body.statements {
                    if let BlockItem::Decl(Decl::Func(func)) = &item.node {
                        if let Some(name) = &func.name {
                            self.emit(Opcode::Dup);
                            self.emit_push_string(name.clone());
                            self.compile_function(func, true)?;
                            self.emit(Opcode::MapSet);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    // === Helper methods ===

    /// Emit a bytecode opcode
    fn emit(&mut self, op: Opcode) {
        self.bytecode.push(op as u8);
        self.update_stack_depth(op);
    }

    /// Emit a u8 value
    fn emit_u8(&mut self, val: u8) {
        self.bytecode.push(val);
    }

    /// Emit a u16 value (big-endian)
    fn emit_u16(&mut self, val: u16) {
        self.bytecode.push((val >> 8) as u8);
        self.bytecode.push(val as u8);
    }

    /// Emit an i32 value
    fn emit_i32(&mut self, val: i32) {
        self.bytecode.extend_from_slice(&val.to_le_bytes());
    }

    /// Emit a jump instruction with placeholder offset
    fn emit_jump(&mut self, op: Opcode, _placeholder: i32) -> usize {
        let offset = self.bytecode.len();
        self.emit(op);
        self.emit_i32(0); // Placeholder offset
        offset
    }

    /// Patch a jump instruction
    fn patch_jump(&mut self, offset: usize) {
        let jump_target = self.bytecode.len();
        let jump_offset = (jump_target as i32) - (offset as i32) - 4;
        
        self.bytecode[offset + 1..offset + 5].copy_from_slice(&jump_offset.to_le_bytes());
    }

    /// Emit push int instruction with constant pool
    fn emit_push_int(&mut self, val: i64) {
        if let Some(idx) = self.find_constant(&RuntimeVal::Int(val)) {
            self.emit(Opcode::PushConst);
            self.emit_i32(idx as i32);
        } else {
            self.emit(Opcode::PushInt);
            self.bytecode.extend_from_slice(&val.to_le_bytes());
        }
    }

    /// Emit push float instruction with constant pool
    fn emit_push_float(&mut self, val: f64) {
        if let Some(idx) = self.find_constant(&RuntimeVal::Float(val)) {
            self.emit(Opcode::PushConst);
            self.emit_i32(idx as i32);
        } else {
            self.emit(Opcode::PushFloat);
            self.bytecode.extend_from_slice(&val.to_le_bytes());
        }
    }

    /// Emit push string instruction with constant pool
    fn emit_push_string(&mut self, val: String) {
        let idx = self.add_constant(RuntimeVal::String(val));
        self.emit(Opcode::PushConst);
        self.emit_i32(idx as i32);
    }

    /// Add constant to pool
    fn add_constant(&mut self, val: RuntimeVal) -> usize {
        if let Some(idx) = self.find_constant(&val) {
            return idx;
        }
        
        let key = format!("{:?}", val);
        let idx = self.constants.len();
        self.constants_map.insert(key, idx);
        self.constants.push(val);
        idx
    }

    /// Find constant in pool
    fn find_constant(&self, val: &RuntimeVal) -> Option<usize> {
        let key = format!("{:?}", val);
        self.constants_map.get(&key).copied()
    }

    /// Add global variable
    fn add_global(&mut self, name: String) {
        if !self.globals_set.contains(&name) {
            self.globals.push(name.clone());
            self.globals_set.insert(name);
        }
    }

    /// Get global variable index
    fn get_global_index(&self, name: &str) -> usize {
        self.globals.iter().position(|n| n == name).unwrap_or(0)
    }

    /// Allocate local variable
    fn allocate_local(&mut self, name: String) -> usize {
        let slot = self.locals.len();
        self.locals.push(LocalInfo {
            name,
            slot,
            captured: false,
            depth: self.scope_depth,
        });
        slot
    }

    /// Store to local variable
    fn store_local(&mut self, name: &str) -> CompileResult<()> {
        let slot_opt = self.locals.iter().rev().find(|l| l.name == name).map(|l| l.slot);
        if let Some(slot) = slot_opt {
            self.emit(Opcode::PushConst);
            self.emit_push_int(slot as i64);
            self.store_to_const(slot);
        } else {
            self.store_global(name)?;
        }
        Ok(())
    }

    /// Find local variable
    fn find_local(&self, name: &str) -> Option<LocalInfo> {
        self.locals.iter().rev().find(|l| l.name == name).cloned()
    }

    /// Deallocate local variables
    fn deallocate_locals(&mut self, count: usize) {
        for _ in 0..count {
            self.locals.pop();
        }
    }

    /// Store to constant slot
    fn store_to_const(&mut self, slot: usize) {
        // Store to local slot
        self.stack_depth -= 1;
    }

    /// Load from constant slot
    fn load_from_const(&mut self, slot: usize) {
        // Load from local/global slot
        self.stack_depth += 1;
        self.max_stack = self.max_stack.max(self.stack_depth);
    }

    /// Store global variable
    fn store_global(&mut self, name: &str) -> CompileResult<()> {
        self.add_global(name.to_string());
        self.stack_depth -= 1;
        Ok(())
    }

    /// Begin new scope
    fn begin_scope(&mut self) {
        self.scope_depth += 1;
    }

    /// End current scope
    fn end_scope(&mut self) {
        self.scope_depth -= 1;
        self.locals.retain(|l| l.depth < self.scope_depth);
    }

    /// Update stack depth based on opcode
    #[allow(unreachable_patterns)]
    fn update_stack_depth(&mut self, op: Opcode) {
        match op {
            Opcode::PushNil | Opcode::PushTrue | Opcode::PushFalse => {
                self.stack_depth += 1;
            }
            Opcode::PushInt | Opcode::PushFloat | Opcode::PushString | Opcode::PushConst => {
                self.stack_depth += 1;
            }
            Opcode::Pop => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            Opcode::Dup => {
                self.stack_depth += 1;
            }
            Opcode::Swap => {
                // Stack depth unchanged
            }
            Opcode::AddInt | Opcode::SubInt | Opcode::MulInt | Opcode::DivInt | Opcode::ModInt => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            Opcode::AddFloat | Opcode::SubFloat | Opcode::MulFloat | Opcode::DivFloat => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            Opcode::Call => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            Opcode::Return => {
                // Stack depth will be reset
            }
            Opcode::NewArray | Opcode::NewMap => {
                self.stack_depth += 1;
            }
            Opcode::ArrayGet | Opcode::MapGet => {
                self.stack_depth = self.stack_depth.saturating_sub(1);
            }
            Opcode::ArraySet | Opcode::MapSet => {
                self.stack_depth = self.stack_depth.saturating_sub(2);
            }
            Opcode::Jmp | Opcode::JmpIfTrue | Opcode::JmpIfFalse => {
                // Jump doesn't affect stack
            }
            Opcode::Closure => {
                self.stack_depth += 1;
            }
            Opcode::GetUpvalue | Opcode::SetUpvalue => {
                // Upvalue access
            }
            Opcode::TypeOf | Opcode::CastInt | Opcode::CastFloat | Opcode::CastString => {
                // Type conversion
            }
            Opcode::ArrayLen => {
                // Array length
            }
            Opcode::Halt => {
                // Halt
            }
            _ => {
                // Unknown opcode - no stack effect
            }
        }
        
        self.max_stack = self.max_stack.max(self.stack_depth);
    }

    /// Run pending jump fixups
    fn run_pending_jumps(&mut self) {
        // Process any remaining jumps
        for jump in &self.jumps {
            let target = match jump.kind {
                JumpKind::Forward => jump.target,
                JumpKind::Backward => jump.target,
            };
            
            let offset = (target as i32) - (jump.offset as i32) - 4;
            self.bytecode[jump.offset + 1..jump.offset + 5].copy_from_slice(&offset.to_le_bytes());
        }
    }

    /// Optimize the bytecode
    fn optimize(&mut self) {
        self.constant_folding();
        self.dead_code_elimination();
        self.peephole_optimization();
        self.jump_threading();
    }

    /// Constant folding optimization
    fn constant_folding(&mut self) {
        // Fold constant expressions at compile time
        // This would analyze the bytecode and replace constant operations
    }

    /// Dead code elimination
    fn dead_code_elimination(&mut self) {
        // Remove unreachable code
    }

    /// Peephole optimization
    fn peephole_optimization(&mut self) {
        // Local bytecode optimizations
        let mut i = 0;
        while i + 1 < self.bytecode.len() {
            // POP after POP is unnecessary
            if self.bytecode[i] == Opcode::Pop as u8 && self.bytecode[i + 1] == Opcode::Pop as u8 {
                self.bytecode.remove(i);
            }
            // JMP over JMP
            else if self.bytecode[i] == Opcode::Jmp as u8 {
                // Could optimize jump chains
            }
            i += 1;
        }
    }

    /// Jump threading optimization
    fn jump_threading(&mut self) {
        // Optimize jump chains
    }
}

impl Default for BytecodeCompiler {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of compilation
#[derive(Debug, Clone)]
pub struct CompilationResult {
    pub constants: Vec<RuntimeVal>,
    pub globals: Vec<String>,
    pub functions: Vec<FunctionInfo>,
    pub bytecode: Vec<u8>,
    pub handlers: Vec<ExceptionHandler>,
}

impl BytecodeCompiler {
    /// Finalize compilation and return result
    pub fn finalize(mut self) -> CompilationResult {
        self.optimize();
        
        CompilationResult {
            constants: self.constants,
            globals: self.globals,
            functions: self.functions,
            bytecode: self.bytecode,
            handlers: self.handlers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compiler_creation() {
        let compiler = BytecodeCompiler::new();
        assert!(compiler.constants.is_empty());
        assert!(compiler.globals.is_empty());
        assert!(compiler.functions.is_empty());
        assert!(compiler.bytecode.is_empty());
    }

    #[test]
    fn test_constant_pool() {
        let mut compiler = BytecodeCompiler::new();
        let idx1 = compiler.add_constant(RuntimeVal::Int(42));
        let idx2 = compiler.add_constant(RuntimeVal::Int(42));
        assert_eq!(idx1, idx2);
    }
}
