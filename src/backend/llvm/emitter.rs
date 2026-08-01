// src/backend/llvm/emitter.rs
//! LLVM IR Emitter
//! 
//! This module handles the emission of LLVM IR to files or memory.

use std::path::Path;

/// LLVM IR emission format
#[derive(Debug, Clone)]
pub enum IrFormat {
    Text,      // .ll format
    Bitcode,   // .bc format
}

/// Emitter for LLVM IR
pub struct Emitter {
    format: IrFormat,
    indent_level: usize,
}

impl Emitter {
    /// Create a new emitter
    pub fn new(format: IrFormat) -> Self {
        Emitter {
            format,
            indent_level: 0,
        }
    }

    /// Emit module header
    pub fn emit_header(&self, triple: &str) -> String {
        let mut out = String::new();
        out.push_str(&format!("; ModuleID = 'wclang_module'\n"));
        out.push_str(&format!("source_filename = \"wclang_module\"\n"));
        out.push_str(&format!("target datalayout = \"e-m:e-i64:64-f80:128-n8:16:32:64-S128\"\n"));
        out.push_str(&format!("target triple = \"{}\"\n", triple));
        out.push_str("\n");
        out
    }

    /// Emit type declaration
    pub fn emit_type_def(&self, name: &str, fields: &[&str]) -> String {
        format!("%{} = type {{ {} }}\n", name, fields.join(", "))
    }

    /// Emit function declaration
    pub fn emit_func_decl(&self, ret_type: &str, name: &str, params: &[&str]) -> String {
        format!("declare {} @{}({})\n", ret_type, name, params.join(", "))
    }

    /// Emit function definition
    pub fn emit_func_def(&self, ret_type: &str, name: &str, params: &[&str]) -> String {
        let mut out = String::new();
        out.push_str(&format!("define {} @{}({}) {{\n", ret_type, name, params.join(", ")));
        out.push_str("entry:\n");
        out
    }

    /// Emit function end
    pub fn emit_func_end(&self, ret_type: &str, value: Option<&str>) -> String {
        match value {
            Some(v) => format!("  ret {} {}\n}}\n", ret_type, v),
            None => format!("  ret void\n}}\n"),
        }
    }

    /// Emit global variable
    pub fn emit_global(&self, name: &str, type_: &str, is_constant: bool, init: Option<&str>) -> String {
        let linkage = if is_constant { "constant" } else { "global" };
        match init {
            Some(i) => format!("@{} = {} {} {}\n", name, linkage, type_, i),
            None => format!("@{} = {} {} zeroinitializer\n", name, linkage, type_),
        }
    }

    /// Emit binary operation
    pub fn emit_binary_op(&self, result: &str, op: &str, lhs: &str, rhs: &str) -> String {
        format!("  {} = {} i32 {}, {}\n", result, op, lhs, rhs)
    }

    /// Emit alloca
    pub fn emit_alloca(&self, result: &str, type_: &str) -> String {
        format!("  {} = alloca {}\n", result, type_)
    }

    /// Emit store
    pub fn emit_store(&self, value: &str, ptr: &str) -> String {
        format!("  store i32 {}, i32* {}\n", value, ptr)
    }

    /// Emit load
    pub fn emit_load(&self, result: &str, ptr: &str) -> String {
        format!("  {} = load i32, i32* {}\n", result, ptr)
    }

    /// Emit branch
    pub fn emit_br(&self, label: &str) -> String {
        format!("  br label %{}\n", label)
    }

    /// Emit conditional branch
    pub fn emit_cond_br(&self, cond: &str, then_label: &str, else_label: &str) -> String {
        format!("  br i1 {}, label %{}, label %{}\n", cond, then_label, else_label)
    }

    /// Emit return
    pub fn emit_ret(&self, type_: &str, value: Option<&str>) -> String {
        match value {
            Some(v) => format!("  ret {} {}\n", type_, v),
            None => format!("  ret void\n"),
        }
    }

