use std::fmt;
use once_cell::sync::Lazy;
use fnv::FnvHashMap;

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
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

impl Token {
    pub fn new(token_type: TokenType, line: usize, column: usize) -> Self {
        Self { token_type, value: None, line, column }
    }
    pub fn with_value(token_type: TokenType, value: String, line: usize, column: usize) -> Self {
        Self { token_type, value: Some(value), line, column }
    }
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

static KEYWORDS: Lazy<FnvHashMap<&'static str, TokenType>> = Lazy::new(|| {
    let mut m = FnvHashMap::with_capacity_and_hasher(80, Default::default());
    m.insert("let", TokenType::Let);
    m.insert("var", TokenType::Var);
    m.insert("const", TokenType::Const);
    m.insert("func", TokenType::Func);
    m.insert("fn", TokenType::Func);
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
    // Polyglot language keywords
    m.insert("python", TokenType::Ident);
    m.insert("py", TokenType::Ident);
    m.insert("c", TokenType::Ident);
    m.insert("cpp", TokenType::Ident);
    m.insert("java", TokenType::Ident);
    m.insert("wasm", TokenType::Ident);
    m.insert("lua", TokenType::Ident);
    m.insert("julia", TokenType::Ident);
    m.insert("r", TokenType::Ident);
    m.insert("go", TokenType::Ident);
    m.insert("swift", TokenType::Ident);
    m.insert("zig", TokenType::Ident);
    m.insert("dotnet", TokenType::Ident);
    m.insert("cs", TokenType::Ident);
    m.insert("matlab", TokenType::Ident);
    m.insert("m", TokenType::Ident);
    m
});

// ─────────────────────────────────────────────────────────────────────────────
// FAST SINGLE-CHAR LOOKUP TABLE — O(1) dispatch, no branches
// ─────────────────────────────────────────────────────────────────────────────
static CHAR_MAP: [TokenType; 256] = build_char_map();

