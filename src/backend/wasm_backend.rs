//! WASM Backend - WebAssembly Compilation
//!
//! Compiles WClang programs to WebAssembly binary format.

use crate::frontend::ast::Program;

/// Compile error types
#[derive(Debug)]
pub enum CompileError {
    UnsupportedFeature(String),
    TypeError(String),
    CodegenError(String),
    IoError(String),
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::UnsupportedFeature(s) => write!(f, "Unsupported feature: {}", s),
            CompileError::TypeError(s) => write!(f, "Type error: {}", s),
            CompileError::CodegenError(s) => write!(f, "Codegen error: {}", s),
            CompileError::IoError(s) => write!(f, "I/O error: {}", s),
        }
    }
}

impl std::error::Error for CompileError {}

/// Compilation result
#[derive(Debug)]
pub struct CompileResult {
    pub bytecode: Vec<u8>,
    pub exports: Vec<String>,
    pub imports: Vec<String>,
}

/// WASM compiler for WClang
#[derive(Debug)]
pub struct WasmCompiler {
    module_builder: Vec<u8>,
}

impl WasmCompiler {
    /// Create a new WASM compiler
    pub fn new() -> Self {
        Self { module_builder: Vec::new() }
    }

    /// Compile a WClang program to WASM
    pub fn compile_program(&mut self, ast: &Program) -> Result<CompileResult, CompileError> {
        let mut exports = Vec::new();
        let mut imports = Vec::new();

        for item in &ast.statements {
            match &item.node {
                crate::frontend::ast::BlockItem::Decl(decl) => {
                    if let crate::frontend::ast::Decl::Func(func) = decl {
                        if let Some(name) = func.name.as_deref() {
                            exports.push(name.to_string());
                        }
                    }
                }
                _ => {}
            }
        }

        let wasm_binary = self.generate_wasm_binary(ast)?;
        Ok(CompileResult { bytecode: wasm_binary, exports, imports })
    }

    fn generate_wasm_binary(&self, _ast: &Program) -> Result<Vec<u8>, CompileError> {
        let mut binary = Vec::new();
        binary.extend_from_slice(&[0x00, 0x61, 0x73, 0x6d]);
        binary.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
        Ok(binary)
    }
}

impl Default for WasmCompiler {
    fn default() -> Self {
        Self::new()
    }
}

/// Compile a WClang AST to WebAssembly binary format
pub fn compile_to_wasm(ast: &Program) -> Result<Vec<u8>, String> {
    let mut compiler = WasmCompiler::new();
    compiler.compile_program(ast)
        .map(|r| r.bytecode)
        .map_err(|e| e.to_string())
}

/// WASM value types
#[derive(Debug, Clone, Copy)]
pub enum WasmType {
    I32,
    I64,
    F32,
    F64,
    V128,
    Funcref,
    Externref,
}

impl WasmType {
    pub fn to_wasm_type(&self) -> u8 {
        match self {
            WasmType::I32 => 0x7f,
            WasmType::I64 => 0x7e,
            WasmType::F32 => 0x7d,
            WasmType::F64 => 0x7c,
            WasmType::V128 => 0x7b,
            WasmType::Funcref => 0x70,
            WasmType::Externref => 0x6f,
        }
    }
}
