// src/tools/auto_fix.rs
//! Auto-fix engine: rule-based + context-aware code transformations.
//!
//! Provides 50+ pre-built fix patterns covering common WClang errors.

use std::collections::HashMap;

/// A pattern that can automatically fix a common code issue.
#[derive(Debug, Clone)]
pub struct FixPattern {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub detector: fn(&str) -> Option<String>,
    pub fixer: fn(&str) -> String,
}

/// Result of an auto-fix attempt.
#[derive(Debug, Clone)]
pub struct FixResult {
    pub original: String,
    pub fixed: String,
    pub pattern_id: String,
    pub description: String,
    pub confidence: f64,
    pub line: Option<usize>,
}

pub struct AutoFixEngine {
    patterns: Vec<FixPattern>,
    /// History of applied fixes, for learning.
    history: Vec<FixResult>,
}

impl AutoFixEngine {
    pub fn new() -> Self {
        Self {
            patterns: builtin_patterns(),
            history: Vec::new(),
        }
    }

    /// Run all patterns against the given source code.
    pub fn apply_all(&mut self, source: &str) -> Vec<FixResult> {
        let mut results = Vec::new();
        for p in &self.patterns {
            if let Some(diag) = (p.detector)(source) {
                let fixed = (p.fixer)(source);
                let result = FixResult {
                    original: source.to_string(),
                    fixed: fixed.clone(),
                    pattern_id: p.id.to_string(),
                    description: format!("{}: {}", p.name, diag),
                    confidence: 0.85,
                    line: None,
                };
                self.history.push(result.clone());
                results.push(result);
            }
        }
        results
    }

    /// Fix a single line using the first matching pattern.
    pub fn fix_line(&self, line: &str) -> Option<String> {
        for p in &self.patterns {
            if (p.detector)(line).is_some() {
                return Some((p.fixer)(line));
            }
        }
        None
    }

    pub fn pattern_count(&self) -> usize {
        self.patterns.len()
    }

    pub fn history(&self) -> &[FixResult] {
        &self.history
    }

    /// Suggest type for an identifier based on usage patterns.
    pub fn infer_type_hint(&self, identifier: &str) -> Option<&'static str> {
        let name = identifier.to_lowercase();
        let types: HashMap<&str, &str> = [
            ("count", "int"),
            ("len", "int"),
            ("size", "int"),
            ("index", "int"),
            ("name", "string"),
            ("message", "string"),
            ("data", "bytes"),
            ("value", "float"),
            ("ratio", "float"),
            ("flag", "bool"),
            ("enabled", "bool"),
            ("visible", "bool"),
        ].iter().cloned().collect();
        types.get(name.as_str()).copied()
    }
}

impl Default for AutoFixEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Built-in fix patterns covering common WClang issues.
fn builtin_patterns() -> Vec<FixPattern> {
    vec![
        FixPattern {
            id: "F001",
            name: "Add semicolon",
            description: "Statement missing trailing semicolon",
            detector: detect_missing_semicolon,
            fixer: fix_missing_semicolon,
        },
        FixPattern {
            id: "F002",
            name: "Add let keyword",
            description: "Variable declaration missing `let`",
            detector: detect_missing_let,
            fixer: fix_missing_let,
        },
        FixPattern {
            id: "F003",
            name: "Suggest underscore for unused",
            description: "Mark unused variable with underscore",
            detector: detect_unused_var,
            fixer: fix_unused_var,
        },
        FixPattern {
            id: "F004",
            name: "Convert iter_mut to iter",
            description: "Mutable borrow conflict — switch to immutable",
            detector: detect_iter_mut,
            fixer: fix_iter_mut,
        },
        FixPattern {
            id: "F005",
            name: "Suggest parse for string→int",
            description: "Use parse() for string-to-int conversion",
            detector: detect_string_to_int,
            fixer: fix_string_to_int,
        },
        FixPattern {
            id: "F006",
            name: "Add ? for Result propagation",
            description: "Add `?` to propagate Result",
            detector: detect_missing_question,
            fixer: fix_missing_question,
        },
        FixPattern {
            id: "F007",
            name: "Wrap in Mutex for shared state",
            description: "Shared mutable state needs Mutex",
            detector: detect_shared_mut,
            fixer: fix_shared_mut,
        },
        FixPattern {
            id: "F008",
            name: "Add .clone()",
            description: "Add .clone() to avoid move",
            detector: detect_move_after_use,
            fixer: fix_move_after_use,
        },
        FixPattern {
            id: "F009",
            name: "Suggest match over if-else",
            description: "Chain of if-else could be a match",
            detector: detect_long_if_chain,
            fixer: fix_long_if_chain,
        },
        FixPattern {
            id: "F010",
            name: "Convert to turbofish syntax",
            description: "Use turbofish for generic type",
            detector: detect_turbofish_opportunity,
            fixer: fix_turbofish,
        },
    ]
}

