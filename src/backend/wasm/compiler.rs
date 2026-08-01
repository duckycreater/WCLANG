// src/backend/wasm/compiler.rs
//! WClang AST to WASM compilation.
//!
//! Converts WClang AST nodes to WebAssembly binary format.

use super::encoder::WasmModule;
use super::instructions::{WasmInstruction, BlockType, MemArg, InstructionEncoder};
use super::sections::{
    ValType, FunctionType, Limits, GlobalType, ImportDesc, ExportDesc,
};

use crate::frontend::ast::{
    Program, Block, BlockItem, Stmt, Expr, Lit, Decl, FuncDecl, Param,
    ASTNode,
};

/// Error type for compilation failures.
#[derive(Debug)]
pub enum CompileError {
    UnsupportedFeature(String),
    TypeMismatch(String),
    InvalidOperation(String),
    TooManyLocals,
    InvalidFunction(String),
}

/// Result type for compilation.
pub type CompileResult<T> = Result<T, CompileError>;

/// WClang to WASM compiler.
#[derive(Debug)]
pub struct WasmCompiler {
    module: WasmModule,
    current_function: Option<u32>,
    local_types: Vec<ValType>,
    string_constants: Vec<String>,
}

impl WasmCompiler {
    /// Create a new compiler instance.
    pub fn new() -> Self {
        WasmCompiler {
            module: WasmModule::new(),
            current_function: None,
            local_types: Vec::new(),
            string_constants: Vec::new(),
        }
    }

    /// Compile a WClang program to WASM binary.
    pub fn compile_program(&mut self, program: &Program) -> CompileResult<Vec<u8>> {
        // Add WASI imports for standard library functions
        self.add_wasi_imports();
        
        // Add memory for the program
        self.module.add_memory(Limits::new(256)); // 256 pages = 16MB
        
        // Compile all declarations
        for item in &program.statements {
            match &item.node {
                BlockItem::Decl(Decl::Func(func)) => {
                    self.compile_function_decl(func)?;
                }
                BlockItem::Decl(_) => {}
                BlockItem::Stmt(stmt) => {
                    self.compile_statement(stmt)?;
                }
                BlockItem::Expr(_) => {}
            }
        }
        
        // Encode the module
        Ok(self.module.encode())
    }

