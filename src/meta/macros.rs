// Compile-time macros - Hygienic macro system for WClang
// Phase 11: Innovative Features

use crate::frontend::ast::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Unique mark for hygiene system
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Mark(u64);

/// Hygiene context tracks marks and generates unique symbols
#[derive(Debug, Clone)]
pub struct HygieneContext {
    marks: Vec<Mark>,
    gensym_counter: u64,
    site_marks: HashMap<Span, Vec<Mark>>,
}

impl Default for HygieneContext {
    fn default() -> Self {
        Self::new()
    }
}

impl HygieneContext {
    pub fn new() -> Self {
        HygieneContext {
            marks: vec![Mark(0)],
            gensym_counter: 0,
            site_marks: HashMap::new(),
        }
    }

    /// Push a new mark onto the stack
    pub fn push_mark(&mut self) -> Mark {
        let mark = Mark(self.marks.len() as u64);
        self.marks.push(mark.clone());
        mark
    }

    /// Pop the top mark from the stack
    pub fn pop_mark(&mut self) -> Option<Mark> {
        if self.marks.len() > 1 {
            self.marks.pop()
        } else {
            None
        }
    }

    /// Get current mark (top of stack)
    pub fn current_mark(&self) -> Mark {
        self.marks.last().cloned().unwrap_or(Mark(0))
    }

    /// Generate a unique symbol
    pub fn gensym(&mut self, prefix: &str) -> String {
        self.gensym_counter += 1;
        format!("{}{}", prefix, self.gensym_counter)
    }

    /// Mark a specific span with marks
    pub fn mark_span(&mut self, span: Span) -> Vec<Mark> {
        let marks: Vec<Mark> = self.marks.clone();
        self.site_marks.insert(span, marks.clone());
        marks
    }

    /// Get marks for a specific span
    pub fn get_span_marks(&self, span: &Span) -> Option<&Vec<Mark>> {
        self.site_marks.get(span)
    }

    /// Create a hygiene context with a fresh mark
    pub fn with_fresh_mark() -> (Self, Mark) {
        let mut ctx = Self::new();
        let mark = ctx.push_mark();
        (ctx, mark)
    }

    /// Clear all site-specific marks
    pub fn clear_site_marks(&mut self) {
        self.site_marks.clear();
    }
}

/// Macro environment stores registered macros
#[derive(Debug, Clone)]
pub struct MacroEnv {
    macros: HashMap<String, MacroDefinition>,
    scope_stack: Vec<HashSet<String>>,
}

impl Default for MacroEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl MacroEnv {
    pub fn new() -> Self {
        MacroEnv {
            macros: HashMap::new(),
            scope_stack: vec![HashSet::new()],
        }
    }

    /// Enter a new scope
    pub fn push_scope(&mut self) {
        self.scope_stack.push(HashSet::new());
    }

    /// Exit the current scope
    pub fn pop_scope(&mut self) {
        if self.scope_stack.len() > 1 {
            self.scope_stack.pop();
        }
    }

    /// Register a macro in current scope
    pub fn register(&mut self, name: String, macro_def: MacroDefinition) {
        if let Some(scope) = self.scope_stack.last_mut() {
            scope.insert(name.clone());
        }
        self.macros.insert(name, macro_def);
    }

    /// Look up a macro by name
    pub fn get(&self, name: &str) -> Option<&MacroDefinition> {
        self.macros.get(name)
    }

    /// Check if a macro exists
    pub fn contains(&self, name: &str) -> bool {
        self.macros.contains_key(name)
    }
}

/// Macro definition
#[derive(Debug, Clone)]
pub enum MacroDefinition {
    Declarative(DeclarativeMacro),
    Procedural(ProcMacro),
}

/// Declarative macro with pattern matching rules
#[derive(Debug, Clone)]
pub struct DeclarativeMacro {
    pub name: String,
    pub rules: Vec<MacroRule>,
    pub hygiene: HygieneContext,
}

