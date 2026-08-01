// src/frontend/statements.rs
//! Statement parsing for WClang.
//! Handles: if/else, while, for-in, return, try/catch, throw, defer,
//! unsafe blocks, signal, effect, and expression statements.

use crate::frontend::lexer::TokenType;
use crate::frontend::ast::*;
use crate::frontend::parser::Parser;

impl Parser {
    pub(crate) fn statement(&mut self) -> Result<ASTNode<BlockItem>, String> {
        if self.match_token(&[TokenType::Return]) {
            let tok = self.previous().clone();
            let mut val = None;
            if !self.check(&TokenType::Semicolon) && !self.check(&TokenType::RBrace) {
                val = Some(self.expression(0)?);
            }
            if self.check(&TokenType::Semicolon) { self.advance(); }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::Return(val)),
            });
        }
        if self.match_token(&[TokenType::Unsafe]) {
            let tok = self.previous().clone();
            let body = self.block()?;
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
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
                    let else_if = self.statement()?;
                    else_branch = Some(Block { statements: vec![else_if] });
                } else {
                    else_branch = Some(self.block()?);
                }
            }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::If { cond, then_branch, else_branch }),
            });
        }
        if self.match_token(&[TokenType::While]) {
            let tok = self.previous().clone();
            let cond = self.expression(0)?;
            let body = self.block()?;
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::While { cond, body }),
            });
        }
        if self.match_token(&[TokenType::For]) {
            let tok = self.previous().clone();
            let var_name = self.consume(TokenType::Ident, "Expect variable name after 'for'")?.value.clone().unwrap();
            self.consume(TokenType::In, "Expect 'in' after for variable")?;
            let iterable = self.expression(0)?;
            let body = self.block()?;
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::ForIn { var_name, iterable, body }),
            });
        }
        if self.match_token(&[TokenType::Defer]) {
            let tok = self.previous().clone();
            let body = self.block()?;
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::Defer(body)),
            });
        }
        if self.match_token(&[TokenType::Try]) {
            let tok = self.previous().clone();
            let try_block = self.block()?;
            let mut catch_param = None;
            let mut catch_block = None;
            let mut finally_block = None;
            if self.match_token(&[TokenType::Catch]) {
                if self.match_token(&[TokenType::LParen]) {
                    let pname = self.consume(TokenType::Ident, "Expect catch param")?.value.clone().unwrap();
                    catch_param = Some(Param { name: pname, type_ann: None });
                    self.consume(TokenType::RParen, "Expect ')'")?;
                }
                catch_block = Some(self.block()?);
            }
            if self.match_token(&[TokenType::Finally]) {
                finally_block = Some(self.block()?);
            }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::TryCatch { try_block, catch_param, catch_block, finally_block }),
            });
        }
        if self.match_token(&[TokenType::Throw]) {
            let tok = self.previous().clone();
            let expr = self.expression(0)?;
            if self.check(&TokenType::Semicolon) { self.advance(); }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::Throw(expr)),
            });
        }
        if self.match_token(&[TokenType::Signal]) {
            let tok = self.previous().clone();
            let name = self.consume(TokenType::Ident, "Expect signal name")?.value.clone().unwrap();
            self.consume(TokenType::Assign, "Expect '=' after signal name")?;
            let initial_value = self.expression(0)?;
            if self.check(&TokenType::Semicolon) { self.advance(); }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::Signal { name, initial_value }),
            });
        }
        if self.match_token(&[TokenType::Effect]) {
            let tok = self.previous().clone();
            let body = self.block()?;
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Stmt(Stmt::Effect { body, dependencies: vec![] }),
            });
        }

        let tok = self.peek().clone();
        let expr = self.expression(0)?;
        if self.check(&TokenType::Semicolon) { self.advance(); }
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Stmt(Stmt::ExprStmt(expr)),
        })
    }

    pub(crate) fn block(&mut self) -> Result<Block, String> {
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
}
