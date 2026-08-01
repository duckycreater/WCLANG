use crate::frontend::ast::*;
use crate::ownership::borrow_intervals::{BorrowInterval, BorrowKind, BorrowTracker};
use crate::ownership::ownership_graph::VarId;
use std::collections::BTreeMap;
use colored::Colorize;

/// Timeline renderer for ownership/borrow visualization
pub struct TimelineRenderer {
    show_colors: bool,
    show_lifetimes: bool,
    width: usize,
}

impl TimelineRenderer {
    pub fn new() -> Self {
        TimelineRenderer {
            show_colors: true,
            show_lifetimes: true,
            width: 80,
        }
    }

    /// Render ownership timeline for a function
    pub fn render_ownership_timeline(&self, function_name: &str, tracker: &BorrowTracker) -> String {
        let mut out = String::new();
        
        // Header
        out.push_str(&format!("\n{} {}\n", "═".repeat(60).cyan(), "═".repeat(60).cyan()));
        out.push_str(&format!("{} Ownership/Borrow Timeline: {}\n", "╔".cyan(), function_name.bold().cyan()));
        out.push_str(&format!("{} {}\n", "╚".cyan(), "═".repeat(59).cyan()));
        
        // Collect all variables and their events
        let mut events: BTreeMap<String, Vec<TimelineEvent>> = BTreeMap::new();
        
        // Add ownership acquisition events
        for (owner, intervals) in &tracker.borrows {
            events.entry(owner.0.clone()).or_default();
            for interval in intervals {
                // Add borrow start event
                events.entry(owner.0.clone()).or_default().push(TimelineEvent {
                    step: interval.start_step,
                    event_type: EventType::BorrowStart,
                    borrower: Some(interval.borrower.0.clone()),
                    borrow_kind: Some(interval.kind.clone()),
                });
                // Add borrow end event
                events.entry(owner.0.clone()).or_default().push(TimelineEvent {
                    step: interval.end_step,
                    event_type: EventType::BorrowEnd,
                    borrower: Some(interval.borrower.0.clone()),
                    borrow_kind: Some(interval.kind.clone()),
                });
            }
        }
        
        if events.is_empty() {
            out.push_str(&"  No ownership events recorded\n".yellow());
            return out;
        }
        
        // Find max step for timeline scale
        let max_step = tracker.borrows.values()
            .flat_map(|v| v.iter())
            .map(|i| i.end_step)
            .max()
            .unwrap_or(10);
        
        // Render each variable's timeline
        for (var_name, var_events) in &events {
            out.push_str(&format!("\n  Variable: {}\n", var_name.green().bold()));
            out.push_str(&"  ┌".cyan());
            for i in 0..self.width.saturating_sub(20) {
                out.push_str(if i % 10 == 0 { "·" } else { "─" });
            }
            out.push_str("┐\n");
            
            // Render events on timeline
            out.push_str("  │");
            for i in 0..self.width.saturating_sub(20) {
                let step = (i * max_step) / (self.width.saturating_sub(20)).max(1);
                let has_event = var_events.iter().any(|e| e.step == step);
                
                if has_event {
                    let event = var_events.iter().find(|e| e.step == step).unwrap();
                    out.push_str(&match event.event_type {
                        EventType::BorrowStart => {
                            let symbol = match event.borrow_kind {
                                Some(BorrowKind::Mutable) if self.show_colors => "◆".red().to_string(),
                                Some(BorrowKind::Shared) if self.show_colors => "◇".yellow().to_string(),
                                Some(BorrowKind::Mutable) => "◆".to_string(),
                                Some(BorrowKind::Shared) => "◇".to_string(),
                                None => "○".to_string(),
                            };
                            symbol
                        }
                        EventType::BorrowEnd => {
                            let symbol = if self.show_colors { "○".cyan().to_string() } else { "○".to_string() };
                            symbol
                        }
                        EventType::Drop => {
                            let symbol = if self.show_colors { "✕".red().to_string() } else { "✕".to_string() };
                            symbol
                        }
                        EventType::Move => {
                            let symbol = if self.show_colors { "→".magenta().to_string() } else { "→".to_string() };
                            symbol
                        }
                    });
                } else {
                    out.push_str(" ");
                }
            }
            out.push_str("│\n");
            
            // Render step markers
            out.push_str("  │");
            for i in 0..self.width.saturating_sub(20) {
                if i % 10 == 0 {
                    let step = (i * max_step) / (self.width.saturating_sub(20)).max(1);
                    let step_str = format!("{:02}", step);
                    for (j, c) in step_str.chars().enumerate() {
                        if i + j < self.width.saturating_sub(20) {
                            out.push_str(&c.to_string());
                        }
                    }
                } else {
                    out.push_str(" ");
                }
            }
            out.push_str("│\n");
            
            // Bottom line
            out.push_str("  └");
            for _ in 0..self.width.saturating_sub(20) {
                out.push_str("─");
            }
            out.push_str("┘\n");
            
            // Legend for this variable
            out.push_str("  Legend: ");
            let has_mut = var_events.iter().any(|e| matches!(e.borrow_kind, Some(BorrowKind::Mutable)));
            let has_shared = var_events.iter().any(|e| matches!(e.borrow_kind, Some(BorrowKind::Shared)));
            
            if has_mut {
                out.push_str(&format!("◆ Mutable borrow  ", ));
            }
            if has_shared {
                out.push_str(&format!("◇ Shared borrow  ", ));
            }
            out.push_str("○ End of borrow\n");
        }
        
        // ASCII art timeline summary
        out.push_str(&format!("\n{} ASCII Timeline:\n", "╔".cyan()));
        out.push_str(&self.render_ascii_timeline(tracker));
        
        // Color legend
        out.push_str(&format!("\n{} Color Legend:\n", "╠".cyan()));
        out.push_str("  ");
        out.push_str(&format!("{} Owned variable\n", "●".green()));
        out.push_str("  ");
        out.push_str(&format!("{} Shared borrow (multiple allowed)\n", "◇".yellow()));
        out.push_str("  ");
        out.push_str(&format!("{} Mutable borrow (exclusive)\n", "◆".red()));
        out.push_str("  ");
        out.push_str(&format!("{} Moved (ownership transferred)\n", "→".magenta()));
        out.push_str("  ");
        out.push_str(&format!("{} Dropped/Freed\n", "✕".red()));
        out.push_str(&"╚".cyan());
        for _ in 0..59 { out.push_str("═"); }
        out.push_str("╝\n");
        
        out
    }

