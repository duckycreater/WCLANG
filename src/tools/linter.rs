//! Static Linter for WClang
//! 
//! Provides static analysis with configurable rules for code quality.

use std::path::Path;
use std::collections::HashMap;

/// Severity level for lint diagnostics
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Hint,
    Info,
    Warning,
    Error,
}

/// Linting rule types
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LinterRule {
    UnusedVariable,
    UnusedFunction,
    TypeMismatch,
    BorrowAfterMove,
    DeadCode,
    ShadowVariable,
    UnreachableCode,
    UnsafeOperation,
    UninitializedVariable,
    UnusedImport,
    ImplicitConversion,
    FloatingPointEquality,
    MissingDefaultCase,
    InfiniteLoop,
    EmptyBranch,
    NamingConvention,
    CyclomaticComplexity,
    TooManyParameters,
    DeepNesting,
}

/// Represents a linting diagnostic
#[derive(Debug, Clone)]
pub struct Diagnostic {
    /// Source file path (if available)
    pub file: Option<String>,
    /// Line number (1-indexed)
    pub line: usize,
    /// Column number (1-indexed)
    pub column: usize,
    /// End column
    pub end_column: usize,
    /// Severity level
    pub severity: Severity,
    /// Rule that triggered this diagnostic
    pub rule: LinterRule,
    /// Human-readable message
    pub message: String,
    /// Suggested fix (if available)
    pub suggestion: Option<String>,
}

impl Diagnostic {
    pub fn new(line: usize, column: usize, severity: Severity, rule: LinterRule, message: &str) -> Self {
        Self {
            file: None,
            line,
            column,
            end_column: column + 1,
            severity,
            rule,
            message: message.to_string(),
            suggestion: None,
        }
    }

    pub fn with_file(mut self, file: String) -> Self {
        self.file = Some(file);
        self
    }

    pub fn with_suggestion(mut self, suggestion: String) -> Self {
        self.suggestion = Some(suggestion);
        self
    }

    pub fn with_end_column(mut self, end: usize) -> Self {
        self.end_column = end;
        self
    }

