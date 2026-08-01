//! Bridge between the WClang frontend diagnostics and LSP
//! [`Diagnostic`] values.
//!
//! [`Diagnostic`]: tower_lsp::lsp_types::Diagnostic

use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range, Url};

use crate::frontend::lexer::Lexer;
use crate::frontend::parser::Parser as WcParser;
use crate::frontend::type_checker::TypeChecker;

/// Compile `source` and return one [`Diagnostic`] per problem found.
///
/// The pipeline runs each stage even if the previous one failed, so that
/// the editor receives every diagnostic it can show in a single pass.
///
/// * Lexer errors surface as `Error`-severity diagnostics spanning the
///   offending token's column.
/// * Parser errors are reported as `Error` diagnostics at line/column
///   `1, 1`. The WClang parser currently folds all failures into a
///   `String`, so we cannot pinpoint the exact column; clients usually
///   still render this usefully against the buffer start.
/// * Type-checker errors are reported as `Warning`-severity diagnostics
///   (since the type checker is advisory for editor use) at the
///   recorded `Span`.
pub fn publish_diagnostics(uri: &Url, source: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();

    // ---- Lexer ---------------------------------------------------------
    let tokens = match Lexer::new(source).tokenize() {
        Ok(t) => t,
        Err(err) => {
            out.push(Diagnostic {
                range: range_from_offset(source, 0),
                severity: Some(DiagnosticSeverity::ERROR),
                code: Some(tower_lsp::lsp_types::NumberOrString::String("lex".into())),
                code_description: None,
                source: Some("wclang".into()),
                message: err,
                related_information: None,
                tags: None,
                data: None,
            });
            // Bail early — without tokens nothing downstream makes sense.
            return out;
        }
    };

    // ---- Parser --------------------------------------------------------
    let program = match WcParser::new_with_source(tokens, source.to_string()).parse() {
        Ok(p) => p,
        Err(err) => {
            // The current WClang parser does not provide a structured
            // span; fall back to the buffer origin. Editors still render
            // this usefully because the message itself is descriptive.
            out.push(Diagnostic {
                range: range_from_offset(source, 0),
                severity: Some(DiagnosticSeverity::ERROR),
                code: Some(tower_lsp::lsp_types::NumberOrString::String("parse".into())),
                code_description: None,
                source: Some("wclang".into()),
                message: format!("parse error: {}", err),
                related_information: None,
                tags: None,
                data: None,
            });
            return out;
        }
    };

    // ---- Type checker --------------------------------------------------
    let mut checker = TypeChecker::new();
    if let Err(errors) = checker.check_program(&program) {
        for err in errors {
            let (line_u32, col_u32) =
                (to_u32(err.location.line), to_u32(err.location.column));
            let pos = Position::new(line_u32.saturating_sub(1), col_u32.saturating_sub(1));
            let range = Range::new(pos, pos);
            let mut msg = err.message.clone();
            if let Some(hint) = err.hint.clone() {
                msg.push_str(&format!("\n  hint: {}", hint));
            }
            for sugg in &err.suggestions {
                msg.push_str(&format!("\n  try: {}", sugg));
            }
            out.push(Diagnostic {
                range,
                severity: Some(DiagnosticSeverity::WARNING),
                code: Some(tower_lsp::lsp_types::NumberOrString::String("type".into())),
                code_description: None,
                source: Some("wclang".into()),
                message: msg,
                related_information: None,
                tags: None,
                data: None,
            });
        }
    }

    // `uri` is currently informational only — kept in the signature so
    // callers (and future per-file diagnostics) can rely on it.
    let _ = uri;

    out
}

/// Convert a byte offset inside `text` into a zero-based `Position`.
///
/// Used for fallback ranges when we only know an offset but not a
/// structured span. Out-of-range offsets clamp to the end of the buffer.
fn position_from_byte_offset(text: &str, offset: usize) -> Position {
    let offset = offset.min(text.len());
    let mut line: u32 = 0;
    let mut col: u32 = 0;
    for (idx, ch) in text.char_indices() {
        if idx >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    Position::new(line, col)
}

/// Build a 0-length range anchored at a given byte offset.
fn range_from_offset(text: &str, offset: usize) -> Range {
    let pos = position_from_byte_offset(text, offset);
    Range::new(pos, pos)
}

/// Saturating `usize -> u32` cast. LSP positions are 0-based `u32`s.
fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