    /// Render a compact ASCII art timeline
    fn render_ascii_timeline(&self, tracker: &BorrowTracker) -> String {
        let mut out = String::new();
        
        // Group intervals by owner
        let mut owner_intervals: Vec<(String, &Vec<BorrowInterval>)> = tracker.borrows
            .iter()
            .map(|(k, v)| (k.0.clone(), v))
            .collect();
        
        owner_intervals.sort_by_key(|(name, _)| name.clone());
        
        for (owner, intervals) in owner_intervals {
            out.push_str(&format!("  {}: ", owner.green()));
            
            // Sort intervals by start
            let mut sorted = intervals.clone();
            sorted.sort_by_key(|i| i.start_step);
            
            for interval in &sorted {
                let bar = if self.show_colors {
                    match interval.kind {
                        BorrowKind::Mutable => {
                            format!("{}{}{}", "[".red(), "███".red(), "]".red())
                        }
                        BorrowKind::Shared => {
                            format!("{}{}{}", "[".yellow(), "▓▓▓".yellow(), "]".yellow())
                        }
                    }
                } else {
                    match interval.kind {
                        BorrowKind::Mutable => "[███]".to_string(),
                        BorrowKind::Shared => "[▓▓▓]".to_string(),
                    }
                };
                out.push_str(&format!("{} ", bar));
            }
            out.push_str("\n");
        }
        
        // Step legend
        out.push_str(&"  Steps: ".cyan());
        let max_step = tracker.borrows.values()
            .flat_map(|v| v.iter())
            .map(|i| i.end_step)
            .max()
            .unwrap_or(10);
        
        for i in (0..=max_step).step_by(2) {
            out.push_str(&format!("{:02} ", i));
        }
        out.push_str("\n");
        
        out
    }

    /// Render a single variable's borrow lifecycle
    pub fn render_variable_lifecycle(&self, var_name: &str, intervals: &[BorrowInterval]) -> String {
        let mut out = String::new();
        
        out.push_str(&format!("\n  {} Lifecycle for `{}`:\n", "╔".cyan(), var_name.green().bold()));
        
        // Start with ownership acquisition
        out.push_str(&format!("  {} {} → {} (owned)\n", "│".cyan(), "0".cyan(), var_name.green()));
        
        // Sort intervals
        let mut sorted = intervals.to_vec();
        sorted.sort_by_key(|i| i.start_step);
        
        for (idx, interval) in sorted.iter().enumerate() {
            let kind_str = match interval.kind {
                BorrowKind::Mutable => "mutable borrow",
                BorrowKind::Shared => "shared borrow",
            };
            
            let kind_color = match interval.kind {
                BorrowKind::Mutable if self.show_colors => kind_str.red().to_string(),
                BorrowKind::Shared if self.show_colors => kind_str.yellow().to_string(),
                _ => kind_str.to_string(),
            };
            
            out.push_str(&format!("  {} {} {} `{}` [step {} - {}]\n", 
                "├─".cyan(), 
                format!("borrow_{}", idx + 1).bold(), 
                kind_color,
                interval.borrower.0,
                interval.start_step,
                interval.end_step
            ));
        }
        
        // End with drop
        let max_step = intervals.iter().map(|i| i.end_step).max().unwrap_or(0);
        out.push_str(&format!("  {} {} (dropped at step {})\n", "└".cyan(), "✕".red(), max_step));
        
        out
    }

