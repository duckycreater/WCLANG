use crate::ownership::borrow_intervals::{BorrowTracker, BorrowKind};
use crate::ownership::alias_analysis::AliasAnalysis;
use crate::explain::proof::SafetyCertificate;
use crate::explain::diagnostics::Diagnostic;

pub struct ProofEngine;

impl ProofEngine {
    pub fn verify(function_name: &str, tracker: &BorrowTracker) -> Result<SafetyCertificate, Diagnostic> {
        match AliasAnalysis::check_conflicts(tracker) {
            Ok(_) => {
                let rules = vec!["AXIOM-1_EXCLUSIVITY", "AXIOM-2_MOVE_SEMANTICS", "AXIOM-3_LIFETIME_BOUNDS"];
                Ok(SafetyCertificate::new(function_name, rules))
            }
            Err((owner, a, b)) => {
                let (prev, viol) = if a.start_step <= b.start_step { (a, b) } else { (b, a) };
                let prev_kind = match prev.kind { BorrowKind::Mutable => "mutable", BorrowKind::Shared => "shared" };
                let viol_kind = match viol.kind { BorrowKind::Mutable => "mutable", BorrowKind::Shared => "shared" };
                
                let message = format!("{} borrow conflicts with prior {} borrow", viol_kind, prev_kind);
                let state_before = format!("Active {} borrow of `{}` from step {} to {}", prev_kind, owner, prev.start_step, prev.end_step);
                let state_after = format!("Invalidated at step {} due to {} borrow", viol.start_step, viol_kind);
                let fix_hint = format!("End the {} borrow before starting the {} borrow", prev_kind, viol_kind);

                let diag = Diagnostic::new(
                    "AXIOM-1_EXCLUSIVITY",
                    "error",
                    &message,
                    viol.start_step, 1, viol.end_step, 1, // rough span approximation
                    &state_before,
                    &state_after,
                    &fix_hint
                );
                
                Err(diag)
            }
        }
    }
}
