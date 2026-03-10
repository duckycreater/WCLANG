use std::fmt;
use std::collections::HashMap;
use lazy_static::lazy_static;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    // Basic Declarations
    Let, Var, Const, Func, Return, If, Else, For, In, While,
    Class, Struct, Extends, Implements, Interface, Override, This, Super,
    Public, Private, Protected,
    Try, Catch, Throw, Finally, Import, From, As, Export,
    True, False, Null, New,

    // Memory & Safety
    Unsafe, Volatile, Owned, Borrow, Mut, Move, Defer, Drop,

    // Performance
    Inline, Noinline, Comptime, Noalloc, Pure,

    // Type System
    Enum, Match, Case, Type, Dynamic, Any, Where, Is, Typeof,

    // Metaprogramming
    Macro, Trait, Impl, Derive, Attribute,

    // Web & Reactive
    Tensor, Server, Html, Component, Route, Signal, Effect, Async, Await, Spawn,

    // Security
    Sandbox, Capability,

    // Operators
    At, Pipe, Ampersand,

    // Identifiers & Literals
    Ident, Int, Float, StringLiteral,

    // Arithmetic
    Plus, Minus, Mul, Div, Mod,
    PlusAssign, MinusAssign, MulAssign, DivAssign,

    // Comparison
    Eq, Neq, Lt, Lte, Gt, Gte,

    // Logic
    And, Or, Not,

    // Arrows
    Arrow, FatArrow,

    // Assignment & Misc
    Assign, Ternary, Colon, Optional, Elvis, Range, DoubleColon,

    // Module System
    Module, Use,

    // Delimiters
    LParen, RParen, LBrace, RBrace, LBracket, RBracket, Comma, Dot, Semicolon,
    
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub token_type: TokenType,
    pub value: Option<String>,
    pub line: usize,
    pub column: usize,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(ref val) = self.value {
            write!(f, "Token({:?}, {:?}, line={}, col={})", self.token_type, val, self.line, self.column)
        } else {
            write!(f, "Token({:?}, line={}, col={})", self.token_type, self.line, self.column)
        }
    }
}

lazy_static! {
    static ref KEYWORDS: HashMap<&'static str, TokenType> = {
        let mut m = HashMap::new();
        m.insert("let", TokenType::Let);
        m.insert("var", TokenType::Var);
        m.insert("const", TokenType::Const);
        m.insert("func", TokenType::Func);
        m.insert("return", TokenType::Return);
        m.insert("if", TokenType::If);
        m.insert("else", TokenType::Else);
        m.insert("for", TokenType::For);
        m.insert("in", TokenType::In);
        m.insert("while", TokenType::While);
        m.insert("class", TokenType::Class);
        m.insert("struct", TokenType::Struct);
        m.insert("extends", TokenType::Extends);
        m.insert("implements", TokenType::Implements);
        m.insert("interface", TokenType::Interface);
        m.insert("override", TokenType::Override);
        m.insert("this", TokenType::This);
        m.insert("super", TokenType::Super);
        m.insert("public", TokenType::Public);
        m.insert("private", TokenType::Private);
        m.insert("protected", TokenType::Protected);
        m.insert("try", TokenType::Try);
        m.insert("catch", TokenType::Catch);
        m.insert("throw", TokenType::Throw);
        m.insert("finally", TokenType::Finally);
        m.insert("import", TokenType::Import);
        m.insert("from", TokenType::From);
        m.insert("as", TokenType::As);
        m.insert("export", TokenType::Export);
        m.insert("true", TokenType::True);
        m.insert("false", TokenType::False);
        m.insert("null", TokenType::Null);
        m.insert("new", TokenType::New);
        m.insert("unsafe", TokenType::Unsafe);
        m.insert("volatile", TokenType::Volatile);
        m.insert("owned", TokenType::Owned);
        m.insert("borrow", TokenType::Borrow);
        m.insert("mut", TokenType::Mut);
        m.insert("move", TokenType::Move);
        m.insert("defer", TokenType::Defer);
        m.insert("drop", TokenType::Drop);
        m.insert("inline", TokenType::Inline);
        m.insert("noinline", TokenType::Noinline);
        m.insert("comptime", TokenType::Comptime);
        m.insert("noalloc", TokenType::Noalloc);
        m.insert("pure", TokenType::Pure);
        m.insert("enum", TokenType::Enum);
        m.insert("match", TokenType::Match);
        m.insert("case", TokenType::Case);
        m.insert("type", TokenType::Type);
        m.insert("dynamic", TokenType::Dynamic);
        m.insert("any", TokenType::Any);
        m.insert("where", TokenType::Where);
        m.insert("is", TokenType::Is);
        m.insert("typeof", TokenType::Typeof);
        m.insert("macro", TokenType::Macro);
        m.insert("derive", TokenType::Derive);
        m.insert("trait", TokenType::Trait);
        m.insert("impl", TokenType::Impl);
        m.insert("tensor", TokenType::Tensor);
        m.insert("server", TokenType::Server);
        m.insert("html", TokenType::Html);
        m.insert("component", TokenType::Component);
        m.insert("route", TokenType::Route);
        m.insert("signal", TokenType::Signal);
        m.insert("effect", TokenType::Effect);
        m.insert("async", TokenType::Async);
        m.insert("await", TokenType::Await);
        m.insert("spawn", TokenType::Spawn);
        m.insert("sandbox", TokenType::Sandbox);
        m.insert("capability", TokenType::Capability);
        m.insert("module", TokenType::Module);
        m.insert("use", TokenType::Use);
        m
    };
}

