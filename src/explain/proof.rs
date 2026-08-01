use serde::{Serialize, Deserialize};
use colored::*;
use std::collections::HashMap;

/// Safety certificate with full proof tree support
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyCertificate {
    pub function: String,
    pub rules_checked: Vec<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof_tree: Option<ProofTree>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

impl SafetyCertificate {
    /// Create a new safety certificate (backward compatible)
    pub fn new(function: &str, rules_checked: Vec<&str>) -> Self {
        SafetyCertificate {
            function: function.to_string(),
            rules_checked: rules_checked.into_iter().map(|s| s.to_string()).collect(),
            status: "safe".to_string(),
            proof_tree: None,
            proof_id: None,
            timestamp: Some(chrono_timestamp()),
        }
    }

    /// Create a safety certificate with a proof tree
    pub fn with_proof(function: &str, rules_checked: Vec<String>, proof_tree: ProofTree) -> Self {
        SafetyCertificate {
            function: function.to_string(),
            rules_checked,
            status: "safe".to_string(),
            proof_tree: Some(proof_tree),
            proof_id: Some(generate_proof_id()),
            timestamp: Some(chrono_timestamp()),
        }
    }

    /// Render the full proof tree in text format
    pub fn render_proof_tree_text(&self) -> String {
        if let Some(tree) = &self.proof_tree {
            let mut out = String::new();
            
            out.push_str(&format!("\n{}", "═".repeat(70).cyan()));
            out.push_str(&format!("\n{} SAFETY PROOF CERTIFICATE\n", "╔".cyan()));
            out.push_str(&format!("{} {}\n", "╚".cyan(), "═".repeat(69).cyan()));
            
            out.push_str(&format!("  Proof ID: {}\n", self.proof_id.as_deref().unwrap_or("N/A").bold()));
            out.push_str(&format!("  Function: {}\n", self.function.green().bold()));
            out.push_str(&format!("  Status:   {}\n", self.status.green().bold()));
            out.push_str(&format!("  Timestamp: {}\n", self.timestamp.as_deref().unwrap_or("N/A")));
            
            out.push_str(&format!("\n  {} Verified Rules:\n", "╠".cyan()));
            for rule in &self.rules_checked {
                out.push_str(&format!("    ✓ {}\n", rule.green()));
            }
            
            out.push_str(&format!("\n{}", "─".repeat(70).cyan()));
            out.push_str(&format!("\n{} PROOF TREE:\n", "╠".cyan()));
            
            for (idx, step) in tree.steps.iter().enumerate() {
                out.push_str(&format!("  [Step {:02}] ", step.step_number));
                out.push_str(&format!("{}: ", step.rule_id.cyan().bold()));
                out.push_str(&format!("{}\n", step.description));
                
                if let Some(premise) = &step.premise {
                    out.push_str(&format!("         Premise: {}\n", premise.dimmed()));
                }
                if let Some(conclusion) = &step.conclusion {
                    out.push_str(&format!("         → {}\n", conclusion.green()));
                }
                
                if idx < tree.steps.len() - 1 {
                    out.push_str("         │\n");
                }
            }
            
            out.push_str(&format!("\n{}", "─".repeat(70).cyan()));
            out.push_str(&format!("\n{} RESULT: ", "╠".cyan()));
            
            match tree.result.as_ref().unwrap_or(&ProofResult::ProvedSafe) {
                ProofResult::ProvedSafe => {
                    out.push_str(&format!("{} PROVED SAFE\n", "✓".green().bold()));
                }
                ProofResult::ProofFailed { rule, reason } => {
                    out.push_str(&format!("{} PROOF FAILED\n", "✗".red().bold()));
                    out.push_str(&format!("  Failed Rule: {}\n", rule.red()));
                    out.push_str(&format!("  Reason: {}\n", reason.red()));
                }
                ProofResult::Inconclusive { reason } => {
                    out.push_str(&format!("{} INCONCLUSIVE\n", "?".yellow().bold()));
                    out.push_str(&format!("  Reason: {}\n", reason.yellow()));
                }
            }
            
            out.push_str(&format!("{}\n", "═".repeat(70).cyan()));
            
            out
        } else {
            // Fallback for certificates without proof trees
            let mut out = String::new();
            out.push_str(&format!("Safety Certificate for {}\n", self.function));
            out.push_str(&format!("Status: {}\n", self.status));
            out.push_str(&format!("Rules checked: {:?}\n", self.rules_checked));
            out
        }
    }

    /// Render in JSON format for tooling integration
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| {
            r#"{"error": "Failed to serialize certificate"}"#.to_string()
        })
    }

    /// Check if this certificate proves safety
    pub fn is_proved_safe(&self) -> bool {
        self.status == "safe"
    }

    /// Get the number of rules verified
    pub fn rules_verified_count(&self) -> usize {
        self.rules_checked.len()
    }
}

