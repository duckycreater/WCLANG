// src/safety/certificate.rs
//! Aggregate `SafetyCertificate` and JSON export.

use crate::explain::proof::ProofResult;
use crate::safety::{
    concurrency::{ConcurrencyResult, ConcurrencySafetyProofEngine},
    type_soundness::{SoundnessResult, TypeSafetyProofEngine},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CertificateFormat {
    Json,
    Text,
    Smt2,
}

#[derive(Debug, Default, Clone)]
pub struct CertificateStats {
    pub type_safety_proven: bool,
    pub memory_safety_proven: bool,
    pub concurrency_safety_proven: bool,
    pub total_proofs: usize,
    pub total_discharged: usize,
    pub duration_ms: u64,
}

/// A simplified memory safety proof result for the aggregate certificate.
#[derive(Debug, Clone)]
pub struct MemoryProofEntry {
    pub axiom: String,
    pub safe: bool,
    pub counterexample: Option<String>,
}

/// Aggregate safety certificate for an entire compilation unit.
#[derive(Debug, Clone)]
pub struct SafetyCertificate {
    pub module_name: String,
    pub timestamp_unix_ms: u64,
    pub stats: CertificateStats,
    pub type_soundness: Option<SoundnessResult>,
    pub memory_safety: Vec<MemoryProofEntry>,
    pub concurrency: Option<ConcurrencyResult>,
    pub json: String,
}

pub struct CertificateBuilder {
    module_name: String,
    type_engine: TypeSafetyProofEngine,
    concurrency_engine: ConcurrencySafetyProofEngine,
    type_soundness: Option<SoundnessResult>,
    memory_safety: Vec<MemoryProofEntry>,
    concurrency: Option<ConcurrencyResult>,
    start_time: std::time::Instant,
}

impl CertificateBuilder {
    pub fn new(module_name: impl Into<String>) -> Self {
        Self {
            module_name: module_name.into(),
            type_engine: TypeSafetyProofEngine::new(),
            concurrency_engine: ConcurrencySafetyProofEngine::new(),
            type_soundness: None,
            memory_safety: Vec::new(),
            concurrency: None,
            start_time: std::time::Instant::now(),
        }
    }

    /// Run type soundness proof on a function.
    pub fn prove_function(&mut self, func: &crate::frontend::ast::FuncDecl) {
        let r = self.type_engine.verify_function(func);
        self.type_soundness = Some(r);
    }

    /// Add a memory safety proof result from a `ProofResult`.
    pub fn add_memory_safety_proof(&mut self, axiom: &str, proof: &ProofResult) {
        let safe = matches!(proof, ProofResult::ProvedSafe);
        let counterexample = match proof {
            ProofResult::ProofFailed { rule: _, reason } => Some(reason.clone()),
            ProofResult::Inconclusive { reason } => Some(reason.clone()),
            _ => None,
        };
        self.memory_safety.push(MemoryProofEntry {
            axiom: axiom.to_string(),
            safe,
            counterexample,
        });
    }

    /// Set concurrency analysis result.
    pub fn set_concurrency_result(&mut self, r: ConcurrencyResult) {
        self.concurrency = Some(r);
    }

    /// Build the certificate.
    pub fn build(self) -> SafetyCertificate {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let type_safety = self.type_soundness.clone().map(|r| r.proved).unwrap_or(false);
        let memory_safety = !self.memory_safety.is_empty()
            && self.memory_safety.iter().all(|p| p.safe);
        let concurrency_safety = self
            .concurrency
            .as_ref()
            .map(|r| r.passed)
            .unwrap_or(true);

        let total_proofs = self.memory_safety.len() as usize
            + self.type_soundness.as_ref().map(|r| r.obligations).unwrap_or(0);
        let total_discharged = self.memory_safety.iter().filter(|p| p.safe).count() as usize
            + self.type_soundness.as_ref().map(|r| r.obligations_discharged).unwrap_or(0);

        let stats = CertificateStats {
            type_safety_proven: type_safety,
            memory_safety_proven: memory_safety,
            concurrency_safety_proven: concurrency_safety,
            total_proofs,
            total_discharged,
            duration_ms: self.start_time.elapsed().as_millis() as u64,
        };

        let json = serialize_json(&self.module_name, now, &stats, &self.type_soundness, &self.memory_safety, &self.concurrency);

        SafetyCertificate {
            module_name: self.module_name,
            timestamp_unix_ms: now,
            stats,
            type_soundness: self.type_soundness,
            memory_safety: self.memory_safety,
            concurrency: self.concurrency,
            json,
        }
    }
}

fn serialize_json(
    module: &str,
    timestamp: u64,
    stats: &CertificateStats,
    type_soundness: &Option<SoundnessResult>,
    memory_safety: &[MemoryProofEntry],
    concurrency: &Option<ConcurrencyResult>,
) -> String {
    let json = serde_json::json!({
        "wclang_safety_certificate": {
            "module": module,
            "timestamp_unix_ms": timestamp,
            "stats": {
                "type_safety_proven": stats.type_safety_proven,
                "memory_safety_proven": stats.memory_safety_proven,
                "concurrency_safety_proven": stats.concurrency_safety_proven,
                "total_proofs": stats.total_proofs,
                "total_discharged": stats.total_discharged,
                "duration_ms": stats.duration_ms,
            },
            "type_soundness": type_soundness.as_ref().map(|r| serde_json::json!({
                "proved": r.proved,
                "obligations": r.obligations,
                "obligations_discharged": r.obligations_discharged,
                "counterexamples": r.counterexamples,
            })),
            "memory_safety": memory_safety.iter().map(|p| serde_json::json!({
                "axiom": p.axiom,
                "safe": p.safe,
                "counterexample": p.counterexample,
            })).collect::<Vec<_>>(),
            "concurrency": concurrency.as_ref().map(|c| serde_json::json!({
                "passed": c.passed,
                "races": c.races.len(),
                "unsend_types": c.unsend_types,
                "unsync_types": c.unsync_types,
            })),
        }
    });
    json.to_string()
}

impl SafetyCertificate {
    /// Pretty-print a human-readable summary.
    pub fn summary(&self) -> String {
        let mut s = String::new();
        s.push_str("=== WClang Safety Certificate ===\n");
        s.push_str(&format!("Module: {}\n", self.module_name));
        s.push_str(&format!("Timestamp: {} ms\n", self.timestamp_unix_ms));
        s.push('\n');
        s.push_str(&format!("Type Safety:     {}\n", if self.stats.type_safety_proven { "PROVEN" } else { "PENDING" }));
        s.push_str(&format!("Memory Safety:   {}\n", if self.stats.memory_safety_proven { "PROVEN" } else { "PENDING" }));
        s.push_str(&format!("Concurrency:     {}\n", if self.stats.concurrency_safety_proven { "PROVEN" } else { "PENDING" }));
        s.push('\n');
        s.push_str(&format!("Total Proofs:    {}\n", self.stats.total_proofs));
        s.push_str(&format!("Discharged:      {}\n", self.stats.total_discharged));
        s.push_str(&format!("Duration:        {} ms\n", self.stats.duration_ms));
        s
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::ast::{Expr, FuncDecl, Lit, Stmt, Block, BlockItem, ASTNode, Span};

    fn empty_fn() -> FuncDecl {
        FuncDecl {
            exported: false,
            name: Some("k".into()),
            params: vec![],
            return_type: Some("int".into()),
            body: Block {
                statements: vec![ASTNode {
                    span: Span { line: 1, column: 1 },
                    attributes: vec![],
                    node: BlockItem::Stmt(Stmt::Return(Some(Expr::Literal(Lit::Int(42))))),
                }],
            },
            noalloc: false,
            is_async: false,
            is_override: false,
            type_params: vec![],
            constraints: vec![],
        }
    }

    #[test]
    fn build_certificate_with_type_soundness() {
        let mut b = CertificateBuilder::new("test_module");
        b.prove_function(&empty_fn());
        let cert = b.build();
        assert!(cert.stats.type_safety_proven);
        let s = cert.summary();
        assert!(s.contains("WClang Safety Certificate"));
    }

    #[test]
    fn certificate_serializes_to_json() {
        let mut b = CertificateBuilder::new("json_module");
        b.prove_function(&empty_fn());
        let cert = b.build();
        let parsed: serde_json::Value = serde_json::from_str(&cert.json).unwrap();
        assert!(parsed["wclang_safety_certificate"]["module"].as_str().unwrap() == "json_module");
    }
}