impl DeclarativeMacro {
    pub fn new(name: String) -> Self {
        DeclarativeMacro {
            name,
            rules: Vec::new(),
            hygiene: HygieneContext::new(),
        }
    }

    pub fn add_rule(&mut self, rule: MacroRule) {
        self.rules.push(rule);
    }
}

/// A single macro rule pattern -> expansion
#[derive(Debug, Clone)]
pub struct MacroRule {
    pub pattern: TokenTree,
    pub template: TokenTree,
    pub constraints: Vec<TokenConstraint>,
}

/// Token tree for macro patterns and templates
#[derive(Debug, Clone)]
pub enum TokenTree {
    Group {
        delimiter: Delimiter,
        content: Vec<TokenTree>,
        span: Span,
    },
    Ident(String, Span),
    Literal(TokenLiteral, Span),
    Punct(PunctChar, Span),
    Breakpoint(Span),
    Meta(String, Vec<TokenTree>, Span),
    SubstVar(SubstVar, Box<TokenTree>),
}

/// Delimiter types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delimiter {
    Parenthesis,
    Brace,
    Bracket,
    None,
}

/// Punctuation characters
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PunctChar {
    Comma,
    Semicolon,
    Colon,
    Dot,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    Question,
    Amp,
    Pipe,
    Caret,
    Tilde,
    At,
    Dollar,
    Hash,
    Lt,
   Gt,
    Eq,
}

/// Token literal types
#[derive(Debug, Clone)]
pub enum TokenLiteral {
    Int(i64),
    Float(f64),
    String(String),
    Char(char),
    Bool(bool),
    Bytes(Vec<u8>),
}

/// Substitution variable type
#[derive(Debug, Clone)]
pub enum SubstVar {
    Expr,
    Statement,
    Pattern,
    Type,
    Ident,
    Item,
    Block,
    Literal,
    Path,
    Vis,
}

impl SubstVar {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "expr" => Some(SubstVar::Expr),
            "stmt" => Some(SubstVar::Statement),
            "pat" => Some(SubstVar::Pattern),
            "type" => Some(SubstVar::Type),
            "ident" => Some(SubstVar::Ident),
            "item" => Some(SubstVar::Item),
            "block" => Some(SubstVar::Block),
            "literal" => Some(SubstVar::Literal),
            "path" => Some(SubstVar::Path),
            "vis" => Some(SubstVar::Vis),
            _ => None,
        }
    }
}

/// Token constraint for pattern matching
#[derive(Debug, Clone)]
pub enum TokenConstraint {
    Repetition {
        var: String,
        min: Option<usize>,
        max: Option<usize>,
        separator: Option<TokenTree>,
    },
    Optional {
        var: String,
    },
    Alternation {
        alternatives: Vec<TokenTree>,
    },
}

/// Procedural macro trait
pub trait ProcMacro: Send + Sync {
    fn name(&self) -> &str;
    fn expand(&self, input: TokenStream) -> TokenStream;
}

/// Token stream for macro input/output
#[derive(Debug, Clone, Default)]
pub struct TokenStream(pub Vec<TokenTree>);

impl TokenStream {
    pub fn new() -> Self {
        TokenStream(Vec::new())
    }

    pub fn from_token_tree(tree: TokenTree) -> Self {
        TokenStream(vec![tree])
    }

    pub fn push(&mut self, tree: TokenTree) {
        self.0.push(tree);
    }

