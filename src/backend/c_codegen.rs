//! C Code Generation Backend for WClang
//!
//! This module provides code generation from WClang AST to C source code.
//! The generated C code can be compiled with any standard C compiler.
//!
//! # Features
//!
//! - Type mapping from WClang to C types
//! - Struct and enum generation
//! - Function compilation
//! - Expression translation
//! - Control flow structures
//! - Memory management patterns
//! - Async to state machine transformation
//! - Header file generation
//! - Standard library bindings
//!
//! # Usage
//!
//! ```rust,ignore
//! use wc_compiler::backend::c_codegen;
//!
//! let program = parse_wclang_source(source_code);
//! let c_code = c_codegen::compile(&program).unwrap();
//! println!("{}", c_code);
//! ```

use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use crate::frontend::ast::*;

// =============================================================================
// Type Definitions
// =============================================================================

/// C code generator state and configuration
pub struct CCodeGen {
    /// Generated output
    output: String,
    /// Current indentation level
    indent: usize,
    /// Type mappings
    type_registry: TypeRegistry,
    /// Generated structs
    structs: Vec<CStruct>,
    /// Generated enums
    enums: Vec<CEnum>,
    /// Generated functions
    functions: Vec<CFunction>,
    /// Include headers
    includes: Vec<String>,
    /// Local variables in current scope
    local_vars: HashMap<String, String>,
    /// Loop labels for break/continue
    loop_labels: Vec<LoopLabel>,
    /// Switch cases
    switch_cases: Vec<SwitchCase>,
    /// Inside switch flag
    in_switch: bool,
    /// Async function state counter
    async_state_counter: u32,
    /// Generate debug info
    debug_info: bool,
    /// Treat warnings as errors
    warnings_as_errors: bool,
}

#[derive(Debug, Clone)]
struct LoopLabel {
    continue_label: String,
    break_label: String,
}

#[derive(Debug, Clone)]
struct SwitchCase {
    case_label: String,
    end_label: String,
}

