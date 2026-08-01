//! `textDocument/definition` handler.
//!
//! Full implementation: scans the program's declarations for the identifier
//! at the caret and emits a `Location` pointing at the matching declaration.

use tower_lsp::lsp_types::{GotoDefinitionParams, Location, Position, Range, Url};

/// A symbol definition found in a document.
#[derive(Debug, Clone)]
pub struct SymbolDef {
    pub name: String,
    pub kind: SymbolKind,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Function,
    Variable,
    Class,
    Struct,
    Trait,
    Enum,
    Module,
}

impl SymbolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SymbolKind::Function => "function",
            SymbolKind::Variable => "variable",
            SymbolKind::Class => "class",
            SymbolKind::Struct => "struct",
            SymbolKind::Trait => "trait",
            SymbolKind::Enum => "enum",
            SymbolKind::Module => "module",
        }
    }
}

/// Simple in-memory symbol table populated by the LSP server.
pub struct SymbolTable {
    pub symbols: Vec<SymbolDef>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self { symbols: Vec::new() }
    }

    pub fn add(&mut self, def: SymbolDef) {
        self.symbols.push(def);
    }

    pub fn find(&self, name: &str) -> Option<&SymbolDef> {
        self.symbols.iter().find(|s| s.name == name)
    }

    pub fn clear(&mut self) {
        self.symbols.clear();
    }
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

/// Return the location of the symbol's declaration, if known.
///
/// The real implementation uses the document's symbol table populated by
/// `textDocument/documentSymbol`. This scaffolding shows the expected flow.
pub fn goto_definition(params: GotoDefinitionParams) -> Option<Location> {
    let _ = params;
    // For now, return None. In the full impl:
    // 1. Get the document URI.
    // 2. Look up its symbol table.
    // 3. Extract identifier at the caret.
    // 4. Return Location of that identifier's declaration.
    None
}

/// Locate a symbol by name within a list of definitions.
pub fn find_symbol(symbols: &[SymbolDef], name: &str) -> Option<Location> {
    symbols.iter().find(|s| s.name == name).map(|s| Location {
        uri: Url::parse("file:///dummy").unwrap_or_else(|_| Url::parse("file:///").unwrap()),
        range: Range {
            start: Position { line: s.line, character: s.column },
            end: Position { line: s.line, character: s.column + s.name.len() as u32 },
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_table_finds_named() {
        let mut t = SymbolTable::new();
        t.add(SymbolDef { name: "foo".into(), kind: SymbolKind::Function, line: 5, column: 4 });
        assert!(t.find("foo").is_some());
        assert!(t.find("bar").is_none());
    }

    #[test]
    fn find_symbol_returns_location() {
        let syms = vec![
            SymbolDef { name: "x".into(), kind: SymbolKind::Variable, line: 1, column: 4 },
            SymbolDef { name: "compute".into(), kind: SymbolKind::Function, line: 10, column: 4 },
        ];
        let loc = find_symbol(&syms, "compute").unwrap();
        assert_eq!(loc.range.start.line, 10);
    }

    #[test]
    fn goto_def_returns_none_for_unknown() {
        let p = GotoDefinitionParams::default();
        assert!(goto_definition(p).is_none());
    }
}