/// Proof tree containing all proof steps
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofTree {
    pub function_name: String,
    pub steps: Vec<ProofStep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<ProofResult>,
}

impl ProofTree {
    pub fn new(function_name: String) -> Self {
        ProofTree {
            function_name,
            steps: Vec::new(),
            result: None,
        }
    }

    pub fn add_step(&mut self, step: ProofStep) {
        self.steps.push(step);
    }

    pub fn set_result(&mut self, result: ProofResult) {
        self.result = Some(result);
    }

    /// Get the total number of proof steps
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    /// Check if the proof was successful
    pub fn is_proved(&self) -> bool {
        matches!(self.result, Some(ProofResult::ProvedSafe))
    }
}

/// A single step in the proof
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofStep {
    pub step_number: usize,
    pub rule_id: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub premise: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<String>,
}

impl ProofStep {
    pub fn new(step_number: usize, rule_id: String, description: String, 
               premise: Option<String>, conclusion: Option<String>) -> Self {
        ProofStep {
            step_number,
            rule_id,
            description,
            premise,
            conclusion,
        }
    }

    /// Render this step as a formatted string
    pub fn render(&self) -> String {
        let mut out = format!("[Step {:02}] {}: {}", 
            self.step_number, 
            self.rule_id.bold(), 
            self.description
        );
        
        if let Some(p) = &self.premise {
            out.push_str(&format!("\n  Premise: {}", p));
        }
        
        if let Some(c) = &self.conclusion {
            out.push_str(&format!("\n  → {}", c));
        }
        
        out
    }
}

/// Result of a proof
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "details")]
pub enum ProofResult {
    #[serde(rename = "proved_safe")]
    ProvedSafe,
    #[serde(rename = "proof_failed")]
    ProofFailed {
        rule: String,
        reason: String,
    },
    #[serde(rename = "inconclusive")]
    Inconclusive {
        reason: String,
    },
}

impl ProofResult {
    /// Check if this result indicates success
    pub fn is_success(&self) -> bool {
        matches!(self, ProofResult::ProvedSafe)
    }

    /// Get a human-readable summary
    pub fn summary(&self) -> String {
        match self {
            ProofResult::ProvedSafe => "All safety rules verified".to_string(),
            ProofResult::ProofFailed { rule, reason } => {
                format!("Proof failed at {}: {}", rule, reason)
            }
            ProofResult::Inconclusive { reason } => {
                format!("Proof inconclusive: {}", reason)
            }
        }
    }
}

/// Generate a unique proof ID
fn generate_proof_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("proof_{:x}_{:x}", duration.as_secs(), duration.subsec_nanos())
}

/// Get current timestamp
fn chrono_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    // Simple UTC timestamp format
    let days = secs / 86400;
    let years = days / 365 + 1970;
    let remaining_days = days % 365;
    let months = remaining_days / 30;
    let day = remaining_days % 30;
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", 
        years, months + 1, day + 1,
        (secs % 86400) / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// Proof context for tracking proof state
