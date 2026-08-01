//! JVM Backend - Main Entry Point
//!
//! This module provides the public API for compiling WClang programs to JVM bytecode.
//! It can be used as the top-level `jvm_backend` module in the compiler pipeline.
//!
//! # Usage
//!
//! ```rust,ignore
//! use wc_compiler::backend::jvm_backend;
//!
//! let program = parse_wclang_source(source_code);
//! jvm_backend::compile(&program, PathBuf::from("./output")).unwrap();
//! ```

use std::path::PathBuf;
use crate::frontend::ast::Program;
use crate::backend::jvm::{JvmBackend, ClassFile, ConstantPoolEntry};

/// Build configuration for JVM compilation
#[derive(Debug, Clone)]
pub struct JvmBuildConfig {
    /// Output directory for .class files
    pub output_dir: PathBuf,
    /// Java target version (default: 8)
    pub java_version: u16,
    /// Generate debug information
    pub debug_info: bool,
    /// Optimization level (0-3)
    pub optimization_level: u8,
    /// Generate line number table
    pub generate_line_numbers: bool,
    /// Generate local variable table
    pub generate_local_vars: bool,
    /// Enable stack map frames
    pub stack_maps: bool,
}

impl Default for JvmBuildConfig {
    fn default() -> Self {
        JvmBuildConfig {
            output_dir: PathBuf::from("."),
            java_version: 8,
            debug_info: true,
            optimization_level: 1,
            generate_line_numbers: true,
            generate_local_vars: true,
            stack_maps: true,
        }
    }
}

/// Compilation result containing generated class file paths
#[derive(Debug, Clone)]
pub struct JvmCompilationResult {
    /// Paths to generated .class files
    pub class_files: Vec<PathBuf>,
    /// Any warnings generated during compilation
    pub warnings: Vec<String>,
    /// Statistics about the compilation
    pub stats: CompilationStats,
}

#[derive(Debug, Clone)]
pub struct CompilationStats {
    pub total_classes: usize,
    pub total_methods: usize,
    pub total_bytecode_size: usize,
    pub compilation_time_ms: u64,
}

/// Compile a WClang program to JVM bytecode with the given configuration
pub fn compile_with_config(
    program: &Program,
    config: JvmBuildConfig,
) -> Result<JvmCompilationResult, String> {
    let start = std::time::Instant::now();
    
    // Create output directory if it doesn't exist
    std::fs::create_dir_all(&config.output_dir)
        .map_err(|e| format!("Failed to create output directory: {}", e))?;
    
    // Initialize backend
    let mut backend = JvmBackend::new(config.output_dir.clone());
    
    // Compile program
    backend.compile(program)?;
    
    let elapsed = start.elapsed().as_millis() as u64;
    
    // Collect generated class files
    let class_files: Vec<PathBuf> = backend.generated_classes.iter()
        .map(|cf| {
            let name = extract_class_name(cf);
            config.output_dir.join(format!("{}.class", name))
        })
        .collect();
    
    // Count statistics
    let total_methods: usize = backend.generated_classes.iter()
        .map(|cf| cf.methods.len())
        .sum();
    
    let total_bytecode_size: usize = backend.generated_classes.iter()
        .map(|cf| {
            cf.methods.iter()
                .map(|m| m.code.len())
                .sum::<usize>()
        })
        .sum();
    
    Ok(JvmCompilationResult {
        class_files,
        warnings: Vec::new(),
        stats: CompilationStats {
            total_classes: backend.generated_classes.len(),
            total_methods,
            total_bytecode_size,
            compilation_time_ms: elapsed,
        },
    })
}

/// Extract class name from a class file
fn extract_class_name(class_file: &ClassFile) -> String {
    for entry in &class_file.constant_pool {
        if let ConstantPoolEntry::Utf8(s) = entry {
            if !s.is_empty() && !s.contains("/") {
                return s.clone();
            }
        }
    }
    "UnknownClass".to_string()
}

/// Simple compile function without configuration
pub fn compile(program: &Program, output_dir: PathBuf) -> Result<(), String> {
    let config = JvmBuildConfig {
        output_dir,
        ..Default::default()
    };
    compile_with_config(program, config)?;
    Ok(())
}

