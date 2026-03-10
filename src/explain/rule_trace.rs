use colored::*;

pub fn render_rule_trace(rule_id: &str, description: &str, fix_suggestion: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("{}\n", "Rule Trace Analysis:".bold().magenta()));
    
    out.push_str(&format!("  {} {}\n", "What:".bold(), "Multiple interfering borrows detected."));
    out.push_str(&format!("  {} [{}] {}\n", "Why:".bold(), rule_id.red().bold(), description));
    out.push_str(&format!("  {} {}\n", "How to fix:".bold(), fix_suggestion.green()));

    out
}