#[derive(Debug, Clone)]
pub struct ProofContext {
    pub current_step: usize,
    pub verified_rules: Vec<String>,
    pub failed_rules: Vec<String>,
    pub variables_tracked: HashMap<String, VariableProofState>,
}

impl ProofContext {
    pub fn new() -> Self {
        ProofContext {
            current_step: 0,
            verified_rules: Vec::new(),
            failed_rules: Vec::new(),
            variables_tracked: HashMap::new(),
        }
    }

    pub fn next_step(&mut self) -> usize {
        self.current_step += 1;
        self.current_step
    }

    pub fn verify_rule(&mut self, rule: &str) {
        self.verified_rules.push(rule.to_string());
    }

    pub fn fail_rule(&mut self, rule: &str) {
        self.failed_rules.push(rule.to_string());
    }
}

/// State of a variable in the proof
#[derive(Debug, Clone)]
pub struct VariableProofState {
    pub name: String,
    pub owner: Option<String>,
    pub is_moved: bool,
    pub active_borrows: Vec<String>,
}

impl Default for ProofContext {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safety_certificate_new() {
        let cert = SafetyCertificate::new("test_fn", vec!["RULE_1", "RULE_2"]);
        assert_eq!(cert.function, "test_fn");
        assert_eq!(cert.rules_checked.len(), 2);
        assert!(cert.is_proved_safe());
    }

    #[test]
    fn test_safety_certificate_with_proof() {
        let mut proof_tree = ProofTree::new("test_fn".to_string());
        proof_tree.add_step(ProofStep::new(
            1,
            "RULE_1".to_string(),
            "Testing rule 1".to_string(),
            None,
            Some("Rule 1 holds".to_string()),
        ));
        proof_tree.set_result(ProofResult::ProvedSafe);

        let cert = SafetyCertificate::with_proof("test_fn", vec!["RULE_1".to_string()], proof_tree);
        assert!(cert.is_proved_safe());
        assert!(cert.proof_tree.is_some());
    }

    #[test]
    fn test_proof_tree_step_count() {
        let mut tree = ProofTree::new("test".to_string());
        tree.add_step(ProofStep::new(1, "A".to_string(), "A".to_string(), None, None));
        tree.add_step(ProofStep::new(2, "B".to_string(), "B".to_string(), None, None));
        assert_eq!(tree.step_count(), 2);
    }

    #[test]
    fn test_proof_result_is_success() {
        assert!(ProofResult::ProvedSafe.is_success());
        assert!(!ProofResult::ProofFailed { rule: "A".to_string(), reason: "B".to_string() }.is_success());
        assert!(!ProofResult::Inconclusive { reason: "C".to_string() }.is_success());
    }

    #[test]
    fn test_proof_tree_is_proved() {
        let mut tree = ProofTree::new("test".to_string());
        assert!(!tree.is_proved());
        
        tree.set_result(ProofResult::ProvedSafe);
        assert!(tree.is_proved());
    }

    #[test]
    fn test_render_proof_tree_text() {
        let mut proof_tree = ProofTree::new("main".to_string());
        proof_tree.add_step(ProofStep::new(
            1,
            "NO_DANGLING_POINTER".to_string(),
            "Checking no dangling pointers".to_string(),
            Some("Lifetime(borrow) ⊆ Lifetime(owner)".to_string()),
            Some("Verified".to_string()),
        ));
        proof_tree.set_result(ProofResult::ProvedSafe);

        let cert = SafetyCertificate::with_proof("main", vec!["NO_DANGLING_POINTER".to_string()], proof_tree);
        let text = cert.render_proof_tree_text();
        
        assert!(text.contains("SAFETY PROOF CERTIFICATE"));
        assert!(text.contains("PROVED SAFE"));
        assert!(text.contains("NO_DANGLING_POINTER"));
    }

    #[test]
    fn test_proof_certificate_json() {
        let cert = SafetyCertificate::new("test", vec!["RULE_1"]);
        let json = cert.to_json();
        assert!(json.contains("test"));
        assert!(serde_json::from_str::<SafetyCertificate>(&json).is_ok());
    }
}
