//! JVM Backend module for WClang compiler.
//!
//! This module provides compilation of WClang programs to JVM bytecode,
//! generating standard .class files that can be run on any JVM implementation.
//!
//! # Architecture
//!
//! - `mod.rs` - Main module entry point and compilation driver
//! - `types.rs` - Type mapping between WClang types and JVM types
//! - `class_file.rs` - JVM class file format encoder
//! - `bytecode.rs` - Bytecode instruction definitions and generation

pub mod types;
pub mod class_file;
pub mod bytecode;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use crate::frontend::ast::*;

/// JVM Backend compiler for WClang.
/// Compiles WClang AST to JVM bytecode (.class files).
pub struct JvmBackend {
    /// Output directory for .class files
    output_dir: PathBuf,
    /// Constant pool entries
    constant_pool: Vec<ConstantPoolEntry>,
    /// Current class being compiled
    current_class: Option<ClassInfo>,
    /// Generated class files
    pub generated_classes: Vec<ClassFile>,
    /// Type context for method compilation
    type_context: HashMap<String, String>,
    /// Class name to index mapping
    class_indices: HashMap<String, u16>,
    /// String constant to index mapping
    string_indices: HashMap<String, u16>,
    /// Next constant pool index
    next_cp_index: u16,
    /// Generate debug line numbers
    debug_line_numbers: bool,
    /// Generate local variable table
    debug_local_vars: bool,
}

#[derive(Debug, Clone)]
pub struct ClassInfo {
    pub name: String,
    pub super_class: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<FieldInfo>,
    pub methods: Vec<MethodInfo>,
    pub access_flags: u16,
    pub is_final: bool,
    pub is_abstract: bool,
}

#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub name: String,
    pub descriptor: String,
    pub access_flags: u16,
    pub constant_value: Option<ConstantPoolEntry>,
}

#[derive(Debug, Clone)]
pub struct MethodInfo {
    pub name: String,
    pub descriptor: String,
    pub access_flags: u16,
    pub code: Vec<u8>,
    pub max_stack: u16,
    pub max_locals: u16,
    pub line_numbers: Vec<(u16, u16)>,
    pub local_vars: Vec<LocalVarInfo>,
    pub exceptions: Vec<ExceptionHandler>,
}

#[derive(Debug, Clone)]
pub struct LocalVarInfo {
    pub name: String,
    pub descriptor: String,
    pub start_pc: u16,
    pub length: u16,
    pub index: u16,
}

