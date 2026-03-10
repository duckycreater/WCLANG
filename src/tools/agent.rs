use miette::{Diagnostic, SourceSpan, NamedSource};
use thiserror::Error;
use std::fmt;
use colored::*;

#[derive(Error, Debug, Diagnostic)]
#[error("Syntax Error: {message}")]
#[diagnostic(
    code(wclang::syntax_error),
    help("{}", suggestion.as_deref().unwrap_or("Check the syntax near the highlighted area."))
)]
pub struct WcCompilerError {
    pub message: String,
    #[source_code]
    pub src: NamedSource<String>,
    #[label("Here")]
    pub span: SourceSpan,
    pub suggestion: Option<String>,
}

pub struct AgenticAssistant;

impl AgenticAssistant {
    pub fn new() -> Self {
        AgenticAssistant {}
    }

    pub fn analyze_and_suggest_fix(&self, code: &str, file_name: &str, error_msg: &str, line: usize, col: usize) {
        println!("{}", "\n=============================================".blue().bold());
        println!("{}", "🤖 Agentic Auto-Fixing Compiler Assistant 🤖".blue().bold());
        println!("{}", "=============================================\n".blue().bold());

        println!("{} {}", "Analyzing error...".yellow(), error_msg.red());

        // Basic heuristic for demonstration
        let mut suggestion = String::new();
        let mut fixed_code = String::new();

        if error_msg.contains("Expect ';'") {
            suggestion = "You seem to be missing a semicolon at the end of the statement.".to_string();
            fixed_code = self.apply_heuristic_fix(code, line, col, ";");
        } else if error_msg.contains("variable") {
            suggestion = "Did you forget to use 'let' or 'var' for this variable declaration?".to_string();
            fixed_code = self.apply_heuristic_fix(code, line, col, "let ");
        } else {
            suggestion = "The syntax appears incorrect. Try consulting the WClang documentation for proper usage.".to_string();
        }

        let offset = self.line_col_to_offset(code, line, col);
        let diag = WcCompilerError {
            message: error_msg.to_string(),
            src: NamedSource::new(file_name, code.to_string()),
            span: (offset, 1).into(),
            suggestion: Some(suggestion.clone()),
        };

        println!("{:?}\n", miette::Report::new(diag));

        if !fixed_code.is_empty() {
            println!("{}", "💡 Suggested Fix:".green().bold());
            println!("```wc");
            println!("{}", fixed_code.yellow());
            println!("```");
            println!("{}", "Press [Enter] to apply this fix automatically, or [Esc] to cancel.".dimmed());
        }
    }

    fn apply_heuristic_fix(&self, code: &str, line: usize, _col: usize, insertion: &str) -> String {
        let lines: Vec<&str> = code.lines().collect();
        let mut new_lines = Vec::new();

        for (i, l) in lines.iter().enumerate() {
            if i + 1 == line {
                if insertion == ";" {
                    new_lines.push(format!("{};", *l));
                } else if insertion == "let " {
                    new_lines.push(format!("let {}", *l));
                } else {
                    new_lines.push(l.to_string());
                }
            } else {
                new_lines.push(l.to_string());
            }
        }
        new_lines.join("\n")
    }

    fn line_col_to_offset(&self, code: &str, line: usize, col: usize) -> usize {
        let mut offset = 0;
        let mut cur_line = 1;
        let mut cur_col = 1;

        for c in code.chars() {
            if cur_line == line && cur_col == col {
                return offset;
            }
            offset += c.len_utf8();
            if c == '\n' {
                cur_line += 1;
                cur_col = 1;
            } else {
                cur_col += 1;
            }
        }
        offset
    }
}
