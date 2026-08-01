// DSL embedding - Embedded domain-specific languages for WClang
// Phase 11: Innovative Features

use crate::frontend::ast::*;
use std::collections::{HashMap};
use std::sync::Arc;

/// DSL embedder manages multiple DSL parsers
#[derive(Debug)]
pub struct DslEmbedder {
    parsers: HashMap<String, Arc<dyn DslParser>>,
    emitters: HashMap<String, Arc<dyn DslEmitter>>,
}

impl Default for DslEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

impl DslEmbedder {
    pub fn new() -> Self {
        let mut embedder = DslEmbedder {
            parsers: HashMap::new(),
            emitters: HashMap::new(),
        };
        embedder.register_builtin_dsls();
        embedder
    }

    fn register_builtin_dsls(&mut self) {
        // HTML DSL
        self.register_parser("html", Arc::new(HtmlDslParser));
        self.register_emitter("html", Arc::new(HtmlDslEmitter));
        
        // SQL DSL
        self.register_parser("sql", Arc::new(SqlDslParser));
        self.register_emitter("sql", Arc::new(SqlDslEmitter));
        
        // Regex DSL
        self.register_parser("regex", Arc::new(RegexDslParser));
        self.register_emitter("regex", Arc::new(RegexDslEmitter));
        
        // GraphQL DSL
        self.register_parser("graphql", Arc::new(GraphQlDslParser));
        self.register_emitter("graphql", Arc::new(GraphQlDslEmitter));
        
        // JSON DSL
        self.register_parser("json", Arc::new(JsonDslParser));
        self.register_emitter("json", Arc::new(JsonDslEmitter));
        
        // CSV DSL
        self.register_parser("csv", Arc::new(CsvDslParser));
        self.register_emitter("csv", Arc::new(CsvDslEmitter));
        
        // Config DSL
        self.register_parser("config", Arc::new(ConfigDslParser));
        self.register_emitter("config", Arc::new(ConfigDslEmitter));
    }

    /// Register a DSL parser
    pub fn register_parser(&mut self, name: &str, parser: Arc<dyn DslParser>) {
        self.parsers.insert(name.to_string(), parser);
    }

    /// Register a DSL emitter
    pub fn register_emitter(&mut self, name: &str, emitter: Arc<dyn DslEmitter>) {
        self.emitters.insert(name.to_string(), emitter);
    }

    /// Parse DSL content
    pub fn parse(&self, dsl_name: &str, content: &str) -> Result<DslAst, DslError> {
        self.parsers
            .get(dsl_name)
            .ok_or_else(|| DslError::UnknownDsl(dsl_name.to_string()))?
            .parse(content)
    }

    /// Emit WClang code from DSL AST
    pub fn emit(&self, dsl_name: &str, ast: &DslAst) -> Result<Expr, DslError> {
        self.emitters
            .get(dsl_name)
            .ok_or_else(|| DslError::UnknownDsl(dsl_name.to_string()))?
            .emit(ast)
    }

    /// Parse and emit in one step
    pub fn compile(&self, dsl_name: &str, content: &str) -> Result<Expr, DslError> {
        let ast = self.parse(dsl_name, content)?;
        self.emit(dsl_name, &ast)
    }

    /// Get list of registered DSLs
    pub fn list_dsls(&self) -> Vec<String> {
        self.parsers.keys().cloned().collect()
    }
}

/// DSL parser trait
pub trait DslParser: Send + Sync {
    fn parse(&self, content: &str) -> Result<DslAst, DslError>;
    fn name(&self) -> &str;
}

/// DSL emitter trait
pub trait DslEmitter: Send + Sync {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError>;
}

/// DSL AST node
#[derive(Debug, Clone)]
pub enum DslAst {
    Html(HtmlAst),
    Sql(SqlAst),
    Regex(RegexAst),
    GraphQl(GraphQlAst),
    Json(JsonAst),
    Csv(CsvAst),
    Config(ConfigAst),
    Raw(String),
}

/// DSL error types
#[derive(Debug, Clone)]
pub enum DslError {
    ParseError { message: String, line: usize, column: usize },
    UnknownDsl(String),
    TypeMismatch(String),
    InvalidSyntax(String),
    EvaluationError(String),
    ValidationError(String),
}

impl std::fmt::Display for DslError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DslError::ParseError { message, line, column } => {
                write!(f, "Parse error at {}:{}: {}", line, column, message)
            }
            DslError::UnknownDsl(name) => write!(f, "Unknown DSL: {}", name),
            DslError::TypeMismatch(msg) => write!(f, "Type mismatch: {}", msg),
            DslError::InvalidSyntax(msg) => write!(f, "Invalid syntax: {}", msg),
            DslError::EvaluationError(msg) => write!(f, "Evaluation error: {}", msg),
            DslError::ValidationError(msg) => write!(f, "Validation error: {}", msg),
        }
    }
}

impl std::error::Error for DslError {}

// ============================================================================
// HTML DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct HtmlDslParser;

impl DslParser for HtmlDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        let tokens = HtmlTokenizer::tokenize(content);
        let ast = HtmlParser::parse(tokens)?;
        Ok(DslAst::Html(ast))
    }

    fn name(&self) -> &str {
        "html"
    }
}

#[derive(Debug, Clone)]
pub struct HtmlDslEmitter;

impl DslEmitter for HtmlDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::Html(html_ast) => self.emit_html(html_ast),
            _ => Err(DslError::TypeMismatch("Expected HTML AST".to_string())),
        }
    }
}

impl HtmlDslEmitter {
    fn emit_html(&self, ast: &HtmlAst) -> Result<Expr, DslError> {
        let vnode = self.ast_to_vnode(ast);
        Ok(Expr::HtmlLiteral {
            tag: ast.tag.clone(),
            attrs: ast.attrs.clone(),
            children: vec![vnode],
        })
    }

