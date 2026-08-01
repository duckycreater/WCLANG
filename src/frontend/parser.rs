// src/frontend/parser.rs
//! Main parser module for WClang.
//! Contains the Parser struct, token utilities, and public API.
//! Actual parsing logic is split across sub-modules:
//!   - declarations.rs — function, class, struct, trait, enum, import, etc.
//!   - statements.rs   — if, while, for, return, try/catch, defer, etc.
//!   - expressions.rs  — binary/unary ops, calls, literals, patterns, etc.

use crate::frontend::lexer::{Token, TokenType};
use crate::frontend::ast::*;

pub struct Parser {
    tokens: Vec<Token>,
    pub(crate) pos: usize,
    source: String,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0, source: String::new() }
    }

    pub fn new_with_source(tokens: Vec<Token>, source: String) -> Self {
        Parser { tokens, pos: 0, source }
    }

    pub(crate) fn get_string_at(&self, line: usize, col: usize) -> String {
        // Find line start
        let mut cur_line = 1usize;
        let mut line_start = 0usize;
        for (i, ch) in self.source.char_indices() {
            if cur_line == line {
                line_start = i;
                break;
            }
            if ch == '\n' {
                cur_line += 1;
            }
        }
        // Find col position
        let mut pos = line_start;
        for _ in 0..col.saturating_sub(1) {
            if pos >= self.source.len() { break; }
            let ch = self.source[pos..].chars().next().unwrap();
            pos += ch.len_utf8();
        }
        // Extract string starting at pos (should be '"')
        if pos >= self.source.len() || self.source.as_bytes()[pos] != b'"' {
            return String::new();
        }
        let mut end = pos + 1;
        let bytes = self.source.as_bytes();
        let mut escaped = false;
        while end < bytes.len() {
            if escaped {
                escaped = false;
            } else if bytes[end] == b'\\' {
                escaped = true;
            } else if bytes[end] == b'"' {
                end += 1;
                break;
            } else if bytes[end] == b'\n' {
                break;
            }
            end += 1;
        }
        self.source[pos..end].to_string()
    }

    pub fn parse(&mut self) -> Result<Program, String> {
        let mut statements = Vec::new();
        while !self.at_end() {
            if let Some(node) = self.declaration()? {
                statements.push(node);
            }
        }
        Ok(Program { statements })
    }

    // ---- Token utilities ----

    pub(crate) fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    #[inline]
    pub(crate) fn peek_nth(&self, n: usize) -> &Token {
        let idx = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    #[inline]
    pub(crate) fn previous(&self) -> &Token {
        &self.tokens[self.pos - 1]
    }

    #[inline]
    pub(crate) fn advance(&mut self) -> &Token {
        let tok = &self.tokens[self.pos];
        if !self.at_end() { self.pos += 1; }
        tok
    }

    #[inline]
    pub(crate) fn at_end(&self) -> bool {
        self.tokens[self.pos].token_type == TokenType::Eof
    }

    #[inline]
    pub(crate) fn check(&self, t: &TokenType) -> bool {
        !self.at_end() && self.tokens[self.pos].token_type == *t
    }

    #[inline]
    pub(crate) fn match_token(&mut self, types: &[TokenType]) -> bool {
        for t in types {
            if self.check(t) {
                self.advance();
                return true;
            }
        }
        false
    }

    #[inline]
    pub(crate) fn consume(&mut self, t: TokenType, msg: &str) -> Result<&Token, String> {
        if self.check(&t) {
            self.advance();
            Ok(&self.tokens[self.pos - 1])
        } else {
            let tok = self.peek();
            Err(format!("{} at line {}, col {}. Got {:?}", msg, tok.line, tok.column, tok.token_type))
        }
    }

    // ---- Shared helpers ----

    #[inline]
    pub(crate) fn parse_type_name(&mut self) -> Result<String, String> {
        // Handle standalone array type: [int], [float], etc.
        if self.check(&TokenType::LBracket) {
            self.consume(TokenType::LBracket, "Expect '['")?;
            let inner = self.parse_type_name()?;
            self.consume(TokenType::RBracket, "Expect ']' after array element type")?;
            return Ok(format!("[{}]", inner));
        }
        let mut name = self.consume(TokenType::Ident, "Expect type name")?.value.clone().unwrap();
        while self.match_token(&[TokenType::DoubleColon]) {
            let next = self.consume(TokenType::Ident, "Expect type path")?.value.clone().unwrap();
            name = format!("{}::{}", name, next);
        }
        // Generic params: Type<A, B>
        if self.match_token(&[TokenType::Lt]) {
            let mut params = vec![self.parse_type_name()?];
            while self.match_token(&[TokenType::Comma]) {
                params.push(self.parse_type_name()?);
            }
            let _ = self.match_token(&[TokenType::Gt]);
            name = format!("{}<{}>", name, params.join(", "));
        }
        // Array types: Type[]
        while self.match_token(&[TokenType::LBracket]) {
            self.consume(TokenType::RBracket, "Expect ']' after array type")?;
            name = format!("{}[]", name);
        }
        // Optional type: Type?
        if self.match_token(&[TokenType::Ternary]) {
            name = format!("{}?", name);
        }
        Ok(name)
    }

    #[inline]
    pub(crate) fn parse_params(&mut self) -> Result<Vec<Param>, String> {
        self.consume(TokenType::LParen, "Expect '('")?;
        let mut params = Vec::new();
        if !self.check(&TokenType::RParen) {
            loop {
                let _mutable = self.match_token(&[TokenType::Mut, TokenType::Owned, TokenType::Borrow]);
                let name = self.consume(TokenType::Ident, "Expect param name")?.value.clone().unwrap();
                let mut type_ann = None;
                if self.match_token(&[TokenType::Colon]) {
                    type_ann = Some(self.parse_type_name()?);
                }
                params.push(Param { name, type_ann });
                if !self.match_token(&[TokenType::Comma]) { break; }
            }
        }
        self.consume(TokenType::RParen, "Expect ')'")?;
        Ok(params)
    }

    pub(crate) fn parse_generic_params(&mut self) -> Vec<GenericParam> {
        let mut params = Vec::new();
        if self.match_token(&[TokenType::Lt]) {
            loop {
                if let Ok(tok) = self.consume(TokenType::Ident, "Expect type param") {
                    let name = tok.value.clone().unwrap();
                    let mut bound = None;
                    if self.match_token(&[TokenType::Colon]) {
                        if let Ok(b) = self.parse_type_name() { bound = Some(b); }
                    }
                    params.push(GenericParam { name, bound });
                }
                if !self.match_token(&[TokenType::Comma]) { break; }
            }
            let _ = self.match_token(&[TokenType::Gt]);
        }
        params
    }

    pub(crate) fn parse_attributes(&mut self) -> Vec<AttributeNode> {
        let mut attrs = Vec::new();
        while self.check(&TokenType::Attribute) || self.check(&TokenType::Derive) {
            if self.match_token(&[TokenType::Attribute]) {
                if self.match_token(&[TokenType::LBracket]) {
                    while !self.check(&TokenType::RBracket) && !self.at_end() {
                        let name = self.advance().value.clone().unwrap_or_default();
                        let mut args = Vec::new();
                        if self.match_token(&[TokenType::LParen]) {
                            while !self.check(&TokenType::RParen) && !self.at_end() {
                                if let Ok(e) = self.expression(0) { args.push(e); }
                                let _ = self.match_token(&[TokenType::Comma]);
                            }
                            let _ = self.match_token(&[TokenType::RParen]);
                        }
                        attrs.push(AttributeNode { name, args });
                        let _ = self.match_token(&[TokenType::Comma]);
                    }
                    let _ = self.match_token(&[TokenType::RBracket]);
                }
            }
            if self.match_token(&[TokenType::Derive]) {
                if self.match_token(&[TokenType::LParen]) {
                    while !self.check(&TokenType::RParen) && !self.at_end() {
                        let name = self.advance().value.clone().unwrap_or_default();
                        attrs.push(AttributeNode { name: format!("derive({})", name), args: vec![] });
                        let _ = self.match_token(&[TokenType::Comma]);
                    }
                    let _ = self.match_token(&[TokenType::RParen]);
                }
            }
        }
        attrs
    }
}