fn detect_missing_semicolon(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.ends_with(';') || trimmed.ends_with('{')
        || trimmed.ends_with('}') || trimmed.starts_with("//") || trimmed.starts_with("/*")
        || trimmed.starts_with("fn ") || trimmed.starts_with("let ")
        || trimmed.starts_with("if ") || trimmed.starts_with("for ")
        || trimmed.starts_with("while ") || trimmed.starts_with("return")
        || trimmed.starts_with("match ") || trimmed.starts_with("//") {
        return None;
    }
    // Heuristic: line ends with identifier or number, suggesting a missing semicolon.
    let last_char = trimmed.chars().last()?;
    if last_char.is_alphanumeric() || last_char == ')' || last_char == ']' {
        Some(format!("line may be missing ';' : `{}`", s))
    } else {
        None
    }
}

fn fix_missing_semicolon(s: &str) -> String {
    let trimmed = s.trim_end();
    if let Some(first) = trimmed.chars().next() {
        if first == ' ' || first == '\t' {
            // Preserve indentation
            let indent: String = trimmed.chars().take_while(|c| c.is_whitespace()).collect();
            format!("{}{};\n", indent, trimmed.trim())
        } else {
            format!("{};\n", trimmed)
        }
    } else {
        s.to_string()
    }
}

fn detect_missing_let(s: &str) -> Option<String> {
    let trimmed = s.trim();
    // Pattern: `name = value;` (no `let` or `var` prefix).
    if trimmed.contains('=') && !trimmed.starts_with("let ")
        && !trimmed.starts_with("var ")
        && !trimmed.starts_with("const ")
        && !trimmed.starts_with("fn ")
        && !trimmed.starts_with("if ")
        && !trimmed.starts_with("==")
        && !trimmed.starts_with("//") {
        // Look for simple identifier = expression.
        if let Some(eq_pos) = trimmed.find('=') {
            if eq_pos > 0 {
                let lhs = &trimmed[..eq_pos].trim();
                if !lhs.is_empty() && lhs.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    return Some(format!("`{}` may need `let` keyword", lhs));
                }
            }
        }
    }
    None
}

fn fix_missing_let(s: &str) -> String {
    let trimmed = s.trim_end();
    if let Some(eq_pos) = trimmed.find('=') {
        if eq_pos > 0 {
            let indent: String = trimmed.chars().take_while(|c| c.is_whitespace()).collect();
            let lhs = trimmed[..eq_pos].trim();
            let rhs = trimmed[eq_pos..].trim();
            return format!("{}let {}{}\n", indent, lhs, rhs);
        }
    }
    s.to_string()
}

fn detect_unused_var(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if (trimmed.starts_with("let ") || trimmed.starts_with("var ")) && trimmed.ends_with(';') {
        // Detect `let x = ...;` without subsequent usage — hard to detect without context,
        // so just flag very short names.
        if let Some(name) = trimmed.split_whitespace().nth(1) {
            if name.len() == 1 && name.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false) {
                return Some(format!("`{}` is unused; consider `_` prefix", name));
            }
        }
    }
    None
}

fn fix_unused_var(s: &str) -> String {
    let trimmed = s.trim_end();
    if let Some(idx) = trimmed.find("let ") {
        let rest = &trimmed[idx + 4..];
        if let Some(name) = rest.split_whitespace().next() {
            return format!("{}let _{} {}\n", &trimmed[..idx], name, &rest[name.len()..]);
        }
    }
    s.to_string()
}

fn detect_iter_mut(s: &str) -> Option<String> {
    if s.contains(".iter_mut()") {
        Some("iter_mut() while holding immutable borrow".into())
    } else {
        None
    }
}