const fn build_char_map() -> [TokenType; 256] {
    let mut map = [TokenType::Ident; 256];
    // Whitespace → skip
    map[b' ' as usize] = TokenType::Eof;  // placeholder for whitespace skip
    map[b'\t' as usize] = TokenType::Eof;
    map[b'\n' as usize] = TokenType::Eof;
    map[b'\r' as usize] = TokenType::Eof;
    // Delimiters
    map[b'(' as usize] = TokenType::LParen;
    map[b')' as usize] = TokenType::RParen;
    map[b'{' as usize] = TokenType::LBrace;
    map[b'}' as usize] = TokenType::RBrace;
    map[b'[' as usize] = TokenType::LBracket;
    map[b']' as usize] = TokenType::RBracket;
    map[b',' as usize] = TokenType::Comma;
    map[b'.' as usize] = TokenType::Dot;
    map[b';' as usize] = TokenType::Semicolon;
    // Single-char ops
    map[b'+' as usize] = TokenType::Plus;
    map[b'-' as usize] = TokenType::Minus;
    map[b'*' as usize] = TokenType::Mul;
    map[b'/' as usize] = TokenType::Div;
    map[b'%' as usize] = TokenType::Mod;
    map[b'@' as usize] = TokenType::At;
    map[b'=' as usize] = TokenType::Assign;
    map[b'<' as usize] = TokenType::Lt;
    map[b'>' as usize] = TokenType::Gt;
    map[b'!' as usize] = TokenType::Not;
    map[b'?' as usize] = TokenType::Ternary;
    map[b':' as usize] = TokenType::Colon;
    map[b'&' as usize] = TokenType::Ampersand;
    map[b'#' as usize] = TokenType::Eof;  // line comment start
    // NOTE: b'"' intentionally NOT in CHAR_MAP — strings are parsed separately
    // Alpha start for identifiers
    map[b'_' as usize] = TokenType::Ident;
    // Digits start numbers (but handled in separate number parsing, not here)
    map[b'0' as usize] = TokenType::Ident;
    map[b'1' as usize] = TokenType::Ident;
    map[b'2' as usize] = TokenType::Ident;
    map[b'3' as usize] = TokenType::Ident;
    map[b'4' as usize] = TokenType::Ident;
    map[b'5' as usize] = TokenType::Ident;
    map[b'6' as usize] = TokenType::Ident;
    map[b'7' as usize] = TokenType::Ident;
    map[b'8' as usize] = TokenType::Ident;
    map[b'9' as usize] = TokenType::Ident;
    map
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

    #[inline]
    fn advance_by(&mut self, count: usize) {
        let end = (self.pos + count).min(self.code.len());
        let slice = &self.code.as_bytes()[self.pos..end];
        for &b in slice {
            if b == b'\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
        }
        self.pos = end;
    }
    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::with_capacity(256);
        let bytes = self.code.as_bytes();
        let code_len = bytes.len();

        // ── Skip UTF-8 BOM (0xEF 0xBB 0xBF) at start of file ───────────────────
        if code_len >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
            self.pos = 3;
            self.column = 4;  // After BOM, column is 4 (BOM is 3 bytes at col 1)
        }

        while self.pos < code_len {
            let start_pos = self.pos;
            let start_line = self.line;
            let start_col = self.column;
            let b = bytes[self.pos];

            // ── Fast whitespace skip ─────────────────────────────────────────
            if b <= b' ' {
                if b == b' ' || b == b'\t' || b == b'\r' {
                    self.pos += 1;
                    self.column += 1;
                    continue;
                }
                if b == b'\n' {
                    self.pos += 1;
                    self.line += 1;
                    self.column = 1;
                    continue;
                }
            }

            // ── Line comments ───────────────────────────────────────────────
            if b == b'/' && self.pos + 1 < code_len && bytes[self.pos + 1] == b'/' {
                let mut end = self.pos + 2;
                while end < code_len && bytes[end] != b'\n' { end += 1; }
                let newlines = bytes[self.pos..end].iter().filter(|&&c| c == b'\n').count();
                self.line += newlines;
                self.column = if let Some(last_newline) = bytes[self.pos..end].iter().rposition(|&c| c == b'\n') {
                    end - last_newline
                } else {
                    self.column + (end - self.pos)
                };
                self.pos = end;
                continue;
            }
            if b == b'#' {
                let mut end = self.pos + 1;
                while end < code_len && bytes[end] != b'\n' { end += 1; }
                self.pos = end;
                continue;
            }

            // ── Two-character operators — branchless dispatch ──────────────────
            // u16::from_le_bytes([b, next]) produces: high_byte << 8 | low_byte
            // For "->": '-' = 0x2D (low), '>' = 0x3E (high) → 0x3E2D
            if self.pos + 1 < code_len {
                let pair = u16::from_le_bytes([b, bytes[self.pos + 1]]);
                let ttype = match pair {
                    0x3D2B => TokenType::PlusAssign,  // += (0x2B + 0x3D<<8)
                    0x3D2D => TokenType::MinusAssign, // -= (0x2D + 0x3D<<8)
                    0x3D2A => TokenType::MulAssign,   // *= (0x2A + 0x3D<<8)
                    0x3D2F => TokenType::DivAssign,   // /= (0x2F + 0x3D<<8)
                    0x3E2D => TokenType::Arrow,       // -> (0x2D + 0x3E<<8)
                    0x3E3D => TokenType::FatArrow,    // => (0x3D + 0x3E<<8)
                    0x3D3D => TokenType::Eq,          // ==
                    0x3D21 => TokenType::Neq,          // != (0x21 + 0x3D<<8)
                    0x3D3C => TokenType::Lte,         // <= (0x3C + 0x3D<<8)
                    0x3D3E => TokenType::Gte,         // >= (0x3E + 0x3D<<8)
                    0x2626 => TokenType::And,          // &&
                    0x7C7C => TokenType::Or,          // ||
                    0x2E3F => TokenType::Optional,     // ?. (0x3F + 0x2E<<8)
                    0x3A3F => TokenType::Elvis,       // ?: (0x3F + 0x3A<<8)
                    0x2E2E => TokenType::Range,       // ..
                    0x3C3E => TokenType::DoubleColon, // <> (0x3E + 0x3C<<8)
                    0x3E7C => TokenType::Pipe,        // |> (0x7C + 0x3E<<8)
                    0x3A3A => TokenType::DoubleColon, // ::
                    _ => TokenType::Eof,
                };
                if ttype != TokenType::Eof {
                    tokens.push(Token { token_type: ttype, value: None, line: start_line, column: start_col });
                    self.advance_by(2);
                    continue;
                }
            }

            // ── Single-char ops — O(1) lookup ───────────────────────────────
            let single = CHAR_MAP[b as usize];
            if single != TokenType::Ident {
                tokens.push(Token { token_type: single, value: None, line: start_line, column: start_col });
                self.advance_by(1);
                continue;
            }

            // ── String literal ───────────────────────────────────────────────
            if b == b'"' {
                let str_start = self.pos;
                let mut end = self.pos + 1;
                while end < code_len && bytes[end] != b'"' && bytes[end] != b'\n' {
                    // Skip backslash + the following character (escape sequence)
                    if bytes[end] == b'\\' && end + 1 < code_len {
                        end += 2;
                    } else {
                        end += 1;
                    }
                }
                if end >= code_len || bytes[end] == b'\n' {
                    return Err(format!("Unterminated string at line {}, col {}", start_line, start_col));
                }
                end += 1;
                let val = &self.code[str_start..end];
                tokens.push(Token { token_type: TokenType::StringLiteral, value: Some(val.to_string()), line: start_line, column: start_col });
                self.advance_by(end - self.pos);
                continue;
            }

            // ── Identifiers & keywords ──────────────────────────────────────
            if b.is_ascii_alphabetic() || b == b'_' {
                let mut end = self.pos + 1;
                while end < code_len {
                    let cb = bytes[end];
                    if cb.is_ascii_alphanumeric() || cb == b'_' {
                        end += 1;
                    } else {
                        break;
                    }
                }
                let val = &self.code[self.pos..end];
                let ttype = KEYWORDS.get(val).copied().unwrap_or(TokenType::Ident);
                tokens.push(Token { token_type: ttype, value: Some(val.to_string()), line: start_line, column: start_col });
                self.advance_by(end - self.pos);
                continue;
            }

            // ── Numbers — fast integer path ──────────────────────────────────
            if b.is_ascii_digit() {
                let mut end = self.pos + 1;
                let mut is_float = false;
                while end < code_len {
                    let cb = bytes[end];
                    if cb.is_ascii_digit() || cb == b'_' {
                        end += 1;
                    } else if cb == b'.' && !is_float && end + 1 < code_len && bytes[end + 1].is_ascii_digit() {
                        is_float = true;
                        end += 1;
                    } else if (cb == b'e' || cb == b'E') && !is_float {
                        is_float = true;
                        end += 1;
                        if end < code_len && (bytes[end] == b'+' || bytes[end] == b'-') { end += 1; }
                    } else {
                        break;
                    }
                }
                let val = &self.code[self.pos..end];
                let stripped = if val.contains('_') { val.replace('_', "") } else { val.to_string() };
                let value = if is_float { stripped.clone() } else { stripped.clone() };
                tokens.push(Token { token_type: if is_float { TokenType::Float } else { TokenType::Int }, value: Some(value), line: start_line, column: start_col });
                self.advance_by(end - self.pos);
                continue;
            }

            return Err(format!("Illegal character '{}' at line {}, column {}", b as char, start_line, start_col));
        }

        tokens.push(Token { token_type: TokenType::Eof, value: None, line: self.line, column: self.column });
        Ok(tokens)
    }
}

impl<'a> Lexer<'a> {
    pub fn debug_tokens(&mut self) -> Result<(), String> {
        let tokens = self.tokenize()?;
        for tok in &tokens {
            eprintln!("  TOKEN: {:?} value={:?} line={} col={}", tok.token_type, tok.value, tok.line, tok.column);
        }
        Ok(())
    }
}
