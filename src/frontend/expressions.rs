// src/frontend/expressions.rs
//! Expression parsing for WClang.
//! Handles: binary/unary ops, calls, member access, indexing, slicing,
//! ternary, match, lambda, literals, patterns, and precedence climbing.

use crate::frontend::lexer::TokenType;
use crate::frontend::ast::*;
use crate::frontend::parser::Parser;

impl Parser {
    pub(crate) fn expression(&mut self, min_prec: u8) -> Result<Expr, String> {
        let mut left = self.primary()?;
        loop {
            let tok = self.peek();
            let prec = get_precedence(&tok.token_type);
            if prec < min_prec { break; }

            if self.match_token(&[
                TokenType::Plus, TokenType::Minus, TokenType::Mul, TokenType::Div, TokenType::Mod,
                TokenType::Eq, TokenType::Neq, TokenType::Lt, TokenType::Lte, TokenType::Gt, TokenType::Gte,
                TokenType::And, TokenType::Or, TokenType::At, TokenType::Pipe,
            ]) {
                let op = token_type_to_operator(&self.previous().token_type);
                let right = self.expression(prec + 1)?;
                left = Expr::BinaryOp(Box::new(left), op, Box::new(right));
                continue;
            }
            // Range: start..end (exclusive) 
            if self.match_token(&[TokenType::Range]) {
                let right = self.expression(prec + 1)?;
                left = Expr::Range {
                    start: Box::new(left),
                    end: Box::new(right),
                    inclusive: false,
                };
                continue;
            }
            if self.match_token(&[TokenType::Assign, TokenType::PlusAssign, TokenType::MinusAssign, TokenType::MulAssign, TokenType::DivAssign]) {
                let op = token_type_to_operator(&self.previous().token_type);
                let right = self.expression(prec)?;
                left = Expr::Assignment(Box::new(left), op, Box::new(right));
                continue;
            }
            if self.match_token(&[TokenType::Optional]) { // ?.
                let member = self.consume(TokenType::Ident, "Expect property name")?.value.clone().unwrap();
                left = Expr::MemberAccess { obj: Box::new(left), member, optional: true };
                continue;
            }
            if self.match_token(&[TokenType::Dot]) {
                let member = self.consume(TokenType::Ident, "Expect property name")?.value.clone().unwrap();
                left = Expr::MemberAccess { obj: Box::new(left), member, optional: false };
                continue;
            }
            if self.match_token(&[TokenType::LParen]) {
                let mut args = Vec::new();
                if !self.check(&TokenType::RParen) {
                    loop {
                        args.push(self.expression(0)?);
                        if !self.match_token(&[TokenType::Comma]) { break; }
                    }
                }
                self.consume(TokenType::RParen, "Expect ')'")?;
                left = Expr::Call { callee: Box::new(left), args, type_args: vec![] };
                continue;
            }
            if self.match_token(&[TokenType::LBracket]) {
                let mut start = None;
                if !self.check(&TokenType::Colon) && !self.check(&TokenType::RBracket) {
                    start = Some(Box::new(self.expression(0)?));
                }
                if self.match_token(&[TokenType::Colon]) {
                    let mut end = None;
                    if !self.check(&TokenType::RBracket) {
                        end = Some(Box::new(self.expression(0)?));
                    }
                    self.consume(TokenType::RBracket, "Expect ']' after slice")?;
                    left = Expr::ArraySlice { obj: Box::new(left), start, end };
                } else {
                    self.consume(TokenType::RBracket, "Expect ']' after index")?;
                    left = Expr::IndexAccess { obj: Box::new(left), index: start.unwrap() };
                }
                continue;
            }
            // Ternary: expr ? then_expr : else_expr
            if self.match_token(&[TokenType::Ternary]) {
                let then_expr = self.expression(0)?;
                self.consume(TokenType::Colon, "Expect ':' in ternary expression")?;
                let else_expr = self.expression(0)?;
                left = Expr::Ternary {
                    cond: Box::new(left),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                };
                continue;
            }
            // Elvis: expr ?: default_expr  → if falsy/null, use fallback
            if self.match_token(&[TokenType::Elvis]) {
                let fallback = self.expression(0)?;
                left = Expr::Elvis {
                    expr: Box::new(left),
                    fallback: Box::new(fallback),
                };
                continue;
            }
            break;
        }
        Ok(left)
    }