/// Generate a main class for a WClang program
pub fn generate_main_class(program: &Program) -> Option<String> {
    // Look for a main function in the program
    for item in &program.statements {
        match &item.node {
            crate::frontend::ast::BlockItem::Decl(decl) => {
                if let crate::frontend::ast::Decl::Func(func) = decl {
                    if func.name.as_deref() == Some("main") {
                        // Check if it takes no arguments
                        if func.params.is_empty() {
                            return Some("Main".to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    None
}

/// Validate that a program can be compiled to JVM
pub fn validate_for_jvm(program: &Program) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    
    // Check for unsupported features
    for item in &program.statements {
        match &item.node {
            crate::frontend::ast::BlockItem::Decl(decl) => {
                match decl {
                    crate::frontend::ast::Decl::Macro { .. } => {
                        errors.push("Macros are not supported in JVM backend".to_string());
                    }
                    crate::frontend::ast::Decl::Server { .. } => {
                        errors.push("Server routes are not supported in JVM backend".to_string());
                    }
                    crate::frontend::ast::Decl::Component { .. } => {
                        errors.push("UI components are not supported in JVM backend".to_string());
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// JVM-specific error types
#[derive(Debug)]
pub enum JvmCompileError {
    /// Unsupported language feature
    UnsupportedFeature(String),
    /// Type mapping error
    TypeError(String),
    /// Method resolution error
    MethodNotFound(String),
    /// Class file generation error
    GenerationError(String),
    /// I/O error
    IoError(std::io::Error),
}

impl std::fmt::Display for JvmCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JvmCompileError::UnsupportedFeature(s) => write!(f, "Unsupported feature: {}", s),
            JvmCompileError::TypeError(s) => write!(f, "Type error: {}", s),
            JvmCompileError::MethodNotFound(s) => write!(f, "Method not found: {}", s),
            JvmCompileError::GenerationError(s) => write!(f, "Code generation error: {}", s),
            JvmCompileError::IoError(e) => write!(f, "I/O error: {}", e),
        }
    }
}

impl std::error::Error for JvmCompileError {}

impl From<std::io::Error> for JvmCompileError {
    fn from(err: std::io::Error) -> Self {
        JvmCompileError::IoError(err)
    }
}

/// CLI helper for the JVM backend
pub mod cli {
    use super::*;
    use std::path::PathBuf;
    
    /// Run the JVM build process from CLI arguments
    pub fn build(
        input_file: PathBuf,
        output_dir: PathBuf,
        java_version: Option<u16>,
    ) -> Result<(), String> {
        // Read input file
        let source = std::fs::read_to_string(&input_file)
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
        
        // Validate
        if let Err(errors) = validate_for_jvm(&program) {
            return Err(errors.join("\n"));
        }
        
        // Configure build
        let mut config = JvmBuildConfig::default();
        config.output_dir = output_dir;
        if let Some(v) = java_version {
            config.java_version = v;
        }
        
        // Compile
        let result = compile_with_config(&program, config)
            .map_err(|e| format!("Compilation error: {}", e))?;
        
        // Print summary
        println!("JVM Compilation Summary:");
        println!("  Classes compiled: {}", result.stats.total_classes);
        println!("  Methods compiled: {}", result.stats.total_methods);
        println!("  Bytecode size: {} bytes", result.stats.total_bytecode_size);
        println!("  Compilation time: {} ms", result.stats.compilation_time_ms);
        println!("  Output files:");
        for f in &result.class_files {
            println!("    {}", f.display());
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = JvmBuildConfig::default();
        assert_eq!(config.java_version, 8);
        assert!(config.debug_info);
        assert_eq!(config.optimization_level, 1);
    }

    #[test]
    fn test_jvm_types() {
        use crate::backend::jvm::types;
        
        assert_eq!(types::wclang_to_jvm("i32"), "I");
        assert_eq!(types::wclang_to_jvm("f64"), "D");
        assert_eq!(types::wclang_to_jvm("String"), "Ljava/lang/String;");
    }
}