/// Type registry for WClang to C type mappings
#[derive(Debug, Clone, Default)]
pub struct TypeRegistry {
    mappings: HashMap<String, CType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CType {
    Void,
    Bool,
    Char,
    Short,
    Int,
    Long,
    LongLong,
    Float,
    Double,
    LongDouble,
    SignedChar,
    UnsignedChar,
    UnsignedShort,
    UnsignedInt,
    UnsignedLong,
    UnsignedLongLong,
    Pointer(Box<CType>),
    Array(Box<CType>, Option<usize>),
    Struct(String),
    Enum(String),
    Union(String),
    Function {
        params: Vec<CType>,
        return_type: Box<CType>,
    },
    Typedef(String),
    Inline(String),
}

#[derive(Debug, Clone)]
pub struct CStruct {
    pub name: String,
    pub fields: Vec<CStructField>,
    pub packed: bool,
    pub alignas: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct CStructField {
    pub name: String,
    pub c_type: CType,
    pub bits: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct CEnum {
    pub name: String,
    pub variants: Vec<CEnumVariant>,
    pub underlying_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CEnumVariant {
    pub name: String,
    pub value: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct CFunction {
    pub name: String,
    pub return_type: CType,
    pub params: Vec<(String, CType)>,
    pub body: String,
    pub is_static: bool,
    pub is_inline: bool,
    pub is_extern: bool,
}

/// Configuration for C code generation
#[derive(Debug, Clone)]
pub struct CCodeGenConfig {
    pub output_dir: std::path::PathBuf,
    pub header_file: bool,
    pub std: String,
    pub optimization_level: u8,
    pub debug_info: bool,
    pub warnings_as_errors: bool,
    pub generate_assertions: bool,
    pub use_stdlib: bool,
    pub generate_main_wrapper: bool,
}

impl Default for CCodeGenConfig {
    fn default() -> Self {
        CCodeGenConfig {
            output_dir: std::path::PathBuf::from("."),
            header_file: true,
            std: "c11".to_string(),
            optimization_level: 2,
            debug_info: false,
            warnings_as_errors: true,
            generate_assertions: true,
            use_stdlib: true,
            generate_main_wrapper: true,
        }
    }
}

/// Result of C code generation
#[derive(Debug, Clone)]
pub struct CCodeGenResult {
    pub source_code: String,
    pub header_code: Option<String>,
    pub warnings: Vec<String>,
    pub stats: CCodeGenStats,
}

#[derive(Debug, Clone)]
pub struct CCodeGenStats {
    pub total_lines: usize,
    pub total_functions: usize,
    pub total_structs: usize,
    pub total_enums: usize,
    pub compilation_time_ms: u64,
}

// =============================================================================
// C Code Generator Implementation
// =============================================================================

impl CCodeGen {
    /// Create a new C code generator with default configuration
    pub fn new() -> Self {
        let mut type_registry = TypeRegistry::default();
        type_registry.register_builtins();
        
        CCodeGen {
            output: String::new(),
            indent: 0,
            type_registry,
            structs: Vec::new(),
            enums: Vec::new(),
            functions: Vec::new(),
            includes: Vec::new(),
            local_vars: HashMap::new(),
            loop_labels: Vec::new(),
            switch_cases: Vec::new(),
            in_switch: false,
            async_state_counter: 0,
            debug_info: false,
            warnings_as_errors: false,
        }
    }

    /// Create a new C code generator with configuration
    pub fn with_config(config: &CCodeGenConfig) -> Self {
        let mut gen = Self::new();
        gen.debug_info = config.debug_info;
        gen.warnings_as_errors = config.warnings_as_errors;
        
        if config.use_stdlib {
            gen.includes.push("#include <stdio.h>".to_string());
            gen.includes.push("#include <stdlib.h>".to_string());
            gen.includes.push("#include <string.h>".to_string());
            gen.includes.push("#include <stdbool.h>".to_string());
            gen.includes.push("#include <stdint.h>".to_string());
        }
        
        gen
    }

    /// Compile a WClang program to C code
    pub fn compile(&mut self, program: &Program) -> Result<CCodeGenResult, String> {
        let start = std::time::Instant::now();
        
        // First pass: collect all declarations
        self.collect_declarations(program)?;
        
        // Second pass: generate code
        self.generate_header()?;
        self.generate_source(program)?;
        
        let elapsed = start.elapsed().as_millis() as u64;
        
        let header = if self.includes.is_empty() {
            None
        } else {
            Some(self.generate_header_content())
        };
        
        Ok(CCodeGenResult {
            source_code: self.output.clone(),
            header_code: header,
            warnings: Vec::new(),
            stats: CCodeGenStats {
                total_lines: self.output.lines().count(),
                total_functions: self.functions.len(),
                total_structs: self.structs.len(),
                total_enums: self.enums.len(),
                compilation_time_ms: elapsed,
            },
        })
    }

    /// Collect all declarations from the program
    fn collect_declarations(&mut self, program: &Program) -> Result<(), String> {
        for item in &program.statements {
            match &item.node {
                BlockItem::Decl(decl) => {
                    self.collect_decl(decl)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn collect_decl(&mut self, decl: &Decl) -> Result<(), String> {
        match decl {
            Decl::Struct(struct_decl) => {
                self.collect_struct(struct_decl)?;
            }
            Decl::Enum(enum_decl) => {
                self.collect_enum(enum_decl)?;
            }
            Decl::Func(func_decl) => {
                self.collect_function(func_decl)?;
            }
            Decl::Class(class_decl) => {
                self.collect_class(class_decl)?;
            }
            Decl::Impl(impl_decl) => {
                for func in &impl_decl.methods {
                    self.collect_function(func)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn collect_struct(&mut self, struct_decl: &StructDecl) -> Result<(), String> {
        let fields: Vec<CStructField> = struct_decl.fields.iter()
            .map(|(name, type_str)| CStructField {
                name: name.clone(),
                c_type: self.wclang_to_c_type(type_str),
                bits: None,
            })
            .collect();
        
        self.structs.push(CStruct {
            name: struct_decl.name.clone(),
            fields,
            packed: false,
            alignas: None,
        });
        Ok(())
    }

    fn collect_enum(&mut self, enum_decl: &EnumDecl) -> Result<(), String> {
        let variants: Vec<CEnumVariant> = enum_decl.variants.iter()
            .enumerate()
            .map(|(_i, v)| CEnumVariant {
                name: v.name.clone(),
                value: None,
            })
            .collect();
        
        self.enums.push(CEnum {
            name: enum_decl.name.clone(),
            variants,
            underlying_type: None,
        });
        Ok(())
    }

    fn collect_function(&mut self, func_decl: &FuncDecl) -> Result<(), String> {
        let name = func_decl.name.clone().unwrap_or_else(|| "anonymous".to_string());
        let return_type = func_decl.return_type
            .as_ref()
            .map(|t| self.wclang_to_c_type(t))
            .unwrap_or(CType::Void);
        
        let params: Vec<(String, CType)> = func_decl.params.iter()
            .map(|p| {
                let c_type = p.type_ann
                    .as_ref()
                    .map(|t| self.wclang_to_c_type(t))
                    .unwrap_or(CType::Int);
                (p.name.clone(), c_type)
            })
            .collect();
        
        self.functions.push(CFunction {
            name,
            return_type,
            params,
            body: String::new(),
            is_static: !func_decl.exported,
            is_inline: false,
            is_extern: false,
        });
        Ok(())
    }

    fn collect_class(&mut self, class_decl: &ClassDecl) -> Result<(), String> {
        for item in &class_decl.body.statements {
            if let BlockItem::Decl(decl) = &item.node {
                self.collect_decl(decl)?;
            }
        }
        Ok(())
    }

    /// Generate header content
    fn generate_header_content(&self) -> String {
        let mut header = String::new();
        
        // Include guard
        header.push_str("#ifndef WCLANG_GENERATED_H\n");
        header.push_str("#define WCLANG_GENERATED_H\n\n");
        
        // Includes
        for include in &self.includes {
            header.push_str(include);
            header.push('\n');
        }
        header.push('\n');
        
        // Forward declarations
        for struct_decl in &self.structs {
            header.push_str(&format!("typedef struct {} {};\n", struct_decl.name, struct_decl.name));
        }
        
        for enum_decl in &self.enums {
            header.push_str(&format!("typedef enum {} {};\n", enum_decl.name, enum_decl.name));
        }
        
        if !self.enums.is_empty() {
            header.push('\n');
        }
        
        // Enum definitions
        for enum_decl in &self.enums {
            header.push_str(&format!("enum {} {{\n", enum_decl.name));
            for (i, variant) in enum_decl.variants.iter().enumerate() {
                if i > 0 {
                    header.push_str(",\n");
                }
                header.push_str(&format!("    {}", variant.name));
            }
            header.push_str("\n};\n\n");
        }
        
        // Struct definitions
        for struct_decl in &self.structs {
            if struct_decl.fields.is_empty() {
                header.push_str(&format!("struct {} {{}};\n\n", struct_decl.name));
                continue;
            }
            
            header.push_str(&format!("struct {} {{\n", struct_decl.name));
            for field in &struct_decl.fields {
                header.push_str(&format!("    {} {};\n", self.c_type_to_string(&field.c_type), field.name));
            }
            header.push_str("};\n\n");
        }
        
        // Function declarations
        for func in &self.functions {
            if func.is_static {
                continue;
            }
            header.push_str(&format_func_decl(func));
            header.push_str(";\n");
        }
        
        header.push_str("\n#endif /* WCLANG_GENERATED_H */\n");
        
        header
    }

    /// Generate header file
    fn generate_header(&mut self) -> Result<(), String> {
        // Header is generated separately in compile()
        Ok(())
    }

    /// Generate source file
    fn generate_source(&mut self, program: &Program) -> Result<(), String> {
        // Reset state
        self.local_vars.clear();
        self.output.clear();
        
        // Write includes
        for include in self.includes.clone() {
            self.writeln(&include)?;
        }
        self.writeln("")?;
        
        // Write includes for generated types
        self.writeln("#include \"wclang_generated.h\"")?;
        self.writeln("")?;
        
        // Write struct definitions
        for struct_decl in self.structs.clone() {
            self.generate_struct_definition(&struct_decl)?;
        }
        
        // Write enum definitions
        for enum_decl in self.enums.clone() {
            self.generate_enum_definition(&enum_decl)?;
        }
        
        // Write function implementations
        for item in &program.statements {
            match &item.node {
                BlockItem::Decl(decl) => {
                    self.generate_decl(decl)?;
                }
                BlockItem::Stmt(stmt) => {
                    self.local_vars.clear();
                    self.generate_statement(stmt)?;
                }
                BlockItem::Expr(expr) => {
                    self.generate_expression(expr)?;
                    self.writeln(";");
                }
            }
        }
        
        Ok(())
    }

    fn generate_struct_definition(&mut self, struct_decl: &CStruct) -> Result<(), String> {
        if struct_decl.fields.is_empty() {
            self.writeln(&format!("struct {} {{}};", struct_decl.name))?;
        } else {
            self.writeln(&format!("struct {} {{", struct_decl.name))?;
            self.indent();
            for field in &struct_decl.fields {
                let field_str = if let Some(bits) = field.bits {
                    format!("{} {} : {};", self.c_type_to_string(&field.c_type), field.name, bits)
                } else {
                    format!("{} {};", self.c_type_to_string(&field.c_type), field.name)
                };
                self.writeln(&field_str)?;
            }
            self.dedent();
            self.writeln("};")?;
        }
        self.writeln("")?;
        Ok(())
    }

    fn generate_enum_definition(&mut self, enum_decl: &CEnum) -> Result<(), String> {
        self.writeln(&format!("enum {} {{", enum_decl.name))?;
        self.indent();
        for (i, variant) in enum_decl.variants.iter().enumerate() {
            let suffix = if i < enum_decl.variants.len() - 1 { "," } else { "" };
            if let Some(value) = variant.value {
                self.writeln(&format!("    {} = {}{}", variant.name, value, suffix))?;
            } else {
                self.writeln(&format!("    {}{}", variant.name, suffix))?;
            }
        }
        self.dedent();
        self.writeln("};")?;
        self.writeln("")?;
        Ok(())
    }

    fn generate_decl(&mut self, decl: &Decl) -> Result<(), String> {
        match decl {
            Decl::Func(func_decl) => {
                self.generate_function(func_decl)?;
            }
            Decl::Class(class_decl) => {
                self.generate_class(class_decl)?;
            }
            Decl::Impl(impl_decl) => {
                for func in &impl_decl.methods {
                    self.generate_function(func)?;
                }
            }
            Decl::Struct(_) | Decl::Enum(_) => {
                // Already generated above
            }
            _ => {}
        }
        Ok(())
    }

    fn generate_function(&mut self, func_decl: &FuncDecl) -> Result<(), String> {
        // Save state
        let saved_locals = self.local_vars.clone();
        self.local_vars.clear();
        
        let name = func_decl.name.clone().unwrap_or_else(|| "main".to_string());
        let return_type = func_decl.return_type
            .as_ref()
            .map(|t| self.wclang_to_c_type(t))
            .unwrap_or(CType::Void);
        
        // Function signature
        let mut signature = String::new();
        
        if func_decl.noalloc {
            signature.push_str("static ");
        } else if func_decl.exported {
            signature.push_str(" ");
        }
        
        signature.push_str(&self.c_type_to_string(&return_type));
        signature.push(' ');
        signature.push_str(&name);
        signature.push('(');
        
        // Parameters
        if func_decl.params.is_empty() {
            signature.push_str("void");
        } else {
            for (i, param) in func_decl.params.iter().enumerate() {
                if i > 0 {
                    signature.push_str(", ");
                }
                let param_type = param.type_ann
                    .as_ref()
                    .map(|t| self.wclang_to_c_type(t))
                    .unwrap_or(CType::Int);
                signature.push_str(&self.c_type_to_string(&param_type));
                signature.push(' ');
                signature.push_str(&param.name);
                
                // Register local variable
                self.local_vars.insert(param.name.clone(), self.c_type_to_string(&param_type));
            }
        }
        signature.push(')');
        
        self.writeln(&signature)?;
        self.writeln("{")?;
        self.indent();
        
        // Function body
        if func_decl.is_async {
            self.generate_async_function_body(&func_decl.body)?;
        } else {
            for item in &func_decl.body.statements {
                self.generate_block_item(&item)?;
            }
        }
        
        self.dedent();
        self.writeln("}")?;
        self.writeln("")?;
        
        // Restore state
        self.local_vars = saved_locals;
        
        Ok(())
    }

    fn generate_async_function_body(&mut self, body: &Block) -> Result<(), String> {
        let state_var = format!("__state_{}", self.async_state_counter);
        self.async_state_counter += 1;
        
        // Generate state enum
        let enum_name = format!("__AsyncState_{}", self.async_state_counter);
        self.writeln(&format!("enum {} {{ __START, __SUSPENDED, __DONE; }}", enum_name))?;
        self.writeln(&format!("static enum {} {} = __START;", enum_name, state_var))?;
        self.writeln("")?;
        
        self.writeln(&format!("switch ({}) {{", state_var))?;
        self.indent();
        
        self.writeln("case __START:")?;
        self.indent();
        
        for item in &body.statements {
            self.generate_block_item(&item)?;
        }
        
        self.writeln(&format!("{} = __DONE;", state_var))?;
        self.writeln("break;")?;
        self.dedent();
        
        self.writeln("case __SUSPENDED:")?;
        self.indent();
        self.writeln("break;")?;
        self.dedent();
        
        self.writeln("case __DONE:")?;
        self.indent();
        self.writeln("return;")?;
        self.dedent();
        
        self.dedent();
        self.writeln("}")?;
        
        Ok(())
    }

    fn generate_class(&mut self, class_decl: &ClassDecl) -> Result<(), String> {
        // Generate struct for the class
        self.writeln(&format!("// Class: {}", class_decl.name))?;
        
        for item in &class_decl.body.statements {
            self.generate_block_item(&item)?;
        }
        
        Ok(())
    }

    fn generate_block_item(&mut self, item: &ASTNode<BlockItem>) -> Result<(), String> {
        match &item.node {
            BlockItem::Stmt(stmt) => {
                self.generate_statement(stmt)?;
            }
            BlockItem::Expr(expr) => {
                self.generate_expression(expr)?;
                self.writeln(";")?;
            }
            BlockItem::Decl(decl) => {
                self.generate_decl(decl)?;
            }
        }
        Ok(())
    }

    fn generate_statement(&mut self, stmt: &Stmt) -> Result<(), String> {
        match stmt {
            Stmt::VarDecl { mutable, name, type_ann, value } => {
                self.generate_var_decl(*mutable, name, type_ann.as_deref(), value)?;
            }
            Stmt::ConstDecl { name, value } => {
                self.generate_const_decl(name, value)?;
            }
            Stmt::ExprStmt(expr) => {
                self.generate_expression(expr)?;
                self.writeln(";")?;
            }
            Stmt::If { cond, then_branch, else_branch } => {
                self.generate_if_statement(cond, then_branch, else_branch.as_ref())?;
            }
            Stmt::While { cond, body } => {
                self.generate_while_statement(cond, body)?;
            }
            Stmt::ForIn { var_name, iterable, body } => {
                self.generate_for_in_statement(var_name, iterable, body)?;
            }
            Stmt::Return(expr) => {
                self.generate_return_statement(expr.as_ref())?;
            }
            Stmt::TryCatch { try_block, catch_param, catch_block, .. } => {
                self.generate_try_catch_statement(try_block, catch_param.as_ref(), catch_block.as_ref())?;
            }
            Stmt::UnsafeBlock(block) => {
                self.generate_unsafe_block(block)?;
            }
            Stmt::Throw(expr) => {
                self.writeln("fprintf(stderr, \"Unhandled exception\");")?;
                self.writeln("exit(1);")?;
                self.generate_expression(expr)?;
                self.writeln(";")?;
            }
            Stmt::Defer(block) => {
                self.writeln("// Deferred cleanup")?;
                for item in &block.statements {
                    self.generate_block_item(&item)?;
                }
            }
            Stmt::Effect { body, dependencies } => {
                self.writeln(&format!("// Effect with dependencies: {:?}", dependencies))?;
                self.generate_block(body)?;
            }
            Stmt::Signal { name, initial_value } => {
                self.writeln(&format!("// Signal: {}", name))?;
                self.generate_expression(initial_value)?;
                self.writeln(";")?;
            }
        }
        Ok(())
    }

    fn generate_var_decl(&mut self, _mutable: bool, name: &str, type_ann: Option<&str>, value: &Expr) -> Result<(), String> {
        let c_type = type_ann
            .map(|t| self.wclang_to_c_type(t))
            .unwrap_or(CType::Int);
        
        let c_type_str = self.c_type_to_string(&c_type);
        
        // Register local variable
        self.local_vars.insert(name.to_string(), c_type_str.clone());
        
        self.write(&format!("{} {} = ", c_type_str, name));
        self.generate_expression(value)?;
        self.writeln(";")?;
        
        Ok(())
    }

    fn generate_const_decl(&mut self, name: &str, value: &Expr) -> Result<(), String> {
        self.write(&format!("const int {} = ", name));
        self.generate_expression(value)?;
        self.writeln(";")?;
        Ok(())
    }

    fn generate_if_statement(&mut self, cond: &Expr, then_branch: &Block, else_branch: Option<&Block>) -> Result<(), String> {
        self.write("if (");
        self.generate_expression(cond)?;
        self.writeln(") {")?;
        self.indent();
        self.generate_block(then_branch)?;
        self.dedent();
        
        if let Some(else_b) = else_branch {
            self.writeln("} else {")?;
            self.indent();
            self.generate_block(else_b)?;
            self.dedent();
        }
        
        self.writeln("}")?;
        Ok(())
    }

    fn generate_while_statement(&mut self, cond: &Expr, body: &Block) -> Result<(), String> {
        let continue_label = format!("__continue_{}", self.loop_labels.len());
        let break_label = format!("__break_{}", self.loop_labels.len());
        
        self.loop_labels.push(LoopLabel {
            continue_label: continue_label.clone(),
            break_label: break_label.clone(),
        });
        
        self.writeln(&format!("while (",))?;
        self.write("    ");
        self.generate_expression(cond)?;
        self.writeln(") {")?;
        self.indent();
        self.generate_block(body)?;
        self.dedent();
        self.writeln("}")?;
        
        self.loop_labels.pop();
        Ok(())
    }

    fn generate_for_in_statement(&mut self, var_name: &str, iterable: &Expr, body: &Block) -> Result<(), String> {
        let continue_label = format!("__continue_{}", self.loop_labels.len());
        let break_label = format!("__break_{}", self.loop_labels.len());
        
        self.loop_labels.push(LoopLabel {
            continue_label: continue_label.clone(),
            break_label: break_label.clone(),
        });
        
        // Simple range-based for loop
        self.write(&format!("for (int {} = 0; ", var_name));
        self.generate_expression(iterable)?;
        self.writeln(&format!("; ++{}) {{", var_name))?;
        
        self.indent();
        self.generate_block(body)?;
        self.dedent();
        
        self.writeln("}")?;
        
        self.loop_labels.pop();
        Ok(())
    }

    fn generate_return_statement(&mut self, expr: Option<&Expr>) -> Result<(), String> {
        if let Some(e) = expr {
            self.write("return ");
            self.generate_expression(e)?;
            self.writeln(";")?;
        } else {
            self.writeln("return;")?;
        }
        Ok(())
    }

    fn generate_try_catch_statement(&mut self, try_block: &Block, catch_param: Option<&Param>, catch_block: Option<&Block>) -> Result<(), String> {
        self.writeln("// Try-catch block")?;
        self.writeln("{")?;
        self.indent();
        
        self.writeln("jmp_buf __env;")?;
        self.writeln("if (setjmp(__env) == 0) {")?;
        self.indent();
        
        for item in &try_block.statements {
            self.generate_block_item(&item)?;
        }
        
        self.dedent();
        self.writeln("} else {")?;
        self.indent();
        
        if let Some(param) = catch_param {
            self.writeln(&format!("// Caught exception in: {}", param.name))?;
        }
        
        if let Some(block) = catch_block {
            for item in &block.statements {
                self.generate_block_item(&item)?;
            }
        }
        
        self.dedent();
        self.writeln("}")?;
        
        self.dedent();
        self.writeln("}")?;
        
        Ok(())
    }

    fn generate_unsafe_block(&mut self, block: &Block) -> Result<(), String> {
        self.writeln("{")?;
        self.writeln("    // Unsafe block")?;
        self.indent();
        
        for item in &block.statements {
            self.generate_block_item(&item)?;
        }
        
        self.dedent();
        self.writeln("}")?;
        Ok(())
    }

    fn generate_block(&mut self, block: &Block) -> Result<(), String> {
        for item in &block.statements {
            self.generate_block_item(&item)?;
        }
        Ok(())
    }

    fn generate_expression(&mut self, expr: &Expr) -> Result<(), String> {
        match expr {
            Expr::Literal(lit) => {
                self.generate_literal(lit)?;
            }
            Expr::Identifier(name) => {
                let _ = self.local_vars.get(name);
                self.write(name);
            }
            Expr::BinaryOp(left, op, right) => {
                self.generate_binary_op(left, op, right)?;
            }
            Expr::UnaryOp(op, operand) => {
                self.generate_unary_op(op, operand)?;
            }
            Expr::Assignment(target, op, value) => {
                self.generate_expression(target)?;
                self.write(&format!(" {} ", op));
                self.generate_expression(value)?;
            }
            Expr::Call { callee, args, .. } => {
                self.generate_call(callee, args)?;
            }
            Expr::MemberAccess { obj, member, .. } => {
                self.generate_expression(obj)?;
                self.write(".");
                self.write(member);
            }
            Expr::IndexAccess { obj, index } => {
                self.generate_expression(obj)?;
                self.write("[");
                self.generate_expression(index)?;
                self.write("]");
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                self.write("(");
                self.generate_expression(cond)?;
                self.write(" ? ");
                self.generate_expression(then_expr)?;
                self.write(" : ");
                self.generate_expression(else_expr)?;
                self.write(")");
            }
            Expr::Elvis { expr, fallback } => {
                self.write("(");
                self.generate_expression(expr)?;
                self.write(" != NULL ? ");
                self.generate_expression(expr)?;
                self.write(" : ");
                self.generate_expression(fallback)?;
                self.write(")");
            }
            Expr::Range { start, end, .. } => {
                self.generate_range(start, end)?;
            }
            Expr::ForceUnwrap(expr) => {
                self.generate_expression(expr)?;
            }
            Expr::StructLiteral { name, fields, .. } => {
                self.writeln(&format!("((struct {}) {{", name))?;
                self.indent();
                for (i, (field_name, field_value)) in fields.iter().enumerate() {
                    if i > 0 {
                        self.writeln(",")?;
                    }
                    self.write(&format!(".{} = ", field_name));
                    self.generate_expression(field_value)?;
                }
                self.writeln("")?;
                self.dedent();
                self.write("})");
            }
            Expr::New { type_name, args } => {
                self.write(&format!("malloc(sizeof(struct {})", type_name));
                if !args.is_empty() {
                    self.write(" /* ");
                    for (i, arg) in args.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.generate_expression(arg)?;
                    }
                    self.write(" */");
                }
                self.write(")");
            }
            Expr::Await(expr) => {
                self.writeln("// await")?;
                self.generate_expression(expr)?;
            }
            Expr::Borrow { target, mutable: _ } => {
                self.write("&(");
                self.generate_expression(target)?;
                self.write(")");
            }
            Expr::Move(expr) => {
                self.generate_expression(expr)?;
            }
            Expr::Drop(expr) => {
                self.write("free(");
                self.generate_expression(expr)?;
                self.write(")");
            }
            Expr::Lambda { params, body } => {
                self.write(&format!("(int /* lambda */{}", params.len()));
                for param in params {
                    let param_type = param.type_ann
                        .as_ref()
                        .map(|t| self.c_type_to_string(&self.wclang_to_c_type(t)))
                        .unwrap_or_else(|| "int".to_string());
                    self.write(&format!(" {} {}", param_type, param.name));
                }
                self.write(") { ");
                match body.as_ref() {
                    ExprOrBlock::Expr(e) => {
                        self.generate_expression(e)?;
                    }
                    ExprOrBlock::Block(b) => {
                        self.generate_block(b)?;
                    }
                }
                self.write(" }");
            }
            Expr::Match { target, arms } => {
                self.generate_match_expression(target, arms)?;
            }
            Expr::Typeof(expr) => {
                self.write("typeof(");
                self.generate_expression(expr)?;
                self.write(")");
            }
            Expr::Comptime(expr) => {
                self.writeln("/* compile-time evaluation */ ")?;
                self.generate_expression(expr)?;
            }
            Expr::Spawn(block) => {
                self.writeln("/* spawn (not directly supported in C) */")?;
                self.generate_block(block)?;
            }
            Expr::Scope(block) => {
                self.generate_block(block)?;
            }
            Expr::Sandbox { caps, body } => {
                self.writeln(&format!("/* sandbox with caps: {:?} */", caps))?;
                self.generate_block(body)?;
            }
            Expr::TensorLiteral(_) => {
                self.write("/* tensor literal */ NULL");
            }
            Expr::HtmlLiteral { tag, .. } => {
                self.write(&format!("/* HTML: <{}> */", tag));
            }
            Expr::GenericInstantiation { target, type_args } => {
                self.generate_expression(target)?;
                self.write("_");
                for (i, arg) in type_args.iter().enumerate() {
                    if i > 0 {
                        self.write("_");
                    }
                    self.write(arg);
                }
            }
            Expr::ArraySlice { obj, start, end, .. } => {
                self.generate_expression(obj)?;
                self.write("[");
                if let Some(s) = start {
                    self.generate_expression(s)?;
                }
                self.write(" : ");
                if let Some(e) = end {
                    self.generate_expression(e)?;
                }
                self.write("]");
            }
            Expr::PointerDereference(expr) => {
                self.write("(*");
                self.generate_expression(expr)?;
                self.write(")");
            }
            Expr::AddressOf(expr) => {
                self.write("(&");
                self.generate_expression(expr)?;
                self.write(")");
            }
        }
        Ok(())
    }

    fn generate_literal(&mut self, lit: &Lit) -> Result<(), String> {
        match lit {
            Lit::Int(n) => {
                self.write(&n.to_string());
            }
            Lit::Float(f) => {
                self.write(&f.to_string());
                if !f.to_string().contains('.') && !f.to_string().contains('e') {
                    self.write(".0");
                }
            }
            Lit::String(s) => {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n")
                    .replace('\r', "\\r")
                    .replace('\t', "\\t");
                self.write(&format!("\"{}\"", escaped));
            }
            Lit::Bool(b) => {
                self.write(if *b { "true" } else { "false" });
            }
            Lit::Null => {
                self.write("NULL");
            }
            Lit::Array(exprs) => {
                self.writeln("(int[]) { ")?;
                self.indent();
                for (i, expr) in exprs.iter().enumerate() {
                    if i > 0 {
                        self.write(", ");
                    }
                    self.generate_expression(expr)?;
                }
                self.dedent();
                self.writeln(" }")?;
            }
            Lit::Map(_pairs) => {
                self.writeln("/* map literal */")?;
                self.write("NULL");
            }
        }
        Ok(())
    }

    fn generate_binary_op(&mut self, left: &Expr, op: &str, right: &Expr) -> Result<(), String> {
        match op {
            "&&" | "||" => {
                self.write("(");
                self.generate_expression(left)?;
                self.write(&format!(" {} ", op));
                self.generate_expression(right)?;
                self.write(")");
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                self.write("(");
                self.generate_expression(left)?;
                self.write(&format!(" {} ", op));
                self.generate_expression(right)?;
                self.write(")");
            }
            "+" | "-" | "*" | "/" | "%" => {
                self.write("(");
                self.generate_expression(left)?;
                self.write(&format!(" {} ", op));
                self.generate_expression(right)?;
                self.write(")");
            }
            "..." | ".." => {
                // Range - generate as a struct
                self.write("__range(");
                self.generate_expression(left)?;
                self.write(", ");
                self.generate_expression(right)?;
                self.write(")");
            }
            "@" => {
                // Matrix multiplication - use a function
                self.write("matmul(");
                self.generate_expression(left)?;
                self.write(", ");
                self.generate_expression(right)?;
                self.write(")");
            }
            "^" => {
                self.write("pow(");
                self.generate_expression(left)?;
                self.write(", ");
                self.generate_expression(right)?;
                self.write(")");
            }
            _ => {
                self.write("(");
                self.generate_expression(left)?;
                self.write(&format!(" {} ", op));
                self.generate_expression(right)?;
                self.write(")");
            }
        }
        Ok(())
    }

    fn generate_unary_op(&mut self, op: &str, operand: &Expr) -> Result<(), String> {
        match op {
            "-" => {
                self.write("(-");
                self.generate_expression(operand)?;
                self.write(")");
            }
            "!" => {
                self.write("(!");
                self.generate_expression(operand)?;
                self.write(")");
            }
            "*" => {
                self.write("(*");
                self.generate_expression(operand)?;
                self.write(")");
            }
            "&" => {
                self.write("(&");
                self.generate_expression(operand)?;
                self.write(")");
            }
            _ => {
                self.write(&format!("({}", op));
                self.generate_expression(operand)?;
                self.write(")");
            }
        }
        Ok(())
    }

    fn generate_call(&mut self, callee: &Expr, args: &[Expr]) -> Result<(), String> {
        self.generate_expression(callee)?;
        self.write("(");
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            self.generate_expression(arg)?;
        }
        self.write(")");
        Ok(())
    }

    fn generate_range(&mut self, start: &Expr, end: &Expr) -> Result<(), String> {
        self.write("__range(");
        self.generate_expression(start)?;
        self.write(", ");
        self.generate_expression(end)?;
        self.write(")");
        Ok(())
    }

    fn generate_match_expression(&mut self, target: &Expr, arms: &[MatchArm]) -> Result<(), String> {
        // Simple match - generate as if-else chain
        self.write("(");
        
        for (i, arm) in arms.iter().enumerate() {
            if i > 0 {
                self.write(" : ");
            }
            
            self.generate_expression(target)?;
            self.write(" == ");
            
            match &arm.pattern {
                Pattern::Literal(lit) => {
                    self.generate_literal(lit)?;
                }
                Pattern::Identifier(name) => {
                    self.write(name);
                }
                Pattern::Wildcard => {
                    self.write("_");
                }
                _ => {
                    self.write("/* complex pattern */");
                }
            }
            
            self.write(" ? ");
            
            match &arm.body {
                ExprOrBlock::Expr(e) => {
                    self.generate_expression(e)?;
                }
                ExprOrBlock::Block(b) => {
                    self.generate_block(b)?;
                }
            }
        }
        
        self.write(")");
        Ok(())
    }

    // =============================================================================
    // Type Mapping
    // =============================================================================

    fn wclang_to_c_type(&self, wclang_type: &str) -> CType {
        // Handle pointer types
        if wclang_type.ends_with('*') {
            let inner = &wclang_type[..wclang_type.len() - 1].trim();
            return CType::Pointer(Box::new(self.wclang_to_c_type(inner)));
        }
        
        // Handle array types
        if let Some(idx) = wclang_type.find('[') {
            let base = &wclang_type[..idx];
            return CType::Pointer(Box::new(self.wclang_to_c_type(base)));
        }
        
        match wclang_type {
            // Integer types
            "i8" | "int8_t" => CType::SignedChar,
            "u8" | "uint8_t" => CType::UnsignedChar,
            "i16" | "int16_t" => CType::Short,
            "u16" | "uint16_t" => CType::UnsignedShort,
            "i32" | "int" | "Int" | "i32_t" | "int32_t" => CType::Int,
            "u32" | "uint32_t" => CType::UnsignedInt,
            "i64" | "i64_t" | "int64_t" => CType::LongLong,
            "u64" | "u64_t" | "uint64_t" => CType::UnsignedLongLong,
            "isize" => CType::LongLong,
            "usize" => CType::UnsignedLongLong,
            
            // Floating point types
            "f32" | "float" | "Float" => CType::Float,
            "f64" | "double" | "Double" => CType::Double,
            
            // Boolean type
            "bool" | "Bool" => CType::Bool,
            
            // Character type
            "char" | "Char" => CType::Char,
            
            // String type
            "String" | "string" | "str" | "Str" => CType::Pointer(Box::new(CType::Char)),
            
            // Void type
            "void" | "Void" | "()" => CType::Void,
            
            // WClang-specific types
            "Tensor" | "tensor" => CType::Struct("Tensor".to_string()),
            "DataFrame" | "dataframe" => CType::Struct("DataFrame".to_string()),
            
            // Option types
            t if t.ends_with('?') => {
                let inner = &t[..t.len() - 1];
                return CType::Pointer(Box::new(self.wclang_to_c_type(inner)));
            }
            
            // Array types
            t if t.starts_with('[') && t.ends_with(']') => {
                // Extract element type and size
                if let Some(idx) = t.find(';') {
                    let element = &t[1..idx];
                    let size = &t[idx + 1..t.len() - 1];
                    let size_opt = size.parse::<usize>().ok();
                    return CType::Array(Box::new(self.wclang_to_c_type(element)), size_opt);
                }
                let element = &t[1..t.len() - 1];
                return CType::Array(Box::new(self.wclang_to_c_type(element)), None);
            }
            
            // Map types
            "Map" | "HashMap" => CType::Struct("HashMap".to_string()),
            
            // Tuple types
            t if t.starts_with('(') && t.ends_with(')') => {
                return CType::Struct("Tuple".to_string());
            }
            
            // Generic types
            t if t.contains('<') => {
                let base = t.split('<').next().unwrap_or(t);
                return self.wclang_to_c_type(base);
            }
            
            // Default: treat as struct
            _ => CType::Struct(wclang_type.to_string()),
        }
    }

    fn c_type_to_string(&self, c_type: &CType) -> String {
        match c_type {
            CType::Void => "void".to_string(),
            CType::Bool => "bool".to_string(),
            CType::Char => "char".to_string(),
            CType::Short => "short".to_string(),
            CType::Int => "int".to_string(),
            CType::Long => "long".to_string(),
            CType::LongLong => "long long".to_string(),
            CType::Float => "float".to_string(),
            CType::Double => "double".to_string(),
            CType::LongDouble => "long double".to_string(),
            CType::SignedChar => "int8_t".to_string(),
            CType::UnsignedChar => "uint8_t".to_string(),
            CType::UnsignedShort => "uint16_t".to_string(),
            CType::UnsignedInt => "uint32_t".to_string(),
            CType::UnsignedLong => "uint32_t".to_string(),
            CType::UnsignedLongLong => "uint64_t".to_string(),
            CType::Pointer(inner) => {
                let inner_str = self.c_type_to_string(inner);
                if matches!(inner.as_ref(), CType::Array(_, _)) {
                    format!("({})*", inner_str)
                } else {
                    format!("{}*", inner_str)
                }
            }
            CType::Array(element, size) => {
                let element_str = self.c_type_to_string(element);
                if let Some(s) = size {
                    format!("{}[{}]", element_str, s)
                } else {
                    format!("{}[]", element_str)
                }
            }
            CType::Struct(name) => format!("struct {}", name),
            CType::Enum(name) => format!("enum {}", name),
            CType::Union(name) => format!("union {}", name),
            CType::Function { params, return_type } => {
                let params_str: Vec<String> = params.iter()
                    .map(|p| self.c_type_to_string(p))
                    .collect();
                format!("{} (*)({})", self.c_type_to_string(return_type), params_str.join(", "))
            }
            CType::Typedef(name) => name.clone(),
            CType::Inline(s) => s.clone(),
        }
    }

    // =============================================================================
    // Utility Methods
    // =============================================================================

    fn write(&mut self, s: &str) {
        self.output.push_str(s);
    }

    fn writeln(&mut self, s: &str) -> Result<(), String> {
        for _ in 0..self.indent {
            self.output.push_str("    ");
        }
        self.output.push_str(s);
        self.output.push('\n');
        Ok(())
    }

    fn indent(&mut self) {
        self.indent += 1;
    }

    fn dedent(&mut self) {
        if self.indent > 0 {
            self.indent -= 1;
        }
    }
}

impl Default for CCodeGen {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Type Registry Implementation
// =============================================================================

impl TypeRegistry {
    fn register_builtins(&mut self) {
        // Integer types
        self.mappings.insert("i8".to_string(), CType::SignedChar);
        self.mappings.insert("u8".to_string(), CType::UnsignedChar);
        self.mappings.insert("i16".to_string(), CType::Short);
        self.mappings.insert("u16".to_string(), CType::UnsignedShort);
        self.mappings.insert("i32".to_string(), CType::Int);
        self.mappings.insert("u32".to_string(), CType::UnsignedInt);
        self.mappings.insert("i64".to_string(), CType::LongLong);
        self.mappings.insert("u64".to_string(), CType::UnsignedLongLong);
        
        // Floating point types
        self.mappings.insert("f32".to_string(), CType::Float);
        self.mappings.insert("f64".to_string(), CType::Double);
        
        // Other types
        self.mappings.insert("bool".to_string(), CType::Bool);
        self.mappings.insert("char".to_string(), CType::Char);
        self.mappings.insert("void".to_string(), CType::Void);
    }

    fn register_struct(&mut self, name: &str, _fields: &[(String, CType)]) {
        self.mappings.insert(name.to_string(), CType::Struct(name.to_string()));
    }

    fn register_enum(&mut self, name: &str) {
        self.mappings.insert(name.to_string(), CType::Enum(name.to_string()));
    }

    fn register_typedef(&mut self, name: &str, c_type: CType) {
        self.mappings.insert(name.to_string(), c_type);
    }
}

// =============================================================================
// Helper Functions
// =============================================================================

fn format_func_decl(func: &CFunction) -> String {
    let mut result = String::new();
    
    if func.is_static {
        result.push_str("static ");
    } else if func.is_extern {
        result.push_str("extern ");
    }
    
    if func.is_inline {
        result.push_str("inline ");
    }
    
    result.push_str(&format_c_type(&func.return_type));
    result.push(' ');
    result.push_str(&func.name);
    result.push('(');
    
    if func.params.is_empty() {
        result.push_str("void");
    } else {
        for (i, (name, c_type)) in func.params.iter().enumerate() {
            if i > 0 {
                result.push_str(", ");
            }
            result.push_str(&format_c_type(c_type));
            result.push(' ');
            result.push_str(name);
        }
    }
    
    result.push(')');
    result
}

fn format_c_type(c_type: &CType) -> String {
    match c_type {
        CType::Void => "void".to_string(),
        CType::Bool => "bool".to_string(),
        CType::Char => "char".to_string(),
        CType::Short => "short".to_string(),
        CType::Int => "int".to_string(),
        CType::Long => "long".to_string(),
        CType::LongLong => "long long".to_string(),
        CType::Float => "float".to_string(),
        CType::Double => "double".to_string(),
        CType::LongDouble => "long double".to_string(),
        CType::SignedChar => "int8_t".to_string(),
        CType::UnsignedChar => "uint8_t".to_string(),
        CType::UnsignedShort => "uint16_t".to_string(),
        CType::UnsignedInt => "uint32_t".to_string(),
        CType::UnsignedLong => "uint32_t".to_string(),
        CType::UnsignedLongLong => "uint64_t".to_string(),
        CType::Pointer(inner) => format!("{}*", format_c_type(inner)),
        CType::Array(element, size) => {
            let element_str = format_c_type(element);
            if let Some(s) = size {
                format!("{}[{}]", element_str, s)
            } else {
                format!("{}[]", element_str)
            }
        }
        CType::Struct(name) => format!("struct {}", name),
        CType::Enum(name) => format!("enum {}", name),
        CType::Union(name) => format!("union {}", name),
        CType::Function { .. } => "/* function pointer */".to_string(),
        CType::Typedef(name) => name.clone(),
        CType::Inline(s) => s.clone(),
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Compile a WClang program to C code
pub fn compile(program: &Program) -> Result<CCodeGenResult, String> {
    let mut gen = CCodeGen::new();
    gen.compile(program)
}

/// Compile with configuration
pub fn compile_with_config(program: &Program, config: &CCodeGenConfig) -> Result<CCodeGenResult, String> {
    let mut gen = CCodeGen::with_config(config);
    gen.compile(program)
}

/// Generate a main wrapper function
pub fn generate_main_wrapper() -> String {
    r#"
// Main wrapper for WClang programs
int main(int argc, char** argv) {
    // Initialize runtime
    wclang_init();
    
    // Run program
    int result = wclang_main(argc, argv);
    
    // Cleanup
    wclang_cleanup();
    
    return result;
}
"#.to_string()
}

// =============================================================================
// CLI Interface
// =============================================================================

pub mod cli {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    
    /// Run C code generation from CLI
    pub fn build(
        input_file: PathBuf,
        output_dir: PathBuf,
        header: bool,
    ) -> Result<(), String> {
        // Read input file
        let source = fs::read_to_string(&input_file)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        
        // Parse
        use crate::frontend::lexer::Lexer;
        use crate::frontend::parser::Parser;
        
        let mut lexer = Lexer::new(&source);
        let tokens = lexer.tokenize()
            .map_err(|e| format!("Lexical error: {}", e))?;
        
        let mut parser = Parser::new(tokens);
        let program = parser.parse()
            .map_err(|e| format!("Parsing error: {}", e))?;
        
        // Configure generation
        let mut config = CCodeGenConfig::default();
        config.output_dir = output_dir.clone();
        config.header_file = header;
        
        // Generate code
        let result = compile_with_config(&program, &config)?;
        
        // Write output files
        let base_name = input_file.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        
        let source_path = output_dir.join(format!("{}.c", base_name));
        fs::write(&source_path, &result.source_code)
            .map_err(|e| format!("Failed to write source: {}", e))?;
        
        println!("Generated C source: {}", source_path.display());
        
        if let Some(header_code) = result.header_code {
            let header_path = output_dir.join(format!("{}.h", base_name));
            fs::write(&header_path, header_code)
                .map_err(|e| format!("Failed to write header: {}", e))?;
            println!("Generated C header: {}", header_path.display());
        }
        
        println!("\nCompilation Summary:");
        println!("  Lines: {}", result.stats.total_lines);
        println!("  Functions: {}", result.stats.total_functions);
        println!("  Structs: {}", result.stats.total_structs);
        println!("  Enums: {}", result.stats.total_enums);
        
        Ok(())
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_type_mapping() {
        let gen = CCodeGen::new();
        
        assert_eq!(gen.wclang_to_c_type("i32"), CType::Int);
        assert_eq!(gen.wclang_to_c_type("f64"), CType::Double);
        assert_eq!(gen.wclang_to_c_type("bool"), CType::Bool);
        assert_eq!(gen.wclang_to_c_type("String"), CType::Pointer(Box::new(CType::Char)));
        assert_eq!(gen.wclang_to_c_type("i32*"), CType::Pointer(Box::new(CType::Int)));
    }

    #[test]
    fn test_c_type_to_string() {
        let gen = CCodeGen::new();
        
        assert_eq!(gen.c_type_to_string(&CType::Int), "int");
        assert_eq!(gen.c_type_to_string(&CType::Double), "double");
        assert_eq!(gen.c_type_to_string(&CType::Bool), "bool");
        assert_eq!(gen.c_type_to_string(&CType::Pointer(Box::new(CType::Int))), "int*");
        assert_eq!(gen.c_type_to_string(&CType::Struct("Point".to_string())), "struct Point");
    }

    #[test]
    fn test_function_declaration() {
        let func = CFunction {
            name: "add".to_string(),
            return_type: CType::Int,
            params: vec![
                ("a".to_string(), CType::Int),
                ("b".to_string(), CType::Int),
            ],
            body: String::new(),
            is_static: false,
            is_inline: false,
            is_extern: false,
        };
        
        let decl = format_func_decl(&func);
        assert_eq!(decl, "int add(int a, int b)");
    }

    #[test]
    fn test_void_function() {
        let func = CFunction {
            name: "print".to_string(),
            return_type: CType::Void,
            params: vec![
                ("msg".to_string(), CType::Pointer(Box::new(CType::Char))),
            ],
            body: String::new(),
            is_static: true,
            is_inline: false,
            is_extern: false,
        };
        
        let decl = format_func_decl(&func);
        assert_eq!(decl, "static void print(char* msg)");
    }
}