    fn ast_to_vnode(&self, ast: &HtmlAst) -> Expr {
        let mut children = Vec::new();
        
        for child in &ast.children {
            match child {
                HtmlChild::Text(s) => {
                    children.push(Expr::Literal(Lit::String(s.clone())));
                }
                HtmlChild::Element(child_ast) => {
                    children.push(self.ast_to_vnode(child_ast));
                }
                HtmlChild::Interpolation(var) => {
                    children.push(Expr::Identifier(var.clone()));
                }
                HtmlChild::IfBlock { cond, then_kids, else_kids } => {
                    let then_exprs: Vec<Expr> = then_kids.iter()
                        .map(|c| self.child_to_expr(c))
                        .collect();
                    let else_exprs: Vec<Expr> = else_kids.iter()
                        .map(|c| self.child_to_expr(c))
                        .collect();
                    
                    children.push(Expr::Ternary {
                        cond: Box::new(Expr::Identifier(cond.clone())),
                        then_expr: Box::new(Expr::ArrayLiteral(then_exprs)),
                        else_expr: Box::new(Expr::ArrayLiteral(else_exprs)),
                    });
                }
                HtmlChild::ForBlock { var, iter, body } => {
                    let body_exprs: Vec<Expr> = body.iter()
                        .map(|c| self.child_to_expr(c))
                        .collect();
                    
                    children.push(Expr::Call {
                        callee: Box::new(Expr::Identifier("map".to_string())),
                        args: vec![
                            Expr::Identifier(iter.clone()),
                            Expr::Lambda {
                                params: vec![Param { name: var.clone(), type_ann: None }],
                                body: Box::new(ExprOrBlock::Block(Block {
                                    statements: vec![],
                                })),
                            },
                        ],
                        type_args: vec![],
                    });
                }
            }
        }
        
        Expr::Identifier(String::new()) // placeholder
    }

