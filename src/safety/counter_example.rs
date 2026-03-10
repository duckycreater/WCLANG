use crate::ownership::borrow_intervals::{BorrowInterval, BorrowKind};
use crate::safety::safety_rules::SafetyRule;

pub struct CounterExample {
    pub violating_step: usize,
    pub violating_action: String,
    pub prior_state: String,
    pub violated_rule: SafetyRule,
}

impl CounterExample {
    pub fn new(owner: &str, previous: &BorrowInterval, violating: &BorrowInterval) -> Self {
        let prev_kind = match previous.kind { BorrowKind::Mutable => "mutable", BorrowKind::Shared => "shared" };
        let viol_kind = match violating.kind { BorrowKind::Mutable => "mutable", BorrowKind::Shared => "shared" };
        
        Self {
            violating_step: violating.start_step,
            violating_action: format!("{} borrow of `{}`", viol_kind, owner),
            prior_state: format!("Active {} borrow of `{}` from step {} to {}", prev_kind, owner, previous.start_step, previous.end_step),
            violated_rule: SafetyRule::LawOfExclusivity,
        }
    }

    pub fn render(&self) -> String {
        format!(
            "CounterExample {{\n  violating_step: {}\n  violating_action: {}\n  prior_state: {}\n  violated_rule: {}\n}}",
            self.violating_step,
            self.violating_action,
            self.prior_state,
            self.violated_rule.formatted()
        )
    }
}

pub fn generate_violation_proof(owner: &str, a: &BorrowInterval, b: &BorrowInterval) -> String {
    let (prev, viol) = if a.start_step <= b.start_step { (a, b) } else { (b, a) };
    let ce = CounterExample::new(owner, prev, viol);
    
    let artifact = ce.render();

    format!(
"{}

💡 Rule Trace Analysis:
  What: Multiple interfering borrows detected.
  Why: Rule {} was violated.
  How to fix: Decouple the borrows or restrict lifetimes using independent lexical scopes.", 
    artifact,
    ce.violated_rule.id()
    )
}