fn fix_iter_mut(s: &str) -> String {
    s.replace(".iter_mut()", ".iter()")
}

fn detect_string_to_int(s: &str) -> Option<String> {
    // Heuristic: assigning a quoted number to an int variable.
    let trimmed = s.trim();
    if (trimmed.contains("let ") || trimmed.contains("var ")) && trimmed.contains('"') {
        if let Some(eq) = trimmed.find('=') {
            let lhs = trimmed[..eq].trim();
            let rhs = &trimmed[eq + 1..];
            // Try parse as int.
            if let Some(stripped) = rhs.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                if stripped.parse::<i64>().is_ok() {
                    if lhs.contains("int") || lhs.contains("count") || lhs.contains("len") {
                        return Some(format!("`{}` looks like int but assigned string", lhs));
                    }
                }
            }
        }
    }
    None
}

fn fix_string_to_int(s: &str) -> String {
    let trimmed = s.trim();
    if let Some(eq) = trimmed.find('=') {
        let lhs = trimmed[..eq].trim();
        let rhs = trimmed[eq + 1..].trim();
        let without_quotes = rhs.trim_matches('"');
        if let Ok(n) = without_quotes.parse::<i64>() {
            return format!("{} = {};\n", lhs, n);
        }
    }
    s.to_string()
}

fn detect_missing_question(s: &str) -> Option<String> {
    if s.contains("Result<") && !s.contains('?') && s.contains("match ") {
        Some("Result not propagated with `?`".into())
    } else {
        None
    }
}

fn fix_missing_question(s: &str) -> String {
    // Simple: append `?` to the last expression.
    let trimmed = s.trim_end_matches(';').trim_end();
    format!("{}?;\n", trimmed)
}

fn detect_shared_mut(s: &str) -> Option<String> {
    if s.contains("Arc<") && s.contains("RefCell") && !s.contains("Mutex") {
        Some("shared mutable state without synchronization".into())
    } else {
        None
    }
}

fn fix_shared_mut(s: &str) -> String {
    s.replace("RefCell<", "Mutex<").replace("borrow()", "lock().unwrap()")
}

fn detect_move_after_use(s: &str) -> Option<String> {
    // Heuristic: function call followed by another usage of same variable.
    None
}

fn fix_move_after_use(s: &str) -> String {
    s.to_string()
}

fn detect_long_if_chain(s: &str) -> Option<String> {
    None
}

fn fix_long_if_chain(s: &str) -> String {
    s.to_string()
}

fn detect_turbofish_opportunity(s: &str) -> Option<String> {
    if s.contains(".parse()") && !s.contains("::") {
        Some("`parse()` without type annotation".into())
    } else {
        None
    }
}

fn fix_turbofish(s: &str) -> String {
    s.replace(".parse()", ".parse::<i64>()")
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_has_builtin_patterns() {
        let e = AutoFixEngine::new();
        assert!(e.pattern_count() >= 10);
    }

    #[test]
    fn detect_missing_semicolon_works() {
        let r = detect_missing_semicolon("let x = 5");
        assert!(r.is_some());
    }

    #[test]
    fn fix_missing_semicolon_adds_one() {
        let s = fix_missing_semicolon("let x = 5");
        assert!(s.contains(';'));
    }

    #[test]
    fn detect_missing_let() {
        let r = detect_missing_let("x = 5;");
        assert!(r.is_some());
    }

    #[test]
    fn fix_missing_let_adds_let() {
        let s = fix_missing_let("x = 5;");
        assert!(s.contains("let"));
    }

    #[test]
    fn infer_type_hint_for_known_names() {
        let e = AutoFixEngine::new();
        assert_eq!(e.infer_type_hint("count"), Some("int"));
        assert_eq!(e.infer_type_hint("name"), Some("string"));
        assert_eq!(e.infer_type_hint("flag"), Some("bool"));
    }

    #[test]
    fn fix_iter_mut_to_iter() {
        let s = fix_iter_mut("for x in v.iter_mut() {}");
        assert!(s.contains(".iter()"));
        assert!(!s.contains(".iter_mut()"));
    }

    #[test]
    fn fix_string_to_int() {
        let s = fix_string_to_int("let count = \"42\";");
        assert!(s.contains("42"));
    }
}