    fn child_to_expr(&self, child: &HtmlChild) -> Expr {
        match child {
            HtmlChild::Text(s) => Expr::Literal(Lit::String(s.clone())),
            HtmlChild::Element(ast) => self.ast_to_vnode(ast),
            HtmlChild::Interpolation(var) => Expr::Identifier(var.clone()),
            HtmlChild::IfBlock { cond, then_kids, else_kids } => Expr::Ternary {
                cond: Box::new(Expr::Identifier(cond.clone())),
                then_expr: Box::new(Expr::ArrayLiteral(then_kids.iter().map(|c| self.child_to_expr(c)).collect())),
                else_expr: Box::new(Expr::ArrayLiteral(else_kids.iter().map(|c| self.child_to_expr(c)).collect())),
            },
            HtmlChild::ForBlock { var, iter, body } => {
                let body_exprs: Vec<Expr> = body.iter()
                    .map(|c| self.child_to_expr(c))
                    .collect();
                Expr::Call {
                    callee: Box::new(Expr::Identifier("map".to_string())),
                    args: vec![
                        Expr::Identifier(iter.clone()),
                        Expr::Lambda {
                            params: vec![Param { name: var.clone(), type_ann: None }],
                            body: Box::new(ExprOrBlock::Expr(Expr::ArrayLiteral(body_exprs))),
                        },
                    ],
                    type_args: vec![],
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct HtmlAst {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<HtmlChild>,
    pub raw: bool,
    pub escape: bool,
}

#[derive(Debug, Clone)]
pub enum HtmlChild {
    Text(String),
    Element(Box<HtmlAst>),
    Interpolation(String),
    IfBlock {
        cond: String,
        then_kids: Vec<HtmlChild>,
        else_kids: Vec<HtmlChild>,
    },
    ForBlock {
        var: String,
        iter: String,
        body: Vec<HtmlChild>,
    },
    MacroCall { name: String, args: Vec<(String, String)> },
    Filter { name: String, content: Vec<HtmlChild> },
}

struct HtmlTokenizer;

impl HtmlTokenizer {
    fn tokenize(content: &str) -> Vec<HtmlToken> {
        let mut tokens = Vec::new();
        let mut chars = content.chars().peekable();
        let mut line = 1;
        let mut col = 1;
        
        while let Some(c) = chars.next() {
            match c {
                '<' => {
                    if chars.peek() == Some(&'/') {
                        chars.next();
                        let name = Self::read_name(&mut chars);
                        Self::skip_whitespace(&mut chars);
                        if chars.next() == Some('>') {
                            tokens.push(HtmlToken::CloseTag(name));
                        }
                    } else if chars.peek() == Some(&'!') {
                        chars.next();
                        if chars.peek() == Some(&'-') {
                            chars.next();
                            if chars.peek() == Some(&'-') {
                                chars.next();
                                Self::skip_comment(&mut chars);
                                continue;
                            }
                        }
                        tokens.push(HtmlToken::Bang);
                    } else {
                        let name = Self::read_name(&mut chars);
                        let attrs = Self::read_attrs(&mut chars);
                        let self_closing = Self::skip_whitespace_and_close(&mut chars);
                        tokens.push(HtmlToken::OpenTag { name, self_closing });
                        tokens.push(HtmlToken::Attributes(attrs));
                    }
                }
                '{' => {
                    if chars.peek() == Some(&'{') {
                        chars.next();
                        let interp = Self::read_interpolation(&mut chars);
                        tokens.push(HtmlToken::Interpolation(interp));
                    } else if chars.peek() == Some(&'%') {
                        chars.next();
                        let block = Self::read_block(&mut chars);
                        tokens.push(HtmlToken::Block(block));
                    } else {
                        tokens.push(HtmlToken::SingleBrace(c));
                    }
                }
                '\n' => {
                    line += 1;
                    col = 1;
                }
                c if !c.is_whitespace() => {
                    let text = Self::read_text(&mut chars, c);
                    tokens.push(HtmlToken::Text(text));
                }
                _ => {}
            }
            col += 1;
        }
        
        tokens
    }

    fn read_name(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        let mut name = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ':' {
                name.push(c);
                chars.next();
            } else {
                break;
            }
        }
        name
    }

    fn read_attrs(chars: &mut std::iter::Peekable<std::str::Chars>) -> Vec<(String, String)> {
        let mut attrs = Vec::new();
        Self::skip_whitespace(chars);
        
        while let Some(&c) = chars.peek() {
            if c == '>' || c == '/' {
                break;
            }
            
            let name = Self::read_name(chars);
            Self::skip_whitespace(chars);
            
            let value = if chars.peek() == Some(&'=') {
                chars.next();
                Self::skip_whitespace(chars);
                Self::read_attr_value(chars)
            } else {
                name.clone()
            };
            
            attrs.push((name, value));
            Self::skip_whitespace(chars);
        }
        
        attrs
    }

    fn read_attr_value(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        let quote = chars.peek().cloned();
        let value = if quote == Some('"') || quote == Some('\'') {
            chars.next();
            let mut val = String::new();
            while let Some(&c) = chars.peek() {
                if c == quote.unwrap() {
                    chars.next();
                    break;
                }
                val.push(c);
                chars.next();
            }
            val
        } else {
            let mut val = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == '>' || c == '/' {
                    break;
                }
                val.push(c);
                chars.next();
            }
            val
        };
        
        value
    }

    fn skip_whitespace(chars: &mut std::iter::Peekable<std::str::Chars>) {
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() && c != '\n' {
                chars.next();
            } else {
                break;
            }
        }
    }

    fn skip_whitespace_and_close(chars: &mut std::iter::Peekable<std::str::Chars>) -> bool {
        Self::skip_whitespace(chars);
        if chars.peek() == Some(&'/') {
            chars.next();
            return true;
        }
        if chars.peek() == Some(&'>') {
            chars.next();
        }
        false
    }

    fn skip_comment(chars: &mut std::iter::Peekable<std::str::Chars>) {
        while let Some(c) = chars.next() {
            if c == '-' && chars.peek() == Some(&'-') && chars.clone().skip(1).peek() == Some(&'>') {
                chars.next();
                chars.next();
                break;
            }
        }
    }

    fn read_text(chars: &mut std::iter::Peekable<std::str::Chars>, first: char) -> String {
        let mut text = String::from(first);
        while let Some(&c) = chars.peek() {
            if c == '<' || c == '{' {
                break;
            }
            text.push(c);
            chars.next();
        }
        text.trim().to_string()
    }

    fn read_interpolation(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        let mut expr = String::new();
        while let Some(&c) = chars.peek() {
            if c == '}' {
                chars.next();
                if chars.peek() == Some(&'}') {
                    chars.next();
                    break;
                }
            }
            expr.push(c);
            chars.next();
        }
        expr.trim().to_string()
    }

    fn read_block(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        let mut block = String::new();
        while let Some(&c) = chars.peek() {
            if c == '%' && chars.clone().skip(1).peek() == Some(&'}') {
                chars.next();
                chars.next();
                break;
            }
            block.push(c);
            chars.next();
        }
        block.trim().to_string()
    }
}

#[derive(Debug, Clone)]
enum HtmlToken {
    OpenTag { name: String, self_closing: bool },
    CloseTag(String),
    Attributes(Vec<(String, String)>),
    Text(String),
    Interpolation(String),
    Block(String),
    SingleBrace(char),
}

struct HtmlParser;

impl HtmlParser {
    fn parse(tokens: Vec<HtmlToken>) -> Result<HtmlAst, DslError> {
        let mut parser = HtmlParserState {
            tokens,
            pos: 0,
        };
        parser.parse_element()
    }
}

struct HtmlParserState {
    tokens: Vec<HtmlToken>,
    pos: usize,
}

impl HtmlParserState {
    fn parse_element(&mut self) -> Result<HtmlAst, DslError> {
        let mut attrs = Vec::new();
        let mut children = Vec::new();
        
        // Skip to first OpenTag
        while self.pos < self.tokens.len() {
            if let HtmlToken::OpenTag { name, .. } = &self.tokens[self.pos] {
                self.pos += 1;
                
                // Parse attributes
                if self.pos < self.tokens.len() {
                    if let HtmlToken::Attributes(a) = &self.tokens[self.pos] {
                        attrs = a.clone();
                        self.pos += 1;
                    }
                }
                
                // Parse children until close tag
                while self.pos < self.tokens.len() {
                    match &self.tokens[self.pos] {
                        HtmlToken::CloseTag(close_name) => {
                            if close_name == name {
                                self.pos += 1;
                                return Ok(HtmlAst {
                                    tag: name,
                                    attrs,
                                    children,
                                    raw: false,
                                    escape: true,
                                });
                            } else {
                                return Err(DslError::ParseError {
                                    message: format!("Mismatched tag: expected </{}>, found </{}>", name, close_name),
                                    line: 0,
                                    column: 0,
                                });
                            }
                        }
                        HtmlToken::OpenTag { name: child_name, .. } => {
                            let child = self.parse_element()?;
                            children.push(HtmlChild::Element(Box::new(child)));
                        }
                        HtmlToken::Text(text) => {
                            if !text.is_empty() {
                                children.push(HtmlChild::Text(text.clone()));
                            }
                            self.pos += 1;
                        }
                        HtmlToken::Interpolation(expr) => {
                            children.push(HtmlChild::Interpolation(expr.clone()));
                            self.pos += 1;
                        }
                        HtmlToken::Block(block) => {
                            let block_children = self.parse_block(block)?;
                            children.extend(block_children);
                            self.pos += 1;
                        }
                        _ => self.pos += 1,
                    }
                }
                
                break;
            } else {
                self.pos += 1;
            }
        }
        
        Err(DslError::ParseError {
            message: "Could not parse HTML".to_string(),
            line: 0,
            column: 0,
        })
    }

    fn parse_block(&self, block: &str) -> Result<Vec<HtmlChild>, DslError> {
        let trimmed = block.trim();
        
        if trimmed.starts_with("if ") {
            let cond = trimmed[3..].trim().to_string();
            return Ok(vec![HtmlChild::IfBlock {
                cond,
                then_kids: Vec::new(),
                else_kids: Vec::new(),
            }]);
        }
        
        if trimmed.starts_with("for ") {
            let parts: Vec<&str> = trimmed[4..].split(" in ").collect();
            if parts.len() == 2 {
                let var = parts[0].trim().to_string();
                let iter = parts[1].trim().to_string();
                return Ok(vec![HtmlChild::ForBlock {
                    var,
                    iter,
                    body: Vec::new(),
                }]);
            }
        }
        
        if trimmed.starts_with("include ") {
            return Ok(vec![HtmlChild::Text(format!("{{{{ include {} }}}}", &trimmed[8..].trim()))]);
        }
        
        if trimmed.starts_with("extends ") {
            return Ok(vec![HtmlChild::Text(format!("{{{{ extends {} }}}}", &trimmed[8..].trim()))]);
        }
        
        if trimmed.starts_with("block ") {
            return Ok(vec![HtmlChild::Text(format!("{{{{ block {} }}}}", &trimmed[6..].trim()))]);
        }
        
        if trimmed.starts_with("macro ") {
            return Ok(vec![HtmlChild::Text(format!("{{{{ macro {} }}}}", &trimmed[6..].trim()))]);
        }
        
        if trimmed.starts_with("call ") {
            return Ok(vec![HtmlChild::Text(format!("{{{{ call {} }}}}", &trimmed[5..].trim()))]);
        }
        
        if trimmed.starts_with("filter ") {
            return Ok(vec![HtmlChild::Text(format!("{{{{ filter {} }}}}", &trimmed[7..].trim()))]);
        }
        
        Ok(vec![])
    }
}

// ============================================================================
// SQL DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct SqlDslParser;

impl DslParser for SqlDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        let tokens = SqlTokenizer::tokenize(content);
        let ast = SqlParser::parse(tokens)?;
        Ok(DslAst::Sql(ast))
    }

    fn name(&self) -> &str {
        "sql"
    }
}

#[derive(Debug, Clone)]
pub struct SqlDslEmitter;

