// src/frontend/declarations.rs
//! Declaration parsing for WClang.
//! Handles: functions, classes, structs, traits, impl, enums, imports,
//! use, type aliases, modules, server, components, macros, capabilities.

use crate::frontend::lexer::TokenType;
use crate::frontend::ast::*;
use crate::frontend::parser::Parser;

impl Parser {
    pub(crate) fn declaration(&mut self) -> Result<Option<ASTNode<BlockItem>>, String> {
        let attributes = self.parse_attributes();
        let mut exported = false;
        let mut is_async = false;
        while self.match_token(&[
            TokenType::Export, TokenType::Public, TokenType::Private,
            TokenType::Protected, TokenType::Override, TokenType::Inline,
        ]) { exported = true; }

        if self.match_token(&[TokenType::Async]) { is_async = true; }

        if self.match_token(&[TokenType::Let, TokenType::Var]) {
            let is_var = self.previous().token_type == TokenType::Var;
            let mutable = !is_var || self.match_token(&[TokenType::Mut]);
            return self.var_decl(mutable).map(Some);
        }
        if self.match_token(&[TokenType::Const]) {
            return self.const_decl().map(Some);
        }
        if self.match_token(&[TokenType::Func]) {
            return self.func_decl(exported, false, is_async, attributes).map(Some);
        }
        if self.match_token(&[TokenType::Class]) {
            return self.class_decl().map(Some);
        }
        if self.match_token(&[TokenType::Struct]) {
            return self.struct_decl(attributes).map(Some);
        }
        if self.match_token(&[TokenType::Trait]) {
            return self.trait_decl().map(Some);
        }
        if self.match_token(&[TokenType::Impl]) {
            return self.impl_decl().map(Some);
        }
        if self.match_token(&[TokenType::Enum]) {
            return self.enum_decl().map(Some);
        }
        if self.match_token(&[TokenType::Import]) {
            return self.import_decl().map(Some);
        }
        if self.match_token(&[TokenType::Use]) {
            return self.use_decl().map(Some);
        }
        if self.match_token(&[TokenType::Type]) {
            return self.type_alias_decl().map(Some);
        }
        if self.match_token(&[TokenType::Module]) {
            return self.module_decl().map(Some);
        }
        if self.match_token(&[TokenType::Server]) {
            return self.server_decl().map(Some);
        }
        if self.match_token(&[TokenType::Component]) {
            return self.component_decl().map(Some);
        }
        if self.match_token(&[TokenType::Macro]) {
            return self.macro_decl().map(Some);
        }
        if self.match_token(&[TokenType::Capability]) {
            return self.capability_decl().map(Some);
        }
        self.statement().map(Some)
    }

    pub(crate) fn var_decl(&mut self, mutable: bool) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect variable name")?.clone();
        let name = tok.value.clone().unwrap();
        let mut type_ann = None;
        if self.match_token(&[TokenType::Colon]) { type_ann = Some(self.parse_type_name()?); }
        
        let mut value = Expr::Literal(Lit::Null);
        if self.match_token(&[TokenType::Assign]) {
            value = self.expression(0)?;
        }
        
