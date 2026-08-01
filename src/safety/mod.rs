//! Safety & proof engine: type soundness, memory safety, concurrency safety.
//!
//! Provides:
//! - `safety_rules`: the 3 core axioms of WClang memory safety.
//! - `proof_engine`:  the proof engine that verifies the axioms.
//! - `counter_example`: human-readable counterexample generation.
//! - `type_soundness`: type soundness proof (Progress + Preservation).
//! - `concurrency`:   concurrency safety proofs (Send/Sync, data races).
//! - `certificate`:   aggregate `SafetyCertificate` for export.

pub mod safety_rules;
pub mod proof_engine;
pub mod counter_example;
pub mod type_soundness;
pub mod concurrency;
pub mod certificate;

pub use safety_rules::{Axiom, SafetyRule, SafetyRuleKind};
pub use proof_engine::ProofEngine;
pub use counter_example::{CounterExample, CounterExampleBuilder, ExecutionTrace};
pub use type_soundness::{TypeSafetyProofEngine, SoundnessTheorem, SoundnessResult};
pub use concurrency::{
    ConcurrencySafetyProofEngine, ConcurrencyResult, RaceViolation, SyncKind,
};
pub use certificate::{
    SafetyCertificate, CertificateBuilder, CertificateFormat, CertificateStats,
};