impl DslEmitter for SqlDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::Sql(sql_ast) => self.emit_sql(sql_ast),
            _ => Err(DslError::TypeMismatch("Expected SQL AST".to_string())),
        }
    }
}

impl SqlDslEmitter {
    fn emit_sql(&self, ast: &SqlAst) -> Result<Expr, DslError> {
        let query = self.ast_to_query_string(ast);
        Ok(Expr::Call {
            callee: Box::new(Expr::Identifier("sql".to_string())),
            args: vec![Expr::Literal(Lit::String(query))],
            type_args: vec![],
        })
    }

    fn ast_to_query_string(&self, ast: &SqlAst) -> String {
        let mut result = String::new();
        
        match ast {
            SqlAst::Select { columns, table, conditions, order_by, limit, offset } => {
                result.push_str("SELECT ");
                result.push_str(&columns.join(", "));
                result.push_str(" FROM ");
                result.push_str(table);
                
                if !conditions.is_empty() {
                    result.push_str(" WHERE ");
                    result.push_str(&conditions.join(" AND "));
                }
                
                if let Some(order) = order_by {
                    result.push_str(" ORDER BY ");
                    result.push_str(order);
                }
                
                if let Some(lim) = limit {
                    result.push_str(" LIMIT ");
                    result.push_str(&lim.to_string());
                }
                
                if let Some(off) = offset {
                    result.push_str(" OFFSET ");
                    result.push_str(&off.to_string());
                }
            }
            SqlAst::Insert { table, columns, values } => {
                result.push_str("INSERT INTO ");
                result.push_str(table);
                result.push_str(" (");
                result.push_str(&columns.join(", "));
                result.push_str(") VALUES (");
                result.push_str(&values.join(", "));
                result.push(')');
            }
            SqlAst::Update { table, sets, conditions } => {
                result.push_str("UPDATE ");
                result.push_str(table);
                result.push_str(" SET ");
                result.push_str(&sets.join(", "));
                
                if !conditions.is_empty() {
                    result.push_str(" WHERE ");
                    result.push_str(&conditions.join(" AND "));
                }
            }
            SqlAst::Delete { table, conditions } => {
                result.push_str("DELETE FROM ");
                result.push_str(table);
                
                if !conditions.is_empty() {
                    result.push_str(" WHERE ");
                    result.push_str(&conditions.join(" AND "));
                }
            }
            SqlAst::Raw(sql) => result.push_str(sql),
        }
        
        result
    }
}

#[derive(Debug, Clone)]
pub enum SqlAst {
    Select {
        columns: Vec<String>,
        table: String,
        conditions: Vec<String>,
        order_by: Option<String>,
        limit: Option<i64>,
        offset: Option<i64>,
    },
    Insert {
        table: String,
        columns: Vec<String>,
        values: Vec<String>,
    },
    Update {
        table: String,
        sets: Vec<String>,
        conditions: Vec<String>,
    },
    Delete {
        table: String,
        conditions: Vec<String>,
    },
    Raw(String),
}

struct SqlTokenizer;

impl SqlTokenizer {
    fn tokenize(content: &str) -> Vec<SqlToken> {
        let mut tokens = Vec::new();
        let mut chars = content.chars().peekable();
        
        while let Some(c) = chars.next() {
            match c {
                'A'..='Z' | 'a'..='z' | '_' => {
                    let word = Self::read_word(&mut chars, c);
                    tokens.push(SqlToken::Ident(word));
                }
                '\'' | '"' => {
                    let string = Self::read_string(&mut chars, c);
                    tokens.push(SqlToken::String(string));
                }
                '0'..='9' => {
                    let num = Self::read_number(&mut chars, c);
                    tokens.push(SqlToken::Number(num));
                }
                '$' => {
                    if chars.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                        let num = Self::read_param(&mut chars);
                        tokens.push(SqlToken::Param(num));
                    } else {
                        tokens.push(SqlToken::Char(c));
                    }
                }
                ' ' | '\t' | '\n' | '\r' => {}
                c => tokens.push(SqlToken::Char(c)),
            }
        }
        
        tokens
    }

    fn read_word(chars: &mut std::iter::Peekable<std::str::Chars>, first: char) -> String {
        let mut word = String::from(first);
        while let Some(&c) = chars.peek() {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
                chars.next();
            } else {
                break;
            }
        }
        word.to_uppercase()
    }

    fn read_string(chars: &mut std::iter::Peekable<std::str::Chars>, quote: char) -> String {
        let mut s = String::new();
        chars.next(); // consume opening quote
        
        while let Some(&c) = chars.peek() {
            if c == quote {
                chars.next();
                if chars.peek() == Some(&quote) {
                    s.push(quote);
                    chars.next();
                } else {
                    break;
                }
            } else {
                s.push(c);
                chars.next();
            }
        }
        
        s
    }

    fn read_number(chars: &mut std::iter::Peekable<std::str::Chars>, first: char) -> String {
        let mut num = String::from(first);
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() || c == '.' {
                num.push(c);
                chars.next();
            } else {
                break;
            }
        }
        num
    }

    fn read_param(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        let mut param = String::from("$");
        chars.next(); // consume $
        
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() {
                param.push(c);
                chars.next();
            } else {
                break;
            }
        }
        
        param
    }
}

#[derive(Debug, Clone)]
enum SqlToken {
    Ident(String),
    String(String),
    Number(String),
    Param(String),
    Char(char),
}

struct SqlParser;