    /// Render borrow intervals with visual bars
    pub fn render_borrow_intervals(&self, tracker: &BorrowTracker) -> String {
        let mut out = String::new();
        out.push_str(&"\nBorrow Interval Visualization:\n".bold().cyan());
        out.push_str(&"─".repeat(60).cyan());
        out.push_str("\n");
        
        let max_step = tracker.borrows.values()
            .flat_map(|v| v.iter())
            .map(|i| i.end_step)
            .max()
            .unwrap_or(10)
            .max(20);
        
        for (owner, intervals) in &tracker.borrows {
            // Header
            out.push_str(&format!("\n{}: ", owner.to_string().green().bold()));
            
            // Render timeline bar
            let bar_width = 40;
            let mut bar = vec![' '; bar_width];
            
            for interval in intervals {
                let start = ((interval.start_step * bar_width) / max_step).min(bar_width - 1);
                let end = ((interval.end_step * bar_width) / max_step).min(bar_width - 1);
                
                for i in start..=end {
                    bar[i] = match interval.kind {
                        BorrowKind::Mutable => '█',
                        BorrowKind::Shared => '▓',
                    };
                }
            }
            
            let bar_str: String = if self.show_colors {
                let mut result = String::new();
                let mut current_kind: Option<BorrowKind> = None;
                
                for (i, c) in bar.iter().enumerate() {
                    if i == 0 || i == bar_width - 1 {
                        result.push(if self.show_colors { '┌' } else { '+' });
                        for _ in 0..bar_width - 2 {
                            result.push(if self.show_colors { '─' } else { '-' });
                        }
                        result.push(if self.show_colors { '┐' } else { '+' });
                        break;
                    }
                    
                    let kind = if *c == '█' { BorrowKind::Mutable } else { BorrowKind::Shared };

                    if Some(&kind) != current_kind.as_ref() {
                        result.push_str(&match kind {
                            BorrowKind::Mutable if self.show_colors => '█'.to_string().red().to_string(),
                            BorrowKind::Shared if self.show_colors => '▓'.to_string().yellow().to_string(),
                            BorrowKind::Mutable => '█'.to_string(),
                            BorrowKind::Shared => '▓'.to_string(),
                        });
                        current_kind = Some(kind);
                    } else {
                        result.push(*c);
                    }
                }
                result
            } else {
                bar.iter().collect()
            };
            
            out.push_str(&bar_str);
            out.push_str(&format!(" (0 ──────────────── {} steps)\n", max_step));
            
            // Legend for this owner's borrows
            for interval in intervals {
                let kind = match interval.kind {
                    BorrowKind::Mutable => "mutable",
                    BorrowKind::Shared => "shared",
                };
                out.push_str(&format!("    {} [{}..{}]\n", kind, interval.start_step, interval.end_step));
            }
        }
        
        out
    }
}

/// Timeline event types
#[derive(Debug, Clone)]
enum EventType {
    BorrowStart,
    BorrowEnd,
    Drop,
    Move,
}

/// A timeline event
#[derive(Debug, Clone)]
struct TimelineEvent {
    step: usize,
    event_type: EventType,
    borrower: Option<String>,
    borrow_kind: Option<BorrowKind>,
}

/// Legacy function for backward compatibility
pub fn render_timeline(owner: &str, start_a: usize, kind_a: &str, start_b: usize, kind_b: &str) -> String {
    let renderer = TimelineRenderer::new();
    let mut tracker = BorrowTracker::new();
    
    let kind_a_borrow = if kind_a == "mutable" { BorrowKind::Mutable } else { BorrowKind::Shared };
    let kind_b_borrow = if kind_b == "mutable" { BorrowKind::Mutable } else { BorrowKind::Shared };
    
    tracker.add_borrow(owner, &format!("borrow_{}", start_a), kind_a_borrow, start_a, start_a + 5);
    tracker.add_borrow(owner, &format!("borrow_{}", start_b), kind_b_borrow, start_b, start_b + 5);
    
    renderer.render_ownership_timeline(owner, &tracker)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timeline_renderer_new() {
        let renderer = TimelineRenderer::new();
        assert!(renderer.show_colors);
        assert!(renderer.show_lifetimes);
    }

    #[test]
    fn test_render_empty_timeline() {
        let tracker = BorrowTracker::new();
        let renderer = TimelineRenderer::new();
        let result = renderer.render_ownership_timeline("test_fn", &tracker);
        assert!(result.contains("Ownership/Borrow Timeline"));
    }

    #[test]
    fn test_render_variable_lifecycle() {
        let renderer = TimelineRenderer::new();
        let intervals = vec![
            BorrowInterval {
                kind: BorrowKind::Shared,
                start_step: 1,
                end_step: 5,
                borrower: VarId("borrow_1".to_string()),
            },
        ];
        let result = renderer.render_variable_lifecycle("x", &intervals);
        assert!(result.contains("Lifecycle"));
        assert!(result.contains("x"));
    }
}