        self.consume(TokenType::Semicolon, "Expect ';' after variable declaration")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Stmt(Stmt::VarDecl { mutable, name, type_ann, value }),
        })
    }

    pub(crate) fn const_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect constant name")?.clone();
        let name = tok.value.clone().unwrap();
        self.consume(TokenType::Assign, "Expect '=' after const name")?;
        let value = self.expression(0)?;
        if self.check(&TokenType::Semicolon) { self.advance(); }
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Stmt(Stmt::ConstDecl { name, value }),
        })
    }

    pub(crate) fn func_decl(&mut self, exported: bool, noalloc: bool, is_async: bool, attributes: Vec<AttributeNode>) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect function name")?.clone();
        let name = Some(tok.value.clone().unwrap());
        let type_params = self.parse_generic_params();
        let params = self.parse_params()?;
        let mut return_type = None;
        if self.match_token(&[TokenType::Arrow]) { return_type = Some(self.parse_type_name()?); }
        let body = self.block()?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes,
            node: BlockItem::Decl(Decl::Func(FuncDecl {
                exported, name, params, return_type, body, noalloc,
                is_async, is_override: false, type_params, constraints: vec![],
            })),
        })
    }

    pub(crate) fn class_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect class name")?.clone();
        let name = tok.value.clone().unwrap();
        let type_params = self.parse_generic_params();
        let mut base = None;
        if self.match_token(&[TokenType::Extends]) {
            base = Some(self.parse_type_name()?);
        }
        let body = self.block()?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Class(ClassDecl { name, base, body, type_params, constraints: vec![] })),
        })
    }

    pub(crate) fn struct_decl(&mut self, attributes: Vec<AttributeNode>) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect struct name")?.clone();
        let name = tok.value.clone().unwrap();
        let type_params = self.parse_generic_params();
        self.consume(TokenType::LBrace, "Expect '{' after struct name")?;
        let mut fields = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            let fname = self.consume(TokenType::Ident, "Expect field name")?.value.clone().unwrap();
            self.consume(TokenType::Colon, "Expect ':' after field name")?;
            let ftype = self.parse_type_name()?;
            fields.push((fname, ftype));
            if !self.match_token(&[TokenType::Comma]) { break; }
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes,
            node: BlockItem::Decl(Decl::Struct(StructDecl { name, fields, type_params, constraints: vec![] })),
        })
    }

    pub(crate) fn trait_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect trait name")?.clone();
        let name = tok.value.clone().unwrap();
        let type_params = self.parse_generic_params();
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut methods = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            if self.match_token(&[TokenType::Func]) {
                if let Ok(node) = self.func_decl(false, false, false, vec![]) {
                    if let BlockItem::Decl(Decl::Func(f)) = node.node { methods.push(f); }
                }
            } else { self.advance(); }
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Trait(TraitDecl { name, methods, type_params, constraints: vec![] })),
        })
    }

    pub(crate) fn impl_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.peek().clone();
        let type_params = self.parse_generic_params();
        let target = self.parse_type_name()?;
        let mut trait_name = None;
        if self.match_token(&[TokenType::For]) {
            trait_name = Some(target.clone());
        }
        let actual_target = if trait_name.is_some() { self.parse_type_name()? } else { target };
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut methods = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            let _ = self.parse_attributes();
            let _ = self.match_token(&[TokenType::Public, TokenType::Private, TokenType::Override]);
            if self.match_token(&[TokenType::Func]) {
                if let Ok(node) = self.func_decl(false, false, false, vec![]) {
                    if let BlockItem::Decl(Decl::Func(f)) = node.node { methods.push(f); }
                }
            } else { self.advance(); }
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Impl(ImplDecl { target_type: actual_target, trait_name, methods, type_params, constraints: vec![] })),
        })
    }

    pub(crate) fn enum_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect enum name")?.clone();
        let name = tok.value.clone().unwrap();
        let mut type_params = Vec::new();
        if self.check(&TokenType::Lt) {
            self.advance();
            loop {
                let tp = self.consume(TokenType::Ident, "Expect type param")?.value.clone().unwrap();
                type_params.push(tp);
                if !self.match_token(&[TokenType::Comma]) { break; }
            }
            let _ = self.match_token(&[TokenType::Gt]);
        }
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut variants = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            let vname = self.consume(TokenType::Ident, "Expect variant name")?.value.clone().unwrap();
            let mut fields = Vec::new();
            if self.match_token(&[TokenType::LParen]) {
                if !self.check(&TokenType::RParen) {
                    loop {
                        let ft = self.parse_type_name()?;
                        fields.push(("".to_string(), ft));
                        if !self.match_token(&[TokenType::Comma]) { break; }
                    }
                }
                self.consume(TokenType::RParen, "Expect ')'")?;
            } else if self.match_token(&[TokenType::LBrace]) {
                while !self.check(&TokenType::RBrace) && !self.at_end() {
                    let fn_ = self.consume(TokenType::Ident, "Expect field name")?.value.clone().unwrap();
                    self.consume(TokenType::Colon, "Expect ':'")?;
                    let ft = self.parse_type_name()?;
                    fields.push((fn_, ft));
                    if !self.match_token(&[TokenType::Comma]) { break; }
                }
                self.consume(TokenType::RBrace, "Expect '}'")?;
            }
            variants.push(EnumVariant { name: vname, fields });
            let _ = self.match_token(&[TokenType::Comma]);
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Enum(EnumDecl { name, type_params, variants })),
        })
    }

    pub(crate) fn import_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.peek().clone();
        
        // Handle polyglot import: import python "numpy"
        // Check if current token is a language keyword followed by a string
        let langs = ["python", "py", "c", "cpp", "java", "wasm", "lua", "julia", "r", "go", "swift", "zig", "dotnet", "cs", "matlab", "m"];
        let current_val = self.peek().value.clone().unwrap_or_default();
        if langs.contains(&current_val.as_str()) {
            let next_tok = self.peek_nth(1);
            if matches!(next_tok.token_type, TokenType::StringLiteral) {
                let lang = current_val;
                let module = next_tok.value.clone().unwrap_or_default().trim_matches('"').to_string();
                self.advance(); // consume lang
                self.advance(); // consume string
                if self.check(&TokenType::Semicolon) { self.advance(); }
                return Ok(ASTNode {
                    span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                    node: BlockItem::Decl(Decl::Import { 
                        module: format!("{} \"{}\"", lang, module), 
                        alias: None, 
                        names: None,
                    }),
                });
            }
        }
        
        if self.match_token(&[TokenType::LBrace]) {
            let mut names = Vec::new();
            loop {
                let n = self.consume(TokenType::Ident, "Expect import name")?.value.clone().unwrap();
                names.push(n);
                if !self.match_token(&[TokenType::Comma]) { break; }
            }
            self.consume(TokenType::RBrace, "Expect '}'")?;
            self.consume(TokenType::From, "Expect 'from'")?;
            let module = self.consume(TokenType::Ident, "Expect module")?.value.clone().unwrap();
            if self.check(&TokenType::Semicolon) { self.advance(); }
            return Ok(ASTNode {
                span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                node: BlockItem::Decl(Decl::Import { module, alias: None, names: Some(names) }),
            });
        }
        let mut lang = String::new();
        if self.match_token(&[TokenType::From]) {
            lang = self.consume(TokenType::Ident, "Expect language name")?.value.clone().unwrap();
        }
        let module = if lang.is_empty() {
            if self.check(&TokenType::StringLiteral) {
                let tok = self.advance();
                let line = tok.line;
                let col = tok.column;
                let s = match tok.value.clone() {
                    Some(v) => v,
                    None => self.get_string_at(line, col),
                };
                s.trim_matches('"').to_string()
            } else {
                self.consume(TokenType::Ident, "Expect module name")?.value.clone().unwrap()
            }
        } else {
            lang.clone()
        };
        let mut alias = None;
        if self.match_token(&[TokenType::As]) {
            alias = Some(self.consume(TokenType::Ident, "Expect alias")?.value.clone().unwrap());
        }
        if self.check(&TokenType::Semicolon) { self.advance(); }
        // If we had a language prefix, prepend it to the module path
        let full_module = if !lang.is_empty() {
            format!("{} {}", lang, module)
        } else {
            module
        };
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Import { module: full_module, alias, names: None }),
        })
    }

    pub(crate) fn use_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.peek().clone();
        let mut path = Vec::new();
        path.push(self.consume(TokenType::Ident, "Expect path")?.value.clone().unwrap());
        while self.match_token(&[TokenType::DoubleColon]) {
            if self.match_token(&[TokenType::Mul]) { // glob: use foo::*
                if self.check(&TokenType::Semicolon) { self.advance(); }
                return Ok(ASTNode {
                    span: Span { line: tok.line, column: tok.column }, attributes: vec![],
                    node: BlockItem::Decl(Decl::Use { path, alias: None, glob: true }),
                });
            }
            path.push(self.consume(TokenType::Ident, "Expect path segment")?.value.clone().unwrap());
        }
        let mut alias = None;
        if self.match_token(&[TokenType::As]) {
            alias = Some(self.consume(TokenType::Ident, "Expect alias")?.value.clone().unwrap());
        }
        if self.check(&TokenType::Semicolon) { self.advance(); }
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Use { path, alias, glob: false }),
        })
    }

    pub(crate) fn type_alias_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect type name")?.clone();
        let name = tok.value.clone().unwrap();
        self.consume(TokenType::Assign, "Expect '='")?;
        let target = self.parse_type_name()?;
        if self.check(&TokenType::Semicolon) { self.advance(); }
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::TypeAlias { name, target }),
        })
    }

    pub(crate) fn module_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect module name")?.clone();
        let name = tok.value.clone().unwrap();
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut body = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            if let Some(item) = self.declaration()? {
                if let BlockItem::Decl(d) = item.node {
                    body.push(ASTNode { span: item.span, attributes: item.attributes, node: d });
                }
            }
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Module { name, body, visibility: "public".to_string() }),
        })
    }

    pub(crate) fn server_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.previous().clone();
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut routes = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.at_end() {
            if self.match_token(&[TokenType::Route]) {
                let method = if self.check(&TokenType::StringLiteral) {
                    let tok = self.advance();
                    let line = tok.line;
                    let col = tok.column;
                    let s = match tok.value.clone() {
                        Some(v) => v,
                        None => self.get_string_at(line, col),
                    };
                    s.trim_matches('"').to_string()
                } else { self.consume(TokenType::Ident, "Expect HTTP method")?.value.clone().unwrap() };
                let path = if self.check(&TokenType::StringLiteral) {
                    let tok = self.advance();
                    let line = tok.line;
                    let col = tok.column;
                    let s = match tok.value.clone() {
                        Some(v) => v,
                        None => self.get_string_at(line, col),
                    };
                    s.trim_matches('"').to_string()
                } else { "/".to_string() };
                let body = self.block()?;
                routes.push(RouteDecl { method, path, body });
            } else { self.advance(); }
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Server { routes }),
        })
    }

    pub(crate) fn component_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect component name")?.clone();
        let name = tok.value.clone().unwrap();
        let params = self.parse_params()?;
        let body = self.block()?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Component { name, params, body }),
        })
    }

    pub(crate) fn macro_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.consume(TokenType::Ident, "Expect macro name")?.clone();
        let name = tok.value.clone().unwrap();
        let _ = self.match_token(&[TokenType::Not]); // optional `!`
        let mut params = Vec::new();
        if self.match_token(&[TokenType::LParen]) {
            while !self.check(&TokenType::RParen) && !self.at_end() {
                let p = self.advance().value.clone().unwrap_or_default();
                params.push(p);
                let _ = self.match_token(&[TokenType::Comma]);
            }
            self.consume(TokenType::RParen, "Expect ')'")?;
        }
        // consume body as block text
        self.consume(TokenType::LBrace, "Expect '{'")?;
        let mut depth = 1;
        let mut body_str = String::new();
        while depth > 0 && !self.at_end() {
            if self.check(&TokenType::LBrace) { depth += 1; }
            if self.check(&TokenType::RBrace) { depth -= 1; if depth == 0 { break; } }
            if let Some(v) = self.peek().value.clone() { body_str.push_str(&v); body_str.push(' '); }
            self.advance();
        }
        self.consume(TokenType::RBrace, "Expect '}'")?;
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Macro { name, params, body: body_str }),
        })
    }

    pub(crate) fn capability_decl(&mut self) -> Result<ASTNode<BlockItem>, String> {
        let tok = self.previous().clone();
        let mut names = Vec::new();
        loop {
            let n = self.consume(TokenType::Ident, "Expect capability name")?.value.clone().unwrap();
            names.push(n);
            if !self.match_token(&[TokenType::Comma]) { break; }
        }
        if self.check(&TokenType::Semicolon) { self.advance(); }
        Ok(ASTNode {
            span: Span { line: tok.line, column: tok.column }, attributes: vec![],
            node: BlockItem::Decl(Decl::Capability { names }),
        })
    }
}