    pub fn extend(&mut self, other: TokenStream) {
        self.0.extend(other.0);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

/// Macro expander walks AST and expands macros
#[derive(Debug)]
pub struct MacroExpander {
    env: MacroEnv,
    hygiene: HygieneContext,
    expansion_depth: usize,
    max_depth: usize,
    enable_trace: bool,
}

impl Default for MacroExpander {
    fn default() -> Self {
        Self::new()
    }
}

impl MacroExpander {
    pub fn new() -> Self {
        MacroExpander {
            env: MacroEnv::new(),
            hygiene: HygieneContext::new(),
            expansion_depth: 0,
            max_depth: 64,
            enable_trace: false,
        }
    }

    /// Register built-in macros
    pub fn register_builtins(&mut self) {
        // macro_rules! for creating macros
        self.register_macro_rules();
        
        // stringify! - convert to string
        self.register_stringify();
        
        // concat! - concatenate literals
        self.register_concat();
        
        // format! - string formatting
        self.register_format();
        
        // env! - read environment variables at compile time
        self.register_env();
        
        // file! and line! - source location
        self.register_source_info();
    }

    fn register_macro_rules(&mut self) {
        // Built-in support for macro_rules! syntax
    }

    fn register_stringify(&mut self) {
        // stringify! implementation
    }

    fn register_concat(&mut self) {
        // concat! implementation
    }

    fn register_format(&mut self) {
        // format! implementation
    }

    fn register_env(&mut self) {
        // env! implementation
    }

    fn register_source_info(&mut self) {
        // file! and line! implementation
    }

    /// Expand all macros in a declaration
    pub fn expand_decl(&mut self, decl: Decl) -> Decl {
        match decl {
            Decl::Macro { name, params, body } => {
                self.expand_macro_decl(name, params, body)
            }
            _ => decl,
        }
    }

    fn expand_macro_decl(&mut self, name: String, params: Vec<String>, body: String) -> Decl {
        let tokens = self.tokenize_macro_body(&body);
        let mut macro_def = DeclarativeMacro::new(name.clone());
        
        // Parse macro_rules syntax
        self.parse_macro_rules(&tokens, &mut macro_def);
        
        self.env.register(name, MacroDefinition::Declarative(macro_def));
        Decl::Macro { name, params, body }
    }

    /// Tokenize macro body into token tree
    fn tokenize_macro_body(&self, body: &str) -> Vec<TokenTree> {
        let mut tokens = Vec::new();
        let mut chars = body.chars().peekable();
        let mut span = Span { line: 1, column: 1 };
        
        while let Some(c) = chars.next() {
            let start_span = span;
            match c {
                '(' | '[' | '{' => {
                    let delimiter = match c {
                        '(' => Delimiter::Parenthesis,
                        '[' => Delimiter::Bracket,
                        '{' => Delimiter::Brace,
                        _ => Delimiter::None,
                    };
                    let (content, end_span) = self.scan_group(&mut chars, delimiter);
                    tokens.push(TokenTree::Group {
                        delimiter,
                        content,
                        span: start_span,
                    });
                    span = end_span;
                }
                '$' => {
                    if let Some(tree) = self.parse_substitution(&mut chars, span) {
                        tokens.push(tree);
                    }
                }
                '"' => {
                    let (lit, end_span) = self.scan_string_literal(&mut chars);
                    tokens.push(TokenTree::Literal(lit, start_span));
                    span = end_span;
                }
                c if c.is_whitespace() => {
                    span.column += 1;
                }
                _ => {
                    let (ident, end_span) = self.scan_ident(chars, c, start_span);
                    tokens.push(TokenTree::Ident(ident, start_span));
                    span = end_span;
                }
            }
        }
        
        tokens
    }

    fn scan_group(&self, chars: &mut std::iter::Peekable<std::str::Chars>, delimiter: Delimiter) -> (Vec<TokenTree>, Span) {
        let closing = match delimiter {
            Delimiter::Parenthesis => ')',
            Delimiter::Bracket => ']',
            Delimiter::Brace => '}',
            Delimiter::None => return (Vec::new(), Span { line: 0, column: 0 }),
        };
        
        let mut content = Vec::new();
        let mut span = Span { line: 0, column: 0 };
        
        while let Some(&c) = chars.peek() {
            if c == closing {
                chars.next();
                span.column += 1;
                break;
            }
            
            let start_span = span;
            match c {
                '(' | '[' | '{' => {
                    let delim = match c {
                        '(' => Delimiter::Parenthesis,
                        '[' => Delimiter::Bracket,
                        '{' => Delimiter::Brace,
                        _ => Delimiter::None,
                    };
                    chars.next();
                    let (inner, end_span) = self.scan_group(chars, delim);
                    content.push(TokenTree::Group { delimiter: delim, content: inner, span: start_span });
                    span = end_span;
                }
                _ => {
                    chars.next();
                    let (text, end_span) = self.scan_until(chars, closing);
                    content.push(TokenTree::Ident(text, start_span));
                    span = end_span;
                }
            }
        }
        
        (content, span)
    }

    fn scan_until(&self, chars: &mut std::iter::Peekable<std::str::Chars>, until: char) -> (String, Span) {
        let mut result = String::new();
        let mut span = Span { line: 0, column: 0 };
        
        while let Some(&c) = chars.peek() {
            if c == until || c == '(' || c == '[' || c == '{' {
                break;
            }
            result.push(c);
            chars.next();
            span.column += 1;
        }
        
        (result.trim().to_string(), span)
    }

    fn parse_substitution(&self, chars: &mut std::iter::Peekable<std::str::Chars>, span: Span) -> Option<TokenTree> {
        chars.next(); // consume $
        
        match chars.peek()? {
            '(' | '[' | '{' => {
                let delimiter = match chars.peek()? {
                    '(' => Delimiter::Parenthesis,
                    '[' => Delimiter::Bracket,
                    '{' => Delimiter::Brace,
                    _ => return None,
                };
                chars.next();
                let (content, _) = self.scan_group(chars, delimiter);
                
                Some(TokenTree::Group {
                    delimiter,
                    content,
                    span,
                })
            }
            '$' => {
                chars.next();
                Some(TokenTree::Meta("$$".to_string(), Vec::new(), span))
            }
            _ => None,
        }
    }

    fn scan_string_literal(&self, chars: &mut std::iter::Peekable<std::str::Chars>) -> (TokenLiteral, Span) {
        let mut value = String::new();
        let mut span = Span { line: 0, column: 0 };
        
        chars.next(); // consume opening quote
        
        while let Some(&c) = chars.peek() {
            if c == '"' {
                chars.next();
                break;
            }
            if c == '\\' {
                chars.next();
                if let Some(&esc) = chars.peek() {
                    match esc {
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        'r' => value.push('\r'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        _ => value.push(esc),
                    }
                    chars.next();
                }
            } else {
                value.push(c);
                chars.next();
            }
            span.column += 1;
        }
        
        (TokenLiteral::String(value), span)
    }

    fn scan_ident(&self, mut chars: std::iter::Peekable<std::str::Chars>, first: char, span: Span) -> (String, Span) {
        let mut ident = String::from(first);
        let mut end_span = span;
        end_span.column += 1;
        
        while let Some(&c) = chars.peek() {
            if c.is_alphanumeric() || c == '_' {
                ident.push(c);
                chars.next();
                end_span.column += 1;
            } else {
                break;
            }
        }
        
        (ident, end_span)
    }

    /// Parse macro_rules! syntax
    fn parse_macro_rules(&self, tokens: &[TokenTree], macro_def: &mut DeclarativeMacro) {
        // Find rules separated by |
        let mut current_pattern: Option<TokenTree> = None;
        let mut rules = Vec::new();
        
        for token in tokens {
            match token {
                TokenTree::Ident(s, _) if s == "=>" => {
                    if let Some(pattern) = current_pattern.take() {
                        // Template would be next, simplified for now
                        rules.push(MacroRule {
                            pattern,
                            template: TokenTree::Breakpoint(Span { line: 0, column: 0 }),
                            constraints: Vec::new(),
                        });
                    }
                }
                TokenTree::Punct(PunctChar::Pipe, _) => {
                    // Rule separator
                    if let Some(pattern) = current_pattern.take() {
                        rules.push(MacroRule {
                            pattern,
                            template: TokenTree::Breakpoint(Span { line: 0, column: 0 }),
                            constraints: Vec::new(),
                        });
                    }
                }
                _ => {
                    if current_pattern.is_none() {
                        current_pattern = Some(token.clone());
                    }
                }
            }
        }
        
        macro_def.rules = rules;
    }

    /// Expand macro calls in an expression
    pub fn expand_expr(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Call { callee, args, type_args } => {
                let callee_str = self.expr_to_string(&callee);
                if let Some(macro_def) = self.env.get(&callee_str) {
                    if self.expansion_depth < self.max_depth {
                        self.expansion_depth += 1;
                        let expanded = self.expand_macro_call(macro_def, &args);
                        self.expansion_depth -= 1;
                        return expanded;
                    }
                }
                Expr::Call { callee, args, type_args }
            }
            Expr::MemberAccess { obj, member, optional } => {
                Expr::MemberAccess {
                    obj: Box::new(self.expand_expr(*obj)),
                    member,
                    optional,
                }
            }
            Expr::BinaryOp(left, op, right) => {
                Expr::BinaryOp(
                    Box::new(self.expand_expr(*left)),
                    op,
                    Box::new(self.expand_expr(*right)),
                )
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                Expr::Ternary {
                    cond: Box::new(self.expand_expr(*cond)),
                    then_expr: Box::new(self.expand_expr(*then_expr)),
                    else_expr: Box::new(self.expand_expr(*else_expr)),
                }
            }
            _ => expr,
        }
    }

    /// Expand a macro call with arguments
    fn expand_macro_call(&mut self, def: &MacroDefinition, args: &[Expr]) -> Expr {
        match def {
            MacroDefinition::Declarative(mac) => {
                self.expand_declarative(mac, args)
            }
            MacroDefinition::Procedural(proc_mac) => {
                self.expand_procedural(proc_mac, args)
            }
        }
    }

    /// Expand a declarative macro
    fn expand_declarative(&mut self, mac: &DeclarativeMacro, args: &[Expr]) -> Expr {
        let args_str = args.iter()
            .map(|a| self.expr_to_string(a))
            .collect::<Vec<_>>()
            .join(", ");
        
        // Return a placeholder expression - actual expansion would require
        // pattern matching against macro rules
        Expr::Call {
            callee: Box::new(Expr::Identifier(format!("__expanded_{}", mac.name))),
            args: args.to_vec(),
            type_args: vec![],
        }
    }

    /// Expand a procedural macro
    fn expand_procedural(&self, _proc_mac: &ProcMacro, args: &[Expr]) -> Expr {
        // Procedural macro expansion would convert args to TokenStream,
        // call the proc macro, and convert back to Expr
        Expr::Call {
            callee: Box::new(Expr::Identifier("__proc_macro".to_string())),
            args: args.to_vec(),
            type_args: vec![],
        }
    }

    /// Convert expression to string for macro expansion
    fn expr_to_string(&self, expr: &Expr) -> String {
        match expr {
            Expr::Identifier(s) => s.clone(),
            Expr::Literal(lit) => format!("{:?}", lit),
            Expr::Call { callee, args, .. } => {
                let callee_str = self.expr_to_string(callee);
                let args_str = args.iter()
                    .map(|a| self.expr_to_string(a))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}({})", callee_str, args_str)
            }
            _ => String::from("__unknown"),
        }
    }

    /// Match a pattern against input tokens
    pub fn match_pattern(&self, pattern: &TokenTree, input: &TokenStream) -> Option<HashMap<String, TokenStream>> {
        let mut bindings = HashMap::new();
        
        if self.match_token_tree(&pattern, &input.0, &mut bindings) {
            Some(bindings)
        } else {
            None
        }
    }

    fn match_token_tree(&self, pattern: &TokenTree, input: &[TokenTree], bindings: &mut HashMap<String, TokenStream>) -> bool {
        match pattern {
            TokenTree::SubstVar(var, sub_pattern) => {
                let var_name = format!("{:?}", var);
                let captured = input.to_vec();
                bindings.insert(var_name, TokenStream(captured));
                true
            }
            TokenTree::Group { delimiter, content, .. } => {
                if input.is_empty() {
                    return false;
                }
                match &input[0] {
                    TokenTree::Group { delimiter: d, content: c, .. } if d == delimiter => {
                        self.match_token_trees(content, c, bindings)
                    }
                    _ => false,
                }
            }
            TokenTree::Ident(s, _) => {
                if input.is_empty() {
                    return false;
                }
                match &input[0] {
                    TokenTree::Ident(s2, _) => s == s2,
                    _ => false,
                }
            }
            _ => true,
        }
    }

    fn match_token_trees(&self, pattern: &[TokenTree], input: &[TokenTree], bindings: &mut HashMap<String, TokenStream>) -> bool {
        if pattern.len() != input.len() {
            return false;
        }
        
        for (p, i) in pattern.iter().zip(input.iter()) {
            if !self.match_token_tree(p, &[i.clone()], bindings) {
                return false;
            }
        }
        
        true
    }

    /// Apply template with bindings
    pub fn apply_template(&self, template: &TokenTree, bindings: &HashMap<String, TokenStream>) -> TokenStream {
        let mut result = Vec::new();
        self.emit_token_tree(template, bindings, &mut result);
        TokenStream(result)
    }

    fn emit_token_tree(&self, template: &TokenTree, bindings: &HashMap<String, TokenStream>, output: &mut Vec<TokenTree>) {
        match template {
            TokenTree::SubstVar(var, sub) => {
                let var_name = format!("{:?}", var);
                if let Some(tokens) = bindings.get(&var_name) {
                    output.extend(tokens.0.clone());
                } else if let Some(sub_template) = self.apply_template_to_sub(sub, bindings) {
                    output.push(sub_template);
                }
            }
            TokenTree::Group { delimiter, content, span } => {
                let mut new_content = Vec::new();
                for tt in content {
                    self.emit_token_tree(tt, bindings, &mut new_content);
                }
                output.push(TokenTree::Group {
                    delimiter: *delimiter,
                    content: new_content,
                    span: *span,
                });
            }
            TokenTree::Meta(name, inner, span) => {
                // Handle meta variables like $*, $+
                if name == "*" || name == "+" || name == "?" {
                    let var_name = name.clone();
                    if let Some(tokens) = bindings.get(&var_name) {
                        output.extend(tokens.0.clone());
                    }
                }
                output.push(TokenTree::Meta(name.clone(), inner.clone(), *span));
            }
            _ => {
                output.push(template.clone());
            }
        }
    }

    fn apply_template_to_sub(&self, sub: &TokenTree, bindings: &HashMap<String, TokenStream>) -> Option<TokenTree> {
        Some(sub.clone())
    }

    /// Parse repetition patterns like $($x:expr),*
    pub fn parse_repetition(&self, pattern: &[TokenTree]) -> Option<(String, RepetitionKind, Option<TokenTree>)> {
        if pattern.len() >= 2 {
            if let TokenTree::Meta(name, inner, _) = &pattern[0] {
                if name == "*" || name == "+" || name == "?" {
                    let var_name = inner.iter()
                        .filter_map(|t| match t {
                            TokenTree::Ident(s, _) => Some(s.clone()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("_");
                    
                    let kind = match name.as_str() {
                        "*" => RepetitionKind::ZeroOrMore,
                        "+" => RepetitionKind::OneOrMore,
                        "?" => RepetitionKind::ZeroOrOne,
                        _ => return None,
                    };
                    
                    let separator = pattern.get(1).cloned();
                    return Some((var_name, kind, separator));
                }
            }
        }
        None
    }

    /// Handle conditional macros
    pub fn expand_conditional(&self, cond: &Expr, then_tokens: &[TokenTree], else_tokens: &[TokenTree]) -> TokenStream {
        // Simplified: always return then branch for now
        // Full implementation would evaluate condition at compile time
        TokenStream(then_tokens.to_vec())
    }

    /// Apply hygiene to expanded code
    pub fn apply_hygiene(&self, tokens: &mut [TokenTree], mark: Mark) {
        for token in tokens.iter_mut() {
            self.apply_hygiene_to_token(token, &mark);
        }
    }

    fn apply_hygiene_to_token(&self, token: &mut TokenTree, mark: &Mark) {
        match token {
            TokenTree::Ident(_, span) => {
                // Attach mark to identifier's span
                self.hygiene.mark_span(*span);
            }
            TokenTree::Group { content, .. } => {
                self.apply_hygiene(content, *mark);
            }
            _ => {}
        }
    }

    /// Check if identifier would conflict with existing bindings
    pub fn check_hygiene_conflict(&self, ident: &str, marks: &[Mark]) -> bool {
        // Simplified conflict check
        // Full implementation would track all visible bindings
        false
    }

    /// Set up hygiene for a macro expansion
    pub fn set_hygiene(&mut self, marks: Vec<Mark>) {
        self.hygiene.marks = marks;
    }

    /// Clear hygiene context
    pub fn clear_hygiene(&mut self) {
        self.hygiene = HygieneContext::new();
    }

    /// Get current hygiene marks
    pub fn get_hygiene_marks(&self) -> Vec<Mark> {
        self.hygiene.marks.clone()
    }

    /// Mark a specific span as hygiene boundary
    pub fn mark(&mut self, span: Span) -> Mark {
        self.hygiene.push_mark();
        self.hygiene.mark_span(span);
        self.hygiene.current_mark()
    }
}

/// Repetition kinds for macro patterns
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepetitionKind {
    ZeroOrMore,
    OneOrMore,
    ZeroOrOne,
}

/// Expansion result with metadata
#[derive(Debug)]
pub struct ExpansionResult {
    pub expanded: Expr,
    pub depth: usize,
    pub macros_expanded: usize,
    pub hygiene_marks: Vec<Mark>,
}

impl ExpansionResult {
    pub fn new(expanded: Expr) -> Self {
        ExpansionResult {
            expanded,
            depth: 0,
            macros_expanded: 0,
            hygiene_marks: Vec::new(),
        }
    }

    pub fn with_depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    pub fn with_marks(mut self, marks: Vec<Mark>) -> Self {
        self.hygiene_marks = marks;
        self
    }
}

/// Macro debugging and tracing
pub struct MacroTracer {
    enabled: bool,
    expansions: Vec<ExpansionTrace>,
}

#[derive(Debug)]
pub struct ExpansionTrace {
    pub macro_name: String,
    pub input: String,
    pub output: String,
    pub depth: usize,
}

impl MacroTracer {
    pub fn new() -> Self {
        MacroTracer {
            enabled: false,
            expansions: Vec::new(),
        }
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }

    pub fn trace(&mut self, name: &str, input: &str, output: &str, depth: usize) {
        if self.enabled {
            self.expansions.push(ExpansionTrace {
                macro_name: name.to_string(),
                input: input.to_string(),
                output: output.to_string(),
                depth,
            });
        }
    }

    pub fn get_traces(&self) -> &[ExpansionTrace] {
        &self.expansions
    }

    pub fn clear(&mut self) {
        self.expansions.clear();
    }
}

impl Default for MacroTracer {
    fn default() -> Self {
        Self::new()
    }
}

/// Proc macro wrapper
pub struct ProcMacroWrapper {
    name: String,
    func: Arc<dyn Fn(TokenStream) -> TokenStream + Send + Sync>,
}

impl ProcMacroWrapper {
    pub fn new<F>(name: String, func: F) -> Self
    where
        F: Fn(TokenStream) -> TokenStream + Send + Sync + 'static,
    {
        ProcMacroWrapper {
            name,
            func: Arc::new(func),
        }
    }
}

impl ProcMacro for ProcMacroWrapper {
    fn name(&self) -> &str {
        &self.name
    }

    fn expand(&self, input: TokenStream) -> TokenStream {
        (self.func)(input)
    }
}

/// Macro rules parser
pub struct MacroRulesParser;

impl MacroRulesParser {
    /// Parse macro_rules! definition
    pub fn parse(tokens: &[TokenTree]) -> Vec<MacroRule> {
        let mut rules = Vec::new();
        let mut i = 0;
        
        while i < tokens.len() {
            if let Some((pattern, template, consumed)) = Self::parse_rule(&tokens[i..]) {
                rules.push(MacroRule {
                    pattern,
                    template,
                    constraints: Vec::new(),
                });
                i += consumed;
            } else {
                i += 1;
            }
        }
        
        rules
    }

    fn parse_rule(input: &[TokenTree]) -> Option<(TokenTree, TokenTree, usize)> {
        // Find the => delimiter
        let arrow_pos = input.iter().position(|t| {
            matches!(t, TokenTree::Ident(s, _) if s == "=>")
        })?;
        
        if arrow_pos == 0 {
            return None;
        }
        
        let pattern_tokens = input[..arrow_pos].to_vec();
        let pattern = if pattern_tokens.len() == 1 {
            pattern_tokens[0].clone()
        } else {
            TokenTree::Group {
                delimiter: Delimiter::None,
                content: pattern_tokens,
                span: Span { line: 0, column: 0 },
            }
        };
        
        let template_start = arrow_pos + 1;
        let template_tokens = input[template_start..].to_vec();
        let template = if template_tokens.is_empty() {
            TokenTree::Breakpoint(Span { line: 0, column: 0 })
        } else if template_tokens.len() == 1 {
            template_tokens[0].clone()
        } else {
            TokenTree::Group {
                delimiter: Delimiter::None,
                content: template_tokens,
                span: Span { line: 0, column: 0 },
            }
        };
        
        Some((pattern, template, input.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gensym() {
        let mut ctx = HygieneContext::new();
        let sym1 = ctx.gensym("x");
        let sym2 = ctx.gensym("x");
        
        assert_ne!(sym1, sym2);
        assert!(sym1.starts_with("x"));
        assert!(sym2.starts_with("x"));
    }

    #[test]
    fn test_mark_stack() {
        let mut ctx = HygieneContext::new();
        let mark1 = ctx.push_mark();
        let mark2 = ctx.push_mark();
        
        assert_eq!(ctx.current_mark(), mark2);
        
        ctx.pop_mark();
        assert_eq!(ctx.current_mark(), mark1);
    }

    #[test]
    fn test_macro_env() {
        let mut env = MacroEnv::new();
        let mac = DeclarativeMacro::new("test".to_string());
        
        env.register("test".to_string(), MacroDefinition::Declarative(mac));
        
        assert!(env.contains("test"));
        assert!(!env.contains("nonexistent"));
    }

    #[test]
    fn test_repetition_parse() {
        let expander = MacroExpander::new();
        let pattern = vec![
            TokenTree::Meta("*".to_string(), vec![TokenTree::Ident("x".to_string(), Span { line: 1, column: 1 })], Span { line: 1, column: 1 }),
            TokenTree::Ident(",".to_string(), Span { line: 1, column: 2 }),
        ];
        
        let result = expander.parse_repetition(&pattern);
        assert!(result.is_some());
        
        let (name, kind, sep) = result.unwrap();
        assert_eq!(name, "x");
        assert_eq!(kind, RepetitionKind::ZeroOrMore);
        assert!(sep.is_some());
    }
}