impl SqlParser {
    fn parse(tokens: Vec<SqlToken>) -> Result<SqlAst, DslError> {
        let keywords: Vec<&str> = tokens.iter()
            .filter_map(|t| match t {
                SqlToken::Ident(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        
        if let Some(&first) = keywords.first() {
            match first {
                "SELECT" => Self::parse_select(&tokens),
                "INSERT" => Self::parse_insert(&tokens),
                "UPDATE" => Self::parse_update(&tokens),
                "DELETE" => Self::parse_delete(&tokens),
                _ => Err(DslError::ParseError {
                    message: format!("Unknown SQL keyword: {}", first),
                    line: 0,
                    column: 0,
                }),
            }
        } else {
            Ok(SqlAst::Raw("".to_string()))
        }
    }

    fn parse_select(tokens: &[SqlToken]) -> Result<SqlAst, DslError> {
        let mut columns = Vec::new();
        let mut table = String::new();
        let mut conditions = Vec::new();
        let mut order_by = None;
        let mut limit = None;
        let mut offset = None;
        
        let idents: Vec<&str> = tokens.iter()
            .filter_map(|t| match t {
                SqlToken::Ident(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        
        // Simple parsing - in real impl would be more sophisticated
        if idents.len() >= 3 && idents[0] == "SELECT" && idents[1] == "FROM" {
            if idents[1] == "*" {
                columns.push("*".to_string());
            } else {
                columns = idents[1].split(',').map(|s| s.trim().to_string()).collect();
            }
            table = idents.get(2).unwrap_or(&"").to_string();
        }
        
        Ok(SqlAst::Select {
            columns,
            table,
            conditions,
            order_by,
            limit,
            offset,
        })
    }

    fn parse_insert(tokens: &[SqlToken]) -> Result<SqlAst, DslError> {
        Ok(SqlAst::Insert {
            table: String::new(),
            columns: Vec::new(),
            values: Vec::new(),
        })
    }

    fn parse_update(tokens: &[SqlToken]) -> Result<SqlAst, DslError> {
        Ok(SqlAst::Update {
            table: String::new(),
            sets: Vec::new(),
            conditions: Vec::new(),
        })
    }

    fn parse_delete(tokens: &[SqlToken]) -> Result<SqlAst, DslError> {
        Ok(SqlAst::Delete {
            table: String::new(),
            conditions: Vec::new(),
        })
    }
}

// ============================================================================
// Regex DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct RegexDslParser;

impl DslParser for RegexDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        // Validate regex at compile time
        match regex_lite::Regex::new(content) {
            Ok(re) => Ok(DslAst::Regex(RegexAst {
                pattern: content.to_string(),
                is_valid: true,
                capture_groups: Self::extract_capture_groups(content),
            })),
            Err(e) => Err(DslError::ParseError {
                message: format!("Invalid regex: {}", e),
                line: 0,
                column: 0,
            }),
        }
    }

    fn name(&self) -> &str {
        "regex"
    }
}

impl RegexDslParser {
    fn extract_capture_groups(pattern: &str) -> Vec<String> {
        let mut groups = Vec::new();
        let mut depth = 0;
        let mut current = String::new();
        let mut in_escape = false;
        
        for c in pattern.chars() {
            if in_escape {
                current.push(c);
                in_escape = false;
                continue;
            }
            
            match c {
                '(' if depth == 0 && current.starts_with("?:") => {
                    // Non-capturing group - skip
                    current.clear();
                }
                '(' if depth == 0 => {
                    if !current.is_empty() {
                        groups.push(current.clone());
                        current.clear();
                    }
                    depth += 1;
                }
                ')' if depth > 0 => {
                    depth -= 1;
                    if depth == 0 && !current.is_empty() {
                        groups.push(current.clone());
                        current.clear();
                    }
                }
                _ => current.push(c),
            }
        }
        
        groups
    }
}

#[derive(Debug, Clone)]
pub struct RegexDslEmitter;

impl DslEmitter for RegexDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::Regex(regex_ast) => self.emit_regex(regex_ast),
            _ => Err(DslError::TypeMismatch("Expected Regex AST".to_string())),
        }
    }
}

impl RegexDslEmitter {
    fn emit_regex(&self, ast: &RegexAst) -> Result<Expr, DslError> {
        Ok(Expr::Call {
            callee: Box::new(Expr::Identifier("regex".to_string())),
            args: vec![Expr::Literal(Lit::String(ast.pattern.clone()))],
            type_args: vec![],
        })
    }
}

#[derive(Debug, Clone)]
pub struct RegexAst {
    pub pattern: String,
    pub is_valid: bool,
    pub capture_groups: Vec<String>,
}

// ============================================================================
// GraphQL DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct GraphQlDslParser;

impl DslParser for GraphQlDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        let tokens = GraphQlTokenizer::tokenize(content);
        let ast = GraphQlParser::parse(tokens)?;
        Ok(DslAst::GraphQl(ast))
    }

    fn name(&self) -> &str {
        "graphql"
    }
}

#[derive(Debug, Clone)]
pub struct GraphQlDslEmitter;

impl DslEmitter for GraphQlDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::GraphQl(gql_ast) => self.emit_graphql(gql_ast),
            _ => Err(DslError::TypeMismatch("Expected GraphQL AST".to_string())),
        }
    }
}

impl GraphQlDslEmitter {
    fn emit_graphql(&self, ast: &GraphQlAst) -> Result<Expr, DslError> {
        Ok(Expr::Call {
            callee: Box::new(Expr::Identifier("graphql".to_string())),
            args: vec![Expr::Literal(Lit::String(ast.to_query_string()))],
            type_args: vec![],
        })
    }
}

#[derive(Debug, Clone)]
pub struct GraphQlAst {
    pub operation: GraphQlOperation,
    pub name: Option<String>,
    pub variables: Vec<GraphQlVariable>,
    pub selections: Vec<GraphQlSelection>,
}

#[derive(Debug, Clone)]
pub enum GraphQlOperation {
    Query,
    Mutation,
    Subscription,
}

#[derive(Debug, Clone)]
pub struct GraphQlVariable {
    pub name: String,
    pub var_type: String,
    pub default_value: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GraphQlSelection {
    pub field: String,
    pub alias: Option<String>,
    pub args: Vec<(String, String)>,
    pub sub_selections: Vec<GraphQlSelection>,
}

impl GraphQlAst {
    fn to_query_string(&self) -> String {
        let mut result = String::new();
        
        match &self.operation {
            GraphQlOperation::Query => result.push_str("query"),
            GraphQlOperation::Mutation => result.push_str("mutation"),
            GraphQlOperation::Subscription => result.push_str("subscription"),
        }
        
        if !self.variables.is_empty() {
            result.push('(');
            let vars: Vec<String> = self.variables.iter()
                .map(|v| format!("${}: {}", v.name, v.var_type))
                .collect();
            result.push_str(&vars.join(", "));
            result.push(')');
        }
        
        if let Some(name) = &self.name {
            result.push(' ');
            result.push_str(name);
        }
        
        result.push_str(" { ");
        
        let sels: Vec<String> = self.selections.iter()
            .map(|s| s.to_string())
            .collect();
        result.push_str(&sels.join(" "));
        
        result.push_str(" }");
        
        result
    }
}

impl GraphQlSelection {
    fn to_string(&self) -> String {
        let mut result = String::new();
        
        if let Some(alias) = &self.alias {
            result.push_str(&format!("{}: ", alias));
        }
        
        result.push_str(&self.field);
        
        if !self.args.is_empty() {
            result.push('(');
            let args: Vec<String> = self.args.iter()
                .map(|(k, v)| format!("{}: {}", k, v))
                .collect();
            result.push_str(&args.join(", "));
            result.push(')');
        }
        
        if !self.sub_selections.is_empty() {
            result.push_str(" { ");
            let sub: Vec<String> = self.sub_selections.iter()
                .map(|s| s.to_string())
                .collect();
            result.push_str(&sub.join(" "));
            result.push_str(" }");
        }
        
        result
    }
}

struct GraphQlTokenizer;

impl GraphQlTokenizer {
    fn tokenize(content: &str) -> Vec<GraphQlToken> {
        let mut tokens = Vec::new();
        let chars: Vec<char> = content.chars().collect();
        let mut pos = 0;
        
        while pos < chars.len() {
            let c = chars[pos];
            
            match c {
                ' ' | '\t' | '\n' | '\r' => pos += 1,
                '{' => { tokens.push(GraphQlToken::Lbrace); pos += 1; }
                '}' => { tokens.push(GraphQlToken::Rbrace); pos += 1; }
                '(' => { tokens.push(GraphQlToken::Lparen); pos += 1; }
                ')' => { tokens.push(GraphQlToken::Rparen); pos += 1; }
                '[' => { tokens.push(GraphQlToken::Lbracket); pos += 1; }
                ']' => { tokens.push(GraphQlToken::Rbracket); pos += 1; }
                ':' => { tokens.push(GraphQlToken::Colon); pos += 1; }
                '=' => { tokens.push(GraphQlToken::Equals); pos += 1; }
                '$' => {
                    pos += 1;
                    let name = Self::read_name(&chars, &mut pos);
                    tokens.push(GraphQlToken::Var(name));
                }
                '"' => {
                    let (s, new_pos) = Self::read_string(&chars, pos);
                    tokens.push(GraphQlToken::String(s));
                    pos = new_pos;
                }
                _ => {
                    let word = Self::read_name(&chars, &mut pos);
                    tokens.push(GraphQlToken::Ident(word));
                }
            }
        }
        
        tokens
    }