    pub(crate) fn primary(&mut self) -> Result<Expr, String> {
        if self.match_token(&[TokenType::Int]) {
            let val = self.previous().value.clone().unwrap().replace("_", "").parse::<i64>().unwrap();
            return Ok(Expr::Literal(Lit::Int(val)));
        }
        if self.match_token(&[TokenType::Float]) {
            let val = self.previous().value.clone().unwrap().parse::<f64>().unwrap();
            return Ok(Expr::Literal(Lit::Float(val)));
        }
        if self.match_token(&[TokenType::StringLiteral]) {
            let tok = self.previous();
            let line = tok.line;
            let col = tok.column;
            let val = match tok.value.clone() {
                Some(v) => v,
                None => self.get_string_at(line, col),
            };
            let stripped = val.trim_matches('"').to_string();
            return Ok(Expr::Literal(Lit::String(stripped)));
        }
        if self.match_token(&[TokenType::True]) {
            return Ok(Expr::Literal(Lit::Bool(true)));
        }
        if self.match_token(&[TokenType::False]) {
            return Ok(Expr::Literal(Lit::Bool(false)));
        }
        if self.match_token(&[TokenType::Null]) {
            return Ok(Expr::Literal(Lit::Null));
        }
        if self.match_token(&[TokenType::This]) {
            return Ok(Expr::Identifier("this".to_string()));
        }
        if self.match_token(&[TokenType::Super]) {
            return Ok(Expr::Identifier("super".to_string()));
        }
        if self.match_token(&[TokenType::Ident]) {
            let val = self.previous().value.clone().unwrap();
            // Check for struct literal: Name { field: value }
            if self.check(&TokenType::LBrace) && self.peek_nth(1).token_type == TokenType::Ident {
                if self.peek_nth(2).token_type == TokenType::Colon {
                    self.advance(); // consume {
                    let mut fields = Vec::new();
                    while !self.check(&TokenType::RBrace) && !self.at_end() {
                        let fname = self.consume(TokenType::Ident, "Expect field name")?.value.clone().unwrap();
                        self.consume(TokenType::Colon, "Expect ':'")?;
                        let fval = self.expression(0)?;
                        fields.push((fname, fval));
                        if !self.match_token(&[TokenType::Comma]) { break; }
                    }
                    self.consume(TokenType::RBrace, "Expect '}'")?;
                    return Ok(Expr::StructLiteral { name: val, fields });
                }
            }
            return Ok(Expr::Identifier(val));
        }
        if self.match_token(&[TokenType::Match]) {
            let target = Box::new(self.expression(0)?);
            self.consume(TokenType::LBrace, "Expect '{' after match target")?;
            let mut arms = Vec::new();
            while !self.check(&TokenType::RBrace) && !self.at_end() {
                let pattern = self.parse_pattern()?;
                let mut guard = None;
                if self.match_token(&[TokenType::If]) {
                    guard = Some(self.expression(0)?);
                }
                self.consume(TokenType::FatArrow, "Expect '=>' after pattern")?;
                let body = if self.check(&TokenType::LBrace) {
                    ExprOrBlock::Block(self.block()?)
                } else {
                    let e = self.expression(0)?;
                    if self.check(&TokenType::Semicolon) { self.advance(); }
                    ExprOrBlock::Expr(e)
                };
                arms.push(MatchArm { pattern, guard, body });
                let _ = self.match_token(&[TokenType::Comma]);
            }
            self.consume(TokenType::RBrace, "Expect '}' after match arms")?;
            return Ok(Expr::Match { target, arms });
        }
        if self.match_token(&[TokenType::Move]) {
            if self.match_token(&[TokenType::LParen]) {
                let expr = self.expression(0)?;
                self.consume(TokenType::RParen, "Expect ')'")?;
                return Ok(Expr::Move(Box::new(expr)));
            }
            let expr = self.expression(8)?;
            return Ok(Expr::Move(Box::new(expr)));
        }
        if self.match_token(&[TokenType::Drop]) {
            if self.match_token(&[TokenType::LParen]) {
                let expr = self.expression(0)?;
                self.consume(TokenType::RParen, "Expect ')'")?;
                return Ok(Expr::Drop(Box::new(expr)));
            }
            let expr = self.expression(8)?;
            return Ok(Expr::Drop(Box::new(expr)));
        }
        if self.match_token(&[TokenType::Borrow]) {
            let expr = self.expression(8)?;
            return Ok(Expr::Borrow { target: Box::new(expr), mutable: false });
        }
        if self.match_token(&[TokenType::Await]) {
            let expr = self.expression(8)?;
            return Ok(Expr::Await(Box::new(expr)));
        }
        if self.match_token(&[TokenType::Spawn]) {
            let body = self.block()?;
            return Ok(Expr::Spawn(body));
        }
        if self.match_token(&[TokenType::Typeof]) {
            if self.match_token(&[TokenType::LParen]) {
                let expr = self.expression(0)?;
                self.consume(TokenType::RParen, "Expect ')'")?;
                return Ok(Expr::Typeof(Box::new(expr)));
            }
            let expr = self.expression(8)?;
            return Ok(Expr::Typeof(Box::new(expr)));
        }
        if self.match_token(&[TokenType::Comptime]) {
            let body_expr = if self.check(&TokenType::LBrace) {
                let body = self.block()?;
                Expr::Scope(body)
            } else {
                self.expression(8)?
            };
            return Ok(Expr::Comptime(Box::new(body_expr)));
        }
        if self.match_token(&[TokenType::Ampersand]) {
            let mutable = self.match_token(&[TokenType::Mut]);
            let expr = self.expression(8)?;
            if mutable {
                return Ok(Expr::Borrow { target: Box::new(expr), mutable: true });
            }
            return Ok(Expr::AddressOf(Box::new(expr)));
        }
        if self.match_token(&[TokenType::Mul]) {
            let expr = self.expression(8)?;
            return Ok(Expr::PointerDereference(Box::new(expr)));
        }
        if self.match_token(&[TokenType::Minus]) {
            let expr = self.expression(8)?;
            return Ok(Expr::UnaryOp("-".to_string(), Box::new(expr)));
        }
        if self.match_token(&[TokenType::Not]) {
            let expr = self.expression(8)?;
            return Ok(Expr::UnaryOp("!".to_string(), Box::new(expr)));
        }
        if self.match_token(&[TokenType::LBracket]) {
            let mut items = Vec::new();
            if !self.check(&TokenType::RBracket) {
                loop {
                    items.push(self.expression(0)?);
                    if !self.match_token(&[TokenType::Comma]) { break; }
                }
            }
            self.consume(TokenType::RBracket, "Expect ']' after list")?;
            return Ok(Expr::Literal(Lit::Array(items)));
        }
        if self.match_token(&[TokenType::LBrace]) {
            let mut items = Vec::new();
            if !self.check(&TokenType::RBrace) {
                loop {
                    let key = self.expression(0)?;
                    self.consume(TokenType::Colon, "Expect ':' after map key")?;
                    let val = self.expression(0)?;
                    items.push((key, val));
                    if !self.match_token(&[TokenType::Comma]) { break; }
                }
            }
            self.consume(TokenType::RBrace, "Expect '}' after map")?;
            return Ok(Expr::Literal(Lit::Map(items)));
        }
        if self.match_token(&[TokenType::Tensor]) {
            let val = self.expression(0)?;
            return Ok(Expr::TensorLiteral(Box::new(val)));
        }
        if self.match_token(&[TokenType::Html]) {
            self.consume(TokenType::Lt, "Expect '<' after html tag open")?;
            let tag = self.consume(TokenType::Ident, "Expect tag name")?.value.clone().unwrap();
            let mut attrs = Vec::new();
            while !self.check(&TokenType::Gt) && !self.at_end() {
                let tok_name = self.peek().clone();
                if tok_name.value.is_none() {
                    return Err(format!("Expect attribute name at line {}, col {}", tok_name.line, tok_name.column));
                }
                let attr_name = tok_name.value.clone().unwrap();
                self.advance();
                self.consume(TokenType::Assign, "Expect '=' after html attr")?;
                let line = self.peek().line;
                let attr_val = if self.match_token(&[TokenType::StringLiteral]) {
                    let tok = self.previous();
                    let line = tok.line;
                    let col = tok.column;
                    match tok.value.clone() {
                        Some(v) => v,
                        None => self.get_string_at(line, col),
                    }
                } else if self.match_token(&[TokenType::Int]) {
                    self.previous().value.clone().unwrap()
                } else {
                    return Err(format!("Expect string or int for html attribute value at line {}", line));
                };
                attrs.push((attr_name, attr_val));
            }
            self.consume(TokenType::Gt, "Expect '>' after html tag close")?;
            // Capture raw inner HTML content by collecting token values
            let mut inner_html = String::new();
            while !self.at_end() {
                if self.check(&TokenType::Lt) {
                    let next = self.peek_nth(1);
                    if next.token_type == TokenType::Div && next.value.as_deref() == Some("/") {
                        let next2 = self.peek_nth(2);
                        if next2.token_type == TokenType::Ident && next2.value.as_deref() == Some(tag.as_str()) {
                            self.advance(); self.advance(); self.advance();
                            self.consume(TokenType::Gt, "Expect '>' after closing tag")?;
                            break;
                        }
                    }
                }
                let tok = self.peek().clone();
                // Reconstruct HTML tokens into raw text
                match tok.token_type {
                    TokenType::Lt => inner_html.push('<'),
                    TokenType::Gt => inner_html.push('>'),
                    TokenType::Assign => inner_html.push('='),
                    TokenType::Div => inner_html.push('/'),
                    TokenType::StringLiteral => {
                        inner_html.push('"');
                        inner_html.push_str(&tok.value.clone().unwrap_or_default());
                        inner_html.push('"');
                    }
                    _ => {
                        if let Some(val) = &tok.value {
                            inner_html.push_str(val);
                        }
                    }
                }
                inner_html.push(' ');
                self.advance();
            }
            let children = vec![Expr::Literal(Lit::String(inner_html.trim().to_string()))];
            return Ok(Expr::HtmlLiteral { tag, attrs, children });
        }
        if self.match_token(&[TokenType::New]) {
            let class_name = self.consume(TokenType::Ident, "Expect class name after new")?.value.clone().unwrap();
            self.consume(TokenType::LParen, "Expect '(' after class name")?;
            let mut args = Vec::new();
            if !self.check(&TokenType::RParen) {
                loop {
                    args.push(self.expression(0)?);
                    if !self.match_token(&[TokenType::Comma]) { break; }
                }
            }
            self.consume(TokenType::RParen, "Expect ')' after arguments")?;
            return Ok(Expr::New { type_name: class_name, args });
        }
        if self.match_token(&[TokenType::Sandbox]) {
            let mut caps = Vec::new();
            if self.match_token(&[TokenType::LBracket]) {
                loop {
                    let c = self.consume(TokenType::Ident, "Expect cap")?.value.clone().unwrap();
                    caps.push(c);
                    if !self.match_token(&[TokenType::Comma]) { break; }
                }
                self.consume(TokenType::RBracket, "Expect ']'")?;
            }
            let body = self.block()?;
            return Ok(Expr::Sandbox { caps, body });
        }
        if self.match_token(&[TokenType::LParen]) {
            // Try to detect lambda: (params) => body
            let save_pos = self.pos;
            let mut params = Vec::new();
            let mut is_lambda = true;
            if self.check(&TokenType::RParen) {
                // () => ... (no params)
                self.advance(); // consume )
                if self.check(&TokenType::FatArrow) {
                    self.advance(); // consume =>
                    let body = if self.check(&TokenType::LBrace) {
                        ExprOrBlock::Block(self.block()?)
                    } else {
                        ExprOrBlock::Expr(self.expression(0)?)
                    };
                    return Ok(Expr::Lambda { params, body: Box::new(body) });
                } else {
                    self.pos = save_pos;
                    is_lambda = false;
                }
            } else {
                // Try collecting identifiers
                let mut ok = true;
                loop {
                    if self.check(&TokenType::Ident) {
                        let name = self.advance().value.clone().unwrap();
                        let mut type_ann = None;
                        if self.match_token(&[TokenType::Colon]) {
                            if let Ok(t) = self.parse_type_name() {
                                type_ann = Some(t);
                            }
                        }
                        params.push(Param { name, type_ann });
                    } else {
                        ok = false;
                        break;
                    }
                    if !self.match_token(&[TokenType::Comma]) {
                        break;
                    }
                }
                if ok && self.check(&TokenType::RParen) {
                    self.advance(); // consume )
                    if self.check(&TokenType::FatArrow) {
                        self.advance(); // consume =>
                        let body = if self.check(&TokenType::LBrace) {
                            ExprOrBlock::Block(self.block()?)
                        } else {
                            ExprOrBlock::Expr(self.expression(0)?)
                        };
                        return Ok(Expr::Lambda { params, body: Box::new(body) });
                    } else {
                        self.pos = save_pos;
                        is_lambda = false;
                    }
                } else {
                    self.pos = save_pos;
                    is_lambda = false;
                }
            }
            if !is_lambda {
                // Normal grouped expression
                let expr = self.expression(0)?;
                self.consume(TokenType::RParen, "Expect ')'")?;
                return Ok(expr);
            }
        }
        let tok = self.peek();
        Err(format!("Expect expression at line {}, col {}", tok.line, tok.column))
    }

