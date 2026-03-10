use crate::frontend::lexer::{Token, TokenType};
use crate::frontend::ast::*;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    pub had_error: bool,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            pos: 0,
            had_error: false,
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_nth(&self, offset: usize) -> &Token {
        if self.pos + offset < self.tokens.len() {
            &self.tokens[self.pos + offset]
        } else {
            &self.tokens[self.tokens.len() - 1]
        }
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.pos - 1]
    }

    fn advance(&mut self) -> &Token {
        if !self.at_end() {
            self.pos += 1;
        }
        self.previous()
    }

    fn at_end(&self) -> bool {
        self.peek().token_type == TokenType::Eof
    }

    fn check(&self, t_type: &TokenType) -> bool {
        if self.at_end() {
            return false;
        }
        self.peek().token_type == *t_type
    }

    fn match_token(&mut self, types: &[TokenType]) -> bool {
        for t in types {
            if self.check(t) {
                self.advance();
                return true;
            }
        }
        false
    }

    fn consume(&mut self, t_type: TokenType, msg: &str) -> Result<&Token, String> {
        if self.check(&t_type) {
            Ok(self.advance())
        } else {
            let tok = self.peek();
            Err(format!("{} at line {}, column {}", msg, tok.line, tok.column))
        }
    }

    fn parse_type_name(&mut self) -> Result<String, String> {
        let tok = self.peek().clone();
        match tok.token_type {
            TokenType::Ident | TokenType::Tensor | TokenType::Html => {
                let name = tok.value.clone().unwrap_or_else(|| "".to_string());
                self.advance();
                Ok(name)
            }
            _ => Err(format!("Expect type name at line {}, col {}", tok.line, tok.column)),
        }
    }

    pub fn parse(&mut self) -> Result<Program, String> {
        let mut statements = Vec::new();
        while !self.at_end() {
            if let Some(decl) = self.declaration()? {
                statements.push(decl);
            }
        }
        Ok(Program { statements })
    }

    fn declaration(&mut self) -> Result<Option<ASTNode<BlockItem>>, String> {
        // Handle export, public, private, protected, override, inline
        let mut exported = false;
        while self.match_token(&[
            TokenType::Export, TokenType::Public, TokenType::Private, 
            TokenType::Protected, TokenType::Override, TokenType::Inline
        ]) {
            exported = true;
        }

        if self.match_token(&[TokenType::Let, TokenType::Var]) {
            let is_var = self.previous().token_type == TokenType::Var;
            if is_var {
                let _ = self.match_token(&[TokenType::Mut]);
            }
            return self.var_decl(is_var).map(Some);
        }

        if self.match_token(&[TokenType::Func]) {
            return self.func_decl(exported, false).map(Some);
        }

        if self.match_token(&[TokenType::Class]) {
            return self.class_decl().map(Some);
        }

        // Add more decl parsing here as needed
        // For now, fallback to statement
        self.statement().map(Some)
    }

    fn var_decl(&mut self, mutable: bool) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect variable name")?.clone();
        let name = tok.value.clone().unwrap();

        let mut type_ann = None;
        if self.match_token(&[TokenType::Colon]) {
            type_ann = Some(self.parse_type_name()?);
        }

        self.consume(TokenType::Assign, "Expect '=' after variable declaration")?;
        let value = self.expression(0)?;

        if self.check(&TokenType::Semicolon) {
            self.advance();
        }

        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column },
            attributes: vec![],
            node: BlockItem::Stmt(Stmt::VarDecl {
                mutable,
                name,
                type_ann,
                value,
            }),
        })
    }

    fn func_decl(&mut self, exported: bool, noalloc: bool) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect function name")?.clone();
        let name = Some(tok.value.clone().unwrap());

        self.consume(TokenType::LParen, "Expect '(' after function name")?;
        let mut params = Vec::new();
        if !self.check(&TokenType::RParen) {
            loop {
                let p_ident = self.consume(TokenType::Ident, "Expect param name")?.clone();
                let mut p_type = None;
                if self.match_token(&[TokenType::Colon]) {
                    p_type = Some(self.parse_type_name()?);
                }
                params.push(Param {
                    name: p_ident.value.unwrap(),
                    type_ann: p_type,
                });
                if !self.match_token(&[TokenType::Comma]) {
                    break;
                }
            }
        }
        self.consume(TokenType::RParen, "Expect ')'")?;

        let mut return_type = None;
        if self.match_token(&[TokenType::Arrow]) {
            return_type = Some(self.parse_type_name()?);
        }

        let body = self.block()?;

        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column },
            attributes: vec![],
            node: BlockItem::Decl(Decl::Func(FuncDecl {
                exported,
                name,
                params,
                return_type,
                body,
                noalloc,
                is_async: false,
                is_override: false,
                type_params: vec![],
                constraints: vec![],
            })),
        })
    }

    fn class_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect class name")?.clone();
        let name = tok.value.clone().unwrap();
        let body = self.block()?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column },
            attributes: vec![],
            node: BlockItem::Decl(Decl::Class(ClassDecl {
                name,
                base: None,
                body,
                type_params: vec![],
                constraints: vec![],
            })),
        })
    }


    fn statement(&mut self) -> Result<ASTNode<BlockItem>, String> {
        if self.match_token(&[TokenType::Return]) {
            let tok = self.previous().clone();
            let mut val = None;
            if !self.check(&TokenType::Semicolon) && !self.check(&TokenType::RBrace) {
                val = Some(self.expression(0)?);
            }
            if self.check(&TokenType::Semicolon) {
                self.advance();
            }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column },
                attributes: vec![],
                node: BlockItem::Stmt(Stmt::Return(val)),
            });
        }
        
        if self.match_token(&[TokenType::Unsafe]) {
            let tok = self.previous().clone();
            let body = self.block()?;
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column },
                attributes: vec![],
                node: BlockItem::Stmt(Stmt::UnsafeBlock(body)),
            });
        }
        
        if self.match_token(&[TokenType::If]) {
            let tok = self.previous().clone();
            let cond = self.expression(0)?;
            let then_branch = self.block()?;
            let mut else_branch = None;
            if self.match_token(&[TokenType::Else]) {
                if self.check(&TokenType::If) {
                    // else if
                    let else_if = self.statement()?;
                    else_branch = Some(Block { statements: vec![else_if] });
                } else {
                    else_branch = Some(self.block()?);
                }
            }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column },
                attributes: vec![],
                node: BlockItem::Stmt(Stmt::If { cond, then_branch, else_branch }),
            });
        }

        let tok = self.peek().clone();
        let expr = self.expression(0)?;
        if self.check(&TokenType::Semicolon) {
            self.advance();
        }
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column },
            attributes: vec![],
            node: BlockItem::Stmt(Stmt::ExprStmt(expr)),
        })
    }

    fn block(&mut self) -> Result<Block, String> {
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            if let Some(decl) = self.declaration()? {
                stmts.push(decl);
            }
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(Block { statements: stmts })
    }

    fn expression(&mut self, min_prec: u8) -> Result<Expr, String> {
        let mut left = self.primary()?;

        loop {
            let tok = self.peek();
            let prec = get_precedence(&tok.token_type);
            if prec < min_prec {
                break;
            }

            if self.match_token(&[
                TokenType::Plus, TokenType::Minus, TokenType::Mul, TokenType::Div, TokenType::Mod,
                TokenType::Eq, TokenType::Neq, TokenType::Lt, TokenType::Lte, TokenType::Gt, TokenType::Gte
            ]) {
                let op = self.previous().value.clone().unwrap_or_else(|| "".to_string());
                let right = self.expression(prec + 1)?;
                left = Expr::BinaryOp(Box::new(left), op, Box::new(right));
                continue;
            }
            
            if self.match_token(&[TokenType::Assign]) {
                let op = self.previous().value.clone().unwrap_or_else(|| "".to_string());
                let right = self.expression(prec)?; // right associative
                left = Expr::Assignment(Box::new(left), op, Box::new(right));
                continue;
            }

            if self.match_token(&[TokenType::Dot]) {
                let member = self.consume(TokenType::Ident, "Expect property name")?.value.clone().unwrap();
                left = Expr::MemberAccess {
                    obj: Box::new(left),
                    member,
                    optional: false,
                };
                continue;
            }

            if self.match_token(&[TokenType::LParen]) {
                let mut args = Vec::new();
                if !self.check(&TokenType::RParen) {
                    loop {
                        args.push(self.expression(0)?);
                        if !self.match_token(&[TokenType::Comma]) {
                            break;
                        }
                    }
                }
                self.consume(TokenType::RParen, "Expect ')'")?;
                left = Expr::Call {
                    callee: Box::new(left),
                    args,
                    type_args: vec![],
                };
                continue;
            }

            if self.match_token(&[TokenType::LBracket]) {
                let mut start = None;
                if !self.check(&TokenType::Colon) && !self.check(&TokenType::RBracket) {
                    start = Some(Box::new(self.expression(0)?));
                }
                if self.match_token(&[TokenType::Colon]) {
                    // Pythonic Slice
                    let mut end = None;
                    if !self.check(&TokenType::RBracket) {
                        end = Some(Box::new(self.expression(0)?));
                    }
                    self.consume(TokenType::RBracket, "Expect ']' after slice")?;
                    left = Expr::ArraySlice { obj: Box::new(left), start, end };
                } else {
                    // Standard Index
                    self.consume(TokenType::RBracket, "Expect ']' after index")?;
                    left = Expr::IndexAccess { obj: Box::new(left), index: start.unwrap() };
                }
                continue;
            }

            break;
        }

        Ok(left)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        if self.match_token(&[TokenType::Int]) {
            let val = self.previous().value.clone().unwrap().replace("_", "").parse::<i64>().unwrap();
            return Ok(Expr::Literal(Lit::Int(val)));
        }
        if self.match_token(&[TokenType::Float]) {
            let val = self.previous().value.clone().unwrap().parse::<f64>().unwrap();
            return Ok(Expr::Literal(Lit::Float(val)));
        }
        if self.match_token(&[TokenType::StringLiteral]) {
            let val = self.previous().value.clone().unwrap();
            let stripped = val.trim_matches('"').to_string();
            return Ok(Expr::Literal(Lit::String(stripped)));
        }
        if self.match_token(&[TokenType::Ident]) {
            let val = self.previous().value.clone().unwrap();
            return Ok(Expr::Identifier(val));
        }
        
        if self.match_token(&[TokenType::Ampersand]) {
            let expr = self.expression(8)?;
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
                self.advance(); // Consume the attribute name (Identifier or Keyword like `class`)
                
                self.consume(TokenType::Assign, "Expect '=' after html attr")?;
                let line = self.peek().line;
                let attr_val = if self.match_token(&[TokenType::StringLiteral]) {
                    self.previous().value.clone().unwrap()
                } else if self.match_token(&[TokenType::Int]) {
                    self.previous().value.clone().unwrap()
                } else {
                    return Err(format!("Expect string or int for html attribute value at line {}", line));
                };
                attrs.push((attr_name, attr_val));
            }

            self.consume(TokenType::Gt, "Expect '>' after html tag close")?;
            
            // Skip children until closing tag `</tag>`
            let children = Vec::new();
            while !self.at_end() {
                if self.check(&TokenType::Lt) {
                    let next = self.peek_nth(1);
                    if next.token_type == TokenType::Div && next.value.as_deref() == Some("/") {
                        let next2 = self.peek_nth(2);
                        if next2.token_type == TokenType::Ident && next2.value.as_deref() == Some(tag.as_str()) {
                            self.advance(); // <
                            self.advance(); // /
                            self.advance(); // tag
                            self.consume(TokenType::Gt, "Expect '>' after closing tag")?;
                            break;
                        }
                    }
                }
                
                // Fallback, just advance to ignore inner tokens for this MVP
                self.advance();
            }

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
            return Ok(Expr::New {
                type_name: class_name,
                args,
            });
        }

        if self.match_token(&[TokenType::LParen]) {
            let expr = self.expression(0)?;
            self.consume(TokenType::RParen, "Expect ')'")?;
            return Ok(expr);
        }

        let tok = self.peek();
        Err(format!("Expect expression at line {}, col {}", tok.line, tok.column))
    }
}

fn get_precedence(t_type: &TokenType) -> u8 {
    match t_type {
        TokenType::Assign | TokenType::PlusAssign | TokenType::MinusAssign => 1,
        TokenType::Or => 2,
        TokenType::And => 3,
        TokenType::Eq | TokenType::Neq => 4,
        TokenType::Lt | TokenType::Lte | TokenType::Gt | TokenType::Gte => 5,
        TokenType::Plus | TokenType::Minus => 7,
        TokenType::Mul | TokenType::Div | TokenType::Mod => 8,
        TokenType::Dot | TokenType::LParen => 9, // highest
        _ => 0,
    }
}
