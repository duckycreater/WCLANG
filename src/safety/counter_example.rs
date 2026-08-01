use crate::ownership::borrow_intervals::{BorrowInterval, BorrowKind};
use crate::ownership::ownership_graph::VarId;
use crate::safety::safety_rules::SafetyRule;
use colored::*;
use serde::{Serialize, Deserialize};

/// Detailed counterexample when proofs fail
#[derive(Debug, Clone)]
pub struct CounterExample {
    pub violating_step: usize,
    pub violating_action: String,
    pub prior_state: String,
    pub violated_rule: SafetyRule,
    pub program_point: Option<ProgramPoint>,
    pub fix_suggestions: Vec<String>,
    pub proof_path: Vec<ProofPathStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgramPoint {
    pub line: usize,
    pub column: usize,
    pub function: String,
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofPathStep {
    pub step: usize,
    pub action: String,
    pub state_before: String,
    pub state_after: String,
}

impl CounterExample {
    /// Create a new counterexample
    pub fn new(owner: &str, previous: &BorrowInterval, violating: &BorrowInterval) -> Self {
        let prev_kind = match previous.kind { BorrowKind::Mutable => "mutable", BorrowKind::Shared => "shared" };
        let viol_kind = match violating.kind { BorrowKind::Mutable => "mutable", BorrowKind::Shared => "shared" };
        
        let mut suggestions = Vec::new();
        
        // Generate contextual fix suggestions
        if matches!(violating.kind, BorrowKind::Mutable) && matches!(previous.kind, BorrowKind::Mutable) {
            suggestions.push("Use sequential borrowing: complete the first borrow before starting the second".to_string());
            suggestions.push("Consider using a block scope to limit the first borrow's lifetime".to_string());
        } else if matches!(violating.kind, BorrowKind::Mutable) && matches!(previous.kind, BorrowKind::Shared) {
            suggestions.push("Cannot create mutable borrow while shared borrows are active".to_string());
            suggestions.push("Drop all shared borrows before creating the mutable borrow".to_string());
        } else if matches!(violating.kind, BorrowKind::Shared) && matches!(previous.kind, BorrowKind::Mutable) {
            suggestions.push("Cannot create shared borrow while a mutable borrow is active".to_string());
            suggestions.push("End the mutable borrow scope before creating shared borrows".to_string());
        }
        
        suggestions.push("Consider using `clone()` if you need independent ownership".to_string());
        suggestions.push("Use `Rc<T>` or `Arc<T>` for shared ownership patterns".to_string());
        
        CounterExample {
            violating_step: violating.start_step,
            violating_action: format!("{} borrow of `{}`", viol_kind, owner),
            prior_state: format!("Active {} borrow of `{}` from step {} to {}", prev_kind, owner, previous.start_step, previous.end_step),
            violated_rule: SafetyRule::LawOfExclusivity,
            program_point: None,
            fix_suggestions: suggestions,
            proof_path: Vec::new(),
        }
    }
    
    /// Create a counterexample with a program point
    pub fn with_program_point(mut self, line: usize, col: usize, function: &str, context: &str) -> Self {
        self.program_point = Some(ProgramPoint {
            line,
            column: col,
            function: function.to_string(),
            context: context.to_string(),
        });
        self
    }
    
    /// Add a step to the proof path
    pub fn add_proof_step(&mut self, step: usize, action: &str, state_before: impl AsRef<str>, state_after: impl AsRef<str>) {
        self.proof_path.push(ProofPathStep {
            step,
            action: action.to_string(),
            state_before: state_before.as_ref().to_string(),
            state_after: state_after.as_ref().to_string(),
        });
    }

    /// Render the counterexample in text format
    pub fn render(&self) -> String {
        let mut out = String::new();
        
        out.push_str(&format!("\n{} CounterExample Generated:\n", "╔".red()));
        out.push_str(&format!("{} {}\n", "╚".red(), "═".repeat(57).red()));
        
        // Violation details
        out.push_str(&format!("\n  {} Violation Details:\n", "╠".cyan()));
        out.push_str(&format!("    Violating step: {}\n", self.violating_step.to_string().red().bold()));
        out.push_str(&format!("    Violating action: {}\n", self.violating_action.red()));
        out.push_str(&format!("    Prior state: {}\n", self.prior_state.yellow()));
        
        // Program point if available
        if let Some(pp) = &self.program_point {
            out.push_str(&format!("\n  {} Program Point:\n", "╠".cyan()));
            out.push_str(&format!("    Location: {}:{}\n", pp.line, pp.column));
            out.push_str(&format!("    Function: {}\n", pp.function.green()));
            out.push_str(&format!("    Context: {}\n", pp.context));
        }
        
        // Violated rule
        out.push_str(&format!("\n  {} Violated Rule:\n", "╠".cyan()));
        out.push_str(&format!("    {}\n", self.violated_rule.formatted()));
        
        // Proof path
        if !self.proof_path.is_empty() {
            out.push_str(&format!("\n  {} Proof Path:\n", "╠".cyan()));
            for path_step in &self.proof_path {
                out.push_str(&format!("    Step {}: {}\n", path_step.step, path_step.action));
                out.push_str(&format!("      Before: {}\n", path_step.state_before));
                out.push_str(&format!("      After:  {}\n", path_step.state_after));
            }
        }
        
        // Fix suggestions
        out.push_str(&format!("\n  {} Suggested Fixes:\n", "╠".green()));
        for (idx, suggestion) in self.fix_suggestions.iter().enumerate() {
            out.push_str(&format!("    {}. {}\n", idx + 1, suggestion.green()));
        }
        
        out.push_str(&format!("\n{}", "═".repeat(60).red()));
        
        out
    }

    /// Render in compact format
    pub fn render_compact(&self) -> String {
        let mut out = String::new();
        
        out.push_str(&format!("CounterExample {{\n"));
        out.push_str(&format!("  violating_step: {}\n", self.violating_step));
        out.push_str(&format!("  violating_action: {}\n", self.violating_action));
        out.push_str(&format!("  prior_state: {}\n", self.prior_state));
        out.push_str(&format!("  violated_rule: {}\n", self.violated_rule.formatted()));
        
        if !self.fix_suggestions.is_empty() {
            out.push_str("  fix_suggestions:\n");
            for s in &self.fix_suggestions {
                out.push_str(&format!("    - {}\n", s));
            }
        }
        
        out.push_str("}\n");
        
        out
    }

    /// Render in JSON format for tooling
    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        struct CounterExampleJson<'a> {
            violating_step: usize,
            violating_action: &'a str,
            prior_state: &'a str,
            violated_rule: String,
            program_point: Option<&'a ProgramPoint>,
            fix_suggestions: &'a [String],
            proof_path: &'a [ProofPathStep],
        }
        
        serde_json::to_string_pretty(&CounterExampleJson {
            violating_step: self.violating_step,
            violating_action: &self.violating_action,
            prior_state: &self.prior_state,
            violated_rule: self.violated_rule.id().to_string(),
            program_point: self.program_point.as_ref(),
            fix_suggestions: &self.fix_suggestions,
            proof_path: &self.proof_path,
        }).unwrap_or_else(|_| r#"{"error": "serialization failed"}"#.to_string())
    }
}

/// Generate a violation proof with detailed trace
pub fn generate_violation_proof(owner: &str, a: &BorrowInterval, b: &BorrowInterval) -> String {
    let (prev, viol) = if a.start_step <= b.start_step { (a, b) } else { (b, a) };
    let mut ce = CounterExample::new(owner, prev, viol);
    
    // Build proof path
    ce.add_proof_step(prev.start_step, "Borrow started", "Variable unborrowed", &format!("Active {} borrow", prev.kind.as_str()));
    ce.add_proof_step(viol.start_step, "Conflicting borrow attempted", &format!("Active {} borrow", prev.kind.as_str()), "Violation detected");
    
    let artifact = ce.render();

    format!(
"{}

{}

Rule Trace Analysis:
  What: Multiple interfering borrows detected.
  Why: Rule {} was violated.
  How to fix: Decouple the borrows or restrict lifetimes using independent lexical scopes.", 
        artifact,
        "─".repeat(60),
        ce.violated_rule.id()
    )
}

/// Generate a detailed counterexample for a specific violation
pub fn generate_detailed_counterexample(
    owner: &str,
    kind_a: BorrowKind,
    start_a: usize,
    end_a: usize,
    kind_b: BorrowKind,
    start_b: usize,
    end_b: usize,
) -> CounterExample {
    let kind_a_str = kind_a.as_str();
    let kind_b_str = kind_b.as_str();

    let interval_a = BorrowInterval {
        kind: kind_a,
        start_step: start_a,
        end_step: end_a,
        borrower: VarId("borrow_a".to_string()),
    };

    let interval_b = BorrowInterval {
        kind: kind_b,
        start_step: start_b,
        end_step: end_b,
        borrower: VarId("borrow_b".to_string()),
    };

    let mut ce = CounterExample::new(owner, &interval_a, &interval_b);

    // Build detailed proof path
    ce.add_proof_step(start_a, "First borrow acquired",
        format!("Variable `{}` is unborrowed", owner),
        format!("Active {} borrow `borrow_a`", kind_a_str));

    ce.add_proof_step(start_b, "Second borrow attempted",
        format!("Active {} borrow `borrow_a`", kind_a_str),
        format!("VIOLATION: Cannot create {} borrow while {} borrow is active",
            kind_b_str,
            kind_a_str));

    // Add program point info
    ce = ce.with_program_point(start_b, 1, "<function>", &format!("Cannot borrow `{}` as {} here", owner, kind_b_str));
    
    ce
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_counterexample_new() {
        let interval_a = BorrowInterval {
            kind: BorrowKind::Shared,
            start_step: 1,
            end_step: 10,
            borrower: VarId("borrow_a".to_string()),
        };
        let interval_b = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 5,
            end_step: 15,
            borrower: VarId("borrow_b".to_string()),
        };
        
        let ce = CounterExample::new("x", &interval_a, &interval_b);
        assert_eq!(ce.violating_step, 5);
        assert!(ce.violating_action.contains("mutable"));
        assert!(!ce.fix_suggestions.is_empty());
    }