#[derive(Debug, Clone)]
pub struct ExceptionHandler {
    pub start_pc: u16,
    pub end_pc: u16,
    pub handler_pc: u16,
    pub catch_type: Option<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConstantPoolEntry {
    Utf8(String),
    Integer(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Class { name_index: u16 },
    String { string_index: u16 },
    Fieldref {
        class_index: u16,
        name_and_type_index: u16,
    },
    Methodref {
        class_index: u16,
        name_and_type_index: u16,
    },
    InterfaceMethodref {
        class_index: u16,
        name_and_type_index: u16,
    },
    NameAndType {
        name_index: u16,
        descriptor_index: u16,
    },
    MethodHandle {
        reference_kind: u8,
        reference_index: u16,
    },
    MethodType {
        descriptor_index: u16,
    },
    InvokeDynamic {
        bootstrap_method_attr_index: u16,
        name_and_type_index: u16,
    },
}

#[derive(Debug, Clone)]
pub struct ClassFile {
    pub minor_version: u16,
    pub major_version: u16,
    pub constant_pool: Vec<ConstantPoolEntry>,
    pub access_flags: u16,
    pub this_class: u16,
    pub super_class: u16,
    pub interfaces: Vec<u16>,
    pub fields: Vec<FieldInfo>,
    pub methods: Vec<MethodInfo>,
}

impl ConstantPoolEntry {
    /// Get the tag byte for this entry
    fn tag(&self) -> u8 {
        match self {
            ConstantPoolEntry::Utf8(_) => 1,
            ConstantPoolEntry::Integer(_) => 3,
            ConstantPoolEntry::Float(_) => 4,
            ConstantPoolEntry::Long(_) => 5,
            ConstantPoolEntry::Double(_) => 6,
            ConstantPoolEntry::Class { .. } => 7,
            ConstantPoolEntry::String { .. } => 8,
            ConstantPoolEntry::Fieldref { .. } => 9,
            ConstantPoolEntry::Methodref { .. } => 10,
            ConstantPoolEntry::InterfaceMethodref { .. } => 11,
            ConstantPoolEntry::NameAndType { .. } => 12,
            ConstantPoolEntry::MethodHandle { .. } => 15,
            ConstantPoolEntry::MethodType { .. } => 16,
            ConstantPoolEntry::InvokeDynamic { .. } => 18,
        }
    }

    /// Calculate the size of this entry in the constant pool
    fn size(&self) -> usize {
        match self {
            ConstantPoolEntry::Utf8(s) => 2 + s.len(),
            ConstantPoolEntry::Integer(_) | ConstantPoolEntry::Float(_) => 4,
            ConstantPoolEntry::Long(_) | ConstantPoolEntry::Double(_) => 8,
            ConstantPoolEntry::Class { .. }
            | ConstantPoolEntry::String { .. }
            | ConstantPoolEntry::Fieldref { .. }
            | ConstantPoolEntry::Methodref { .. }
            | ConstantPoolEntry::InterfaceMethodref { .. }
            | ConstantPoolEntry::NameAndType { .. }
            | ConstantPoolEntry::MethodHandle { .. }
            | ConstantPoolEntry::MethodType { .. }
            | ConstantPoolEntry::InvokeDynamic { .. } => 4,
        }
    }
}

impl JvmBackend {
    /// Create a new JVM backend
    pub fn new(output_dir: PathBuf) -> Self {
        JvmBackend {
            output_dir,
            constant_pool: Vec::new(),
            current_class: None,
            generated_classes: Vec::new(),
            type_context: HashMap::new(),
            class_indices: HashMap::new(),
            string_indices: HashMap::new(),
            next_cp_index: 1,
            debug_line_numbers: true,
            debug_local_vars: true,
        }
    }

    /// Compile a WClang program to JVM bytecode
    pub fn compile(&mut self, program: &Program) -> Result<(), String> {
        // Reset state
        self.constant_pool.clear();
        self.class_indices.clear();
        self.string_indices.clear();
        self.next_cp_index = 1;
        
        // Add java/lang/Object to constant pool first
        self.constant_pool.push(ConstantPoolEntry::Utf8("java/lang/Object".to_string()));
        
        // Process top-level declarations
        for item in &program.statements {
            match &item.node {
                BlockItem::Decl(decl) => {
                    self.compile_decl(decl)?;
                }
                BlockItem::Stmt(stmt) => {
                    self.compile_top_level_stmt(stmt)?;
                }
                BlockItem::Expr(_) => {}
            }
        }
        
        // If no classes generated, create a default main class
        if self.generated_classes.is_empty() {
            self.generate_default_main_class(program)?;
        }
        
        // Write all generated class files
        for class_file in &self.generated_classes {
            self.write_class_file(class_file)?;
        }
        
        Ok(())
    }

    fn compile_decl(&mut self, decl: &Decl) -> Result<(), String> {
        match decl {
            Decl::Class(class_decl) => {
                self.compile_class(class_decl)?;
            }
            Decl::Struct(struct_decl) => {
                self.compile_struct(struct_decl)?;
            }
            Decl::Func(func_decl) => {
                // Standalone functions - generate as methods in a class
                let class_name = func_decl.name.clone().unwrap_or_else(|| "Main".to_string());
                self.compile_function_to_class(&class_name, func_decl)?;
            }
            Decl::Impl(impl_decl) => {
                self.compile_impl(impl_decl)?;
            }
            Decl::Enum(enum_decl) => {
                self.compile_enum(enum_decl)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn compile_top_level_stmt(&mut self, stmt: &Stmt) -> Result<(), String> {
        match stmt {
            Stmt::VarDecl { name, type_ann, value, .. } => {
                // Generate a static field for top-level variable
                if let Some(class_file) = self.generated_classes.first_mut() {
                    let descriptor = type_ann.as_deref()
                        .map(types::wclang_to_jvm)
                        .unwrap_or_else(|| "I".to_string());
                    
                    class_file.fields.push(FieldInfo {
                        name: name.clone(),
                        descriptor,
                        access_flags: 0x0008, // ACC_STATIC
                        constant_value: None,
                    });
                }
            }
            Stmt::ExprStmt(expr) => {
                // Top-level expression - compile as statement in main
                let _ = expr;
            }
            _ => {}
        }
        Ok(())
    }

    fn compile_class(&mut self, class_decl: &ClassDecl) -> Result<(), String> {
        let class_name = class_decl.name.replace('.', "/");
        let super_class = class_decl.base.clone()
            .map(|b| b.replace('.', "/"))
            .unwrap_or_else(|| "java/lang/Object".to_string());
        
        let mut class_info = ClassInfo {
            name: class_name.clone(),
            super_class: Some(super_class),
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            access_flags: 0x0001, // ACC_PUBLIC
            is_final: false,
            is_abstract: false,
        };
        
        // Process class body
        for item in &class_decl.body.statements {
            match &item.node {
                BlockItem::Decl(decl) => {
                    match decl {
                        Decl::Func(func) => {
                            let method = self.compile_method(&class_name, func, false)?;
                            class_info.methods.push(method);
                        }
                        Decl::Struct(inner_struct) => {
                            // Compile nested struct as separate class
                            self.compile_struct(inner_struct)?;
                        }
                        _ => {}
                    }
                }
                BlockItem::Stmt(_) => {}
                BlockItem::Expr(_) => {}
            }
        }
        
        // Generate default constructor if no constructors
        if !class_info.methods.iter().any(|m| m.name == "<init>") {
            let constructor = self.generate_constructor(&class_name)?;
            class_info.methods.insert(0, constructor);
        }
        
        // Convert to class file
        let class_file = self.create_class_file(&class_info)?;
        self.generated_classes.push(class_file);
        
        Ok(())
    }

    fn compile_struct(&mut self, struct_decl: &StructDecl) -> Result<(), String> {
        let class_name = struct_decl.name.replace('.', "/");
        
        let mut class_info = ClassInfo {
            name: class_name.clone(),
            super_class: Some("java/lang/Object".to_string()),
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            access_flags: 0x0000,
            is_final: true,
            is_abstract: false,
        };
        
        // Add fields from struct
        for (field_name, field_type) in &struct_decl.fields {
            let jvm_type = types::wclang_to_jvm(field_type);
            class_info.fields.push(FieldInfo {
                name: field_name.clone(),
                descriptor: jvm_type,
                access_flags: 0x0001, // ACC_PUBLIC
                constant_value: None,
            });
        }
        
        // Generate constructor
        let constructor = self.generate_struct_constructor(&class_name, &struct_decl.fields)?;
        class_info.methods.push(constructor);
        
        // Generate getters and setters
        for (field_name, field_type) in &struct_decl.fields {
            let jvm_type = types::wclang_to_jvm(field_type);
            
            // Getter
            let getter_code = self.generate_getter_code(&jvm_type);
            class_info.methods.push(MethodInfo {
                name: field_name.clone(),
                descriptor: format!("(){}", jvm_type),
                access_flags: 0x0001, // ACC_PUBLIC
                code: getter_code,
                max_stack: 1,
                max_locals: 1,
                line_numbers: vec![(0, 1)],
                local_vars: Vec::new(),
                exceptions: Vec::new(),
            });
            
            // Setter
            let setter_code = self.generate_setter_code(&jvm_type);
            class_info.methods.push(MethodInfo {
                name: format!("set_{}", field_name),
                descriptor: format!("({})V", jvm_type),
                access_flags: 0x0001,
                code: setter_code,
                max_stack: 2,
                max_locals: 2,
                line_numbers: vec![(0, 1)],
                local_vars: Vec::new(),
                exceptions: Vec::new(),
            });
        }
        
        let class_file = self.create_class_file(&class_info)?;
        self.generated_classes.push(class_file);
        
        Ok(())
    }

    fn compile_enum(&mut self, enum_decl: &EnumDecl) -> Result<(), String> {
        let class_name = enum_decl.name.replace('.', "/");
        
        let mut class_info = ClassInfo {
            name: class_name.clone(),
            super_class: Some("java/lang/Enum".to_string()),
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            access_flags: 0x4031, // ACC_PUBLIC | ACC_FINAL | ACC_SUPER
            is_final: true,
            is_abstract: false,
        };
        
        // Add static fields for each variant
        for (i, variant) in enum_decl.variants.iter().enumerate() {
            let ordinal = i as i32;
            class_info.fields.push(FieldInfo {
                name: variant.name.clone(),
                descriptor: format!("L{};", class_name),
                access_flags: 0x0019, // ACC_PUBLIC | ACC_STATIC | ACC_FINAL
                constant_value: None,
            });
        }
        
        // Generate private constructor
        let constructor = self.generate_enum_constructor(enum_decl.variants.len())?;
        class_info.methods.push(constructor);
        
        let class_file = self.create_class_file(&class_info)?;
        self.generated_classes.push(class_file);
        
        Ok(())
    }

    fn compile_impl(&mut self, impl_decl: &ImplDecl) -> Result<(), String> {
        // Find or create the target class
        let target_class = impl_decl.target_type.replace('.', "/");
        
        for func in &impl_decl.methods {
            self.compile_function_to_class(&target_class, func)?;
        }
        
        Ok(())
    }

    fn compile_function_to_class(&mut self, class_name: &str, func_decl: &FuncDecl) -> Result<(), String> {
        let method = self.compile_method(class_name, func_decl, func_decl.noalloc)?;
        
        // Find or create class file for this class
        let class_file = self.generated_classes.iter_mut()
            .find(|cf| {
                // Find by class name in constant pool
                for entry in &cf.constant_pool {
                    if let ConstantPoolEntry::Utf8(s) = entry {
                        if s == class_name {
                            return true;
                        }
                    }
                }
                false
            });
        
        if let Some(cf) = class_file {
            cf.methods.push(method);
        } else {
            // Create new class for this function
            let mut class_info = ClassInfo {
                name: class_name.to_string(),
                super_class: Some("java/lang/Object".to_string()),
                interfaces: Vec::new(),
                fields: Vec::new(),
                methods: vec![method],
                access_flags: 0x0001,
                is_final: false,
                is_abstract: false,
            };
            
            // Generate main method if this is the main class
            if class_name.ends_with("Main") || class_name == "Main" {
                let main_method = self.generate_main_wrapper()?;
                class_info.methods.push(main_method);
            }
            
            let class_file = self.create_class_file(&class_info)?;
            self.generated_classes.push(class_file);
        }
        
        Ok(())
    }

    fn compile_method(&mut self, class_name: &str, func_decl: &FuncDecl, is_static: bool) -> Result<MethodInfo, String> {
        let method_name = func_decl.name.clone().unwrap_or_else(|| "<init>".to_string());
        
        // Build method descriptor
        let param_types: Vec<String> = func_decl.params.iter()
            .filter_map(|p| p.type_ann.clone())
            .collect();
        
        let param_descriptors: Vec<String> = param_types.iter()
            .map(|t| types::wclang_to_jvm(t))
            .collect();
        
        let return_type = func_decl.return_type.clone()
            .map(|t| types::wclang_to_jvm(&t))
            .unwrap_or_else(|| "V".to_string());
        
        let descriptor = format!("({}){}", param_descriptors.join(""), return_type);
        
        // Create code generator
        let mut code_gen = bytecode::CodeGenerator::new();
        
        // Local variable mapping
        let mut local_vars: HashMap<String, usize> = HashMap::new();
        let mut next_local = 0usize;
        
        // Add 'this' for instance methods
        if !is_static && method_name != "<init>" {
            local_vars.insert("this".to_string(), next_local);
            next_local += 1;
        }
        
        // Add parameters as local variables
        for param in &func_decl.params {
            local_vars.insert(param.name.clone(), next_local);
            // Track slot increment based on type
            if let Some(type_ann) = &param.type_ann {
                let jvm_type = types::wclang_to_jvm(type_ann);
                if jvm_type == "J" || jvm_type == "D" {
                    next_local += 2;
                } else {
                    next_local += 1;
                }
            } else {
                next_local += 1;
            }
        }
        
        // Generate bytecode for function body
        for item in &func_decl.body.statements {
            match &item.node {
                BlockItem::Stmt(stmt) => {
                    self.compile_statement_to_code(stmt, &mut code_gen, &local_vars)?;
                }
                BlockItem::Expr(expr) => {
                    self.compile_expression_to_code(expr, &mut code_gen, &local_vars)?;
                    code_gen.add(bytecode::opcodes::POP); // Discard result
                }
                BlockItem::Decl(_) => {}
            }
        }
        
        // Add return instruction
        if return_type == "V" {
            code_gen.add(bytecode::opcodes::RETURN);
        } else {
            let return_op = bytecode::get_return_instruction(&return_type);
            code_gen.add(return_op);
        }
        
        // Calculate max stack (simplified)
        let max_stack = 4u16.max(code_gen.get_max_stack() as u16);
        let max_locals = next_local as u16;
        
        Ok(MethodInfo {
            name: method_name,
            descriptor,
            access_flags: if is_static { 0x0008 } else { 0x0001 }, // ACC_STATIC or ACC_PUBLIC
            code: code_gen.finish(),
            max_stack,
            max_locals,
            line_numbers: vec![(0, 1)],
            local_vars: Vec::new(),
            exceptions: Vec::new(),
        })
    }

    fn compile_statement_to_code(
        &self,
        stmt: &Stmt,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        match stmt {
            Stmt::VarDecl { name, type_ann, value, .. } => {
                // Compile value
                self.compile_expression_to_code(value, code_gen, local_vars)?;
                
                // Get type
                let type_str = type_ann.as_deref().unwrap_or("I");
                let jvm_type = types::wclang_to_jvm(type_str);
                
                // Store in local variable
                let slot = local_vars.get(name)
                    .copied()
                    .unwrap_or_else(|| local_vars.len());
                
                let store_op = bytecode::get_store_instruction(slot as u8, &jvm_type);
                code_gen.add(store_op);
                
                if slot > 255 {
                    // Need wide instruction
                    code_gen.add(bytecode::opcodes::WIDE);
                    code_gen.add(store_op);
                    code_gen.add_2byte(slot as u16);
                }
            }
            Stmt::Return(expr) => {
                if let Some(e) = expr {
                    self.compile_expression_to_code(e, code_gen, local_vars)?;
                }
                code_gen.add(bytecode::opcodes::RETURN);
            }
            Stmt::ExprStmt(expr) => {
                self.compile_expression_to_code(expr, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::POP);
            }
            Stmt::If { cond, then_branch, else_branch } => {
                self.compile_if_statement(cond, then_branch, else_branch.as_ref(), code_gen, local_vars)?;
            }
            Stmt::While { cond, body } => {
                self.compile_while_statement(cond, body, code_gen, local_vars)?;
            }
            Stmt::ForIn { var_name, iterable, body } => {
                self.compile_for_in_statement(var_name, iterable, body, code_gen, local_vars)?;
            }
            _ => {
                // Other statements - emit NOP
                code_gen.add(bytecode::opcodes::NOP);
            }
        }
        Ok(())
    }

    fn compile_if_statement(
        &self,
        cond: &Expr,
        then_branch: &Block,
        else_branch: Option<&Block>,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        // Compile condition
        self.compile_expression_to_code(cond, code_gen, local_vars)?;
        
        // Jump to else if condition is false
        let cond_jump_pos = code_gen.current_pos();
        code_gen.add(bytecode::opcodes::IFEQ);
        code_gen.add_2byte(0); // Placeholder offset
        
        // Compile then branch
        for item in &then_branch.statements {
            if let BlockItem::Stmt(s) = &item.node {
                self.compile_statement_to_code(s, code_gen, local_vars)?;
            }
        }
        
        // Jump over else branch
        let else_jump_pos = code_gen.current_pos();
        code_gen.add(bytecode::opcodes::GOTO);
        code_gen.add_2byte(0); // Placeholder
        
        // Patch condition jump
        let else_start = code_gen.current_pos();
        let cond_offset = else_start as i16 - cond_jump_pos as i16;
        code_gen.patch_2byte(cond_jump_pos + 1, cond_offset as u16);
        
        // Compile else branch
        if let Some(else_b) = else_branch {
            for item in &else_b.statements {
                if let BlockItem::Stmt(s) = &item.node {
                    self.compile_statement_to_code(s, code_gen, local_vars)?;
                }
            }
        }
        
        // Patch else jump
        let end_pos = code_gen.current_pos();
        let else_offset = end_pos as i16 - else_start as i16;
        code_gen.patch_2byte(else_jump_pos + 1, else_offset as u16);
        
        Ok(())
    }

    fn compile_while_statement(
        &self,
        cond: &Expr,
        body: &Block,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        let loop_start = code_gen.current_pos();
        
        // Compile condition
        self.compile_expression_to_code(cond, code_gen, local_vars)?;
        
        // Jump out if condition is false
        let cond_jump = code_gen.current_pos();
        code_gen.add(bytecode::opcodes::IFEQ);
        code_gen.add_2byte(0);
        
        // Compile body
        for item in &body.statements {
            if let BlockItem::Stmt(s) = &item.node {
                self.compile_statement_to_code(s, code_gen, local_vars)?;
            }
        }
        
        // Jump back to condition
        code_gen.add(bytecode::opcodes::GOTO);
        let back_offset = loop_start as i16 - code_gen.current_pos() as i16 - 2;
        code_gen.add_2byte(back_offset as u16);
        
        // Patch condition jump to exit
        let exit_pos = code_gen.current_pos();
        let exit_offset = exit_pos as i16 - cond_jump as i16 + 2;
        code_gen.patch_2byte(cond_jump + 1, exit_offset as u16);
        
        Ok(())
    }

    fn compile_for_in_statement(
        &self,
        var_name: &str,
        iterable: &Expr,
        body: &Block,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        // Simplified for-in: iterate over range
        let loop_start = code_gen.current_pos();
        
        // Initialize counter (load 0)
        code_gen.add(bytecode::opcodes::ICONST_0);
        
        let counter_slot = local_vars.len();
        
        // Store counter
        code_gen.add(bytecode::opcodes::ISTORE);
        code_gen.add(counter_slot as u8);
        
        // Condition check
        let cond_pos = code_gen.current_pos();
        
        // Load counter
        code_gen.add(bytecode::opcodes::ILOAD);
        code_gen.add(counter_slot as u8);
        
        // Compare with limit
        self.compile_expression_to_code(iterable, code_gen, local_vars)?;
        
        // Jump out if counter >= limit
        code_gen.add(bytecode::opcodes::IF_ICMPGE);
        code_gen.add_2byte(0);
        
        // Load loop variable
        let var_slot = local_vars.get(var_name)
            .copied()
            .unwrap_or(counter_slot + 1);
        code_gen.add(bytecode::opcodes::ILOAD);
        code_gen.add(counter_slot as u8);
        code_gen.add(bytecode::opcodes::ISTORE);
        code_gen.add(var_slot as u8);
        
        // Compile body
        for item in &body.statements {
            if let BlockItem::Stmt(s) = &item.node {
                self.compile_statement_to_code(s, code_gen, local_vars)?;
            }
        }
        
        // Increment counter
        code_gen.add(bytecode::opcodes::ILOAD);
        code_gen.add(counter_slot as u8);
        code_gen.add(bytecode::opcodes::ICONST_1);
        code_gen.add(bytecode::opcodes::IADD);
        code_gen.add(bytecode::opcodes::ISTORE);
        code_gen.add(counter_slot as u8);
        
        // Jump back
        code_gen.add(bytecode::opcodes::GOTO);
        let back_offset = cond_pos as i16 - code_gen.current_pos() as i16 - 2;
        code_gen.add_2byte(back_offset as u16);
        
        // Exit point
        let exit_pos = code_gen.current_pos();
        let exit_offset = exit_pos as i16 - cond_pos as i16 + 2;
        code_gen.patch_2byte(cond_pos + 3, exit_offset as u16);
        
        Ok(())
    }

    fn compile_expression_to_code(
        &self,
        expr: &Expr,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        match expr {
            Expr::Literal(lit) => {
                self.compile_literal(lit, code_gen)?;
            }
            Expr::Identifier(name) => {
                if let Some(&slot) = local_vars.get(name) {
                    let load_op = bytecode::get_load_instruction(slot as u8, "I");
                    code_gen.add(load_op);
                    
                    if slot > 255 {
                        code_gen.add(bytecode::opcodes::WIDE);
                        code_gen.add(load_op);
                        code_gen.add_2byte(slot as u16);
                    }
                } else {
                    // Global or field access
                    code_gen.add(bytecode::opcodes::ACONST_NULL);
                }
            }
            Expr::BinaryOp(left, op, right) => {
                self.compile_binary_op(left, op, right, code_gen, local_vars)?;
            }
            Expr::UnaryOp(op, operand) => {
                self.compile_unary_op(op, operand, code_gen, local_vars)?;
            }
            Expr::Call { callee, args, .. } => {
                self.compile_call(callee, args, code_gen, local_vars)?;
            }
            Expr::Assignment(target, _, value) => {
                // Compile value first
                self.compile_expression_to_code(value, code_gen, local_vars)?;
                
                // Store to target
                if let Expr::Identifier(name) = target.as_ref() {
                    if let Some(&slot) = local_vars.get(name) {
                        code_gen.add(bytecode::istore(slot as u8));
                    }
                }
            }
            Expr::New { type_name, args } => {
                self.compile_new_object(type_name, args, code_gen, local_vars)?;
            }
            Expr::MemberAccess { obj, member, .. } => {
                self.compile_member_access(obj, member, code_gen, local_vars)?;
            }
            Expr::IndexAccess { obj, index } => {
                self.compile_index_access(obj, index, code_gen, local_vars)?;
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                self.compile_ternary(cond, then_expr, else_expr, code_gen, local_vars)?;
            }
            _ => {
                // Other expressions - emit null
                code_gen.add(bytecode::opcodes::ACONST_NULL);
            }
        }
        Ok(())
    }

    fn compile_literal(&self, lit: &Lit, code_gen: &mut bytecode::CodeGenerator) -> Result<(), String> {
        match lit {
            Lit::Int(n) => {
                let code = bytecode::load_integer(*n as i32);
                code_gen.extend(code);
            }
            Lit::Float(f) => {
                let code = bytecode::load_float(*f as f32);
                code_gen.extend(code);
            }
            Lit::String(s) => {
                // Would need string constant pool entry
                code_gen.add(bytecode::opcodes::ACONST_NULL);
            }
            Lit::Bool(b) => {
                if *b {
                    code_gen.add(bytecode::opcodes::ICONST_1);
                } else {
                    code_gen.add(bytecode::opcodes::ICONST_0);
                }
            }
            Lit::Null => {
                code_gen.add(bytecode::opcodes::ACONST_NULL);
            }
            Lit::Array(exprs) => {
                // Create array with elements
                code_gen.extend(bytecode::load_integer(exprs.len() as i32));
                code_gen.add(bytecode::opcodes::ICONST_1);
                code_gen.add(bytecode::opcodes::NEWARRAY);
                code_gen.add(10); // T_INT
                
                for (i, elem) in exprs.iter().enumerate() {
                    code_gen.add(bytecode::opcodes::DUP);
                    code_gen.extend(bytecode::load_integer(i as i32));
                    self.compile_expression_to_code(elem, code_gen, &HashMap::new())?;
                    code_gen.add(bytecode::opcodes::IASTORE);
                }
            }
            Lit::Map(_) => {
                code_gen.add(bytecode::opcodes::ACONST_NULL);
            }
        }
        Ok(())
    }

    fn compile_binary_op(
        &self,
        left: &Expr,
        op: &str,
        right: &Expr,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        match op {
            "+" => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::IADD);
            }
            "-" => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::ISUB);
            }
            "*" => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::IMUL);
            }
            "/" => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::IDIV);
            }
            "%" => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::IREM);
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
                
                let jump_op = match op {
                    "==" => bytecode::opcodes::IF_ICMPEQ,
                    "!=" => bytecode::opcodes::IF_ICMPNE,
                    "<" => bytecode::opcodes::IF_ICMPLT,
                    "<=" => bytecode::opcodes::IF_ICMPLE,
                    ">" => bytecode::opcodes::IF_ICMPGT,
                    ">=" => bytecode::opcodes::IF_ICMPGE,
                    _ => bytecode::opcodes::IF_ICMPEQ,
                };
                
                // Compare and set result
                code_gen.add(jump_op);
                code_gen.add_2byte(8); // Skip to else
                code_gen.add(bytecode::opcodes::ICONST_1);
                code_gen.add(bytecode::opcodes::GOTO);
                code_gen.add_2byte(5); // Skip else
                code_gen.add(bytecode::opcodes::ICONST_0);
            }
            "&&" => {
                // Short-circuit AND
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::IFEQ);
                code_gen.add_2byte(6); // Skip if false
                self.compile_expression_to_code(right, code_gen, local_vars)?;
            }
            "||" => {
                // Short-circuit OR
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                code_gen.add(bytecode::opcodes::IFNE);
                code_gen.add_2byte(6); // Skip if true
                self.compile_expression_to_code(right, code_gen, local_vars)?;
            }
            _ => {
                self.compile_expression_to_code(left, code_gen, local_vars)?;
                self.compile_expression_to_code(right, code_gen, local_vars)?;
            }
        }
        Ok(())
    }

    fn compile_unary_op(
        &self,
        op: &str,
        operand: &Expr,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        self.compile_expression_to_code(operand, code_gen, local_vars)?;
        
        match op {
            "-" => {
                code_gen.add(bytecode::opcodes::INEG);
            }
            "!" => {
                // Boolean not: x ^ 1
                code_gen.add(bytecode::opcodes::ICONST_1);
                code_gen.add(bytecode::opcodes::IXOR);
            }
            _ => {}
        }
        Ok(())
    }

    fn compile_call(
        &self,
        callee: &Expr,
        args: &[Expr],
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        // Load object reference if method call
        match callee {
            Expr::Identifier(_) => {
                // Static call - no object needed
            }
            _ => {
                self.compile_expression_to_code(callee, code_gen, local_vars)?;
            }
        }
        
        // Load arguments
        for arg in args {
            self.compile_expression_to_code(arg, code_gen, local_vars)?;
        }
        
        // INVOKEVIRTUAL (placeholder)
        code_gen.add(bytecode::opcodes::INVOKEVIRTUAL);
        code_gen.add_2byte(0); // Method ref index placeholder
        
        Ok(())
    }

    fn compile_new_object(
        &self,
        type_name: &str,
        args: &[Expr],
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        // NEW
        code_gen.add(bytecode::opcodes::NEW);
        code_gen.add_2byte(0); // Class index placeholder
        code_gen.add(bytecode::opcodes::DUP);
        
        // Load constructor arguments
        for arg in args {
            self.compile_expression_to_code(arg, code_gen, local_vars)?;
        }
        
        // INVOKESPECIAL
        code_gen.add(bytecode::opcodes::INVOKESPECIAL);
        code_gen.add_2byte(0); // Constructor method ref placeholder
        
        Ok(())
    }

    fn compile_member_access(
        &self,
        obj: &Expr,
        member: &str,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        self.compile_expression_to_code(obj, code_gen, local_vars)?;
        
        // GETFIELD
        code_gen.add(bytecode::opcodes::GETFIELD);
        code_gen.add_2byte(0); // Field ref placeholder
        
        Ok(())
    }

    fn compile_index_access(
        &self,
        obj: &Expr,
        index: &Expr,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        self.compile_expression_to_code(obj, code_gen, local_vars)?;
        self.compile_expression_to_code(index, code_gen, local_vars)?;
        code_gen.add(bytecode::opcodes::AALOAD);
        
        Ok(())
    }

    fn compile_ternary(
        &self,
        cond: &Expr,
        then_expr: &Expr,
        else_expr: &Expr,
        code_gen: &mut bytecode::CodeGenerator,
        local_vars: &HashMap<String, usize>,
    ) -> Result<(), String> {
        self.compile_expression_to_code(cond, code_gen, local_vars)?;
        
        let else_jump = code_gen.current_pos();
        code_gen.add(bytecode::opcodes::IFEQ);
        code_gen.add_2byte(0); // Placeholder
        
        self.compile_expression_to_code(then_expr, code_gen, local_vars)?;
        
        let end_jump = code_gen.current_pos();
        code_gen.add(bytecode::opcodes::GOTO);
        code_gen.add_2byte(0); // Placeholder
        
        let else_start = code_gen.current_pos();
        self.compile_expression_to_code(else_expr, code_gen, local_vars)?;
        
        let end_pos = code_gen.current_pos();
        code_gen.patch_2byte(else_jump + 1, (else_start - else_jump) as u16);
        code_gen.patch_2byte(end_jump + 1, (end_pos - end_jump) as u16);
        
        Ok(())
    }

    fn create_class_file(&self, class_info: &ClassInfo) -> Result<ClassFile, String> {
        let mut constant_pool = Vec::new();
        
        // Track UTF8 indices
        let mut utf8_indices: HashMap<String, usize> = HashMap::new();
        
        // Add Utf8 entries first
        let _ = self.add_utf8_to_pool("java/lang/Object".to_string(), &mut constant_pool, &mut utf8_indices);
        
        // Add class name
        let this_class_idx = self.add_class_entry(&class_info.name, &mut constant_pool, &mut utf8_indices)?;
        
        // Add super class
        let super_class_name = class_info.super_class.as_deref().unwrap_or("java/lang/Object");
        let super_class_idx = self.add_class_entry(super_class_name, &mut constant_pool, &mut utf8_indices)?;
        
        // Build method/field references
        let mut method_indices: HashMap<String, u16> = HashMap::new();
        for method in &class_info.methods {
            let descriptor_key = format!("{}:{}", method.name, method.descriptor);
            let name_idx = self.add_utf8_to_pool(method.name.clone(), &mut constant_pool, &mut utf8_indices)? as u16;
            let desc_idx = self.add_utf8_to_pool(method.descriptor.clone(), &mut constant_pool, &mut utf8_indices)? as u16;
            
            let nat_idx = constant_pool.len();
            constant_pool.push(ConstantPoolEntry::NameAndType {
                name_index: name_idx,
                descriptor_index: desc_idx,
            });
            
            let method_ref_idx = constant_pool.len();
            constant_pool.push(ConstantPoolEntry::Methodref {
                class_index: this_class_idx,
                name_and_type_index: nat_idx as u16,
            });
            
            method_indices.insert(descriptor_key, method_ref_idx as u16);
        }
        
        let access_flags = class_info.access_flags
            | if class_info.is_final { 0x0010 } else { 0 }
            | if class_info.is_abstract { 0x0400 } else { 0 };
        
        Ok(ClassFile {
            minor_version: 0,
            major_version: 52, // Java 8
            constant_pool,
            access_flags,
            this_class: this_class_idx,
            super_class: super_class_idx,
            interfaces: Vec::new(),
            fields: class_info.fields.clone(),
            methods: class_info.methods.clone(),
        })
    }

    fn add_utf8_to_pool(
        &self,
        s: String,
        pool: &mut Vec<ConstantPoolEntry>,
        utf8_indices: &mut HashMap<String, usize>,
    ) -> Result<usize, String> {
        if let Some(&idx) = utf8_indices.get(&s) {
            return Ok(idx);
        }
        
        let idx = pool.len() + 1;
        utf8_indices.insert(s.clone(), idx);
        pool.push(ConstantPoolEntry::Utf8(s));
        Ok(idx)
    }

    fn add_class_entry(
        &self,
        class_name: &str,
        pool: &mut Vec<ConstantPoolEntry>,
        utf8_indices: &mut HashMap<String, usize>,
    ) -> Result<u16, String> {
        let name_idx = self.add_utf8_to_pool(class_name.to_string(), pool, utf8_indices)? as u16;
        
        let class_idx = pool.len() + 1;
        pool.push(ConstantPoolEntry::Class { name_index: name_idx });
        
        Ok(class_idx as u16)
    }

    fn generate_constructor(&self, class_name: &str) -> Result<MethodInfo, String> {
        let mut code = Vec::new();
        
        // ALOAD_0 (this)
        code.push(bytecode::opcodes::ALOAD_0);
        
        // INVOKESPECIAL java/lang/Object/<init>()V
        code.push(bytecode::opcodes::INVOKESPECIAL);
        code.extend(vec![0x00, 0x01]); // Object.<init>
        
        // RETURN
        code.push(bytecode::opcodes::RETURN);
        
        Ok(MethodInfo {
            name: "<init>".to_string(),
            descriptor: "()V".to_string(),
            access_flags: 0x0001, // ACC_PUBLIC
            code,
            max_stack: 1,
            max_locals: 1,
            line_numbers: vec![(0, 1)],
            local_vars: Vec::new(),
            exceptions: Vec::new(),
        })
    }

    fn generate_struct_constructor(&self, class_name: &str, fields: &[(String, String)]) -> Result<MethodInfo, String> {
        let mut code = Vec::new();
        
        // ALOAD_0
        code.push(bytecode::opcodes::ALOAD_0);
        
        // INVOKESPECIAL Object/<init>()
        code.push(bytecode::opcodes::INVOKESPECIAL);
        code.extend(vec![0x00, 0x01]);
        
        // Initialize fields to default values
        for (field_name, field_type) in fields {
            // ALOAD_0
            code.push(bytecode::opcodes::ALOAD_0);
            
            // Load default value based on type
            let jvm_type = types::wclang_to_jvm(field_type);
            match jvm_type.as_str() {
                "I" | "Z" | "B" | "C" | "S" => {
                    code.push(bytecode::opcodes::ICONST_0);
                }
                "J" => {
                    code.push(bytecode::opcodes::LCONST_0);
                }
                "F" => {
                    code.push(bytecode::opcodes::FCONST_0);
                }
                "D" => {
                    code.push(bytecode::opcodes::DCONST_0);
                }
                _ => {
                    code.push(bytecode::opcodes::ACONST_NULL);
                }
            }
            
            // PUTFIELD (placeholder)
            code.extend(vec![bytecode::opcodes::PUTFIELD, 0x00, 0x00]);
        }
        
        // RETURN
        code.push(bytecode::opcodes::RETURN);
        
        Ok(MethodInfo {
            name: "<init>".to_string(),
            descriptor: "()V".to_string(),
            access_flags: 0x0001,
            code,
            max_stack: 2,
            max_locals: 1,
            line_numbers: vec![(0, 1)],
            local_vars: Vec::new(),
            exceptions: Vec::new(),
        })
    }

    fn generate_enum_constructor(&self, variant_count: usize) -> Result<MethodInfo, String> {
        let mut code = Vec::new();
        
        // ALOAD_0
        code.push(bytecode::opcodes::ALOAD_0);
        
        // Load String name and int ordinal
        code.push(bytecode::opcodes::ALOAD_1);
        code.push(bytecode::opcodes::ILOAD_2);
        
        // INVOKESPECIAL Enum.<init>(String, int)
        code.push(bytecode::opcodes::INVOKESPECIAL);
        code.extend(vec![0x00, 0x02]); // Enum.<init>
        
        // RETURN
        code.push(bytecode::opcodes::RETURN);
        
        Ok(MethodInfo {
            name: "<init>".to_string(),
            descriptor: "(Ljava/lang/String;I)V".to_string(),
            access_flags: 0x0002, // ACC_PRIVATE
            code,
            max_stack: 2,
            max_locals: 3,
            line_numbers: vec![(0, 1)],
            local_vars: Vec::new(),
            exceptions: Vec::new(),
        })
    }

    fn generate_getter_code(&self, field_type: &str) -> Vec<u8> {
        let mut code = Vec::new();
        
        // ALOAD_0 (this)
        code.push(bytecode::opcodes::ALOAD_0);
        
        // GETFIELD (placeholder)
        code.push(bytecode::opcodes::GETFIELD);
        code.push(0x00);
        code.push(0x00);
        
        // Return value
        match field_type {
            "I" | "Z" | "B" | "C" | "S" => code.push(bytecode::opcodes::IRETURN),
            "J" => code.push(bytecode::opcodes::LRETURN),
            "F" => code.push(bytecode::opcodes::FRETURN),
            "D" => code.push(bytecode::opcodes::DRETURN),
            _ => code.push(bytecode::opcodes::ARETURN),
        }
        
        code
    }

    fn generate_setter_code(&self, field_type: &str) -> Vec<u8> {
        let mut code = Vec::new();
        
        // ALOAD_0 (this)
        code.push(bytecode::opcodes::ALOAD_0);
        
        // Load parameter based on type
        match field_type {
            "I" | "Z" | "B" | "C" | "S" => code.push(bytecode::opcodes::ILOAD_1),
            "J" => code.push(bytecode::opcodes::LLOAD_1),
            "F" => code.push(bytecode::opcodes::FLOAD_1),
            "D" => code.push(bytecode::opcodes::DLOAD_1),
            _ => code.push(bytecode::opcodes::ALOAD_1),
        }
        
        // PUTFIELD (placeholder)
        code.push(bytecode::opcodes::PUTFIELD);
        code.push(0x00);
        code.push(0x00);
        
        // RETURN
        code.push(bytecode::opcodes::RETURN);
        
        code
    }

    fn generate_main_wrapper(&self) -> Result<MethodInfo, String> {
        let mut code = Vec::new();
        
        // Get System.out
        code.push(bytecode::opcodes::GETSTATIC);
        code.extend(vec![0x00, 0x03]); // System.out
        
        // Push message
        code.push(bytecode::opcodes::LDC);
        code.push(0x04); // String index
        
        // INVOKEVIRTUAL PrintStream.println(String)
        code.push(bytecode::opcodes::INVOKEVIRTUAL);
        code.extend(vec![0x00, 0x05]);
        
        // RETURN
        code.push(bytecode::opcodes::RETURN);
        
        Ok(MethodInfo {
            name: "main".to_string(),
            descriptor: "([Ljava/lang/String;)V".to_string(),
            access_flags: 0x0009, // ACC_PUBLIC | ACC_STATIC
            code,
            max_stack: 2,
            max_locals: 1,
            line_numbers: vec![(0, 1)],
            local_vars: vec![LocalVarInfo {
                name: "args".to_string(),
                descriptor: "[Ljava/lang/String;".to_string(),
                start_pc: 0,
                length: 0,
                index: 0,
            }],
            exceptions: Vec::new(),
        })
    }

    fn generate_default_main_class(&mut self, program: &Program) -> Result<(), String> {
        let mut class_info = ClassInfo {
            name: "Main".to_string(),
            super_class: Some("java/lang/Object".to_string()),
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            access_flags: 0x0031, // ACC_PUBLIC | ACC_SUPER
            is_final: false,
            is_abstract: false,
        };
        
        // Generate main method
        let mut main_code = bytecode::CodeGenerator::new();
        
        for item in &program.statements {
            match &item.node {
                BlockItem::Stmt(stmt) => {
                    self.compile_statement_to_code(stmt, &mut main_code, &HashMap::new())?;
                }
                BlockItem::Expr(expr) => {
                    self.compile_expression_to_code(expr, &mut main_code, &HashMap::new())?;
                    main_code.add(bytecode::opcodes::POP);
                }
                BlockItem::Decl(_) => {}
            }
        }
        
        main_code.add(bytecode::opcodes::RETURN);
        
        let main_method = MethodInfo {
            name: "main".to_string(),
            descriptor: "([Ljava/lang/String;)V".to_string(),
            access_flags: 0x0009, // ACC_PUBLIC | ACC_STATIC
            code: main_code.finish(),
            max_stack: 4,
            max_locals: 1,
            line_numbers: vec![(0, 1)],
            local_vars: Vec::new(),
            exceptions: Vec::new(),
        };
        
        class_info.methods.push(main_method);
        
        // Add constructor
        let constructor = self.generate_constructor("Main")?;
        class_info.methods.insert(0, constructor);
        
        let class_file = self.create_class_file(&class_info)?;
        self.generated_classes.push(class_file);
        
        Ok(())
    }

    fn write_class_file(&self, class_file: &ClassFile) -> Result<(), String> {
        let class_name = self.extract_class_name(class_file);
        let path = self.output_dir.join(format!("{}.class", class_name.replace("/", "_")));
        
        let file = File::create(&path)
            .map_err(|e| format!("Failed to create file: {}", e))?;
        let mut writer = BufWriter::new(file);
        
        class_file::write_class_file(&mut writer, class_file)
            .map_err(|e| format!("Failed to write class file: {}", e))?;
        
        Ok(())
    }

    fn extract_class_name(&self, class_file: &ClassFile) -> String {
        for entry in &class_file.constant_pool {
            if let ConstantPoolEntry::Utf8(s) = entry {
                if !s.is_empty() && !s.contains("/") {
                    return s.clone();
                }
            }
        }
        "UnknownClass".to_string()
    }
}