    pub(crate) fn parse_pattern(&mut self) -> Result<Pattern, String> {
        if self.match_token(&[TokenType::Case]) {
            // 'case' keyword before a pattern (e.g. "case 1 => ...")
            if self.check(&TokenType::Int) {
                self.advance();
                let val = self.previous().value.clone().unwrap().parse::<i64>().unwrap();
                return Ok(Pattern::Literal(Lit::Int(val)));
            }
            if self.check(&TokenType::StringLiteral) {
                self.advance();
                let tok = self.previous();
                let val = match tok.value.clone() {
                    Some(v) => v,
                    None => self.get_string_at(tok.line, tok.column),
                };
                return Ok(Pattern::Literal(Lit::String(val.trim_matches('"').to_string())));
            }
            if self.check(&TokenType::Ident) {
                self.advance();
                let name = self.previous().value.clone().unwrap();
                return Ok(Pattern::Identifier(name));
            }
        }
        if self.match_token(&[TokenType::Ident]) {
            let name = self.previous().value.clone().unwrap();
            if self.match_token(&[TokenType::DoubleColon]) {
                let variant = self.consume(TokenType::Ident, "Expect variant name")?.value.clone().unwrap();
                let full_name = format!("{}::{}", name, variant);
                if self.match_token(&[TokenType::LParen]) {
                    let mut sub = Vec::new();
                    if !self.check(&TokenType::RParen) {
                        loop {
                            sub.push(self.parse_pattern()?);
                            if !self.match_token(&[TokenType::Comma]) { break; }
                        }
                    }
                    self.consume(TokenType::RParen, "Expect ')'")?;
                    return Ok(Pattern::Constructor(full_name, sub));
                }
                if self.match_token(&[TokenType::LBrace]) {
                    let mut sub = Vec::new();
                    while !self.check(&TokenType::RBrace) && !self.at_end() {
                        sub.push(self.parse_pattern()?);
                        let _ = self.match_token(&[TokenType::Comma]);
                    }
                    self.consume(TokenType::RBrace, "Expect '}'")?;
                    return Ok(Pattern::Constructor(full_name, sub));
                }
                return Ok(Pattern::Constructor(full_name, vec![]));
            }
            if self.match_token(&[TokenType::LParen]) {
                let mut sub = Vec::new();
                if !self.check(&TokenType::RParen) {
                    loop {
                        sub.push(self.parse_pattern()?);
                        if !self.match_token(&[TokenType::Comma]) { break; }
                    }
                }
                self.consume(TokenType::RParen, "Expect ')'")?;
                return Ok(Pattern::Constructor(name, sub));
            }
            return Ok(Pattern::Identifier(name));
        }
        if self.match_token(&[TokenType::Int]) {
            let val = self.previous().value.clone().unwrap().parse::<i64>().unwrap();
            return Ok(Pattern::Literal(Lit::Int(val)));
        }
        if self.match_token(&[TokenType::StringLiteral]) {
            let tok = self.previous();
            let line = tok.line;
            let col = tok.column;
            let val = match tok.value.clone() {
                Some(v) => v,
                None => self.get_string_at(line, col),
            };
            return Ok(Pattern::Literal(Lit::String(val.trim_matches('"').to_string())));
        }
        if self.match_token(&[TokenType::True]) {
            return Ok(Pattern::Literal(Lit::Bool(true)));
        }
        if self.match_token(&[TokenType::False]) {
            return Ok(Pattern::Literal(Lit::Bool(false)));
        }
        if self.match_token(&[TokenType::Null]) {
            return Ok(Pattern::Literal(Lit::Null));
        }
        if self.match_token(&[TokenType::Mul]) { // _ wildcard
            return Ok(Pattern::Wildcard);
        }
        Err(format!("Expect pattern at line {}, col {}", self.peek().line, self.peek().column))
    }
}