    fn read_name(chars: &[char], pos: &mut usize) -> String {
        let mut name = String::new();
        while *pos < chars.len() && (chars[*pos].is_alphanumeric() || chars[*pos] == '_') {
            name.push(chars[*pos]);
            *pos += 1;
        }
        name
    }

    fn read_string(chars: &[char], start: usize) -> (String, usize) {
        let mut s = String::new();
        let mut pos = start + 1;
        
        while pos < chars.len() && chars[pos] != '"' {
            if chars[pos] == '\\' && pos + 1 < chars.len() {
                pos += 1;
                s.push(chars[pos]);
            } else {
                s.push(chars[pos]);
            }
            pos += 1;
        }
        
        (s, pos + 1)
    }
}

#[derive(Debug, Clone)]
enum GraphQlToken {
    Ident(String),
    String(String),
    Var(String),
    Lbrace,
    Rbrace,
    Lparen,
    Rparen,
    Lbracket,
    Rbracket,
    Colon,
    Equals,
}

struct GraphQlParser;

impl GraphQlParser {
    fn parse(tokens: Vec<GraphQlToken>) -> Result<GraphQlAst, DslError> {
        Ok(GraphQlAst {
            operation: GraphQlOperation::Query,
            name: None,
            variables: Vec::new(),
            selections: Vec::new(),
        })
    }
}

// ============================================================================
// JSON DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct JsonDslParser;

impl DslParser for JsonDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        serde_json::from_str(content)
            .map(|v| DslAst::Json(JsonAst { value: v }))
            .map_err(|e| DslError::ParseError {
                message: format!("Invalid JSON: {}", e),
                line: 0,
                column: 0,
            })
    }

    fn name(&self) -> &str {
        "json"
    }
}

#[derive(Debug, Clone)]
pub struct JsonDslEmitter;

impl DslEmitter for JsonDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::Json(json_ast) => {
                let json_str = serde_json::to_string(&json_ast.value)
                    .map_err(|e| DslError::EvaluationError(e.to_string()))?;
                Ok(Expr::Literal(Lit::String(json_str)))
            }
            _ => Err(DslError::TypeMismatch("Expected JSON AST".to_string())),
        }
    }
}

#[derive(Debug, Clone)]
pub struct JsonAst {
    pub value: serde_json::Value,
}

// ============================================================================
// CSV DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct CsvDslParser;

impl DslParser for CsvDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        let lines: Vec<&str> = content.lines().collect();
        
        if lines.is_empty() {
            return Ok(DslAst::Csv(CsvAst {
                headers: Vec::new(),
                rows: Vec::new(),
                inferred_types: Vec::new(),
            }));
        }
        
        let headers: Vec<String> = lines[0]
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();
        
        let mut rows: Vec<Vec<String>> = Vec::new();
        for line in &lines[1..] {
            let values: Vec<String> = line
                .split(',')
                .map(|s| s.trim().to_string())
                .collect();
            rows.push(values);
        }
        
        let inferred_types = Self::infer_types(&rows);
        
        Ok(DslAst::Csv(CsvAst {
                headers,
                rows,
                inferred_types,
            }))

    fn name(&self) -> &str {
        "csv"
    }
}

impl CsvDslParser {
    fn infer_types(rows: &[Vec<String>]) -> Vec<ColumnType> {
        if rows.is_empty() {
            return Vec::new();
        }
        
        let num_cols = rows[0].len();
        let mut types = vec![ColumnType::String; num_cols];
        
        for col in 0..num_cols {
            let mut is_int = true;
            let mut is_float = true;
            let mut is_bool = true;
            
            for row in rows {
                if let Some(val) = row.get(col) {
                    let trimmed = val.trim();
                    
                    if is_int && trimmed.parse::<i64>().is_err() {
                        is_int = false;
                    }
                    if is_float && trimmed.parse::<f64>().is_err() {
                        is_float = false;
                    }
                    if is_bool && !matches!(trimmed.to_lowercase().as_str(), "true" | "false" | "1" | "0" | "yes" | "no" | "") {
                        is_bool = false;
                    }
                }
            }
            
            types[col] = if is_int {
                ColumnType::Int
            } else if is_float {
                ColumnType::Float
            } else if is_bool {
                ColumnType::Bool
            } else {
                ColumnType::String
            };
        }
        
        types
    }
}

#[derive(Debug, Clone)]
pub struct CsvDslEmitter;

impl DslEmitter for CsvDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::Csv(csv_ast) => self.emit_csv(csv_ast),
            _ => Err(DslError::TypeMismatch("Expected CSV AST".to_string())),
        }
    }
}