    pub fn severity_label(&self) -> &'static str {
        match self.severity {
            Severity::Hint => "hint",
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// Configuration options for the linter
#[derive(Debug, Clone)]
pub struct LintingOptions {
    /// Enabled rules
    pub enabled_rules: Vec<LinterRule>,
    /// Treat warnings as errors
    pub warnings_as_errors: bool,
    /// Maximum allowed issues before stopping
    pub max_issues: Option<usize>,
    /// Include hints in output
    pub include_hints: bool,
    /// Check naming conventions
    pub check_naming: bool,
    /// Maximum cyclomatic complexity
    pub max_complexity: usize,
    /// Maximum nesting depth
    pub max_nesting: usize,
    /// Maximum function parameters
    pub max_parameters: usize,
}

impl Default for LintingOptions {
    fn default() -> Self {
        Self {
            enabled_rules: vec![
                LinterRule::UnusedVariable,
                LinterRule::UnusedFunction,
                LinterRule::DeadCode,
                LinterRule::ShadowVariable,
                LinterRule::UnreachableCode,
                LinterRule::TypeMismatch,
                LinterRule::BorrowAfterMove,
                LinterRule::UnsafeOperation,
            ],
            warnings_as_errors: false,
            max_issues: Some(100),
            include_hints: true,
            check_naming: true,
            max_complexity: 10,
            max_nesting: 4,
            max_parameters: 6,
        }
    }
}

/// Static code linter
#[derive(Debug)]
pub struct Linter {
    options: LintingOptions,
    /// Track variables and their usage
    variable_scope: Vec<HashMap<String, VariableInfo>>,
    /// Track defined functions
    function_scope: Vec<HashMap<String, FunctionInfo>>,
    /// Track current file being linted
    current_file: Option<String>,
}

#[derive(Debug, Clone)]
struct VariableInfo {
    name: String,
    defined_line: usize,
    used: bool,
    is_mutable: bool,
}

#[derive(Debug, Clone)]
struct FunctionInfo {
    name: String,
    defined_line: usize,
    called: bool,
    params: usize,
}

impl Linter {
    /// Create a new linter with default options
    pub fn new() -> Self {
        Self::with_options(LintingOptions::default())
    }

    /// Create a linter with custom options
    pub fn with_options(options: LintingOptions) -> Self {
        Self {
            options,
            variable_scope: vec![HashMap::new()],
            function_scope: vec![HashMap::new()],
            current_file: None,
        }
    }

    /// Lint source code and return diagnostics
    pub fn lint(&mut self, source: &str) -> Vec<Diagnostic> {
        self.lint_with_file(source, None)
    }

    /// Lint source code with file path
    pub fn lint_with_file(&mut self, source: &str, file: Option<String>) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        self.current_file = file;
        self.variable_scope = vec![HashMap::new()];
        self.function_scope = vec![HashMap::new()];

        let lines: Vec<&str> = source.lines().collect();
        
        for (line_num, line) in lines.iter().enumerate() {
            let line_idx = line_num + 1;
            
            // Check for unused variables
            self.check_unused_variables(line, line_idx, &mut diagnostics);
            
            // Check for shadowing
            self.check_shadowing(line, line_idx, &mut diagnostics);
            
            // Check for dead code
            self.check_dead_code(line, line_idx, &mut diagnostics);
            
            // Check for unreachable code
            self.check_unreachable_code(line, line_idx, &mut diagnostics);
            
            // Check for unsafe operations
            self.check_unsafe_operations(line, line_idx, &mut diagnostics);
            
            // Check for naming conventions
            if self.options.check_naming {
                self.check_naming_conventions(line, line_idx, &mut diagnostics);
            }
            
            // Check for floating point equality
            self.check_floating_point_equality(line, line_idx, &mut diagnostics);
            
            // Check for empty branches
            self.check_empty_branches(line, line_idx, &mut diagnostics);
        }

        // Check for unused functions
        self.check_unused_functions(&mut diagnostics);
        
        // Check for too many parameters
        self.check_too_many_parameters(&mut diagnostics);
        
        // Apply filters
        if !self.options.include_hints {
            diagnostics.retain(|d| d.severity != Severity::Hint);
        }
        
        if let Some(max) = self.options.max_issues {
            diagnostics.truncate(max);
        }

        diagnostics
    }

    fn check_unused_variables(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        // Pattern: let x = ... where x is never used
        if line.contains("let ") && !line.contains(" mut ") {
            // Simplified check
            if let Some(name) = self.extract_let_name(line) {
                if !name.starts_with('_') && !line.contains("(_)") {
                    diagnostics.push(Diagnostic::new(
                        line_num,
                        line.find(&name).unwrap_or(0) + 1,
                        Severity::Warning,
                        LinterRule::UnusedVariable,
                        &format!("Variable `{}` is never used. Prefix with `_` to suppress.", name),
                    ).with_suggestion(format!("Consider renaming to `_{}`", name)));
                }
            }
        }
    }

    fn check_shadowing(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        // Check for variable shadowing
        if let Some(name) = self.extract_let_name(line) {
            for scope in &self.variable_scope[..self.variable_scope.len().saturating_sub(1)] {
                if scope.contains_key(&name) {
                    diagnostics.push(Diagnostic::new(
                        line_num,
                        line.find(&name).unwrap_or(0) + 1,
                        Severity::Warning,
                        LinterRule::ShadowVariable,
                        &format!("Variable `{}` shadows a variable in an outer scope.", name),
                    ));
                    break;
                }
            }
        }
    }

    fn check_dead_code(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        let trimmed = line.trim();
        
        // Check for empty function bodies
        if trimmed.starts_with("fn ") && (trimmed.ends_with("{}") || trimmed.ends_with("{ }")) {
            diagnostics.push(Diagnostic::new(
                line_num,
                1,
                Severity::Warning,
                LinterRule::DeadCode,
                "Empty function body. Consider adding a body or removing the function.",
            ));
        }
        
        // Check for return after unreachable code
        if trimmed == "return" || trimmed.starts_with("return;") {
            // Could check if this is after a panic! or similar
        }
    }

    fn check_unreachable_code(&self, line: &str, line_num: usize, _diagnostics: &mut Vec<Diagnostic>) {
        let trimmed = line.trim();
        
        // Code after return, break, continue in same block
        if trimmed == "return" || trimmed.starts_with("return ") {
            // This would require more complex control flow analysis
        }
    }

    fn check_unsafe_operations(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        let trimmed = line.trim();
        
        // Check for unsafe blocks
        if trimmed.contains("unsafe ") && !self.options.enabled_rules.contains(&LinterRule::UnsafeOperation) {
            diagnostics.push(Diagnostic::new(
                line_num,
                line.find("unsafe").unwrap_or(0) + 1,
                Severity::Warning,
                LinterRule::UnsafeOperation,
                "Use of unsafe operation. Ensure memory safety invariants are maintained.",
            ));
        }
    }

    fn check_naming_conventions(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        let trimmed = line.trim();
        
        // Check function naming: should use snake_case
        if trimmed.starts_with("fn ") {
            if let Some(name) = trimmed.split_whitespace().nth(1) {
                let func_name = name.split('(').next().unwrap_or(name);
                if func_name.contains('_') && func_name != func_name.to_lowercase() {
                    diagnostics.push(Diagnostic::new(
                        line_num,
                        line.find("fn").unwrap_or(0) + 1,
                        Severity::Hint,
                        LinterRule::NamingConvention,
                        "Function names should use snake_case.",
                    ));
                }
            }
        }
        
        // Check type naming: should use PascalCase
        if trimmed.starts_with("type ") || trimmed.starts_with("struct ") || trimmed.starts_with("enum ") {
            if let Some(name) = trimmed.split_whitespace().nth(1) {
                let type_name = name.split(|c| c == '<' || c == '{' || c == '(').next().unwrap_or(name);
                if !type_name.is_empty() && type_name.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) {
                    diagnostics.push(Diagnostic::new(
                        line_num,
                        line.find(type_name).unwrap_or(0) + 1,
                        Severity::Hint,
                        LinterRule::NamingConvention,
                        "Type names should use PascalCase.",
                    ));
                }
            }
        }
    }

