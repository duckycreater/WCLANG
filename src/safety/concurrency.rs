// src/safety/concurrency.rs
//! Concurrency safety proofs.
//!
//! Implements Send/Sync trait bound verification and data race detection.

use serde::{Deserialize, Serialize};

/// Kind of a synchronization trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SyncKind {
    /// Type can be safely transferred across thread boundaries.
    Send,
    /// Type can be safely shared between threads via shared references.
    Sync,
}

/// Concurrency result: did the analysis pass?
#[derive(Debug, Clone)]
pub struct ConcurrencyResult {
    pub passed: bool,
    pub races: Vec<RaceViolation>,
    pub unsend_types: Vec<String>,
    pub unsync_types: Vec<String>,
}

/// A detected data race.
#[derive(Debug, Clone)]
pub struct RaceViolation {
    pub variable: String,
    pub site_a: String,
    pub site_b: String,
    pub severity: RaceSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RaceSeverity {
    Warning,
    Error,
}

/// Concurrency safety proof engine.
pub struct ConcurrencySafetyProofEngine;

impl ConcurrencySafetyProofEngine {
    pub fn new() -> Self {
        Self
    }

    /// Verify Send/Sync bounds for a type.
    ///
    /// Convention: a type `T` is `Send` iff all its fields are `Send`,
    /// and similarly for `Sync`. We model types by name.
    pub fn verify_send_sync(&self, ty: &str, fields: &[(&str, &str)]) -> ConcurrencyResult {
        let mut unsend = Vec::new();
        let mut unsync = Vec::new();

        for (field_name, field_ty) in fields {
            if !is_send_compatible(field_ty) {
                unsend.push(format!("{}::{}", ty, field_name));
            }
            if !is_sync_compatible(field_ty) {
                unsync.push(format!("{}::{}", ty, field_name));
            }
        }

        let passed = unsend.is_empty() && unsync.is_empty();
        ConcurrencyResult {
            passed,
            races: vec![],
            unsend_types: unsend,
            unsync_types: unsync,
        }
    }

    /// Detect potential data races between two access sites.
    pub fn detect_race(&self, var: &str, site_a: &str, site_b: &str) -> Option<RaceViolation> {
        if site_a == site_b {
            return None;
        }
        // Heuristic: any two writes or a write+read on the same variable
        // without an explicit lock is a race. Real implementation would
        // check happens-before relationships.
        if (site_a.contains("write") && site_b.contains("write"))
            || (site_a.contains("write") && site_b.contains("read"))
            || (site_a.contains("read") && site_b.contains("write"))
        {
            Some(RaceViolation {
                variable: var.to_string(),
                site_a: site_a.to_string(),
                site_b: site_b.to_string(),
                severity: RaceSeverity::Error,
            })
        } else {
            None
        }
    }

    /// Analyze a list of (variable, site) access records for races.
    pub fn analyze_accesses(
        &self,
        accesses: &[(String, String, AccessKind)],
    ) -> ConcurrencyResult {
        let mut races = Vec::new();
        let mut unsend = Vec::new();
        let mut unsync = Vec::new();

        // Quadratic race detection.
        for i in 0..accesses.len() {
            for j in (i + 1)..accesses.len() {
                let (ref va, ref sa, ka) = accesses[i];
                let (ref vb, ref sb, kb) = accesses[j];
                if va != vb { continue; }
                let races_here = match (ka, kb) {
                    (AccessKind::Write, AccessKind::Write)
                    | (AccessKind::Write, AccessKind::Read)
                    | (AccessKind::Read, AccessKind::Write) => true,
                    _ => false,
                };
                if races_here && sa != sb {
                    races.push(RaceViolation {
                        variable: va.clone(),
                        site_a: sa.clone(),
                        site_b: sb.clone(),
                        severity: RaceSeverity::Error,
                    });
                }
            }
        }

        // Send/Sync: just record that nothing was found.
        let _ = (&mut unsend, &mut unsync);

        ConcurrencyResult {
            passed: races.is_empty(),
            races,
            unsend_types: unsend,
            unsync_types: unsync,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccessKind {
    Read,
    Write,
}

/// Type is Send iff it doesn't contain raw pointers or non-Send references.
fn is_send_compatible(ty: &str) -> bool {
    !ty.contains("*const") && !ty.contains("*mut") && !ty.contains("RefCell")
}

/// Type is Sync iff it doesn't contain interior mutability or raw pointers.
fn is_sync_compatible(ty: &str) -> bool {
    !ty.contains("Cell<") && !ty.contains("RefCell") && !ty.contains("*mut")
}

impl Default for ConcurrencySafetyProofEngine {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_sync_pass_for_safe_struct() {
        let engine = ConcurrencySafetyProofEngine::new();
        let r = engine.verify_send_sync("MyStruct", &[("a", "i32"), ("b", "String")]);
        assert!(r.passed);
        assert!(r.unsend_types.is_empty());
    }

    #[test]
    fn send_fails_for_raw_pointer() {
        let engine = ConcurrencySafetyProofEngine::new();
        let r = engine.verify_send_sync("BadStruct", &[("ptr", "*const u8")]);
        assert!(!r.passed);
        assert!(!r.unsend_types.is_empty());
    }

    #[test]
    fn sync_fails_for_refcell() {
        let engine = ConcurrencySafetyProofEngine::new();
        let r = engine.verify_send_sync("BadStruct", &[("x", "RefCell<i32>")]);
        assert!(!r.passed);
        assert!(!r.unsync_types.is_empty());
    }

    #[test]
    fn race_detected_between_write_sites() {
        let engine = ConcurrencySafetyProofEngine::new();
        let accesses = vec![
            ("x".into(), "task_a:write".into(), AccessKind::Write),
            ("x".into(), "task_b:write".into(), AccessKind::Write),
        ];
        let r = engine.analyze_accesses(&accesses);
        assert!(!r.passed);
        assert_eq!(r.races.len(), 1);
    }

    #[test]
    fn no_race_when_only_reads() {
        let engine = ConcurrencySafetyProofEngine::new();
        let accesses = vec![
            ("x".into(), "task_a:read".into(), AccessKind::Read),
            ("x".into(), "task_b:read".into(), AccessKind::Read),
        ];
        let r = engine.analyze_accesses(&accesses);
        assert!(r.passed);
    }
}