use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Span {
    pub start: [usize; 2],
    pub end: [usize; 2],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExplainHint {
    pub state_before: String,
    pub state_after: String,
    pub fix_hint: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub rule: String,
    pub severity: String,
    pub message: String,
    pub span: Span,
    pub explain: ExplainHint,
}

impl Diagnostic {
    pub fn new(
        rule: &str,
        severity: &str,
        message: &str,
        start_line: usize,
        start_col: usize,
        end_line: usize,
        end_col: usize,
        state_before: &str,
        state_after: &str,
        fix_hint: &str,
    ) -> Self {
        Diagnostic {
            rule: rule.to_string(),
            severity: severity.to_string(),
            message: message.to_string(),
            span: Span {
                start: [start_line, start_col],
                end: [end_line, end_col],
            },
            explain: ExplainHint {
                state_before: state_before.to_string(),
                state_after: state_after.to_string(),
                fix_hint: fix_hint.to_string(),
            },
        }
    }
}