impl CsvDslEmitter {
    fn emit_csv(&self, ast: &CsvAst) -> Result<Expr, DslError> {
        Ok(Expr::Call {
            callee: Box::new(Expr::Identifier("csv".to_string())),
            args: vec![
                Expr::Literal(Lit::String(ast.headers.join(","))),
                Expr::Literal(Lit::Array(ast.rows.iter().map(|r| {
                    Expr::Literal(Lit::String(r.join(",")))
                }).collect())),
            ],
            type_args: vec![],
        })
    }
}

#[derive(Debug, Clone)]
pub struct CsvAst {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub inferred_types: Vec<ColumnType>,
}

#[derive(Debug, Clone)]
pub enum ColumnType {
    Int,
    Float,
    Bool,
    String,
}

// ============================================================================
// Config DSL
// ============================================================================

#[derive(Debug, Clone)]
pub struct ConfigDslParser;

impl DslParser for ConfigDslParser {
    fn parse(&self, content: &str) -> Result<DslAst, DslError> {
        let tokens = ConfigTokenizer::tokenize(content);
        let ast = ConfigParser::parse(tokens)?;
        Ok(DslAst::Config(ast))
    }

    fn name(&self) -> &str {
        "config"
    }
}

#[derive(Debug, Clone)]
pub struct ConfigDslEmitter;

impl DslEmitter for ConfigDslEmitter {
    fn emit(&self, ast: &DslAst) -> Result<Expr, DslError> {
        match ast {
            DslAst::Config(config_ast) => self.emit_config(config_ast),
            _ => Err(DslError::TypeMismatch("Expected Config AST".to_string())),
        }
    }
}

impl ConfigDslEmitter {
    fn emit_config(&self, ast: &ConfigAst) -> Result<Expr, DslError> {
        let map = self.ast_to_map(&ast.root);
        Ok(Expr::Literal(Lit::Map(map)))
    }

    fn ast_to_map(&self, items: &[ConfigItem]) -> Vec<(Expr, Expr)> {
        items.iter()
            .map(|item| {
                let key = Expr::Literal(Lit::String(item.key.clone()));
                let value = match &item.value {
                    ConfigValue::String(s) => Expr::Literal(Lit::String(s.clone())),
                    ConfigValue::Number(n) => Expr::Literal(Lit::Float(*n)),
                    ConfigValue::Boolean(b) => Expr::Literal(Lit::Bool(*b)),
                    ConfigValue::Array(arr) => {
                        let items: Vec<Expr> = arr.iter()
                            .map(|v| self.value_to_expr(v))
                            .collect();
                        Expr::Literal(Lit::Array(items))
                    }
                    ConfigValue::Section(section) => {
                        let map = self.ast_to_map(section);
                        Expr::Literal(Lit::Map(map))
                    }
                };
                (key, value)
            })
            .collect()
    }

    fn value_to_expr(&self, value: &ConfigValue) -> Expr {
        match value {
            ConfigValue::String(s) => Expr::Literal(Lit::String(s.clone())),
            ConfigValue::Number(n) => Expr::Literal(Lit::Float(*n)),
            ConfigValue::Boolean(b) => Expr::Literal(Lit::Bool(*b)),
            ConfigValue::Array(arr) => {
                let items: Vec<Expr> = arr.iter().map(|v| self.value_to_expr(v)).collect();
                Expr::Literal(Lit::Array(items))
            }
            ConfigValue::Section(_) => Expr::Literal(Lit::Null),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfigAst {
    pub root: Vec<ConfigItem>,
}

#[derive(Debug, Clone)]
pub struct ConfigItem {
    pub key: String,
    pub value: ConfigValue,
}

#[derive(Debug, Clone)]
pub enum ConfigValue {
    String(String),
    Number(f64),
    Boolean(bool),
    Array(Vec<ConfigValue>),
    Section(Vec<ConfigItem>),
}

struct ConfigTokenizer;

impl ConfigTokenizer {
    fn tokenize(content: &str) -> Vec<ConfigToken> {
        let mut tokens = Vec::new();
        let lines: Vec<&str> = content.lines().collect();
        
        let mut in_array = false;
        
        for (line_num, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
                continue;
            }
            
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                tokens.push(ConfigToken::Section(trimmed[1..trimmed.len()-1].to_string()));
            } else if let Some(eq_pos) = trimmed.find('=') {
                let key = trimmed[..eq_pos].trim().to_string();
                let value = trimmed[eq_pos + 1..].trim().to_string();
                tokens.push(ConfigToken::KeyValue(key, value));
            } else if trimmed.starts_with('{') && trimmed.ends_with('}') {
                tokens.push(ConfigToken::InlineTable(trimmed[1..trimmed.len()-1].to_string()));
            } else {
                tokens.push(ConfigToken::Unknown(line_num + 1, trimmed.to_string()));
            }
        }
        
        tokens
    }
}

#[derive(Debug, Clone)]
enum ConfigToken {
    Section(String),
    KeyValue(String, String),
    InlineTable(String),
    Unknown(usize, String),
}

struct ConfigParser;

impl ConfigParser {
    fn parse(tokens: Vec<ConfigToken>) -> Result<ConfigAst, DslError> {
        let mut root = Vec::new();
        let mut current_section: Option<String> = None;
        
        for token in tokens {
            match token {
                ConfigToken::KeyValue(key, value) => {
                    let config_value = Self::parse_value(&value)?;
                    if let Some(section) = current_section.take() {
                        root.push(ConfigItem {
                            key: section,
                            value: ConfigValue::Section(vec![ConfigItem {
                                key,
                                value: config_value,
                            }]),
                        });
                    } else {
                        root.push(ConfigItem {
                            key,
                            value: config_value,
                        });
                    }
                }
                ConfigToken::Section(name) => {
                    current_section = Some(name);
                }
                ConfigToken::InlineTable(content) => {
                    let items = Self::parse_inline_table(&content)?;
                    root.push(ConfigItem {
                        key: String::new(),
                        value: ConfigValue::Section(items),
                    });
                }
                ConfigToken::Unknown(line, content) => {
                    return Err(DslError::ParseError {
                        message: format!("Unknown token at line {}: {}", line, content),
                        line,
                        column: 0,
                    });
                }
            }
        }
        
        Ok(ConfigAst { root })
    }

    fn parse_value(value: &str) -> Result<ConfigValue, DslError> {
        let trimmed = value.trim();
        
        // String
        if (trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')) 
        {
            let inner = &trimmed[1..trimmed.len()-1];
            return Ok(ConfigValue::String(inner.to_string()));
        }
        
        // Boolean
        match trimmed.to_lowercase().as_str() {
            "true" | "yes" | "on" => return Ok(ConfigValue::Boolean(true)),
            "false" | "no" | "off" => return Ok(ConfigValue::Boolean(false)),
            _ => {}
        }
        
        // Number
        if let Ok(n) = trimmed.parse::<f64>() {
            return Ok(ConfigValue::Number(n));
        }
        
        // Array
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let inner = &trimmed[1..trimmed.len()-1];
            let items = Self::parse_array(inner)?;
            return Ok(ConfigValue::Array(items));
        }
        
        // Default to string
        Ok(ConfigValue::String(trimmed.to_string()))
    }

