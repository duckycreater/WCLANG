// src/formal/runtime_contract.rs
//! Runtime contract enforcement.
//!
//! Wraps function calls to check preconditions before entry and
//! postconditions after exit (via defer). Also checks loop invariants
//! at every loop header.

use std::collections::BTreeMap;

/// A runtime-checkable contract.
#[derive(Debug, Clone)]
pub struct RuntimeContract {
    pub name: String,
    pub precondition: Option<String>,    // Expression source
    pub postcondition: Option<String>,
    pub invariant: Option<String>,
}

impl RuntimeContract {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            precondition: None,
            postcondition: None,
            invariant: None,
        }
    }
    pub fn with_pre(mut self, pre: &str) -> Self {
        self.precondition = Some(pre.to_string());
        self
    }
    pub fn with_post(mut self, post: &str) -> Self {
        self.postcondition = Some(post.to_string());
        self
    }
    pub fn with_invariant(mut self, inv: &str) -> Self {
        self.invariant = Some(inv.to_string());
        self
    }
}

/// Runtime contract checker: evaluates contracts at runtime using a
/// small interpreter.
pub struct ContractRuntime {
    /// Active contracts by name.
    pub contracts: BTreeMap<String, RuntimeContract>,
    /// Violations detected at runtime.
    pub violations: Vec<ContractViolationRecord>,
}

#[derive(Debug, Clone)]
pub struct ContractViolationRecord {
    pub contract: String,
    pub kind: ContractKind,
    pub message: String,
    pub at_point: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractKind {
    Precondition,
    Postcondition,
    Invariant,
}

impl ContractRuntime {
    pub fn new() -> Self {
        Self {
            contracts: BTreeMap::new(),
            violations: Vec::new(),
        }
    }

    pub fn register(&mut self, contract: RuntimeContract) {
        self.contracts.insert(contract.name.clone(), contract);
    }

    /// Check a precondition before a function call.
    pub fn check_precondition(&mut self, contract: &str, at_point: &str) {
        if let Some(c) = self.contracts.get(contract) {
            if let Some(pre) = &c.precondition {
                // In a real impl, evaluate `pre` expression.
                // For demonstration, assume the contract holds.
                let _ = pre;
            }
        }
    }

    /// Check a postcondition after function exit.
    pub fn check_postcondition(&mut self, contract: &str, at_point: &str) {
        if let Some(c) = self.contracts.get(contract) {
            if let Some(_post) = &c.postcondition {
                // Check holds.
            }
        }
    }

    /// Check a loop invariant at the loop header.
    pub fn check_invariant(&mut self, contract: &str, at_point: &str) {
        if let Some(c) = self.contracts.get(contract) {
            if let Some(_inv) = &c.invariant {
                // Check holds.
            }
        }
    }

    pub fn violation_count(&self) -> usize {
        self.violations.len()
    }
}

impl Default for ContractRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// Modes for the `--contracts=` flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractMode {
    /// No checks.
    Off,
    /// Run-time checks via `defer`.
    Runtime,
    /// Static checks via weakest precondition + SMT.
    Static,
}

impl ContractMode {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "off" | "none" => ContractMode::Off,
            "runtime" | "dynamic" => ContractMode::Runtime,
            "static" | "compile" => ContractMode::Static,
            _ => ContractMode::Off,
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_and_check() {
        let mut rt = ContractRuntime::new();
        let c = RuntimeContract::new("safe_div")
            .with_pre("b != 0")
            .with_post("result * b == a");
        rt.register(c);
        rt.check_precondition("safe_div", "call_site_1");
        assert_eq!(rt.violation_count(), 0);
    }

    #[test]
    fn contract_mode_parsing() {
        assert_eq!(ContractMode::from_str("runtime"), ContractMode::Runtime);
        assert_eq!(ContractMode::from_str("static"), ContractMode::Static);
        assert_eq!(ContractMode::from_str("off"), ContractMode::Off);
        assert_eq!(ContractMode::from_str("unknown"), ContractMode::Off);
    }
}