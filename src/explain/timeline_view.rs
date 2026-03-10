use colored::*;

pub fn render_timeline(owner: &str, start_a: usize, kind_a: &str, start_b: usize, kind_b: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("{}\n", "Memory Safety Timeline:".bold().cyan()));
    
    // Sort events
    let (first_step, first_kind, second_step, second_kind) = if start_a <= start_b {
        (start_a, kind_a, start_b, kind_b)
    } else {
        (start_b, kind_b, start_a, kind_a)
    };

    out.push_str(&format!("  Step {:02} │ {}\n", 0, format!("Variable `{}` acquired unique ownership", owner).green()));
    out.push_str("          │\n");
    out.push_str(&format!("  Step {:02} │ {}\n", first_step, format!("Active {} borrow begins", first_kind).yellow()));
    out.push_str("          │\n");
    out.push_str(&format!("  Step {:02} │ {}\n", second_step, format!("💥 CONFLICT: {} borrow attempted while previous borrow is still active!", second_kind).red().bold()));

    out
}
