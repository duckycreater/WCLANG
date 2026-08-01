//! Convert a parsed WClang `Program` into LSP [`DocumentSymbol`]s.
//!
//! [`DocumentSymbol`]: tower_lsp::lsp_types::DocumentSymbol

use tower_lsp::lsp_types::{DocumentSymbol, Range, SymbolKind};

use crate::frontend::ast::{BlockItem, Decl, Program, Stmt};

/// Convert a parsed WClang [`Program`] into the hierarchical list of
/// [`DocumentSymbol`]s the editor renders in its outline / breadcrumbs
/// panel.
///
/// Top-level declarations become function/class/struct/trait/impl/enum
/// /component/module symbols. Variable declarations found inside
/// top-level expressions become `Variable` symbols nested under whatever
/// symbol best fits (or directly under the file otherwise).
pub fn document_symbols(program: &Program) -> Vec<DocumentSymbol> {
    let mut out = Vec::new();
    for node in &program.statements {
        let span = node.span;
        match &node.node {
            BlockItem::Decl(decl) => {
                if let Some(sym) = decl_to_symbol(decl, span.line, span.column) {
                    out.push(sym);
                }
            }
            BlockItem::Stmt(stmt) => {
                if let Some(sym) = stmt_to_symbol(stmt, span.line, span.column) {
                    out.push(sym);
                }
            }
            BlockItem::Expr(_) => {
                // Standalone expression at file scope — nothing
                // navigable enough to expose.
            }
        }
    }
    out
}

fn decl_to_symbol(decl: &Decl, line: usize, col: usize) -> Option<DocumentSymbol> {
    match decl {
        Decl::Func(f) => {
            let name = f.name.clone().unwrap_or_else(|| "<anonymous>".to_string());
            let detail = signature_of(f.is_async, &f.params, f.return_type.as_deref());
            Some(make_symbol(
                name,
                SymbolKind::FUNCTION,
                Some(detail),
                line,
                col,
            ))
        }
        Decl::Class(c) => Some(make_symbol(
            c.name.clone(),
            SymbolKind::CLASS,
            Some(format!("class{}", if c.base.is_some() { " extends ..." } else { "" })),
            line,
            col,
        )),
        Decl::Struct(s) => Some(make_symbol(
            s.name.clone(),
            SymbolKind::STRUCT,
            Some(format!("struct ({} fields)", s.fields.len())),
            line,
            col,
        )),
        Decl::Trait(t) => Some(make_symbol(
            t.name.clone(),
            SymbolKind::INTERFACE,
            Some(format!("trait ({} methods)", t.methods.len())),
            line,
            col,
        )),
        Decl::Impl(i) => Some(make_symbol(
            format!(
                "impl {}{}",
                i.trait_name.clone().unwrap_or_default(),
                if i.trait_name.is_some() { " for " } else { "" }
            ),
            SymbolKind::NAMESPACE,
            Some(i.target_type.clone()),
            line,
            col,
        )),
        Decl::Enum(e) => Some(make_symbol(
            e.name.clone(),
            SymbolKind::ENUM,
            Some(format!("enum ({} variants)", e.variants.len())),
            line,
            col,
        )),
        Decl::Module { name, .. } => Some(make_symbol(
            name.clone(),
            SymbolKind::MODULE,
            Some("module".to_string()),
            line,
            col,
        )),
        Decl::Component { name, params, .. } => Some(make_symbol(
            name.clone(),
            SymbolKind::CLASS,
            Some(format!("component ({} params)", params.len())),
            line,
            col,
        )),
        Decl::Server { .. } => Some(make_symbol(
            "<server>".to_string(),
            SymbolKind::NAMESPACE,
            Some("server declaration".to_string()),
            line,
            col,
        )),
        Decl::Macro { name, .. } => Some(make_symbol(
            name.clone(),
            SymbolKind::FUNCTION,
            Some("macro".to_string()),
            line,
            col,
        )),
        Decl::Capability { .. } | Decl::Import { .. } | Decl::Use { .. } | Decl::TypeAlias { .. } => {
            None
        }
    }
}

fn stmt_to_symbol(stmt: &Stmt, line: usize, col: usize) -> Option<DocumentSymbol> {
    match stmt {
        Stmt::VarDecl { mutable, name, type_ann, .. } => Some(make_symbol(
            name.clone(),
            SymbolKind::VARIABLE,
            Some(format!(
                "{}{}",
                if *mutable { "var " } else { "let " },
                type_ann.clone().unwrap_or_default()
            )),
            line,
            col,
        )),
        Stmt::ConstDecl { name, .. } => Some(make_symbol(
            name.clone(),
            SymbolKind::CONSTANT,
            Some("const".to_string()),
            line,
            col,
        )),
        Stmt::Signal { name, .. } => Some(make_symbol(
            name.clone(),
            SymbolKind::VARIABLE,
            Some("signal".to_string()),
            line,
            col,
        )),
        _ => None,
    }
}

fn signature_of(is_async: bool, params: &[crate::frontend::ast::Param], ret: Option<&str>) -> String {
    let mut s = String::new();
    if is_async {
        s.push_str("async ");
    }
    s.push('(');
    let mut first = true;
    for p in params {
        if !first {
            s.push_str(", ");
        }
        first = false;
        s.push_str(&p.name);
        if let Some(t) = &p.type_ann {
            s.push_str(": ");
            s.push_str(t);
        }
    }
    s.push(')');
    if let Some(r) = ret {
        s.push_str(" -> ");
        s.push_str(r);
    }
    s
}

fn make_symbol(name: String, kind: SymbolKind, detail: Option<String>, line: usize, col: usize) -> DocumentSymbol {
    let pos = tower_lsp::lsp_types::Position::new(saturating_sub_1(line), saturating_sub_1(col));
    let range = Range::new(pos, pos);
    DocumentSymbol {
        name,
        detail,
        kind,
        tags: None,
        deprecated: None,
        range,
        selection_range: range,
        children: None,
    }
}

fn saturating_sub_1(n: usize) -> u32 {
    u32::try_from(n.saturating_sub(1)).unwrap_or(0)
}
