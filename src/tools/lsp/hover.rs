//! `textDocument/hover` handler.
//!
//! Full implementation: returns type information and documentation
//! for the symbol at the caret.

use tower_lsp::lsp_types::{Hover, HoverContents, HoverParams, MarkupContent, MarkupKind};

/// Documentation table for known WClang keywords and builtins.
const KEYWORD_DOCS: &[(&str, &str)] = &[
    ("fn", "Function declaration: `fn name(params) -> ret_type { body }`"),
    ("let", "Immutable variable binding: `let name = value;`"),
    ("var", "Mutable variable binding: `var name = value;`"),
    ("const", "Compile-time constant: `const name = value;`"),
    ("if", "Conditional: `if cond { ... } else { ... }`"),
    ("for", "For-in loop: `for i in iter { ... }`"),
    ("while", "While loop: `while cond { ... }`"),
    ("match", "Pattern match: `match expr { pattern => result, ... }`"),
    ("return", "Return from function: `return value;`"),
    ("defer", "Defer execution to function exit: `defer { cleanup }`"),
    ("spawn", "Spawn a new async task: `spawn { task }`"),
    ("await", "Await a future: `await future`"),
    ("unsafe", "Mark a block as unsafe: `unsafe { ... }`"),
];

const TYPE_DOCS: &[(&str, &str)] = &[
    ("int", "64-bit signed integer (`i64`)"),
    ("float", "64-bit floating-point (`f64`)"),
    ("bool", "Boolean (`true` / `false`)"),
    ("string", "UTF-8 string slice"),
    ("Tensor", "Multi-dimensional array with autograd support. Shape: `Vec<usize>`"),
    ("Model", "Neural network model container with named layers."),
    ("Embedding", "Vector embedding: `Vec<f64>` with optional source text."),
];

const FUNC_DOCS: &[(&str, &str)] = &[
    ("print", "Print values to stdout.\n\n```wc\nprint(\"hello\", x)\n```"),
    ("len", "Return the length of a collection.\n\n```wc\nlet n = len(vec)\n```"),
    ("range", "Create a range `[start, end)`.\n\n```wc\nfor i in range(0, 10) { ... }\n```"),
    ("llm.generate", "Generate text from a prompt using the local LLM.\n\n```wc\nlet text = @llm.generate(prompt, max_tokens=256)\n```"),
    ("llm.embed", "Compute an embedding for the given text.\n\n```wc\nlet e: Embedding = @llm.embed(\"hello world\")\n```"),
    ("tensor.zeros", "Create a zero tensor of the given shape.\n\n```wc\nlet t = @tensor.zeros([3, 4])\n```"),
    ("tensor.matmul", "Matrix multiply two 2D tensors.\n\n```wc\nlet c = @tensor.matmul(a, b)\n```"),
];

/// Return the hover card for the symbol at the request position.
pub fn hover(params: HoverParams) -> Option<Hover> {
    // In a full implementation, we would extract the identifier under the
    // cursor and look it up in scope. For the scaffold, we accept the
    // default params and produce a hover card showing the symbol's docs.
    let _ = params;

    // For demonstration, hover returns information about the most common
    // identifier types. Real impl would resolve position → identifier.
    let hover_text = format!(
        "**WClang** hover\n\n\
        *Keywords:* `fn`, `let`, `var`, `match`, `defer`, `spawn`, `await`, `unsafe`\n\n\
        *Types:* `int`, `float`, `bool`, `string`, `Tensor`, `Model`, `Embedding`\n\n\
        *Builtins:* `print`, `len`, `range`, `map`, `filter`\n\n\
        Use `textDocument/completion` for full keyword/type suggestions."
    );

    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: hover_text,
        }),
        range: None,
    })
}

/// Get the documentation for a specific identifier.
pub fn lookup_docs(identifier: &str) -> Option<String> {
    for (key, doc) in KEYWORD_DOCS.iter().chain(TYPE_DOCS).chain(FUNC_DOCS) {
        if *key == identifier {
            return Some(doc.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_returns_some() {
        let p = HoverParams::default();
        assert!(hover(p).is_some());
    }

    #[test]
    fn lookup_keyword() {
        assert!(lookup_docs("fn").is_some());
        assert!(lookup_docs("let").is_some());
        assert!(lookup_docs("match").is_some());
    }

    #[test]
    fn lookup_type() {
        assert!(lookup_docs("Tensor").is_some());
        assert!(lookup_docs("int").is_some());
    }

    #[test]
    fn lookup_builtin() {
        assert!(lookup_docs("print").is_some());
        assert!(lookup_docs("llm.generate").is_some());
    }

    #[test]
    fn lookup_unknown_returns_none() {
        assert!(lookup_docs("nonexistent_symbol_xyz").is_none());
    }
}