    /// Emit comparison
    pub fn emit_icmp(&self, result: &str, op: &str, lhs: &str, rhs: &str) -> String {
        format!("  {} = icmp {} i32 {}, {}\n", result, op, lhs, rhs)
    }

    /// Emit function call
    pub fn emit_call(&self, result: Option<&str>, func: &str, args: &[&str]) -> String {
        match result {
            Some(r) => format!("  {} = call i32 @{}({})\n", r, func, args.join(", ")),
            None => format!("  call void @{}({})\n", func, args.join(", ")),
        }
    }

    /// Emit select
    pub fn emit_select(&self, result: &str, cond: &str, then_val: &str, else_val: &str) -> String {
        format!("  {} = select i1 {}, i32 {}, i32 {}\n", result, cond, then_val, else_val)
    }

    /// Emit getelementptr
    pub fn emit_gep(&self, result: &str, ptr: &str, indices: &[&str]) -> String {
        let indices_str = indices.iter()
            .map(|i| format!("i32 {}", i))
            .collect::<Vec<_>>()
            .join(", ");
        format!("  {} = getelementptr i32, i32* {}, {}\n", result, ptr, indices_str)
    }

    /// Emit module to file
    pub fn emit_to_file(&self, ir: &str, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, ir)
    }

    /// Emit module to bitcode (placeholder)
    pub fn emit_to_bitcode(&self, _ir: &str) -> Vec<u8> {
        // TODO: Use inkwell to emit bitcode
        vec![]
    }
}

/// Builder for constructing LLVM IR
pub struct IrBuilder {
    buffer: String,
    indent: usize,
}

impl IrBuilder {
    /// Create a new IR builder
    pub fn new() -> Self {
        IrBuilder {
            buffer: String::new(),
            indent: 0,
        }
    }

    /// Add a line with current indentation
    pub fn line(&mut self, content: &str) -> &mut Self {
        for _ in 0..self.indent {
            self.buffer.push_str("  ");
        }
        self.buffer.push_str(content);
        self.buffer.push('\n');
        self
    }

    /// Increase indentation
    pub fn indent(&mut self) -> &mut Self {
        self.indent += 1;
        self
    }

    /// Decrease indentation
    pub fn dedent(&mut self) -> &mut Self {
        self.indent = self.indent.saturating_sub(1);
        self
    }

    /// Add a block with auto-indentation
    pub fn block<F>(&mut self, name: &str, f: F) -> &mut Self
    where
        F: FnOnce(&mut IrBuilder),
    {
        self.line(&format!("{}:", name));
        self.indent();
        f(self);
        self.dedent();
        self
    }

    /// Get the built IR
    pub fn build(self) -> String {
        self.buffer
    }
}

impl Default for IrBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for IrFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IrFormat::Text => write!(f, "LLVM IR (.ll)"),
            IrFormat::Bitcode => write!(f, "LLVM Bitcode (.bc)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_emitter_header() {
        let emitter = Emitter::new(IrFormat::Text);
        let header = emitter.emit_header("x86_64-pc-linux-gnu");
        assert!(header.contains("target triple"));
        assert!(header.contains("x86_64-pc-linux-gnu"));
    }

    #[test]
    fn test_emitter_func_decl() {
        let emitter = Emitter::new(IrFormat::Text);
        let decl = emitter.emit_func_decl("i32", "foo", &["i32", "i32"]);
        assert_eq!(decl.trim(), "declare i32 @foo(i32, i32)");
    }

    #[test]
    fn test_emitter_binary_op() {
        let emitter = Emitter::new(IrFormat::Text);
        let op = emitter.emit_binary_op("%1", "add", "%a", "%b");
        assert!(op.contains("add"));
    }

    #[test]
    fn test_ir_builder() {
        let ir = IrBuilder::new()
            .line("; Test")
            .block("entry", |b| {
                b.line("%1 = alloca i32");
                b.line("store i32 42, i32* %1");
            })
            .build();
        
        assert!(ir.contains("entry:"));
        assert!(ir.contains("alloca"));
    }
}