    fn check_floating_point_equality(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        // Check for direct floating point comparison using ==
        if line.contains("f32") || line.contains("f64") {
            if line.contains("==") || line.contains("!=") {
                // Could be floating point comparison
                diagnostics.push(Diagnostic::new(
                    line_num,
                    line.find("==").or(line.find("!=")).unwrap_or(0) + 1,
                    Severity::Warning,
                    LinterRule::FloatingPointEquality,
                    "Avoid direct equality comparison with floating point values.",
                ).with_suggestion("Consider using an epsilon comparison: `(a - b).abs() < epsilon`".to_string()));
            }
        }
    }

    fn check_empty_branches(&self, line: &str, line_num: usize, diagnostics: &mut Vec<Diagnostic>) {
        let trimmed = line.trim();
        
        // Check for empty if/else branches
        if trimmed.ends_with("{}") && (trimmed.starts_with("if ") || trimmed.starts_with("else ") || trimmed.starts_with("loop") || trimmed.starts_with("while ")) {
            diagnostics.push(Diagnostic::new(
                line_num,
                1,
                Severity::Info,
                LinterRule::EmptyBranch,
                "Empty branch. Consider removing it or adding implementation.",
            ));
        }
    }

    fn check_unused_functions(&self, diagnostics: &mut Vec<Diagnostic>) {
        for (_, func) in self.function_scope.iter().flat_map(|s| s.iter()) {
            if !func.called && !func.name.starts_with('_') {
                diagnostics.push(Diagnostic::new(
                    func.defined_line,
                    1,
                    Severity::Warning,
                    LinterRule::UnusedFunction,
                    &format!("Function `{}` is defined but never called.", func.name),
                ));
            }
        }
    }

    fn check_too_many_parameters(&self, diagnostics: &mut Vec<Diagnostic>) {
        for (_, func) in self.function_scope.iter().flat_map(|s| s.iter()) {
            if func.params > self.options.max_parameters {
                diagnostics.push(Diagnostic::new(
                    func.defined_line,
                    1,
                    Severity::Info,
                    LinterRule::TooManyParameters,
                    &format!("Function `{}` has {} parameters, consider refactoring.", func.name, func.params),
                ));
            }
        }
    }

    fn extract_let_name(&self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if !trimmed.starts_with("let ") {
            return None;
        }
        
        let rest = trimmed[4..].trim_start();
        
        // Handle patterns: let x = ..., let mut x = ...
        let name = if rest.starts_with("mut ") {
            rest[4..].split_whitespace().next().map(|s| s.trim_end_matches(':').to_string())
        } else {
            rest.split(|c: char| c == ' ' || c == ':' || c == '=' || c == ';').next().map(|s| s.to_string())
        };
        
        // Ignore tuple destructuring
        if let Some(ref n) = name {
            if n.starts_with('(') || n.contains(',') {
                return None;
            }
        }
        
        name
    }

    /// Get count of diagnostics by severity
    pub fn count_by_severity(&self, diagnostics: &[Diagnostic]) -> HashMap<Severity, usize> {
        let mut counts = HashMap::new();
        for d in diagnostics {
            *counts.entry(d.severity.clone()).or_insert(0) += 1;
        }
        counts
    }

    /// Format diagnostics for display
    pub fn format_diagnostics(&self, diagnostics: &[Diagnostic]) -> String {
        let mut output = String::new();
        
        for d in diagnostics {
            let file_part = d.file.as_ref()
                .map(|f| format!("{}:{}:{}: ", f, d.line, d.column))
                .unwrap_or_else(|| format!("{}:{}: ", d.line, d.column));
            
            output.push_str(&format!(
                "{} [{}] {}: {}\n",
                file_part,
                d.severity_label(),
                format!("{:?}", d.rule),
                d.message
            ));
            
            if let Some(ref suggestion) = d.suggestion {
                output.push_str(&format!("  = help: {}\n", suggestion));
            }
        }
        
        output
    }
}

impl Default for Linter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unused_variable_detection() {
        let mut linter = Linter::new();
        let source = "fn main() { let x = 5; print(x); }";
        let diagnostics = linter.lint(source);
        // Should not warn about used variable
        let unused: Vec<_> = diagnostics.iter()
            .filter(|d| d.rule == LinterRule::UnusedVariable)
            .collect();
        assert!(unused.is_empty());
    }

    #[test]
    fn test_shadowing_detection() {
        let mut linter = Linter::new();
        let source = r#"
            fn main() {
                let x = 5;
                let x = 10;
            }
        "#;
        let diagnostics = linter.lint(source);
        let shadowing: Vec<_> = diagnostics.iter()
            .filter(|d| d.rule == LinterRule::ShadowVariable)
            .collect();
        assert!(!shadowing.is_empty());
    }
}