    #[test]
    fn test_counterexample_with_program_point() {
        let interval_a = BorrowInterval {
            kind: BorrowKind::Shared,
            start_step: 1,
            end_step: 10,
            borrower: VarId("borrow_a".to_string()),
        };
        let interval_b = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 5,
            end_step: 15,
            borrower: VarId("borrow_b".to_string()),
        };
        
        let ce = CounterExample::new("x", &interval_a, &interval_b)
            .with_program_point(10, 5, "main", "let b = &mut x;");
        
        assert!(ce.program_point.is_some());
        let pp = ce.program_point.unwrap();
        assert_eq!(pp.line, 10);
        assert_eq!(pp.function, "main");
    }

    #[test]
    fn test_counterexample_render() {
        let interval_a = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 1,
            end_step: 10,
            borrower: VarId("borrow_a".to_string()),
        };
        let interval_b = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 5,
            end_step: 15,
            borrower: VarId("borrow_b".to_string()),
        };
        
        let ce = CounterExample::new("x", &interval_a, &interval_b);
        let output = ce.render();
        
        assert!(output.contains("CounterExample"));
        assert!(output.contains("violating_step"));
        assert!(output.contains("x"));
    }

    #[test]
    fn test_counterexample_json() {
        let interval_a = BorrowInterval {
            kind: BorrowKind::Shared,
            start_step: 1,
            end_step: 10,
            borrower: VarId("borrow_a".to_string()),
        };
        let interval_b = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 5,
            end_step: 15,
            borrower: VarId("borrow_b".to_string()),
        };
        
        let ce = CounterExample::new("x", &interval_a, &interval_b);
        let json = ce.to_json();
        
        assert!(json.contains("violating_step"));
        assert!(json.contains("5"));
        assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());
    }

    #[test]
    fn test_generate_violation_proof() {
        let interval_a = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 1,
            end_step: 10,
            borrower: VarId("borrow_a".to_string()),
        };
        let interval_b = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 5,
            end_step: 15,
            borrower: VarId("borrow_b".to_string()),
        };
        
        let proof = generate_violation_proof("x", &interval_a, &interval_b);
        assert!(proof.contains("CounterExample"));
        assert!(proof.contains("VIOLATION"));
    }

    #[test]
    fn test_generate_detailed_counterexample() {
        let ce = generate_detailed_counterexample(
            "x",
            BorrowKind::Shared,
            1,
            10,
            BorrowKind::Mutable,
            5,
            15,
        );
        
        assert_eq!(ce.violating_step, 5);
        assert!(!ce.proof_path.is_empty());
        assert!(ce.program_point.is_some());
    }

    #[test]
    fn test_counterexample_proof_path() {
        let interval_a = BorrowInterval {
            kind: BorrowKind::Shared,
            start_step: 1,
            end_step: 10,
            borrower: VarId("borrow_a".to_string()),
        };
        let interval_b = BorrowInterval {
            kind: BorrowKind::Mutable,
            start_step: 5,
            end_step: 15,
            borrower: VarId("borrow_b".to_string()),
        };
        
        let mut ce = CounterExample::new("x", &interval_a, &interval_b);
        ce.add_proof_step(1, "Start", "A", "B");
        ce.add_proof_step(5, "End", "B", "C");
        
        assert_eq!(ce.proof_path.len(), 2);
        assert_eq!(ce.proof_path[0].step, 1);
        assert_eq!(ce.proof_path[1].step, 5);
    }
}
