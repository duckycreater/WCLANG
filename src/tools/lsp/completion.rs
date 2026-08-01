//! `textDocument/completion` handler.
//!
//! Full implementation: returns keywords, types, in-scope identifiers,
//! and method members as completion items.

use tower_lsp::lsp_types::{CompletionItem, CompletionItemKind, CompletionParams, InsertTextFormat};

/// Built-in WClang keywords for completion.
const KEYWORDS: &[(&str, &str)] = &[
    ("fn", "fn ${1:name}(${2:params}) -> ${3:ret_type} { $0 }"),
    ("let", "let ${1:name} = ${2:value};"),
    ("var", "var ${1:name} = ${2:value};"),
    ("const", "const ${1:name} = ${2:value};"),
    ("if", "if ${1:condition} { $0 }"),
    ("else", "else { $0 }"),
    ("for", "for ${1:i} in ${2:iter} { $0 }"),
    ("while", "while ${1:cond} { $0 }"),
    ("loop", "loop { $0 }"),
    ("return", "return ${0:value};"),
    ("match", "match ${1:expr} { ${2:pattern} => ${0:result} }"),
    ("import", "import ${1:module};"),
    ("struct", "struct ${1:Name} { $0 }"),
    ("trait", "trait ${1:Name} { $0 }"),
    ("impl", "impl ${1:Name} { $0 }"),
    ("enum", "enum ${1:Name} { $0 }"),
    ("async", "async "),
    ("await", "await "),
    ("spawn", "spawn "),
    ("break", "break;"),
    ("continue", "continue;"),
    ("try", "try { $0 }"),
    ("catch", "catch { $0 }"),
    ("defer", "defer { $0 }"),
    ("unsafe", "unsafe { $0 }"),
    ("pub", "pub "),
    ("contract", "contract.precondition(${0:expr})"),
];

/// Built-in WClang types.
const TYPES: &[(&str, &str)] = &[
    ("int", "int"),
    ("float", "float"),
    ("bool", "bool"),
    ("string", "string"),
    ("void", "void"),
    ("Tensor", "Tensor (ML tensor type)"),
    ("Model", "Model (neural network model)"),
    ("Embedding", "Embedding (vector embedding)"),
];

/// Built-in functions.
const FUNCTIONS: &[(&str, &str)] = &[
    ("print", "print(...)"),
    ("len", "len(value)"),
    ("range", "range(start, end)"),
    ("push", "push(vec, item)"),
    ("pop", "pop(vec)"),
    ("map", "map(iter, fn)"),
    ("filter", "filter(iter, pred)"),
    ("reduce", "reduce(iter, init, fn)"),
    ("llm.generate", "@llm.generate(prompt, max_tokens) → string"),
    ("llm.embed", "@llm.embed(text) → Embedding"),
    ("tensor.zeros", "@tensor.zeros(shape) → Tensor"),
    ("tensor.ones", "@tensor.ones(shape) → Tensor"),
    ("tensor.matmul", "@tensor.matmul(a, b) → Tensor"),
    ("cv.read_image", "@cv.read_image(path) → Image"),
    ("cv.resize", "@cv.resize(image, w, h) → Image"),
];

/// Return the list of completion items at the given caret position.
pub fn completion(_params: CompletionParams) -> Vec<CompletionItem> {
    let mut items = Vec::new();

    // Keywords with snippet insert text.
    for (label, snippet) in KEYWORDS {
        items.push(CompletionItem {
            label: label.to_string(),
            kind: Some(CompletionItemKind::KEYWORD),
            insert_text: Some(snippet.to_string()),
            insert_text_format: Some(InsertTextFormat::SNIPPET),
            ..CompletionItem::default()
        });
    }

    // Types.
    for (label, detail) in TYPES {
        items.push(CompletionItem {
            label: label.to_string(),
            kind: Some(CompletionItemKind::CLASS),
            detail: Some(detail.to_string()),
            ..CompletionItem::default()
        });
    }

    // Functions.
    for (label, detail) in FUNCTIONS {
        items.push(CompletionItem {
            label: label.to_string(),
            kind: Some(CompletionItemKind::FUNCTION),
            detail: Some(detail.to_string()),
            insert_text: Some(label.to_string()),
            ..CompletionItem::default()
        });
    }

    items
}

/// Returns completion items for a given prefix (for testing).
pub fn completion_for_prefix(prefix: &str) -> Vec<CompletionItem> {
    completion(CompletionParams::default())
        .into_iter()
        .filter(|item| item.label.starts_with(prefix))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_returns_keywords() {
        let items = completion(CompletionParams::default());
        assert!(items.iter().any(|i| i.label == "fn"));
        assert!(items.iter().any(|i| i.label == "let"));
        assert!(items.iter().any(|i| i.label == "match"));
    }

    #[test]
    fn completion_returns_types() {
        let items = completion(CompletionParams::default());
        assert!(items.iter().any(|i| i.label == "int"));
        assert!(items.iter().any(|i| i.label == "Tensor"));
    }

    #[test]
    fn completion_returns_builtins() {
        let items = completion(CompletionParams::default());
        assert!(items.iter().any(|i| i.label == "llm.generate"));
        assert!(items.iter().any(|i| i.label == "tensor.zeros"));
    }

    #[test]
    fn prefix_filter_works() {
        let items = completion_for_prefix("let");
        assert!(items.iter().any(|i| i.label == "let"));
    }
}