    /// Add WASI imports for standard library functionality.
    fn add_wasi_imports(&mut self) {
        let fd_write_type = self.module.add_type(
            vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32],
            vec![ValType::I32],
        );
        let fd_read_type = self.module.add_type(
            vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32],
            vec![ValType::I32],
        );
        let fd_close_type = self.module.add_type(vec![ValType::I32], vec![ValType::I32]);
        let proc_exit_type = self.module.add_type(vec![ValType::I32], vec![]);
        
        self.module.add_import("wasi_snapshot_preview1", "fd_write", ImportDesc::Function(fd_write_type));
        self.module.add_import("wasi_snapshot_preview1", "fd_read", ImportDesc::Function(fd_read_type));
        self.module.add_import("wasi_snapshot_preview1", "fd_close", ImportDesc::Function(fd_close_type));
        self.module.add_import("wasi_snapshot_preview1", "proc_exit", ImportDesc::Function(proc_exit_type));
    }

    /// Compile a function declaration.
    fn compile_function_decl(&mut self, func: &FuncDecl) -> CompileResult<()> {
        let name = func.name.as_deref().unwrap_or("anonymous");
        
        let param_types: Vec<ValType> = func.params.iter()
            .map(|p| self.string_type_to_valtype(p.type_ann.as_deref().unwrap_or("i32")))
            .collect();
        
        let return_type = self.string_type_to_valtype(func.return_type.as_deref().unwrap_or("void"));
        let result_types = if return_type == ValType::Void {
            vec![]
        } else {
            vec![return_type]
        };
        
        let type_idx = self.module.add_type(param_types.clone(), result_types);
        let func_idx = self.module.add_function(type_idx);
        
        self.current_function = Some(func_idx);
        self.local_types = param_types;
        
        let body_code = self.compile_block(&func.body)?;
        
        let mut code = body_code;
        if code.last() != Some(&0x0B) {
            code.push(0x0B);
        }
        
        self.module.add_code(vec![], code);
        
        if func.exported {
            self.module.add_export(name, ExportDesc::Function(func_idx));
        }
        
        self.current_function = None;
        self.local_types.clear();
        
        Ok(())
    }

    /// Compile a block of statements.
    fn compile_block(&mut self, block: &Block) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        
        for item in &block.statements {
            match &item.node {
                BlockItem::Stmt(stmt) => {
                    code.extend_from_slice(&self.compile_statement(stmt)?);
                }
                BlockItem::Expr(expr) => {
                    code.extend_from_slice(&self.compile_expression(expr)?);
                    code.push(0x1A);
                }
                BlockItem::Decl(_) => {}
            }
        }
        
        Ok(code)
    }

    /// Compile a single statement.
    fn compile_statement(&mut self, stmt: &Stmt) -> CompileResult<Vec<u8>> {
        match stmt {
            Stmt::Return(expr) => self.compile_return(expr),
            Stmt::ExprStmt(expr) => {
                let mut code = self.compile_expression(expr)?;
                code.push(0x1A);
                Ok(code)
            }
            Stmt::VarDecl { name, type_ann, value, .. } => {
                self.compile_var_decl(name, type_ann.as_deref(), value)
            }
            Stmt::ConstDecl { value, .. } => {
                let code = self.compile_expression(value)?;
                Ok(code)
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
            Stmt::TryCatch { .. } => Err(CompileError::UnsupportedFeature("try-catch".to_string())),
            Stmt::UnsafeBlock(_) => Err(CompileError::UnsupportedFeature("unsafe blocks".to_string())),
            Stmt::Throw(_) => Err(CompileError::UnsupportedFeature("throw".to_string())),
            Stmt::Defer(_) => Err(CompileError::UnsupportedFeature("defer".to_string())),
            Stmt::Effect { .. } => Err(CompileError::UnsupportedFeature("effects".to_string())),
            Stmt::Signal { .. } => Err(CompileError::UnsupportedFeature("signals".to_string())),
        }
    }

    /// Compile a return statement.
    fn compile_return(&mut self, expr: &Option<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        if let Some(e) = expr {
            code.extend_from_slice(&self.compile_expression(e)?);
        }
        code.push(0x0F);
        Ok(code)
    }

    /// Compile a variable declaration.
    fn compile_var_decl(&mut self, name: &str, type_ann: Option<&str>, value: &Expr) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(value)?);
        let val_type = self.string_type_to_valtype(type_ann.unwrap_or("i32"));
        let local_idx = self.local_types.len() as u32;
        self.local_types.push(val_type);
        code.push(0x21);
        code.extend_from_slice(&encode_varuint32(local_idx));
        Ok(code)
    }

    /// Compile an if statement.
    fn compile_if(&mut self, cond: &Expr, then_branch: &Block, else_branch: Option<&Block>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(cond)?);
        code.push(0x04);
        code.push(0x40);
        code.extend_from_slice(&self.compile_block(then_branch)?);
        if let Some(else_b) = else_branch {
            code.push(0x05);
            code.extend_from_slice(&self.compile_block(else_b)?);
        }
        code.push(0x0B);
        Ok(code)
    }

    /// Compile a while loop.
    fn compile_while(&mut self, cond: &Expr, body: &Block) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.push(0x03);
        code.push(0x40);
        code.extend_from_slice(&self.compile_expression(cond)?);
        code.push(0x04);
        code.push(0x40);
        code.push(0x0C);
        code.push(0x01);
        code.push(0x0B);
        code.push(0x0B);
        code.extend_from_slice(&self.compile_block(body)?);
        code.push(0x0C);
        code.push(0x00);
        code.push(0x0B);
        Ok(code)
    }

    /// Compile a for-in loop.
    fn compile_for_in(&mut self, var_name: &str, iterable: &Expr, body: &Block) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(iterable)?);
        let iter_idx = self.local_types.len() as u32;
        self.local_types.push(ValType::I32);
        code.push(0x21);
        code.extend_from_slice(&encode_varuint32(iter_idx));
        code.extend_from_slice(&self.compile_block(body)?);
        Ok(code)
    }

    /// Compile an expression.
    fn compile_expression(&mut self, expr: &Expr) -> CompileResult<Vec<u8>> {
        match expr {
            Expr::Literal(lit) => self.compile_literal(lit),
            Expr::Identifier(id) => self.compile_identifier(id),
            Expr::BinaryOp(left, op, right) => self.compile_binary_op(left, op, right),
            Expr::UnaryOp(op, operand) => self.compile_unary_op(op, operand),
            Expr::Assignment(left, op, right) => self.compile_assignment(left, op, right),
            Expr::Call { callee, args, .. } => self.compile_call(callee, args),
            Expr::MemberAccess { obj, member, .. } => self.compile_member_access(obj, member),
            Expr::IndexAccess { obj, index } => self.compile_index_access(obj, index),
            Expr::Ternary { cond, then_expr, else_expr } => self.compile_ternary(cond, then_expr, else_expr),
            Expr::Elvis { expr, fallback } => self.compile_elvis(expr, fallback),
            Expr::Range { .. } => Err(CompileError::UnsupportedFeature("ranges".to_string())),
            Expr::Lambda { .. } => Err(CompileError::UnsupportedFeature("lambdas".to_string())),
            Expr::ForceUnwrap(expr) => self.compile_expression(expr),
            Expr::PointerDereference(expr) => self.compile_pointer_deref(expr),
            Expr::AddressOf(expr) => self.compile_address_of(expr),
            Expr::ArraySlice { .. } => Err(CompileError::UnsupportedFeature("array slices".to_string())),
            Expr::Borrow { .. } => Err(CompileError::UnsupportedFeature("borrowing".to_string())),
            Expr::Move(_) => Err(CompileError::UnsupportedFeature("move semantics".to_string())),
            Expr::Drop(_) => Err(CompileError::UnsupportedFeature("drop".to_string())),
            Expr::New { .. } => Err(CompileError::UnsupportedFeature("new".to_string())),
            Expr::Match { .. } => Err(CompileError::UnsupportedFeature("match".to_string())),
            Expr::Await(_) => Err(CompileError::UnsupportedFeature("await".to_string())),
            Expr::Spawn(_) => Err(CompileError::UnsupportedFeature("spawn".to_string())),
            Expr::Scope(_) => Err(CompileError::UnsupportedFeature("scope".to_string())),
            Expr::Sandbox { .. } => Err(CompileError::UnsupportedFeature("sandbox".to_string())),
            Expr::Comptime(_) => Err(CompileError::UnsupportedFeature("comptime".to_string())),
            Expr::StructLiteral { .. } => Err(CompileError::UnsupportedFeature("struct literals".to_string())),
            Expr::TensorLiteral(_) => Err(CompileError::UnsupportedFeature("tensor literals".to_string())),
            Expr::HtmlLiteral { .. } => Err(CompileError::UnsupportedFeature("HTML literals".to_string())),
            Expr::Typeof(_) => Err(CompileError::UnsupportedFeature("typeof".to_string())),
            Expr::GenericInstantiation { .. } => Err(CompileError::UnsupportedFeature("generics".to_string())),
        }
    }

    /// Compile a literal value.
    fn compile_literal(&mut self, lit: &Lit) -> CompileResult<Vec<u8>> {
        match lit {
            Lit::Int(n) => {
                let mut code = vec![0x41];
                code.extend_from_slice(&encode_varint32(*n as i32));
                Ok(code)
            }
            Lit::Float(f) => {
                let mut code = vec![0x43];
                code.extend_from_slice(&(*f as f32).to_le_bytes());
                Ok(code)
            }
            Lit::String(s) => self.compile_string_literal(s),
            Lit::Bool(b) => Ok(vec![0x41, if *b { 1 } else { 0 }]),
            Lit::Null => Ok(vec![0xD0, 0x6F]),
            Lit::Array(_) => Ok(vec![0x41, 0x00]),
            Lit::Map(_) => Err(CompileError::UnsupportedFeature("map literals".to_string())),
        }
    }

    /// Compile a string literal.
    fn compile_string_literal(&mut self, s: &str) -> CompileResult<Vec<u8>> {
        let string_idx = self.string_constants.len();
        self.string_constants.push(s.to_string());
        let address = (string_idx * 256) as i32;
        let mut code = vec![0x41];
        code.extend_from_slice(&encode_varint32(address));
        Ok(code)
    }

    /// Compile an identifier/variable access.
    fn compile_identifier(&mut self, id: &str) -> CompileResult<Vec<u8>> {
        let idx = self.get_variable_index(id)?;
        let mut code = vec![0x20];
        code.extend_from_slice(&encode_varuint32(idx));
        Ok(code)
    }

    /// Compile a binary operation.
    fn compile_binary_op(&mut self, left: &Box<Expr>, op: &str, right: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(left)?);
        code.extend_from_slice(&self.compile_expression(right)?);
        
        match op {
            "+" => code.push(0x6A),
            "-" => code.push(0x6B),
            "*" => code.push(0x6C),
            "/" => code.push(0x6E),
            "%" => code.push(0x70),
            "&" => code.push(0x71),
            "|" => code.push(0x72),
            "^" => code.push(0x73),
            "<<" => code.push(0x74),
            ">>" => code.push(0x76),
            "==" => code.push(0x46),
            "!=" => code.push(0x47),
            "<" => code.push(0x49),
            "<=" => code.push(0x4D),
            ">" => code.push(0x4B),
            ">=" => code.push(0x4F),
            "&&" => {
                code.pop();
                code.push(0x04);
                code.push(0x40);
                code.extend_from_slice(&self.compile_expression(right)?);
                code.push(0x0B);
            }
            "||" => {
                code.pop();
                code.push(0x04);
                code.push(0x40);
                code.extend_from_slice(&[0x41, 0x01, 0x0B]);
                code.extend_from_slice(&self.compile_expression(right)?);
                code.push(0x0B);
            }
            _ => return Err(CompileError::InvalidOperation(op.to_string())),
        }
        Ok(code)
    }

    /// Compile a unary operation.
    fn compile_unary_op(&mut self, op: &str, operand: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(operand)?);
        match op {
            "-" => {
                code.push(0x41);
                code.push(0x00);
                code.push(0x6B);
            }
            "!" => code.push(0x45),
            "~" => {
                code.push(0x41);
                code.push(0x00);
                code.push(0x73);
            }
            "*" => {
                code.push(0x28);
                code.push(0x00);
                code.push(0x00);
            }
            "&" => return Err(CompileError::UnsupportedFeature("addressof".to_string())),
            _ => return Err(CompileError::InvalidOperation(op.to_string())),
        }
        Ok(code)
    }

    /// Compile an assignment expression.
    fn compile_assignment(&mut self, left: &Box<Expr>, _op: &str, right: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        if let Expr::Identifier(name) = left.as_ref() {
            code.extend_from_slice(&self.compile_expression(right)?);
            let idx = self.get_variable_index(name)?;
            code.push(0x21);
            code.extend_from_slice(&encode_varuint32(idx));
        }
        Ok(code)
    }

    /// Compile a function call.
    fn compile_call(&mut self, callee: &Box<Expr>, args: &[Expr]) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        for arg in args {
            code.extend_from_slice(&self.compile_expression(arg)?);
        }
        let func_name = match callee.as_ref() {
            Expr::Identifier(name) => name,
            _ => return Err(CompileError::UnsupportedFeature("indirect calls".to_string())),
        };
        let func_idx = self.get_function_index(func_name)?;
        code.push(0x10);
        code.extend_from_slice(&encode_varuint32(func_idx));
        Ok(code)
    }

    /// Compile member access.
    fn compile_member_access(&mut self, obj: &Box<Expr>, _member: &str) -> CompileResult<Vec<u8>> {
        self.compile_expression(obj)
    }

    /// Compile index access.
    fn compile_index_access(&mut self, obj: &Box<Expr>, index: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(obj)?);
        code.extend_from_slice(&self.compile_expression(index)?);
        code.extend_from_slice(&[0x41, 0x04, 0x6C, 0x6A, 0x28, 0x02, 0x00]);
        Ok(code)
    }

    /// Compile pointer dereference.
    fn compile_pointer_deref(&mut self, expr: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(expr)?);
        code.extend_from_slice(&[0x28, 0x00, 0x00]);
        Ok(code)
    }

    /// Compile address-of.
    fn compile_address_of(&mut self, _expr: &Box<Expr>) -> CompileResult<Vec<u8>> {
        Err(CompileError::UnsupportedFeature("addressof".to_string()))
    }

    /// Compile a ternary expression.
    fn compile_ternary(&mut self, cond: &Box<Expr>, then_expr: &Box<Expr>, else_expr: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(cond)?);
        code.push(0x04);
        code.push(0x7F);
        code.extend_from_slice(&self.compile_expression(then_expr)?);
        code.push(0x05);
        code.extend_from_slice(&self.compile_expression(else_expr)?);
        code.push(0x0B);
        Ok(code)
    }

    /// Compile Elvis operator.
    fn compile_elvis(&mut self, expr: &Box<Expr>, fallback: &Box<Expr>) -> CompileResult<Vec<u8>> {
        let mut code = Vec::new();
        code.extend_from_slice(&self.compile_expression(expr)?);
        code.push(0x1B);
        code.push(0x04);
        code.push(0x7F);
        code.extend_from_slice(&self.compile_expression(fallback)?);
        code.push(0x0B);
        Ok(code)
    }

    /// Convert a string type annotation to WASM value type.
    fn string_type_to_valtype(&self, type_str: &str) -> ValType {
        match type_str {
            "i32" | "int" | "Int" | "u32" | "uint" | "usize" => ValType::I32,
            "i64" | "long" => ValType::I64,
            "f32" | "float" | "Float" => ValType::F32,
            "f64" | "double" | "Double" => ValType::F64,
            "bool" | "boolean" | "Bool" => ValType::I32,
            "String" | "string" | "str" => ValType::I32,
            "void" | "unit" | "Unit" | "nil" => ValType::Void,
            _ => ValType::I32,
        }
    }

    /// Get the index of a variable.
    fn get_variable_index(&mut self, _name: &str) -> CompileResult<u32> {
        let idx = self.local_types.len().saturating_sub(1);
        Ok(idx as u32)
    }

    /// Get the index of a function.
    fn get_function_index(&mut self, _name: &str) -> CompileResult<u32> {
        Ok(4)
    }
}

impl Default for WasmCompiler {
    fn default() -> Self {
        Self::new()
    }
}

// Helper functions for encoding varints
fn encode_varuint32(val: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut v = val;
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            buf.push(byte | 0x80);
        } else {
            buf.push(byte);
            break;
        }
    }
    buf
}

fn encode_varint32(val: i32) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut v = val;
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if (v == 0 && byte & 0x40 == 0) || (v == -1 && byte & 0x40 != 0) {
            buf.push(byte);
            break;
        } else {
            buf.push(byte | 0x80);
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_module() {
        let compiler = WasmCompiler::new();
        let program = Program { statements: vec![] };
        let result = compiler.compile_program(&program);
        assert!(result.is_ok());
        let bytes = result.unwrap();
        assert!(!bytes.is_empty());
        assert_eq!(&bytes[0..4], b"\0asm");
    }
}