/// Compile a WClang program to JVM bytecode
pub fn compile_to_jvm(program: &Program, output_dir: PathBuf) -> Result<(), String> {
    let mut backend = JvmBackend::new(output_dir);
    backend.compile(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_class_file_structure() {
        let mut backend = JvmBackend::new(PathBuf::from("."));
        
        let class_info = ClassInfo {
            name: "Test".to_string(),
            super_class: Some("java/lang/Object".to_string()),
            interfaces: vec![],
            fields: vec![],
            methods: vec![],
            access_flags: 0x0001,
            is_final: false,
            is_abstract: false,
        };
        
        let class_file = backend.create_class_file(&class_info).unwrap();
        assert_eq!(class_file.major_version, 52);
        assert_eq!(class_file.minor_version, 0);
    }

    #[test]
    fn test_bytecode_generation() {
        let mut gen = bytecode::CodeGenerator::new();
        gen.add(bytecode::opcodes::BIPUSH);
        gen.add(42);
        gen.add(bytecode::opcodes::POP);
        
        let code = gen.finish();
        assert_eq!(code.len(), 3);
    }

    #[test]
    fn test_constant_pool_entry_size() {
        assert_eq!(ConstantPoolEntry::Integer(42).size(), 4);
        assert_eq!(ConstantPoolEntry::Utf8("test".to_string()).size(), 6);
    }
}