pub struct Lexer<'a> {
    code: &'a str,
    pos: usize,
    line: usize,
    column: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(code: &'a str) -> Self {
        Lexer {
            code,
            pos: 0,
            line: 1,
            column: 1,
        }
    }

    fn advance(&mut self, offset: usize, code: &str) {
        let text = &code[..offset];
        self.pos += offset;
        for c in text.chars() {
            if c == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();
        // Uses regex from the regex crate or simple char matching.
        // For performance and correctness to python's regex, we'll write a manual precise scanner.
        let bytes = self.code.as_bytes();
        
        while self.pos < self.code.len() {
            let start_pos = self.pos;
            let start_line = self.line;
            let start_col = self.column;
            
            let c = bytes[self.pos] as char;
            let mut matched = false;
            let current_slice = &self.code[self.pos..];
            
            // Skip Whitespace
            if c.is_ascii_whitespace() {
                let mut offset = 0;
                for ch in current_slice.chars() {
                    if ch.is_ascii_whitespace() {
                        offset += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                self.advance(offset, current_slice);
                continue;
            }

            // Comments
            if current_slice.starts_with("//") || current_slice.starts_with("#") {
                let end = current_slice.find('\n').unwrap_or(current_slice.len());
                self.advance(end, current_slice);
                continue;
            }

            // Multi-char operators
            let ops2 = [
                ("+=", TokenType::PlusAssign), ("-=", TokenType::MinusAssign),
                ("*=", TokenType::MulAssign), ("/=", TokenType::DivAssign),
                ("->", TokenType::Arrow), ("=>", TokenType::FatArrow),
                ("==", TokenType::Eq), ("!=", TokenType::Neq),
                ("<=", TokenType::Lte), (">=", TokenType::Gte),
                ("&&", TokenType::And), ("||", TokenType::Or),
                ("?.", TokenType::Optional), ("?:", TokenType::Elvis),
                ("..", TokenType::Range), ("|>", TokenType::Pipe),
                ("::", TokenType::DoubleColon),
            ];
            
            for (op, ttype) in ops2.iter() {
                if current_slice.starts_with(op) {
                    tokens.push(Token {
                        token_type: ttype.clone(),
                        value: Some(op.to_string()),
                        line: start_line,
                        column: start_col,
                    });
                    self.advance(op.len(), current_slice);
                    matched = true;
                    break;
                }
            }
            if matched { continue; }

            // Single char ops
            let ops1 = [
                ('+', TokenType::Plus), ('-', TokenType::Minus), ('*', TokenType::Mul),
                ('/', TokenType::Div), ('%', TokenType::Mod), ('@', TokenType::At),
                ('=', TokenType::Assign), ('<', TokenType::Lt), ('>', TokenType::Gt),
                ('!', TokenType::Not), ('?', TokenType::Ternary), (':', TokenType::Colon),
                ('(', TokenType::LParen), (')', TokenType::RParen),
                ('{', TokenType::LBrace), ('}', TokenType::RBrace),
                ('[', TokenType::LBracket), (']', TokenType::RBracket),
                (',', TokenType::Comma), ('.', TokenType::Dot), (';', TokenType::Semicolon),
                ('&', TokenType::Ampersand),
            ];
            
            for (op, ttype) in ops1.iter() {
                if c == *op {
                    tokens.push(Token {
                        token_type: ttype.clone(),
                        value: Some(op.to_string()),
                        line: start_line,
                        column: start_col,
                    });
                    self.advance(1, current_slice);
                    matched = true;
                    break;
                }
            }
            if matched { continue; }

            // String logic
            if c == '"' {
                let mut offset = 1;
                let mut escape = false;
                let mut closed = false;
                for (i, ch) in current_slice[1..].char_indices() {
                    offset += ch.len_utf8();
                    if escape {
                        escape = false;
                    } else if ch == '\\' {
                        escape = true;
                    } else if ch == '"' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return Err(format!("Unterminated string at line {}, col {}", start_line, start_col));
                }
                let val = &current_slice[..offset];
                tokens.push(Token {
                    token_type: TokenType::StringLiteral,
                    value: Some(val.to_string()),
                    line: start_line,
                    column: start_col,
                });
                self.advance(offset, current_slice);
                continue;
            }

            // Identifiers / Keywords
            if c.is_ascii_alphabetic() || c == '_' {
                let mut offset = 0;
                for ch in current_slice.chars() {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        offset += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                let val = &current_slice[..offset];
                if let Some(ttype) = KEYWORDS.get(val) {
                    tokens.push(Token {
                        token_type: ttype.clone(),
                        value: Some(val.to_string()),
                        line: start_line,
                        column: start_col,
                    });
                } else {
                    tokens.push(Token {
                        token_type: TokenType::Ident,
                        value: Some(val.to_string()),
                        line: start_line,
                        column: start_col,
                    });
                }
                self.advance(offset, current_slice);
                continue;
            }

            // Numbers
            if c.is_ascii_digit() || (c == '.' && current_slice.len() > 1 && current_slice[1..].chars().next().unwrap().is_ascii_digit()) {
                // Regex from python: \d*\.\d+(?:[eE][+-]?\d+)?|\d+\.\d*(?:[eE][+-]?\d+)?|\d+[eE][+-]?\d+
                // OR Int: \d+(?:_\d+)*
                let mut is_float = c == '.';
                let mut offset = if c == '.' { 1 } else { 0 };
                let mut has_e = false;
                let mut bytes_iter = current_slice[offset..].bytes().peekable();
                
                while let Some(&b) = bytes_iter.peek() {
                    if b.is_ascii_digit() || b == b'_' {
                        offset += 1;
                        bytes_iter.next();
                    } else if b == b'.' && !is_float {
                        is_float = true;
                        offset += 1;
                        bytes_iter.next();
                    } else if (b == b'e' || b == b'E') && !has_e {
                        is_float = true;
                        has_e = true;
                        offset += 1;
                        bytes_iter.next();
                        if let Some(&nb) = bytes_iter.peek() {
                            if nb == b'+' || nb == b'-' {
                                offset += 1;
                                bytes_iter.next();
                            }
                        }
                    } else {
                        break;
                    }
                }
                
                let val = &current_slice[..offset];
                tokens.push(Token {
                    token_type: if is_float { TokenType::Float } else { TokenType::Int },
                    value: Some(val.to_string()),
                    line: start_line,
                    column: start_col,
                });
                self.advance(offset, current_slice);
                continue;
            }

            return Err(format!("Illegal character '{}' at line {}, column {}", c, start_line, start_col));
        }

        tokens.push(Token {
            token_type: TokenType::Eof,
            value: None,
            line: self.line,
            column: self.column,
        });

        Ok(tokens)
    }
}
