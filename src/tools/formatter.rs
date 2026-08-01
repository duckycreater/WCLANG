//! Code Formatter for WClang
//! 
//! Provides configurable code formatting with support for various style options.

use std::path::{Path, PathBuf};
use std::fs;
use std::io::{self, Write};

/// Formatter options for configuring style
#[derive(Debug, Clone)]
pub struct FormatOptions {
    /// Indentation style
    pub indent_style: IndentStyle,
    /// Number of spaces per indent (when using spaces)
    pub indent_size: usize,
    /// Maximum line length before wrapping
    pub max_line_length: usize,
    /// Whether to remove trailing whitespace
    pub trim_trailing_whitespace: bool,
    /// Whether to add semicolons after statements
    pub insert_semicolons: bool,
    /// Space inside brackets
    pub bracket_spacing: bool,
    /// Add trailing comma in multi-line arrays/objects
    pub trailing_comma: TrailingComma,
    /// Whether to use tabs for indentation
    pub use_tabs: bool,
    /// Whether to format single-line items
    pub format_single_line: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            indent_style: IndentStyle::Space,
            indent_size: 4,
            max_line_length: 100,
            trim_trailing_whitespace: true,
            insert_semicolons: true,
            bracket_spacing: true,
            trailing_comma: TrailingComma::Never,
            use_tabs: false,
            format_single_line: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentStyle {
    Space,
    Tab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailingComma {
    Never,
    Always,
    MultiLineOnly,
}

/// Code formatter for WClang source files
#[derive(Debug, Clone)]
pub struct Formatter {
    options: FormatOptions,
}

impl Formatter {
    /// Create a new formatter with default options
    pub fn new() -> Self {
        Self::with_options(FormatOptions::default())
    }

    /// Create a new formatter with custom options
    pub fn with_options(options: FormatOptions) -> Self {
        Self { options }
    }

    /// Format source code string
    pub fn format_source(&self, source: &str) -> String {
        self.format_string(source)
    }

    /// Main formatting function
    pub fn format_string(&self, source: &str) -> String {
        let mut result = String::new();
        let mut line_start = true;
        let mut indent_level = 0;
        let mut in_string = false;
        let mut string_char = ' ';
        let mut in_comment = false;
        let mut in_block_comment = false;
        let mut prev_char = ' ';
        let mut spaces_after_brace = 0;

        for (i, c) in source.char_indices() {
            // Handle comments
            if in_block_comment {
                if prev_char == '*' && c == '/' {
                    in_block_comment = false;
                    result.push(c);
                    prev_char = c;
                    continue;
                }
                result.push(c);
                prev_char = c;
                continue;
            }

            if in_comment {
                if c == '\n' {
                    result.push(c);
                    in_comment = false;
                    line_start = true;
                    prev_char = c;
                    continue;
                }
                result.push(c);
                prev_char = c;
                continue;
            }

            // Handle string literals
            if in_string {
                result.push(c);
                if c == '\\' && prev_char != '\\' {
                    // Skip next character (escape sequence)
                    if let Some(next_c) = source.chars().nth(i + 1) {
                        result.push(next_c);
                        prev_char = next_c;
                        continue;
                    }
                } else if c == string_char && prev_char != '\\' {
                    in_string = false;
                }
                prev_char = c;
                continue;
            }

            // Start of string or comment
            if c == '"' || c == '\'' {
                in_string = true;
                string_char = c;
                result.push(c);
                prev_char = c;
                continue;
            }

            if prev_char != '\\' && c == '/' {
                if let Some(next_c) = source.chars().nth(i + 1) {
                    if next_c == '/' {
                        in_comment = true;
                        result.push(c);
                        prev_char = c;
                        continue;
                    } else if next_c == '*' {
                        in_block_comment = true;
                        result.push(c);
                        prev_char = c;
                        continue;
                    }
                }
            }

            // Handle whitespace
            if c.is_whitespace() {
                if c == '\n' {
                    // Trim trailing whitespace if enabled
                    if self.options.trim_trailing_whitespace {
                        while result.ends_with(' ') || result.ends_with('\t') {
                            result.pop();
                        }
                    }
                    result.push(c);
                    line_start = true;
                    spaces_after_brace = 0;
                } else if line_start {
                    // Skip leading whitespace (will add proper indentation)
                } else if spaces_after_brace > 0 {
                    spaces_after_brace += 1;
                    if spaces_after_brace <= self.options.indent_size + 1 {
                        result.push(c);
                    }
                } else {
                    result.push(c);
                }
                prev_char = c;
                continue;
            }

            line_start = false;

            // Handle braces for indentation
            if c == '{' {
                // Add newline and indent before opening brace
                if !result.is_empty() && !result.ends_with('\n') {
                    result.push('\n');
                }
                result.push_str(&self.get_indent(indent_level));
                indent_level += 1;
                result.push(c);
                spaces_after_brace = 1;
            } else if c == '}' {
                indent_level = indent_level.saturating_sub(1);
                if !result.ends_with('\n') {
                    result.push('\n');
                }
                result.push_str(&self.get_indent(indent_level));
                result.push(c);
                spaces_after_brace = 0;
                
                // Handle trailing comma
                match self.options.trailing_comma {
                    TrailingComma::Always => {
                        // Skip for now, complex to implement properly
                    }
                    TrailingComma::MultiLineOnly => {
                        // Skip for now
                    }
                    TrailingComma::Never => {}
                }
            } else if c == ';' {
                result.push(c);
                if self.options.insert_semicolons {
                    // Semicolon already present, ensure proper spacing
                }
            } else if c == ':' {
                result.push(c);
                // Add space after colon in objects
                if !result.ends_with(' ') {
                    result.push(' ');
                }
            } else {
                result.push(c);
            }

            prev_char = c;
        }

        // Final cleanup
        if self.options.trim_trailing_whitespace {
            while result.ends_with(' ') || result.ends_with('\t') {
                result.pop();
            }
            while result.ends_with("\n\n\n") {
                result.pop();
            }
        }

        result
    }

    /// Format a file in place
    pub fn format_file(&self, path: &Path) -> io::Result<()> {
        let content = fs::read_to_string(path)?;
        let formatted = self.format_string(&content);
        
        let mut file = fs::File::create(path)?;
        file.write_all(formatted.as_bytes())?;
        
        Ok(())
    }

    /// Format multiple files
    pub fn format_files(&self, paths: &[PathBuf]) -> Vec<(PathBuf, io::Result<()>)> {
        paths.iter()
            .map(|p| (p.clone(), self.format_file(p)))
            .collect()
    }

    /// Get indentation string based on current options
    fn get_indent(&self, level: usize) -> String {
        if self.options.use_tabs {
            "\t".repeat(level)
        } else {
            " ".repeat(level * self.options.indent_size)
        }
    }

    /// Check if code needs formatting
    pub fn needs_formatting(&self, source: &str) -> bool {
        let formatted = self.format_string(source);
        formatted != source
    }

    /// Format with diff output
    pub fn format_with_diff(&self, source: &str) -> String {
        let formatted = self.format_string(source);
        
        if formatted == source {
            String::new()
        } else {
            format!("--- Original\n+++ Formatted\n@@ -1 +1 @@\n-{}\n+{}", 
                source.lines().take(5).collect::<Vec<_>>().join("\n"),
                formatted.lines().take(5).collect::<Vec<_>>().join("\n"))
        }
    }
}

impl Default for Formatter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_formatting() {
        let formatter = Formatter::new();
        let source = "fn main() { return 42; }";
        let formatted = formatter.format_string(source);
        assert!(formatted.contains('\n'));
    }

    #[test]
    fn test_trim_trailing_whitespace() {
        let formatter = Formatter::new();
        let source = "fn test() {}\n   \n";
        let formatted = formatter.format_string(source);
        assert!(!formatted.ends_with("   \n"));
    }
}