    fn parse_array(content: &str) -> Result<Vec<ConfigValue>, DslError> {
        let mut items = Vec::new();
        let mut depth = 0;
        let mut current = String::new();
        
        for c in content.chars() {
            match c {
                '[' => { depth += 1; current.push(c); }
                ']' => { depth -= 1; current.push(c); }
                ',' if depth == 0 => {
                    items.push(Self::parse_value(&current)?);
                    current.clear();
                }
                _ => current.push(c),
            }
        }
        
        if !current.trim().is_empty() {
            items.push(Self::parse_value(&current)?);
        }
        
        Ok(items)
    }

    fn parse_inline_table(content: &str) -> Result<Vec<ConfigItem>, DslError> {
        let mut items = Vec::new();
        
        for pair in content.split(',') {
            let pair = pair.trim();
            if let Some(eq_pos) = pair.find('=') {
                let key = pair[..eq_pos].trim().to_string();
                let value = Self::parse_value(pair[eq_pos + 1..].trim())?;
                items.push(ConfigItem { key, value });
            }
        }
        
        Ok(items)
    }
}

// ============================================================================
// DSL Macros
// ============================================================================

/// Macro for embedding HTML DSL
#[macro_export]
macro_rules! html {
    ($($content:tt)*) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile("html", stringify!($($content)*)).unwrap()
    }};
}

/// Macro for embedding SQL DSL
#[macro_export]
macro_rules! sql {
    ($($content:tt)*) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile("sql", stringify!($($content)*)).unwrap()
    }};
}

/// Macro for embedding Regex DSL
#[macro_export]
macro_rules! regex {
    ($($content:tt)*) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile("regex", stringify!($($content)*)).unwrap()
    }};
}

/// Macro for embedding JSON DSL
#[macro_export]
macro_rules! json {
    ($($content:tt)*) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile("json", stringify!($($content)*)).unwrap()
    }};
}

/// Macro for embedding CSV DSL
#[macro_export]
macro_rules! csv {
    ($($content:tt)*) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile("csv", stringify!($($content)*)).unwrap()
    }};
}

/// Macro for embedding Config DSL
#[macro_export]
macro_rules! config {
    ($($content:tt)*) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile("config", stringify!($($content)*)).unwrap()
    }};
}

/// Generic DSL macro entry point
#[macro_export]
macro_rules! dsl {
    ($dsl_name:expr, $content:expr) => {{
        let dsl = $crate::meta::dsl::DslEmbedder::new();
        dsl.compile($dsl_name, $content).unwrap()
    }};
}

/// SQL query builder
#[derive(Debug, Clone)]
pub struct SqlBuilder {
    table: Option<String>,
    columns: Vec<String>,
    conditions: Vec<String>,
    order_by: Option<(String, bool)>,
    limit: Option<i64>,
    offset: Option<i64>,
}

impl SqlBuilder {
    pub fn new() -> Self {
        SqlBuilder {
            table: None,
            columns: Vec::new(),
            conditions: Vec::new(),
            order_by: None,
            limit: None,
            offset: None,
        }
    }

    pub fn table(mut self, table: &str) -> Self {
        self.table = Some(table.to_string());
        self
    }

    pub fn select(mut self, columns: &[&str]) -> Self {
        self.columns = columns.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn where_clause(mut self, cond: &str) -> Self {
        self.conditions.push(cond.to_string());
        self
    }

    pub fn order_by(mut self, field: &str, asc: bool) -> Self {
        self.order_by = Some((field.to_string(), asc));
        self
    }

    pub fn limit(mut self, n: i64) -> Self {
        self.limit = Some(n);
        self
    }

    pub fn offset(mut self, n: i64) -> Self {
        self.offset = Some(n);
        self
    }

    pub fn build(&self) -> String {
        let mut sql = String::from("SELECT ");
        
        if self.columns.is_empty() {
            sql.push('*');
        } else {
            sql.push_str(&self.columns.join(", "));
        }
        
        sql.push_str(" FROM ");
        sql.push_str(self.table.as_deref().unwrap_or(""));
        
        if !self.conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&self.conditions.join(" AND "));
        }
        
        if let Some((field, asc)) = &self.order_by {
            sql.push_str(" ORDER BY ");
            sql.push_str(field);
            if !asc {
                sql.push_str(" DESC");
            }
        }
        
        if let Some(lim) = self.limit {
            sql.push_str(&format!(" LIMIT {}", lim));
        }
        
        if let Some(off) = self.offset {
            sql.push_str(&format!(" OFFSET {}", off));
        }
        
        sql
    }
}

impl Default for SqlBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sql_builder() {
        let query = SqlBuilder::new()
            .table("users")
            .select(&["id", "name", "email"])
            .where_clause("age > 18")
            .order_by("name", true)
            .limit(10)
            .build();
        
        assert!(query.contains("SELECT id, name, email"));
        assert!(query.contains("FROM users"));
        assert!(query.contains("WHERE age > 18"));
        assert!(query.contains("ORDER BY name"));
        assert!(query.contains("LIMIT 10"));
    }

    #[test]
    fn test_csv_type_inference() {
        let csv_content = "name,age,active\nAlice,25,true\nBob,30,false";
        
        let dsl = DslEmbedder::new();
        let ast = dsl.parse("csv", csv_content).unwrap();
        
        if let DslAst::Csv(csv_ast) = ast {
            assert_eq!(csv_ast.headers, vec!["name", "age", "active"]);
            assert_eq!(csv_ast.inferred_types[1], ColumnType::Int);
            assert_eq!(csv_ast.inferred_types[2], ColumnType::Bool);
        } else {
            panic!("Expected CSV AST");
        }
    }

    #[test]
    fn test_regex_validation() {
        let dsl = DslEmbedder::new();
        
        let result = dsl.parse("regex", r"\d+\.\d+");
        assert!(result.is_ok());
        
        let result = dsl.parse("regex", r"[invalid(");
        assert!(result.is_err());
    }

    #[test]
    fn test_config_parsing() {
        let config_content = r#"
            name = "WClang"
            version = 1.0
            enabled = true
            
            [database]
            host = "localhost"
            port = 5432
        "#;
        
        let dsl = DslEmbedder::new();
        let result = dsl.parse("config", config_content);
        assert!(result.is_ok());
    }
}