#[inline]
pub(crate) fn get_precedence(t_type: &TokenType) -> u8 {
    match t_type {
        TokenType::Assign | TokenType::PlusAssign | TokenType::MinusAssign | TokenType::MulAssign | TokenType::DivAssign => 1,
        TokenType::Or => 2,
        TokenType::And => 3,
        TokenType::Eq | TokenType::Neq => 4,
        TokenType::Lt | TokenType::Lte | TokenType::Gt | TokenType::Gte => 5,
        TokenType::Range => 6,
        TokenType::Plus | TokenType::Minus => 7,
        TokenType::Mul | TokenType::Div | TokenType::Mod => 8,
        TokenType::At | TokenType::Pipe => 8, // @ (matrix mul) and |> (pipe)
        TokenType::Dot | TokenType::Optional | TokenType::LParen | TokenType::LBracket => 10,
        TokenType::Ternary | TokenType::Elvis => 2, // ?: and ?: have low precedence like Or
        _ => 0,
    }
}

/// Convert a TokenType to its operator string representation.
/// This is needed because operator tokens (Plus, Minus, etc.) don't have
/// a `value` field — they need to be mapped from their type to the symbol.
fn token_type_to_operator(t: &TokenType) -> String {
    match t {
        TokenType::Plus => "+".to_string(),
        TokenType::Minus => "-".to_string(),
        TokenType::Mul => "*".to_string(),
        TokenType::Div => "/".to_string(),
        TokenType::Mod => "%".to_string(),
        TokenType::Eq => "==".to_string(),
        TokenType::Neq => "!=".to_string(),
        TokenType::Lt => "<".to_string(),
        TokenType::Lte => "<=".to_string(),
        TokenType::Gt => ">".to_string(),
        TokenType::Gte => ">=".to_string(),
        TokenType::And => "&&".to_string(),
        TokenType::Or => "||".to_string(),
        TokenType::At => "@".to_string(),
        TokenType::Pipe => "|>".to_string(),
        TokenType::Assign => "=".to_string(),
        TokenType::PlusAssign => "+=".to_string(),
        TokenType::MinusAssign => "-=".to_string(),
        TokenType::MulAssign => "*=".to_string(),
        TokenType::DivAssign => "/=".to_string(),
        TokenType::Arrow => "->".to_string(),
        TokenType::DoubleColon => "::".to_string(),
        TokenType::Optional => "?".to_string(),
        _ => {
            // Fallback: try to use the token's value if available
            // (for keywords like "and"/"or" that some parsers use)
            String::new()
        }
    }
}
