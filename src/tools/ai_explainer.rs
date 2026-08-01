// src/tools/ai_explainer.rs
//! AI-assisted error explanation.
//!
//! Provides context-aware explanations for compiler errors. When an LLM is
//! available, the explanation is augmented with a natural-language root-cause
//! analysis.

use serde::{Deserialize, Serialize};

/// A diagnostic produced by the WClang compiler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub span: Option<(usize, usize)>,
    pub severity: Severity,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

/// Result of explaining a diagnostic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Explanation {
    pub diagnostic_code: String,
    pub short: String,
    pub detailed: String,
    pub fix_suggestions: Vec<String>,
    pub root_cause: Option<String>,
}

pub struct AiExplainer;

impl AiExplainer {
    pub fn new() -> Self {
        Self
    }

    /// Explain a diagnostic.
    ///
    /// If `use_llm` is true, attempt to call an LLM to generate an enhanced
    /// explanation; otherwise fall back to the rule-based explanation.
    pub fn explain(&self, diag: &Diagnostic, source_context: Option<&str>, use_llm: bool) -> Explanation {
        let short = self.short_explanation(diag);
        let detailed = self.detailed_explanation(diag, source_context);
        let fix_suggestions = self.fix_suggestions(diag);
        let root_cause = if use_llm {
            self.llm_root_cause(diag, source_context)
        } else {
            None
        };

        Explanation {
            diagnostic_code: diag.code.clone(),
            short,
            detailed,
            fix_suggestions,
            root_cause,
        }
    }

    fn short_explanation(&self, diag: &Diagnostic) -> String {
        match diag.code.as_str() {
            "E0001" => "Syntax error".into(),
            "E0002" => "Type mismatch".into(),
            "E0003" => "Undefined variable".into(),
            "E0004" => "Borrow conflict".into(),
            "E0005" => "Use after move".into(),
            "E0006" => "Data race detected".into(),
            "E0007" => "Double free".into(),
            "W0001" => "Unused variable".into(),
            "W0002" => "Dead code".into(),
            _ => diag.message.clone(),
        }
    }

    fn detailed_explanation(&self, diag: &Diagnostic, source_context: Option<&str>) -> String {
        let mut s = format!("{}\n\n", diag.message);
        if let Some(ctx) = source_context {
            s.push_str("Context:\n");
            for line in ctx.lines().take(10) {
                s.push_str(&format!("  {}\n", line));
            }
        }
        s.push_str(&format!("\nCode: {} ({:?})", diag.code, diag.severity));
        s
    }

    fn fix_suggestions(&self, diag: &Diagnostic) -> Vec<String> {
        match diag.code.as_str() {
            "E0002" => vec![
                "Check the types of both sides of the operation.".into(),
                "Use an explicit cast if the types are compatible.".into(),
            ],
            "E0003" => vec![
                "Verify the variable name spelling.".into(),
                "Check if the variable is in scope.".into(),
                "If the variable is declared later, move the declaration earlier.".into(),
            ],
            "E0004" => vec![
                "Use a clone if you need an owned copy.".into(),
                "Reduce the borrow scope by extracting the operation.".into(),
                "Use interior mutability (`RefCell`, `Cell`) if needed.".into(),
            ],
            "E0005" => vec![
                "Use a reference instead of moving.".into(),
                "Clone the value before the move if you still need it.".into(),
            ],
            "E0006" => vec![
                "Wrap the shared state in a `Mutex` or `RwLock`.".into(),
                "Use a channel (`mpsc`) for cross-task communication.".into(),
                "Ensure all accesses happen in the same task.".into(),
            ],
            "E0007" => vec![
                "Drop the variable before reassigning.".into(),
                "Use `Option<T>::take()` to consume and reset.".into(),
                "Use RAII guards for automatic cleanup.".into(),
            ],
            _ => vec![],
        }
    }

    fn llm_root_cause(&self, diag: &Diagnostic, _source_context: Option<&str>) -> Option<String> {
        // Real impl would call the LLM here. For now return None to indicate
        // no LLM was reached (we're in offline mode).
        let _ = diag;
        None
    }
}

impl Default for AiExplainer {
    fn default() -> Self {
        Self::new()
    }
}

/// Rule-based fix patterns. The WClang fix engine knows a set of patterns
/// it can apply automatically. This list grows over time.
pub const RULE_PATTERNS: &[(&str, &str, &str)] = &[
    ("missing_semicolon", ";$", "Add a semicolon."),
    ("unused_variable", "^let\\s+\\w+\\s*=", "Prefix with underscore: `_name`."),
    ("borrow_conflict", "\\.iter_mut\\(\\)", "Try `iter()` (immutable) instead of `iter_mut()`."),
    ("type_mismatch_int_str", "\"\\d+\"", "Use `parse::<i32>()` to convert string to integer."),
];

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explain_borrow_conflict() {
        let e = AiExplainer::new();
        let diag = Diagnostic {
            code: "E0004".into(),
            message: "cannot borrow as mutable".into(),
            span: Some((1, 5)),
            severity: Severity::Error,
            suggestion: None,
        };
        let exp = e.explain(&diag, None, false);
        assert!(exp.short.contains("Borrow"));
        assert!(!exp.fix_suggestions.is_empty());
    }

    #[test]
    fn explain_data_race() {
        let e = AiExplainer::new();
        let diag = Diagnostic {
            code: "E0006".into(),
            message: "data race".into(),
            span: None,
            severity: Severity::Error,
            suggestion: None,
        };
        let exp = e.explain(&diag, None, false);
        assert!(exp.detailed.contains("data race"));
        assert!(exp.fix_suggestions.iter().any(|s| s.contains("Mutex")));
    }
}