# WClang Compiler Internals Guide

> **Đối tượng:** Developer muốn hiểu cách WClang hoạt động bên trong
> **Phiên bản:** WClang v4.0 | **Cập nhật:** May 2026

---

## Mục lục

1. [Tổng quan kiến trúc](#1-tổng-quan-kiến-trúc)
2. [Frontend — Lexer](#2-frontend--lexer)
3. [Frontend — Parser](#3-frontend--parser)
4. [Frontend — AST](#4-frontend--ast)
5. [Type Checker](#5-type-checker)
6. [Midend — IR Lowering](#6-midend--ir-lowering)
7. [Midend — Borrow Checker](#7-midend--borrow-checker)
8. [Backend — Interpreter](#8-backend--interpreter)
9. [Backend — Builtins](#9-backend--builtins)
10. [Backend — JVM Compiler](#10-backend--jvm-compiler)
11. [Backend — C Code Generator](#11-backend--c-code-generator)
12. [Safety — EMSE Proof Engine](#12-safety--emse-proof-engine)
13. [Runtime — Memory Management](#13-runtime--memory-management)
14. [Runtime — Async/Tokio](#14-runtime--asynctokio)
15. [Toolchain — Auto-Fix Engine](#15-toolchain--auto-fix-engine)

---

## 1. Tổng quan kiến trúc

### 1.1 Compiler Pipeline

```
Source Code (.wc)
       │
       ▼
┌─────────────────┐
│   LEXER          │  Tokenize source → token stream
│   lexer.rs       │  580 lines
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│   PARSER         │  Build AST from tokens
│   parser.rs      │  183 lines (core)
│   + declarations  │  420 lines
│   + statements   │  150 lines
│   + expressions  │  492 lines
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│   TYPE CHECKER   │  Hindley-Milner type inference
│   type_checker   │  HM algorithm
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│   AST            │  Abstract Syntax Tree
│   ast.rs        │  ~200 lines
└────────┬────────┘
         │
         ├──────────────────────────────────────┐
         ▼                                      ▼
┌─────────────────┐                  ┌─────────────────┐
│   BORROW         │                  │   PROOF ENGINE   │
│   CHECKER        │                  │   EMSE          │
│   borrow_checker │                  │   proof_engine   │
│   711 lines      │                  │   3 axioms      │
└────────┬────────┘                  └────────┬─────────┘
         │                                      │
         └──────────────┬───────────────────────┘
                        ▼
              ┌─────────────────┐
              │   IR LOWERING    │
              │   lowering.rs    │
              │   723 lines     │
              └────────┬────────┘
                       │
                       ▼
             ┌─────────────────┐
             │   IR (SSA)      │
             │   ir.rs         │
             │   285 lines    │
             └────────┬────────┘
                      │
         ┌────────────┼────────────┐
         ▼            ▼            ▼
┌──────────────┐ ┌──────────┐ ┌──────────┐
│ INTERPRETER │ │ JVM      │ │ C        │
│ Tree-walking│ │ Compiler │ │ Generator│
│ (default)   │ │ bytecode │ │          │
└──────────────┘ └──────────┘ └──────────┘
```

### 1.2 Source Directory Structure

```
src/
├── bin/
│   └── wc.rs                    # CLI entry point (209 lines)
├── lib.rs                        # Library root (exports modules)
│
├── frontend/
│   ├── mod.rs                   # Module exports
│   ├── lexer.rs                 # Tokenizer (580 lines)
│   ├── parser.rs                # Parser core (183 lines)
│   ├── ast.rs                   # AST node definitions (~200 lines)
│   ├── declarations.rs           # Fn/class/struct/enum parsing (420 lines)
│   ├── statements.rs             # If/while/for/return parsing (150 lines)
│   ├── expressions.rs           # Binary/lambda/call parsing (492 lines)
│   └── type_checker.rs         # HM type inference
│
├── midend/
│   ├── lowering.rs              # AST → IR lowering (723 lines)
│   └── ir.rs                   # IR type definitions (285 lines)
│
├── backend/
│   ├── interpreter.rs           # Tree-walking interpreter (1131 lines)
│   ├── builtins.rs              # 150+ builtin functions (406 lines)
│   ├── values.rs                # Runtime value types (~170 lines)
│   ├── environment.rs           # Scope management
│   ├── ffi.rs                   # Foreign function interface
│   ├── jit.rs                   # JIT compiler (stub)
│   ├── bytecode_compiler.rs     # Bytecode compiler
│   ├── c_codegen.rs            # C code generation
│   ├── llvm_backend.rs           # LLVM backend entry
│   ├── llvm/                    # LLVM implementation
│   │   ├── emitter.rs          # IR emission
│   │   ├── types.rs           # LLVM type mapping
│   │   └── runtime.rs         # Runtime library
│   ├── wasm_backend.rs          # WebAssembly backend
│   ├── wasm/                    # WASM compiler
│   ├── jvm_backend.rs          # JVM backend
│   ├── jvm/                    # JVM bytecode
│   ├── clr_backend.rs          # .NET CLR backend
│   └── clr/                    # CIL emitter
│
├── ownership/
│   ├── borrow_checker.rs       # AST-walking borrow checker (711 lines)
│   ├── borrow_intervals.rs      # Step-based lifetime intervals
│   ├── ownership_graph.rs      # Ownership state graph
│   ├── lifetimes.rs            # Lifetime types
│   ├── interior_mutability.rs   # Rc, Arc, RefCell
│   └── mod.rs
│
├── safety/
│   ├── proof_engine.rs        # EMSE proof engine (3 axioms)
│   ├── safety_rules.rs        # 3 axioms + derived rules
│   └── counter_example.rs     # Error generation
│
├── explain/
│   ├── proof.rs               # Safety certificates
│   ├── rule_trace.rs          # Step-by-step tracing
│   ├── timeline_view.rs        # Visual borrow timelines
│   └── diagnostics.rs
│
├── runtime/
│   ├── mod.rs, core.rs
│   ├── tensor.rs              # 70+ tensor operations
│   ├── gc.rs                 # Generational GC
│   ├── memory.rs              # Ownership tracking, C ABI
│   ├── async_runtime.rs       # Tokio-based async
│   ├── net.rs                 # HTTP, database, auth
│   ├── cache.rs              # Redis client
│   ├── http.rs              # HTTP server/client
│   ├── websocket.rs         # WebSocket
│   ├── fs.rs                  # Async file I/O
│   ├── logger.rs             # Structured logging
│   ├── database.rs           # ORM
│   └── auth.rs               # JWT, OAuth2
│
├── cfg/
│   └── cfg.rs                # Control flow graph (137 lines)
│
├── tools/
│   ├── agent.rs              # Auto-fix engine (458 lines)
│   ├── repl.rs               # Interactive REPL
│   ├── debugger.rs
│   ├── formatter.rs
│   ├── linter.rs
│   └── package_manager.rs
│
├── ml/                        # Machine learning
│   ├── nn.rs, autograd.rs, optimizers.rs
│   ├── llm.rs, onnx.rs, tensor_ext.rs, tokenizer.rs
│
├── cv/                        # Computer vision
│   ├── image.rs, video.rs
│   ├── feature_detection.rs, object_detection.rs
│
├── scientific/                 # Scientific computing
│   ├── calculus.rs, linear_algebra.rs, optimization.rs
│
├── data/                      # Data science
│   ├── dataframe.rs, signal.rs, statistics.rs, visualization.rs
│
├── polyglot/                   # Language bridges
│   ├── ffi.rs, languages.rs, marshaling.rs
│   ├── runtime_value.rs, type_registry.rs, error_handling.rs
│   └── bridges/               # 13 language bridges
│
├── embedded/                   # Embedded/WASM
│   ├── baremetal.rs, wasm.rs, targets.rs
│   ├── allocators.rs, ffi.rs
│
├── game/                      # Game engine
│   ├── ecs.rs, physics.rs, audio.rs, networking.rs
│
├── gui/                       # GUI (wgpu)
│   ├── window.rs, rendering.rs, widgets.rs, input.rs
│
├── distributed/                # Distributed computing
│   ├── actors.rs, cluster.rs, data.rs
│
├── meta/                      # Metaprogramming
│   ├── comptime.rs, dsl.rs, macros.rs
│
├── formal/                    # Formal methods
│   ├── contracts.rs, model_checker.rs
│
├── optimization/               # Optimization
│   ├── ai_optimizer.rs, auto_parallel.rs
│
├── testing/                   # Testing framework
│   ├── runner.rs, assertions.rs, macros.rs
│
├── mobile/                    # Mobile
│   ├── ui.rs, sensors.rs, notifications.rs
│
├── python_extension/           # Python extension
│   ├── mod.rs, numpy_interop.rs
│
├── ide/                       # IDE integration
│   ├── mod.rs, git.rs
│
└── bindings/
    └── python.rs
```

### 1.3 Module Graph

```
┌──────────────────────────────────────────────────────────────┐
│                        bin/wc.rs                             │
│                    (CLI: run, check, fix)                   │
└─────────────────────────────┬────────────────────────────────┘
                              │
                              ▼
┌──────────────────────────────────────────────────────────────┐
│                        lib.rs                               │
│             (exports all modules, registers builtins)         │
└────────┬─────────────────────────────────┬──────────────────┘
         │                                 │
         ▼                                 ▼
┌─────────────────────┐       ┌─────────────────────────────┐
│    frontend/         │       │     backend/                 │
│  lexer + parser     │──────▶│  interpreter + builtins      │
│  + ast + type      │       │  + ffi + bytecode            │
└─────────────────────┘       └──────────────┬──────────────┘
         │                                      │
         │              ┌───────────────────────┘
         ▼              ▼
┌─────────────────────┐       ┌─────────────────────────────┐
│    ownership/       │       │     runtime/                 │
│  borrow_checker    │──────▶│  tensor + gc + async      │
│  + lifetimes       │       │  + net + cache             │
└─────────────────────┘       └─────────────────────────────┘
         │
         ▼
┌─────────────────────┐
│     safety/         │
│  proof_engine       │
│  + safety_rules    │
└─────────────────────┘
```

---

## 2. Frontend — Lexer

**File:** `src/frontend/lexer.rs` (~580 lines)

### 2.1 Token Types

```rust
pub enum TokenType {
    // ── Literals ──────────────────────────────────────
    Int(i64),
    Float(f64),
    String(String),
    Char(char),
    Bool(bool),
    Ident(String),

    // ── Keywords: Variables ──────────────────────────────
    Let,
    Var,          // mutable variable
    Const,         // compile-time constant

    // ── Keywords: Functions ───────────────────────────
    Func,
    Fn,

    // ── Keywords: Types ───────────────────────────────
    IntKwd,
    FloatKwd,
    StringKwd,
    BoolKwd,
    CharKwd,
    Void,
    BoolTrue,
    BoolFalse,
    Null,

    // ── Keywords: OOP ────────────────────────────────
    Class,
    Struct,
    Extends,
    Implements,
    Interface,
    Override,
    This,
    Super,
    New,
    Init,

    // ── Keywords: Visibility ─────────────────────────
    Public,
    Private,
    Protected,

    // ── Keywords: Control Flow ───────────────────────
    If,
    Else,
    While,
    For,
    In,
    Loop,
    Break,
    Continue,
    Return,

    // ── Keywords: Error Handling ────────────────────
    Try,
    Catch,
    Throw,
    Finally,
    Panic,

    // ── Keywords: Memory ──────────────────────────────
    Unsafe,
    Volatile,
    Owned,
    Borrow,
    Mut,
    Move,
    Defer,
    Drop,

    // ── Keywords: Async ──────────────────────────────
    Async,
    Await,
    Spawn,

    // ── Keywords: Modules ────────────────────────────
    Import,
    From,
    As,
    Use,
    Export,
    Module,

    // ── Keywords: Types & Generics ──────────────────
    Enum,
    Match,
    Case,
    Trait,
    Impl,
    Derive,
    Type,
    Dynamic,
    Any,
    Where,
    Is,
    Typeof,

    // ── Keywords: Performance ───────────────────────
    Inline,
    NoInline,
    NoAlloc,
    Comptime,
    Pure,

    // ── Keywords: Web & Reactive ───────────────────
    Tensor,
    Server,
    Route,
    Html,
    Component,
    Signal,
    Effect,

    // ── Keywords: Meta ─────────────────────────────
    Macro,
    Attribute,

    // ── Keywords: Security ─────────────────────────
    Sandbox,
    Capability,

    // ── Operators ────────────────────────────────────
    Plus,           // +
    Minus,          // -
    Star,           // *
    Slash,          // /
    Percent,        // %
    Equal,          // =
    EqEq,           // ==
    Bang,           // !
    BangEq,         // !=
    Lt,             // <
    LtEq,           // <=
   Gt,             // >
    GtEq,          // >=
    Ampersand,      // &
    AmpersandAmpersand,  // &&
    Pipe,           // |
    PipePipe,       // ||
    PipeGt,         // |>
    At,             // @
    BangEqEq,       // !==  (future)
    PlusEq,         // +=
    MinusEq,        // -=
    StarEq,         // *=
    SlashEq,        // /=
    PercentEq,      // %=
    PlusPlus,       // ++
    MinusMinus,     // --

    // ── Bitwise ────────────────────────────────────
    Caret,          // ^
    Tilde,          // ~
    LtLt,           // <<
    GtGt,           // >>
    AmpersandEq,    // &=
    PipeEq,         // |=
    CaretEq,        // ^=

    // ── Delimiters ──────────────────────────────────
    LeftParen,      // (
    RightParen,     // )
    LeftBrace,      // {
    RightBrace,     // }
    LeftBracket,     // [
    RightBracket,    // ]
    Comma,          // ,
    Dot,            // .
    DotDot,         // ..
    DotDotDot,      // ...
    Colon,          // :
    ColonColon,     // ::
    Semicolon,      // ;
    Arrow,          // ->
    FatArrow,       // =>
    Question,       // ?
    QuestionDot,    // ?.
    QuestionEq,      // ?: (elvis)
    Backslash,      // \ (lambda)
    Hash,           // #
    Dollar,         // $ (comptime)

    // ── Special ─────────────────────────────────────
    Eof,
    Newline,
    Comment,
    Error(String),
    Whitespace,
}
```

### 2.2 Lexer Implementation

```rust
pub struct Lexer {
    source: Vec<char>,   // Source as character array
    pos: usize,           // Current position
    line: usize,         // Current line number
    col: usize,           // Current column
    tokens: Vec<Token>,    // Accumulated tokens
}

pub struct Token {
    pub token_type: TokenType,
    pub lexeme: String,    // Raw text
    pub line: usize,
    pub col: usize,
}

impl Lexer {
    pub fn new(source: String) -> Self {
        Lexer {
            source: source.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
            tokens: Vec::new(),
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        while !self.is_at_end() {
            self.skip_whitespace();
            if self.is_at_end() { break; }

            let start_line = self.line;
            let start_col = self.col;
            let c = self.advance();

            match c {
                // Operators
                '+' => self.add_token(match_char('+')
                    .map(|_| TokenType::PlusPlus)
                    .or_else(|| match_char('=')
                        .map(|_| TokenType::PlusEq))
                    .unwrap_or(TokenType::Plus)),

                '-' => self.add_token(match_char('-')
                    .map(|_| TokenType::MinusMinus)
                    .or_else(|| match_char('>')
                        .map(|_| TokenType::Arrow))
                    .or_else(|| match_char('=')
                        .map(|_| TokenType::MinusEq))
                    .unwrap_or(TokenType::Minus)),

                '*' => self.add_token(match_char('=')
                    .map(|_| TokenType::StarEq)
                    .unwrap_or(TokenType::Star)),

                '/' => self.add_token(match_char('=')
                    .map(|_| TokenType::SlashEq)
                    .unwrap_or(TokenType::Slash)),

                // Two-character operators
                '=' => self.add_token(match_char('=')
                    .map(|_| TokenType::EqEq)
                    .or_else(|| match_char('>')
                        .map(|_| TokenType::FatArrow))
                    .unwrap_or(TokenType::Equal)),

                '!' => self.add_token(match_char('=')
                    .map(|_| TokenType::BangEq)
                    .unwrap_or(TokenType::Bang)),

                '<' => self.add_token(
                    match_char('=').map(|_| TokenType::LtEq)
                        .or_else(|| match_char('<')
                            .map(|_| TokenType::LtLt))
                        .unwrap_or(TokenType::Lt)),

                '>' => self.add_token(
                    match_char('=').map(|_| TokenType::GtEq)
                        .or_else(|| match_char('>')
                            .map(|_| TokenType::GtGt))
                        .unwrap_or(TokenType::Gt)),

                '&' => self.add_token(match_char('&')
                    .map(|_| TokenType::AmpersandAmpersand)
                    .or_else(|| match_char('=')
                        .map(|_| TokenType::AmpersandEq))
                    .or_else(|| match_char('&')
                        .map(|_| TokenType::AmpersandAmpersand))  // && alias
                    .unwrap_or(TokenType::Ampersand)),

                '|' => self.add_token(match_char('|')
                    .map(|_| TokenType::PipePipe)
                    .or_else(|| match_char('>')
                        .map(|_| TokenType::PipeGt))  // |>
                    .or_else(|| match_char('=')
                        .map(|_| TokenType::PipeEq))
                    .unwrap_or(TokenType::Pipe)),

                // Delimiters
                '(' => self.add_token(TokenType::LeftParen),
                ')' => self.add_token(TokenType::RightParen),
                '{' => self.add_token(TokenType::LeftBrace),
                '}' => self.add_token(TokenType::RightBrace),
                '[' => self.add_token(TokenType::LeftBracket),
                ']' => self.add_token(TokenType::RightBracket),
                ',' => self.add_token(TokenType::Comma),
                ';' => self.add_token(TokenType::Semicolon),
                ':' => self.add_token(match_char(':')
                    .map(|_| TokenType::ColonColon)
                    .unwrap_or(TokenType::Colon)),
                '.' => self.add_token(
                    match_char('.').and_then(|_| match_char('.'))
                        .map(|_| TokenType::DotDotDot)
                        .or_else(|| match_char('.')
                            .map(|_| TokenType::DotDot))
                        .unwrap_or(TokenType::Dot)),

                // String literal
                '"' => self.string()?,
                '\'' => self.char()?,
                '`' => self.template_string()?,

                // Number
                '0'..='9' => self.number(c)?,

                // Identifier / keyword
                'a'..='z' | 'A'..='Z' | '_' => self.identifier(c)?,

                // Comment
                '/' => {
                    if match_char('/') {
                        self.single_line_comment();
                    } else if match_char('*') {
                        self.multi_line_comment()?;
                    } else {
                        self.add_token(TokenType::Slash);
                    }
                }

                '#' => self.skip_attribute()?,

                _ => return Err(LexError::new(
                    format!("Unexpected character: '{}' at line {}, col {}",
                        c, start_line, start_col)
                )),
            }
        }

        self.add_token(TokenType::Eof);
        Ok(self.tokens.clone())
    }

    fn string(&mut self) -> Result<(), LexError> {
        let mut value = String::new();
        while !match_char('"') && !self.is_at_end() {
            if self.peek() == '\\' {
                self.advance(); // skip \
                let escaped = self.advance();
                match escaped {
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    '\\' => value.push('\\'),
                    '"' => value.push('"'),
                    _ => value.push(escaped),
                }
            } else {
                value.push(self.advance());
            }
        }
        // Consume closing "
        if !self.is_at_end() { self.advance(); }
        self.add_token(TokenType::String(value));
        Ok(())
    }

    fn number(&mut self, first: char) -> Result<(), LexError> {
        let mut digits = String::from(first);
        while matches!(self.peek(), '0'..='9') { digits.push(self.advance()); }

        // Hex / Binary / Octal
        if digits == "0" {
            if match_char('x') {
                // Hexadecimal
                while matches!(self.peek(), '0'..='9' | 'a'..='f' | 'A'..='F') {
                    digits.push(self.advance());
                }
                let val = i64::from_str_radix(&digits[2..], 16).unwrap();
                self.add_token(TokenType::Int(val));
                return Ok(());
            }
            if match_char('b') {
                // Binary
                while matches!(self.peek(), '0'..='1') {
                    digits.push(self.advance());
                }
                let val = i64::from_str_radix(&digits[2..], 2).unwrap();
                self.add_token(TokenType::Int(val));
                return Ok(());
            }
        }

        // Float check
        if match_char('.') && matches!(self.peek(), '0'..='9') {
            digits.push('.');
            while matches!(self.peek(), '0'..='9') { digits.push(self.advance()); }
            self.add_token(TokenType::Float(digits.parse().unwrap()));
        } else {
            self.add_token(TokenType::Int(digits.parse().unwrap()));
        }
        Ok(())
    }

    fn identifier(&mut self, first: char) -> Result<(), LexError> {
        let mut name = String::from(first);
        while matches!(self.peek(), 'a'..='z' | 'A'..='Z' | '0'..='9' | '_') {
            name.push(self.advance());
        }

        // Keyword lookup (hash map for O(1) lookup)
        match KEYWORDS.get(&name) {
            Some(&kw) => self.add_token(kw),
            None => self.add_token(TokenType::Ident(name)),
        }
        Ok(())
    }
}

// Keyword table — O(1) lookup
lazy_static::lazy_static! {
    static ref KEYWORDS: HashMap<&'static str, TokenType> = {
        let mut m = HashMap::new();
        // Variables
        m.insert("let", TokenType::Let);
        m.insert("var", TokenType::Var);
        m.insert("const", TokenType::Const);
        // Functions
        m.insert("func", TokenType::Func);
        m.insert("fn", TokenType::Fn);
        // Types
        m.insert("int", TokenType::IntKwd);
        m.insert("float", TokenType::FloatKwd);
        m.insert("string", TokenType::StringKwd);
        m.insert("bool", TokenType::BoolKwd);
        m.insert("char", TokenType::CharKwd);
        m.insert("void", TokenType::Void);
        // ... all keywords
        m
    };
}
```

---

## 3. Frontend — Parser

**File:** `src/frontend/parser.rs` (183 lines core) + declarations.rs (420 lines) + statements.rs (150 lines) + expressions.rs (492 lines)

### 3.1 Parser Structure

```rust
pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn parse(&mut self, tokens: Vec<Token>) -> Result<Program, ParseError> {
        let mut parser = Parser { tokens, pos: 0 };
        let mut stmts = Vec::new();
        while !parser.is_at_end() {
            match parser.parse_toplevel() {
                Ok(stmt) => stmts.push(stmt),
                Err(e) => {
                    parser.synchronize();
                    return Err(e);
                }
            }
        }
        Ok(Program { statements: stmts })
    }

    fn parse_toplevel(&mut self) -> Result<Stmt, ParseError> {
        match self.current().token_type {
            TokenType::Func | TokenType::Fn => self.parse_func(),
            TokenType::Class => self.parse_class(),
            TokenType::Struct => self.parse_struct(),
            TokenType::Enum => self.parse_enum(),
            TokenType::Trait => self.parse_trait(),
            TokenType::Impl => self.parse_impl(),
            TokenType::Import => self.parse_import(),
            TokenType::From => self.parse_from_import(),
            TokenType::Use => self.parse_use(),
            TokenType::Type => self.parse_type_alias(),
            TokenType::Module => self.parse_module(),
            TokenType::Server => self.parse_server(),
            TokenType::Component => self.parse_component(),
            TokenType::Macro => self.parse_macro(),
            TokenType::Capability => self.parse_capability(),
            TokenType::Signal => self.parse_signal(),
            TokenType::Effect => self.parse_effect(),
            TokenType::Test => self.parse_test(),
            TokenType::Bench => self.parse_bench(),
            _ => self.parse_statement(),
        }
    }
}
```

### 3.2 Expression Parsing (Pratt Parser)

```rust
// Precedence levels (lowest to highest)
#[derive(Order, Clone, Copy)]
enum Precedence {
    None,
    Assignment,   // =
    Or,           // ||
    And,          // &&
    Equality,     // == !=
    Comparison,   // < > <= >=
    Term,         // + -
    Factor,       // * / %
    Unary,        // ! - &
    Call,         // () []
    Primary,
}

impl Parser {
    // Pratt parser — top-down operator precedence
    fn parse_expression(&mut self, precedence: Precedence) -> Result<Expr, ParseError> {
        let mut left = self.parse_prefix()?;
        while !self.is_at_end()
            && precedence < self.get_infix_precedence(self.current().token_type)
        {
            left = self.parse_infix(left)?;
        }
        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<Expr, ParseError> {
        match self.current().token_type {
            TokenType::Int(n) => { self.advance(); Ok(Expr::Int(n)) }
            TokenType::Float(n) => { self.advance(); Ok(Expr::Float(n)) }
            TokenType::String(s) => { self.advance(); Ok(Expr::String(s)) }
            TokenType::BoolTrue => { self.advance(); Ok(Expr::Bool(true)) }
            TokenType::BoolFalse => { self.advance(); Ok(Expr::Bool(false)) }
            TokenType::Null => { self.advance(); Ok(Expr::Null) }
            TokenType::Ident(_) => self.parse_identifier_or_call(),
            TokenType::LeftParen => self.parse_group_or_tuple_or_fn(),
            TokenType::LeftBracket => self.parse_array_literal(),
            TokenType::LeftBrace => self.parse_map_or_block(),
            TokenType::Minus => self.parse_unary(),
            TokenType::Bang => self.parse_unary(),
            TokenType::Ampersand => self.parse_reference(),
            TokenType::Pipe => self.parse_lambda(),
            TokenType::If => self.parse_if_expr(),
            TokenType::Match => self.parse_match(),
            TokenType::PipeGt => self.parse_pipe(),
            TokenType::Tensor => self.parse_tensor_literal(),
            TokenType::Html => self.parse_html(),
            _ => Err(ParseError::new(format!(
                "Unexpected token: {:?}", self.current().token_type
            ))),
        }
    }

    // Infix operators
    fn parse_infix(&mut self, left: Expr) -> Result<Expr, ParseError> {
        let op = self.current().token_type.clone();
        let prec = self.get_infix_precedence(&op);
        self.advance();

        // Special case: pipe operator
        if matches!(op, TokenType::PipeGt) {
            let right = self.parse_expression(Precedence::Pipe)?;
            return Ok(Expr::Pipe(Box::new(left), Box::new(right)));
        }

        // Ternary operator
        if matches!(op, TokenType::Question) {
            let then_branch = self.parse_expression(Precedence::Assignment)?;
            self.expect(TokenType::Colon)?;
            let else_branch = self.parse_expression(Precedence::Assignment)?;
            return Ok(Expr::Ternary {
                condition: Box::new(left),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(else_branch),
            });
        }

        // Assignment
        if matches!(op, TokenType::Equal) {
            return Ok(Expr::Assign {
                target: Box::new(left),
                value: Box::new(self.parse_expression(Precedence::Assignment)?),
            });
        }

        // Binary operators
        let right = self.parse_expression(prec)?;
        Ok(Expr::Binary {
            left: Box::new(left),
            op: self.convert_token_to_op(&op),
            right: Box::new(right),
        })
    }
}
```

### 3.3 Declaration Parsing

```rust
// src/frontend/declarations.rs

impl Parser {
    fn parse_func(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Func)?;
        let name = self.expect_ident()?;
        let generics = self.parse_generics()?;

        // Parameters
        self.expect(TokenType::LeftParen)?;
        let mut params = Vec::new();
        if !check(TokenType::RightParen) {
            loop {
                let name = self.expect_ident()?;
                let param_type = if check(TokenType::Colon) {
                    self.advance();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                params.push(Param { name, param_type });
                if !check(TokenType::Comma) { break; }
                self.advance();
            }
        }
        self.expect(TokenType::RightParen)?;

        // Return type
        let return_type = if check(TokenType::Arrow) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };

        // Body
        let body = self.parse_block()?;

        Ok(Stmt::Func {
            name,
            generics,
            params,
            return_type,
            body,
            attrs: Vec::new(),
        })
    }

    fn parse_class(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Class)?;
        let name = self.expect_ident()?;
        let generics = self.parse_generics()?;

        // Extends
        let superclass = if check(TokenType::Extends) {
            self.advance();
            Some(self.expect_ident()?)
        } else {
            None
        };

        // Implements
        let interfaces = self.parse_implements()?;

        self.expect(TokenType::LeftBrace)?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();

        while !check(TokenType::RightBrace) {
            if check(TokenType::Func) || check(TokenType::Fn) {
                methods.push(self.parse_func()?);
            } else {
                fields.push(self.parse_field()?);
            }
        }
        self.expect(TokenType::RightBrace)?;

        Ok(Stmt::Class {
            name,
            generics,
            superclass,
            interfaces,
            fields,
            methods,
        })
    }

    fn parse_enum(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Enum)?;
        let name = self.expect_ident()?;

        self.expect(TokenType::LeftBrace)?;
        let mut variants = Vec::new();

        loop {
            if check(TokenType::RightBrace) { break; }
            let variant_name = self.expect_ident()?;

            // Parse variant data
            let data = if check(TokenType::LeftParen) {
                self.advance();
                let mut fields = Vec::new();
                if !check(TokenType::RightParen) {
                    loop {
                        fields.push(self.parse_type()?);
                        if !check(TokenType::Comma) { break; }
                        self.advance();
                    }
                }
                self.expect(TokenType::RightParen)?;
                Some(fields)
            } else if check(TokenType::LeftBrace) {
                self.advance();
                let mut fields = Vec::new();
                if !check(TokenType::RightBrace) {
                    loop {
                        let fname = self.expect_ident()?;
                        self.expect(TokenType::Colon)?;
                        let ftype = self.parse_type()?;
                        fields.push((fname, ftype));
                        if !check(TokenType::Comma) { break; }
                        self.advance();
                    }
                }
                self.expect(TokenType::RightBrace)?;
                Some(fields.into_iter().map(|(n, t)| EnumField { name: n, field_type: t }).collect())
            } else {
                None
            };

            variants.push(EnumVariant {
                name: variant_name,
                data,
            });

            if !check(TokenType::Comma) { break; }
            self.advance();
        }
        self.expect(TokenType::RightBrace)?;

        Ok(Stmt::Enum { name, variants })
    }

    fn parse_trait(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Trait)?;
        let name = self.expect_ident()?;
        let generics = self.parse_generics()?;

        self.expect(TokenType::LeftBrace)?;
        let mut methods = Vec::new();
        while !check(TokenType::RightBrace) {
            methods.push(self.parse_func()?);
        }
        self.expect(TokenType::RightBrace)?;

        Ok(Stmt::Trait { name, generics, methods })
    }

    fn parse_impl(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Impl)?;
        let trait_name = self.parse_type()?;
        self.expect(TokenType::For)?;
        let type_name = self.parse_type()?;

        self.expect(TokenType::LeftBrace)?;
        let mut methods = Vec::new();
        while !check(TokenType::RightBrace) {
            methods.push(self.parse_func()?);
        }
        self.expect(TokenType::RightBrace)?;

        Ok(Stmt::Impl { trait_name, type_name, methods })
    }

    fn parse_import(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Import)?;
        let path = self.expect_string()?;
        let alias = if check(TokenType::As) {
            self.advance();
            Some(self.expect_ident()?)
        } else {
            None
        };
        self.expect(TokenType::Semicolon)?;
        Ok(Stmt::Import { path, alias })
    }

    fn parse_server(&mut self) -> Result<Stmt, ParseError> {
        self.expect(TokenType::Server)?;
        let name = if check(TokenType::Ident(_)) {
            Some(self.expect_ident()?)
        } else {
            None
        };

        self.expect(TokenType::LeftBrace)?;
        let mut routes = Vec::new();
        while !check(TokenType::RightBrace) {
            routes.push(self.parse_route()?);
        }
        self.expect(TokenType::RightBrace)?;
        Ok(Stmt::Server { name, routes })
    }
}
```

---

## 4. Frontend — AST

**File:** `src/frontend/ast.rs`

```rust
// ═══════════════════════════════════════════════════════════════
// ROOT NODE
// ═══════════════════════════════════════════════════════════════
pub struct Program {
    pub statements: Vec<Stmt>,
}

// ═══════════════════════════════════════════════════════════════
// STATEMENTS
// ═══════════════════════════════════════════════════════════════
pub enum Stmt {
    // ── Declarations ──────────────────────────────────
    Func {
        name: String,
        generics: Vec<String>,
        params: Vec<Param>,
        return_type: Option<Type>,
        body: Vec<Stmt>,
        attrs: Vec<Attribute>,
    },
    Class {
        name: String,
        generics: Vec<String>,
        superclass: Option<String>,
        interfaces: Vec<String>,
        fields: Vec<Field>,
        methods: Vec<Stmt>,
    },
    Struct {
        name: String,
        generics: Vec<String>,
        fields: Vec<Field>,
    },
    Enum {
        name: String,
        variants: Vec<EnumVariant>,
    },
    Trait {
        name: String,
        generics: Vec<String>,
        methods: Vec<Stmt>,
    },
    Impl {
        trait_name: Type,
        type_name: Type,
        methods: Vec<Stmt>,
    },
    TypeAlias {
        name: String,
        target: Type,
    },
    Module {
        name: String,
        stmts: Vec<Stmt>,
    },

    // ── Control Flow ──────────────────────────────────
    Let {
        name: String,
        mutable: bool,
        value: Option<Box<Expr>>,
        type_annotation: Option<Type>,
    },
    Var {
        name: String,
        value: Option<Box<Expr>>,
        type_annotation: Option<Type>,
    },
    If {
        condition: Box<Expr>,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
    },
    While {
        condition: Box<Expr>,
        body: Vec<Stmt>,
    },
    For {
        variable: String,
        iterable: Box<Expr>,
        body: Vec<Stmt>,
    },
    ForIn {
        variable: String,
        iterable: Box<Expr>,
        body: Vec<Stmt>,
    },
    Match {
        value: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Return(Option<Box<Expr>>),
    Break,
    Continue,

    // ── Error Handling ────────────────────────────────
    Try {
        body: Vec<Stmt>,
        catches: Vec<CatchBlock>,
        finally_body: Option<Vec<Stmt>>,
    },
    Throw(Box<Expr>),
    Panic(String),

    // ── Memory ──────────────────────────────────────
    Defer(Box<Stmt>),
    Drop(Box<Expr>),
    Unsafe(Vec<Stmt>),

    // ── Async ───────────────────────────────────────
    Async(Vec<Stmt>),

    // ── Module ───────────────────────────────────────
    Import { path: String, alias: Option<String> },
    FromImport { path: String, items: Vec<(String, Option<String>)> },
    Use { path: Vec<String> },
    Export(Vec<String>),

    // ── Reactive ────────────────────────────────────
    Signal { name: String, value: Box<Expr> },
    Effect(Vec<Stmt>),

    // ── Special ────────────────────────────────────
    Server { name: Option<String>, routes: Vec<Route> },
    Component { name: String, params: Vec<Param>, body: Vec<Stmt> },
    Route { method: String, path: String, body: Vec<Stmt> },
    Macro { name: String, params: Vec<Param>, body: Vec<Stmt> },
    Capability(Vec<String>),

    // ── Expression Statement ─────────────────────────
    Expr(Box<Expr>),
}

// ═══════════════════════════════════════════════════════════════
// EXPRESSIONS
// ═══════════════════════════════════════════════════════════════
pub enum Expr {
    // ── Literals ───────────────────────────────────
    Int(i64),
    Float(f64),
    String(String),
    Char(char),
    Bool(bool),
    Null,
    Undefined,

    // ── Collection Literals ──────────────────────────
    Array(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Tuple(Vec<Expr>),

    // ── Operations ─────────────────────────────────
    Binary {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Ternary {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Assignment {
        target: Box<Expr>,
        value: Box<Expr>,
    },
    CompoundAssign {
        target: Box<Expr>,
        op: BinOp,
        value: Box<Expr>,
    },

    // ── Calls & Indexing ────────────────────────────
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        type_args: Vec<Type>,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    Slice {
        object: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    MemberAccess {
        object: Box<Expr>,
        property: String,
    },
    MethodCall {
        object: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },

    // ── Special ───────────────────────────────────
    Lambda {
        params: Vec<Param>,
        body: Vec<Stmt>,
        return_type: Option<Type>,
    },
    Pipe {
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Match {
        value: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },

    // ── References ────────────────────────────────
    Reference(Box<Expr>),         // &expr
    Dereference(Box<Expr>),       // *expr
    Move(Box<Expr>),             // move expr

    // ── Special Literals ────────────────────────────
    Tensor(Vec<Vec<Expr>>),       // tensor[[...], [...]]
    Html(Vec<HtmlNode>),          // html { ... }

    // ── Identifiers ────────────────────────────────
    Ident(String),
    Super,
    This,

    // ── Await/Spawn ───────────────────────────────
    Await(Box<Expr>),
    Spawn(Box<Expr>),

    // ── Error ────────────────────────────────────
    Error(String),
}

// ═══════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════
pub enum Type {
    Int, Float, String, Bool, Char, Void,
    Never,
    Any,
    Dynamic,
    Null,
    Tuple(Vec<Type>),
    Array(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Function(Vec<Type>, Box<Type>),
    Generic(String),
    Parametric(String, Vec<Type>),
    Nullable(Box<Type>),
    Optional(Box<Type>),
    Tensor,
    Result(Box<Type>, Box<Type>),
    UserDefined(String),
    Unit,
}
```

---

## 5. Type Checker

**File:** `src/frontend/type_checker.rs`

Hindley-Milner type inference algorithm:

```rust
pub struct TypeChecker {
    env: TypeEnv,
    unification: HashMap<TypeVar, Type>,
}

impl TypeChecker {
    // Hindley-Milner inference
    pub fn infer(&mut self, expr: &Expr) -> Result<Type, TypeError> {
        match expr {
            Expr::Int(_) => Ok(Type::Int),
            Expr::Float(_) => Ok(Type::Float),
            Expr::String(_) => Ok(Type::String),
            Expr::Bool(_) => Ok(Type::Bool),
            Expr::Null => Ok(Type::Null),

            Expr::Ident(name) => {
                self.env.get(name)
                    .ok_or_else(|| TypeError::UndefinedVariable(name.clone()))
            }

            Expr::Lambda { params, body, return_type } => {
                let mut param_types = Vec::new();
                for p in params {
                    let t = match &p.param_type {
                        Some(t) => self.resolve(t)?,
                        None => Type::Var(self.fresh_var()),
                    };
                    self.env.insert(p.name.clone(), t.clone());
                    param_types.push(t);
                }

                for stmt in body {
                    self.check_stmt(stmt)?;
                }

                let ret_type = return_type.as_ref()
                    .map(|t| self.resolve(t))
                    .unwrap_or(Ok(Type::Unit))?;

                Ok(Type::Function(param_types, Box::new(ret_type)))
            }

            Expr::Call { callee, args, type_args } => {
                let func_type = self.infer(callee)?;
                let arg_types = args.iter()
                    .map(|a| self.infer(a))
                    .collect::<Result<Vec<_>, _>>()?;

                match func_type {
                    Type::Function(params, ret) => {
                        // Unify argument types
                        for (arg_t, param_t) in arg_types.iter().zip(params.iter()) {
                            self.unify(arg_t.clone(), param_t.clone())?;
                        }
                        Ok(*ret)
                    }
                    Type::Var(tv) => {
                        let ret_var = self.fresh_var();
                        self.unify(Type::Function(arg_types, Box::new(ret_var.clone())), func_type.clone())?;
                        Ok(ret_var)
                    }
                    _ => Err(TypeError::NotCallable),
                }
            }

            Expr::Binary { left, op, right } => {
                let l = self.infer(left)?;
                let r = self.infer(right)?;
                self.unify(l.clone(), r.clone())?;
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod
                        => Ok(Type::Int),
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
                        => Ok(Type::Bool),
                    _ => Err(TypeError::UnsupportedOp),
                }
            }

            Expr::If { condition, then_branch, else_branch } => {
                self.unify(self.infer(condition)?, Type::Bool)?;
                let t = self.infer(then_branch)?;
                if let Some(e) = else_branch {
                    let e_t = self.infer(e)?;
                    self.unify(t.clone(), e_t)?;
                }
                Ok(t)
            }
        }
    }

    fn unify(&mut self, a: Type, b: Type) -> Result<(), TypeError> {
        match (a, b) {
            (Type::Var(a), Type::Var(b)) if a == b => Ok(()),
            (Type::Var(v), t) | (t, Type::Var(v)) => {
                self.occurs_check(v.clone(), t.clone())?;
                self.unification.insert(v, t);
                Ok(())
            }
            (Type::Function(a1, r1), Type::Function(a2, r2)) => {
                for (p1, p2) in a1.iter().zip(a2.iter()) {
                    self.unify(p1.clone(), p2.clone())?;
                }
                self.unify(*r1, *r2)
            }
            (a, b) if a == b => Ok(()),
            _ => Err(TypeError::Mismatch(a, b)),
        }
    }
}
```

---

## 6. Midend — IR Lowering

**File:** `src/midend/lowering.rs` (723 lines) + `src/midend/ir.rs` (285 lines)

### 6.1 IR Type Definitions

```rust
// Intermediate Representation — SSA-style
pub struct Module {
    pub name: String,
    pub functions: Vec<Function>,
}

pub struct Function {
    pub name: String,
    pub params: Vec<IrParam>,
    pub locals: Vec<LocalVar>,
    pub basic_blocks: Vec<BasicBlock>,
    pub entry: BB,
    pub exit: BB,
}

pub struct BasicBlock {
    pub id: BB,
    pub label: String,
    pub instructions: Vec<IrInstruction>,
    pub terminator: Terminator,
}

pub enum IrInstruction {
    // ── Memory ──────────────────────────────────
    Alloc { dest: Reg, ty: IrType, count: Option<Reg> },
    Load { dest: Reg, src: Value },
    Store { dest: Value, src: Reg },
    LoadElement { dest: Reg, ptr: Value, indices: Vec<Value> },

    // ── Arithmetic ────────────────────────────────
    BinaryOp { dest: Reg, op: IrOp, lhs: Value, rhs: Value },
    UnaryOp { dest: Reg, op: IrOp, operand: Value },
    Negate { dest: Reg, operand: Value },

    // ── Control Flow ───────────────────────────────
    Jump { target: BB },
    Branch { cond: Value, then: BB, else_: BB },
    Switch { value: Value, default: BB, cases: Vec<(Value, BB)> },
    Phi { dest: Reg, pairs: Vec<(BB, Value)> },

    // ── Function Calls ───────────────────────────
    Call { dest: Option<Reg>, func: Value, args: Vec<Value> },
    Invoke { dest: Option<Reg>, obj: Value, method: String, args: Vec<Value> },
    TailCall { func: Value, args: Vec<Value> },

    // ── Memory Safety ────────────────────────────
    Borrow { dest: Reg, src: Value, mutable: bool },
    Move { dest: Reg, src: Value },
    Drop(Value),
    Retain(Value),
    Release(Value),

    // ── Casts ───────────────────────────────────
    Bitcast { dest: Reg, src: Value, to: IrType },
    IntToFloat { dest: Reg, src: Value },
    FloatToInt { dest: Reg, src: Value },
    IntToPtr { dest: Reg, src: Value },
    PtrToInt { dest: Reg, src: Value },

    // ── Debug ───────────────────────────────────
    DebugLoc { line: u32, col: u32 },
    Nop,
}

pub enum Terminator {
    Return(Option<Value>),
    Jump(BB),
    Branch { cond: Value, then: BB, else_: BB },
    Unreachable,
}

pub enum Value {
    Reg(Reg),
    Constant(Const),
    Global(String),
    Arg(u32),
}

pub enum IrOp {
    Add, Sub, Mul, Div, Mod,
    And, Or, Xor,
    Shl, Shr,
    Eq, Ne, Lt, Le, Gt, Ge,
    FAdd, FSub, FMul, FDiv,
    FEq, FNe, FLt, FLe, FGt, FGe,
}
```

### 6.2 CFG-based Control Flow Lowering

```rust
// if/else → then_block + else_block + merge_block
fn lower_if(&mut self, stmt: &Stmt) -> BasicBlock {
    let cond = self.lower_expr(&stmt.condition);
    let then_bb = self.lower_block(&stmt.then_branch);
    let else_bb = stmt.else_branch.as_ref()
        .map(|b| self.lower_block(b))
        .unwrap_or_else(|| self.create_block("else_default"));
    let merge_bb = self.create_block("if_merge");

    self.blocks[cond_bb].terminator = Terminator::Branch {
        cond,
        then: then_bb,
        else_: else_bb,
    };
    self.blocks[then_bb].terminator = Terminator::Jump(merge_bb);
    if self.blocks.get(else_bb).is_none() {
        self.blocks[else_bb].terminator = Terminator::Jump(merge_bb);
    }
    self.blocks[merge_bb].terminator = Terminator::Nop;
    merge_bb
}

// while → cond_block + body_block + exit_block (with back-edge)
fn lower_while(&mut self, stmt: &Stmt) -> BasicBlock {
    let cond_bb = self.create_block("while_cond");
    let body_bb = self.lower_block(&stmt.body);
    let exit_bb = self.create_block("while_exit");

    self.current_block = entry_bb;
    self.emit(Jump(cond_bb));

    self.current_block = cond_bb;
    let cond = self.lower_expr(&stmt.condition);
    self.blocks[cond_bb].terminator = Terminator::Branch {
        cond, then: body_bb, else_: exit_bb,
    };

    self.current_block = body_bb;
    self.lower_block(&stmt.body);
    self.blocks[body_bb].terminator = Terminator::Jump(cond_bb);  // back-edge

    self.current_block = exit_bb;
    exit_bb
}

// for-in → iterator protocol lowering
fn lower_for_in(&mut self, stmt: &Stmt) -> BasicBlock {
    // for x in iterable
    // lowered to:
    //   __iter = iterable.__iter()
    //   loop:
    //     __has_next = __iter.__has_next()
    //     br __has_next, body, exit
    //   body:
    //     x = __iter.__next()
    //     <loop body>
    //     jmp loop
    //   exit:
    //     ...
}
```

---

## 7. Midend — Borrow Checker

**File:** `src/ownership/borrow_checker.rs` (711 lines)

### 7.1 Borrow State Machine

```rust
#[derive(Clone, Debug, PartialEq)]
pub enum OwnershipState {
    Owned,                    // Single owner, no borrows
    BorrowedShared,          // Immutable borrow active
    BorrowedMutable,         // Mutable borrow active
    Moved,                   // Ownership moved out
    Dropped,                  // Value was dropped
    Locked,                   // Locked by mutex/rwlock
}

pub struct BorrowEntry {
    pub var_id: VarId,
    pub borrow_id: BorrowId,
    pub kind: BorrowKind,
    pub from_line: usize,
    pub to_line: usize,      // Estimated lifetime end
    pub scope: ScopeId,
}

pub enum BorrowKind {
    Shared,                  // &T (read-only)
    Mutable,                 // &mut T (exclusive write)
    Move,                    // move T (ownership transfer)
}

pub struct BorrowChecker {
    scopes: Vec<Scope>,
    active_borrows: Vec<BorrowEntry>,
    moved_values: HashSet<VarId>,
    dropped_values: HashSet<VarId>,
    var_states: HashMap<VarId, OwnershipState>,
    borrow_counter: u64,
}

impl BorrowChecker {
    pub fn analyze(&mut self, stmts: &[Stmt]) -> Result<(), BorrowError> {
        for stmt in stmts {
            self.check_stmt(stmt)?;
        }
        // Check for use-after-move
        self.validate_no_moved_access()?;
        Ok(())
    }

    fn check_stmt(&mut self, stmt: &Stmt) -> Result<(), BorrowError> {
        match stmt {
            Stmt::Let { name, mutable, value, .. } => {
                self.enter_scope();
                let var_id = self.declare_var(name.clone(), *mutable);
                if let Some(expr) = value {
                    let val_state = self.eval_expr(expr)?;
                    self.validate_assignment(&val_state, var_id)?;
                }
                self.exit_scope();
            }

            Stmt::If { condition, then_branch, else_branch } => {
                self.analyze(condition)?;
                self.analyze(then_branch)?;
                if let Some(eb) = else_branch {
                    self.analyze(eb)?;
                }
            }

            Stmt::While { condition, body } => {
                self.analyze(condition)?;
                self.analyze(body)?;
            }

            Stmt::For { variable, iterable, body } => {
                self.enter_scope();
                self.analyze(iterable)?;
                self.declare_var(variable.clone(), false);
                self.analyze(body)?;
                self.exit_scope();
            }

            Stmt::Return(Some(expr)) => {
                // Check no borrowed values returned
                self.validate_return(expr)?;
            }

            _ => {}
        }
        Ok(())
    }

    fn check_borrow(&mut self, var_id: VarId, kind: BorrowKind) -> Result<BorrowId, BorrowError> {
        let current_state = self.var_states.get(&var_id);

        match kind {
            BorrowKind::Shared => {
                // Rule: Cannot shared-borrow if already mutable-borrowed
                let has_mut = self.active_borrows.iter().any(|b|
                    b.var_id == var_id && matches!(b.kind, BorrowKind::Mutable));
                if has_mut {
                    return Err(BorrowError::ConflictingBorrow {
                        var_id,
                        kind: "immutable borrow while mutable borrow exists".into(),
                        line: self.current_line,
                    });
                }
                // Rule: Cannot shared-borrow if value was moved
                if self.moved_values.contains(&var_id) {
                    return Err(BorrowError::UseAfterMove {
                        var_id,
                        borrow_id: self.borrow_counter,
                        line: self.current_line,
                    });
                }
            }

            BorrowKind::Mutable => {
                // Rule: Cannot mutable-borrow if ANY borrow exists
                let has_any = self.active_borrows.iter().any(|b| b.var_id == var_id);
                if has_any {
                    return Err(BorrowError::ConflictingBorrow {
                        var_id,
                        kind: "mutable borrow while other borrows active".into(),
                        line: self.current_line,
                    });
                }
                if self.moved_values.contains(&var_id) {
                    return Err(BorrowError::UseAfterMove {
                        var_id,
                        borrow_id: self.borrow_counter,
                        line: self.current_line,
                    });
                }
            }

            BorrowKind::Move => {
                // Rule: Cannot move if any borrow exists
                let has_borrow = self.active_borrows.iter().any(|b| b.var_id == var_id);
                if has_borrow {
                    return Err(BorrowError::MoveWhileBorrowed {
                        var_id,
                        borrow_id: self.active_borrows.iter()
                            .find(|b| b.var_id == var_id)
                            .map(|b| b.borrow_id).unwrap(),
                        line: self.current_line,
                    });
                }
            }
        }

        let borrow_id = self.borrow_counter;
        self.borrow_counter += 1;
        self.borrow_id += 1;
        self.active_borrows.push(BorrowEntry {
            var_id,
            borrow_id,
            kind,
            from_line: self.current_line,
            to_line: self.estimate_lifetime(),
            scope: self.current_scope(),
        });

        Ok(borrow_id)
    }

    fn release_borrow(&mut self, borrow_id: BorrowId) {
        self.active_borrows.retain(|b| b.borrow_id != borrow_id);
    }
}

#[derive(Error, Debug)]
pub enum BorrowError {
    #[error("cannot use '{var_id}' after it was moved at line {line}")]
    UseAfterMove { var_id: VarId, borrow_id: BorrowId, line: usize },

    #[error("conflicting borrow of '{var_id}': {kind}")]
    ConflictingBorrow { var_id: VarId, kind: String, line: usize },

    #[error("cannot move '{var_id}' while it is borrowed (borrow_id={borrow_id}) at line {line}")]
    MoveWhileBorrowed { var_id: VarId, borrow_id: BorrowId, line: usize },

    #[error("cannot mutably borrow '{var_id}' after it was moved at line {line}")]
    DoubleMutableBorrow { var_id: VarId, line: usize },
}
```

---

## 8. Backend — Interpreter

**File:** `src/backend/interpreter.rs` (1131 lines)

### 8.1 Two-Pass Execution Model

```rust
pub struct Interpreter {
    globals: Environment,
    frames: Vec<CallFrame>,
    builtins: HashMap<String, BuiltinFn>,
    stdout: Vec<String>,
}

impl Interpreter {
    pub fn new() -> Self {
        let mut i = Interpreter {
            globals: Environment::new(),
            frames: Vec::new(),
            builtins: HashMap::new(),
            stdout: Vec::new(),
        };
        i.register_builtins();
        i
    }

    pub fn run(&mut self, program: Program) -> Result<Value, RuntimeError> {
        // ── PASS 1: Declarations ──────────────────────────
        // Register all top-level declarations in environment
        for stmt in &program.statements {
            match stmt {
                Stmt::Func { name, params, body, .. } => {
                    let func = Value::Function(name.clone(), params.clone(), body.clone());
                    self.globals.define(name.clone(), func, false);
                }
                Stmt::Class { name, fields, methods, .. } => {
                    let class = Value::Class(ClassDecl {
                        name: name.clone(),
                        fields: fields.clone(),
                        methods: methods.clone(),
                    });
                    self.globals.define(name.clone(), class, false);
                }
                Stmt::Enum { name, variants } => {
                    let enum_ = Value::Enum(EnumDecl {
                        name: name.clone(),
                        variants: variants.clone(),
                    });
                    self.globals.define(name.clone(), enum_, false);
                }
                Stmt::Trait { name, methods, .. } => {
                    let trait_ = Value::Trait(TraitDecl {
                        name: name.clone(),
                        methods: methods.clone(),
                    });
                    self.globals.define(name.clone(), trait_, false);
                }
                Stmt::Import { path, alias } => {
                    self.load_module(path, alias.as_deref())?;
                }
                // ... other declarations
                _ => {}
            }
        }

        // ── PASS 2: Execution ─────────────────────────────
        // Execute statements until main() completes
        for stmt in &program.statements {
            if matches!(stmt, Stmt::Func { name, .. } if name != "main") {
                continue;  // Skip non-main declarations (already processed in Pass 1)
            }
            if matches!(stmt, Stmt::Class { .. }
                | Stmt::Enum { .. }
                | Stmt::Trait { .. }
                | Stmt::Import { .. }) {
                continue;  // Skip (already processed in Pass 1)
            }
            self.execute_stmt(stmt)?;
        }

        Ok(Value::Null)
    }

    fn execute_stmt(&mut self, stmt: &Stmt) -> Result<ControlFlow, RuntimeError> {
        match stmt {
            Stmt::Let { name, mutable, value, .. } => {
                let val = value.as_ref()
                    .map(|e| self.evaluate(e))
                    .transpose()?
                    .unwrap_or(Value::Null);
                self.current_env().define(name.clone(), val, *mutable);
                Ok(ControlFlow::Continue)
            }

            Stmt::Return(expr) => {
                let val = expr.as_ref()
                    .map(|e| self.evaluate(e))
                    .transpose()?
                    .unwrap_or(Value::Null);
                Err(ControlFlow::Return(val))
            }

            Stmt::If { condition, then_branch, else_branch } => {
                let cond = self.evaluate(condition)?;
                if cond.is_truthy() {
                    self.execute_block(then_branch)?;
                } else if let Some(eb) = else_branch {
                    self.execute_block(eb)?;
                }
                Ok(ControlFlow::Continue)
            }

            Stmt::While { condition, body } => {
                loop {
                    let cond = self.evaluate(condition)?;
                    if !cond.is_truthy() { break; }
                    match self.execute_block(body) {
                        Ok(ControlFlow::Continue) => {}
                        Ok(ControlFlow::Break) => break,
                        Ok(ControlFlow::Return(_)) => return Err(ControlFlow::Return(Value::Null)),
                        Err(cf) => return Err(cf),
                    }
                }
                Ok(ControlFlow::Continue)
            }

            Stmt::For { variable, iterable, body } => {
                let iter = self.evaluate(iterable)?;
                match iter {
                    Value::Array(arr) => {
                        for item in arr {
                            self.current_env().define(variable.clone(), item, false);
                            match self.execute_block(body) {
                                Ok(ControlFlow::Continue) => {}
                                Ok(ControlFlow::Break) => break,
                                Ok(ControlFlow::Return(_)) => return Err(ControlFlow::Return(Value::Null)),
                                Err(cf) => return Err(cf),
                            }
                        }
                    }
                    Value::Range { start, end, inclusive } => {
                        let (start, end) = (start as i64, end as i64);
                        let end = if *inclusive { end + 1 } else { end };
                        for i in start..end {
                            self.current_env().define(variable.clone(), Value::Int(i), false);
                            match self.execute_block(body) {
                                Ok(ControlFlow::Continue) => {}
                                Ok(ControlFlow::Break) => break,
                                Ok(ControlFlow::Return(_)) => return Err(ControlFlow::Return(Value::Null)),
                                Err(cf) => return Err(cf),
                            }
                        }
                    }
                    _ => return Err(RuntimeError::NotIterable(typeof(&iter))),
                }
                Ok(ControlFlow::Continue)
            }

            Stmt::Match { value, arms } => {
                let val = self.evaluate(value)?;
                for arm in arms {
                    if self.match_arm(&val, &arm.pattern, &arm.guard)? {
                        if let Some(body) = &arm.body {
                            self.execute_block(body)?;
                        }
                        return Ok(ControlFlow::Continue);
                    }
                }
                Ok(ControlFlow::Continue)
            }

            Stmt::Try { body, catches, finally_body } => {
                match self.execute_block(body) {
                    Ok(cf) => {
                        if let Some(fb) = finally_body {
                            self.execute_block(fb)?;
                        }
                        Ok(cf)
                    }
                    Err(ControlFlow::Return(v)) => {
                        if let Some(fb) = finally_body {
                            self.execute_block(fb)?;
                        }
                        Err(ControlFlow::Return(v))
                    }
                    Err(ControlFlow::Break) | Err(ControlFlow::Continue) => {
                        if let Some(fb) = finally_body {
                            self.execute_block(fb)?;
                        }
                        Err(ControlFlow::Continue)
                    }
                    Err(ControlFlow::Panic(msg)) => {
                        // Find matching catch
                        for catch in catches {
                            self.current_env().define(catch.param.clone(), Value::String(msg.clone()), false);
                        }
                        for catch in catches {
                            self.execute_block(&catch.body)?;
                        }
                        if let Some(fb) = finally_body {
                            self.execute_block(fb)?;
                        }
                        Ok(ControlFlow::Continue)
                    }
                }
            }

            Stmt::Defer(stmt) => {
                self.deferred.push_back(Box::new((stmt.clone(), self.current_env().snapshot())));
                Ok(ControlFlow::Continue)
            }

            Stmt::Break => Ok(ControlFlow::Break),
            Stmt::Continue => Ok(ControlFlow::Continue),
            Stmt::Panic(msg) => Err(ControlFlow::Panic(msg.clone())),

            Stmt::Server { routes, .. } => {
                for route in routes {
                    self.register_route(route)?;
                }
                Ok(ControlFlow::Continue)
            }

            Stmt::Expr(expr) => {
                self.evaluate(expr)?;
                Ok(ControlFlow::Continue)
            }

            _ => Ok(ControlFlow::Continue),
        }
    }

    fn evaluate(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Float(f) => Ok(Value::Float(*f)),
            Expr::String(s) => Ok(Value::String(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Null => Ok(Value::Null),

            Expr::Ident(name) => {
                self.get_var(name)
                    .ok_or_else(|| RuntimeError::UndefinedVariable(name.clone()))
            }

            Expr::Binary { left, op, right } => {
                let l = self.evaluate(left)?;
                let r = self.evaluate(right)?;
                self.apply_binary_op(&l, op, &r)
            }

            Expr::Call { callee, args, .. } => {
                let func = self.evaluate(callee)?;
                let evaluated_args: Vec<Value> = args.iter()
                    .map(|a| self.evaluate(a))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(func, evaluated_args)
            }

            Expr::Pipe { left, right } => {
                let input = self.evaluate(left)?;
                self.eval_pipe(input, right)
            }

            Expr::Index { object, index } => {
                let obj = self.evaluate(object)?;
                let idx = self.evaluate(index)?;
                self.index_access(&obj, &idx)
            }

            Expr::MemberAccess { object, property } => {
                let obj = self.evaluate(object)?;
                self.member_access(&obj, property)
            }

            Expr::Lambda { params, body, .. } => {
                Ok(Value::Function(
                    format!("lambda_{}", self.lambda_counter),
                    params.clone(),
                    body.clone(),
                ))
            }

            Expr::Array(items) => {
                let values: Vec<Value> = items.iter()
                    .map(|e| self.evaluate(e))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Value::Array(values))
            }

            Expr::Map(pairs) => {
                let mut map = HashMap::new();
                for (k, v) in pairs {
                    let key = self.evaluate(k)?;
                    let val = self.evaluate(v)?;
                    map.insert(self.value_to_key(&key), val);
                }
                Ok(Value::Map(map))
            }

            Expr::Match { value, arms } => {
                let val = self.evaluate(value)?;
                for arm in arms {
                    if self.match_arm(&val, &arm.pattern, &arm.guard)? {
                        return match &arm.body {
                            Some(body) => self.execute_block(body).map(|_| Value::Null),
                            None => Ok(Value::Null),
                        };
                    }
                }
                Err(RuntimeError::NonExhaustiveMatch)
            }

            Expr::Await(expr) => {
                self.evaluate(expr)  // For now, await is no-op in interpreter
            }

            Expr::Spawn(expr) => {
                // Spawn task in background
                self.spawn_task(expr)?;
                Ok(Value::Null)
            }

            Expr::This => {
                self.current_frame()
                    .get("this")
                    .ok_or(RuntimeError::NoThisContext)
            }

            Expr::Super => {
                self.get_var("super")
                    .ok_or(RuntimeError::NoSuperContext)
            }

            Expr::Move(expr) => {
                let val = self.evaluate(expr)?;
                Ok(val)  // Mark as moved
            }

            Expr::Range { start, end, inclusive } => {
                let s = self.evaluate(start)?;
                let e = self.evaluate(end)?;
                match (s, e) {
                    (Value::Int(s), Value::Int(e)) => {
                        Ok(Value::Range { start: s, end: e, inclusive: *inclusive })
                    }
                    _ => Err(RuntimeError::TypeError("Range requires integers".into())),
                }
            }

            Expr::Tensor(rows) => {
                let data: Vec<f64> = rows.iter().flat_map(|row| {
                    row.iter().map(|e| self.literal_to_f64(e))
                }).collect();
                let shape = vec![rows.len(), if rows.is_empty() { 0 } else { rows[0].len() }];
                Ok(Value::Tensor(Tensor::new(data, shape)))
            }

            _ => Err(RuntimeError::Unimplemented(format!("{:?}", expr))),
        }
    }

    fn call(&mut self, func: Value, args: Vec<Value>) -> Result<Value, RuntimeError> {
        match func {
            Value::Function(name, params, body) => {
                if args.len() != params.len() {
                    return Err(RuntimeError::ArityMismatch {
                        expected: params.len(),
                        got: args.len(),
                    });
                }

                self.push_frame(CallFrame::new(name.clone()));

                // Bind parameters + `this`
                for (param, arg) in params.iter().zip(args.into_iter()) {
                    self.current_frame().define(param.name.clone(), arg, param.is_mutable);
                }

                let result = self.execute_block(&body);
                self.pop_frame();

                match result {
                    Ok(ControlFlow::Continue) => Ok(Value::Null),
                    Ok(ControlFlow::Return(v)) => Ok(v),
                    Ok(ControlFlow::Break | ControlFlow::Continue) => Ok(Value::Null),
                    Err(ControlFlow::Return(v)) => Ok(v),
                    Err(ControlFlow::Break) => Err(RuntimeError::UnexpectedBreak),
                    Err(ControlFlow::Continue) => Err(RuntimeError::UnexpectedContinue),
                    Err(ControlFlow::Panic(msg)) => Err(RuntimeError::Panic(msg)),
                }
            }

            Value::Class(class) => {
                // Instantiation — call constructor or create instance
                Ok(Value::Instance(Instance::new(class, args)?))
            }

            Value::NativeFunction(f) => {
                (f)(args)
            }

            Value::Builtin(name) => {
                self.call_builtin(&name, args)
            }

            _ => Err(RuntimeError::NotCallable(typeof(&func))),
        }
    }

    fn eval_pipe(&mut self, input: Value, right: &Expr) -> Result<Value, RuntimeError> {
        match right {
            Expr::Ident(name) => {
                // Pipe to a function name
                let func = self.get_var(name)
                    .ok_or_else(|| RuntimeError::UndefinedVariable(name.clone()))?;
                self.call(func, vec![input])
            }
            Expr::Call { callee, args, type_args } => {
                // Pipe to a function call — insert piped value as first arg
                let mut all_args = vec![input];
                for arg in args {
                    all_args.push(self.evaluate(arg)?);
                }
                let func = self.evaluate(callee)?;
                self.call(func, all_args)
            }
            _ => {
                // Pipe to arbitrary expression — evaluate RHS, then call with input
                let rhs_val = self.evaluate(right)?;
                self.call(rhs_val, vec![input])
            }
        }
    }
}
```

### 8.2 Member Access Dispatch

```rust
    fn member_access(&mut self, obj: &Value, property: &str) -> Result<Value, RuntimeError> {
        match obj {
            Value::String(s) => {
                match property {
                    "length" => Ok(Value::Int(s.len() as i64)),
                    "to_upper" => Ok(Value::String(s.to_uppercase())),
                    "to_lower" => Ok(Value::String(s.to_lowercase())),
                    "trim" => Ok(Value::String(s.trim().into())),
                    "chars" => Ok(Value::Array(
                        s.chars().map(|c| Value::String(c.to_string())).collect()
                    )),
                    "is_empty" => Ok(Value::Bool(s.is_empty())),
                    "contains" => Ok(Value::NativeFunction(
                        Box::new(move |args: Vec<Value>| {
                            if let Value::String(sub) = &args[0] {
                                Ok(Value::Bool(s.contains(sub)))
                            } else {
                                Err(RuntimeError::TypeError("contains needs string".into()))
                            }
                        })
                    )),
                    "split" => Ok(Value::NativeFunction(
                        Box::new(move |args: Vec<Value>| {
                            if let Value::String(sep) = &args[0] {
                                Ok(Value::Array(
                                    s.split(sep.as_str())
                                        .map(|p| Value::String(p.into()))
                                        .collect()
                                ))
                            } else {
                                Err(RuntimeError::TypeError("split needs string".into()))
                            }
                        })
                    )),
                    _ => Err(RuntimeError::NoMethod(property.into())),
                }
            }

            Value::Array(arr) => {
                match property {
                    "length" | "len" => Ok(Value::Int(arr.len() as i64)),
                    "push" => Ok(Value::NativeFunction(Box::new(
                        move |args: Vec<Value>| {
                            let mut a = arr.clone();
                            a.push(args[0].clone());
                            Ok(Value::Array(a))
                        }
                    ))),
                    "join" => Ok(Value::NativeFunction(Box::new(
                        move |args: Vec<Value>| {
                            if let Value::String(sep) = &args[0] {
                                let strings: Vec<String> = arr.iter()
                                    .map(|v| v.to_string())
                                    .collect();
                                Ok(Value::String(strings.join(sep.as_str())))
                            } else {
                                Err(RuntimeError::TypeError("join needs string".into()))
                            }
                        }
                    ))),
                    _ => Err(RuntimeError::NoMethod(property.into())),
                }
            }

            Value::Map(m) => {
                match property {
                    "keys" => Ok(Value::Array(
                        m.keys().map(|k| Value::String(k.clone())).collect()
                    )),
                    "values" => Ok(Value::Array(
                        m.values().map(|v| v.clone()).collect()
                    )),
                    "len" | "length" => Ok(Value::Int(m.len() as i64)),
                    _ => Err(RuntimeError::NoMethod(property.into())),
                }
            }

            Value::Tensor(t) => {
                match property {
                    "shape" => Ok(Value::Array(
                        t.shape.iter().map(|s| Value::Int(*s as i64)).collect()
                    )),
                    "transpose" => Ok(Value::Tensor(t.transpose())),
                    "flatten" => Ok(Value::Tensor(t.clone().into_owned().into_iter().collect())),
                    _ => Err(RuntimeError::NoMethod(property.into())),
                }
            }

            Value::Instance(inst) => {
                // Look up method in class
                if let Some(method) = inst.class.methods.iter()
                    .find(|m| m.name == property)
                {
                    // Return a bound method (object + method)
                    Ok(Value::BoundMethod {
                        object: Value::Instance(inst.clone()),
                        method: method.clone(),
                    })
                } else {
                    // Return field
                    inst.fields.get(property)
                        .cloned()
                        .ok_or_else(|| RuntimeError::NoField(property.into()))
                }
            }

            _ => Err(RuntimeError::NoMemberAccess(property.into())),
        }
    }
```

---

## 9. Backend — Builtins

**File:** `src/backend/builtins.rs` (406 lines) — **150+ builtin functions**

```rust
pub fn register_builtins(env: &mut Environment) {
    // ── Core I/O ───────────────────────────────────
    env.add_builtin("print", |args| {
        for arg in args { print!("{}", arg); }
        println!();
        Ok(Value::Null)
    });

    env.add_builtin("println", |args| {
        for arg in args { print!("{}", arg); }
        println!();
        Ok(Value::Null)
    });

    env.add_builtin("format", |args| {
        let template = args[0].as_string()?;
        let params = &args[1..];
        let result = format_string(template, params);
        Ok(Value::String(result))
    });

    env.add_builtin("input", |args| {
        let prompt = args.first()
            .map(|a| a.to_string())
            .unwrap_or_default();
        if !prompt.is_empty() { print!("{}", prompt); }
        let mut buf = String::new();
        std::io::stdin().read_line(&mut buf).unwrap();
        Ok(Value::String(buf.trim().into()))
    });

    // ── Type Conversion ────────────────────────────
    env.add_builtin("to_int", |args| {
        match &args[0] {
            Value::Int(n) => Ok(Value::Int(*n)),
            Value::Float(f) => Ok(Value::Int(*f as i64)),
            Value::String(s) => Ok(Value::Int(s.parse().unwrap_or(0))),
            Value::Bool(b) => Ok(Value::Int(if *b { 1 } else { 0 })),
            _ => Err(RuntimeError::TypeError("cannot convert to int".into())),
        }
    });

    env.add_builtin("to_float", |args| {
        match &args[0] {
            Value::Float(f) => Ok(Value::Float(*f)),
            Value::Int(n) => Ok(Value::Float(*n as f64)),
            Value::String(s) => Ok(Value::Float(s.parse().unwrap_or(0.0))),
            _ => Err(RuntimeError::TypeError("cannot convert to float".into())),
        }
    });

    env.add_builtin("to_string", |args| {
        Ok(Value::String(args[0].to_string()))
    });

    env.add_builtin("typeof", |args| {
        Ok(Value::String(args[0].type_name()))
    });

    env.add_builtin("size_of", |args| {
        Ok(Value::Int(args[0].size_of() as i64))
    });

    // ── Math ──────────────────────────────────────
    env.add_builtin("abs", |args| { /* ... */ });
    env.add_builtin("sqrt", |args| { /* ... */ });
    env.add_builtin("pow", |args| { /* ... */ });
    env.add_builtin("sin", |args| { /* ... */ });
    env.add_builtin("cos", |args| { /* ... */ });
    env.add_builtin("tan", |args| { /* ... */ });
    env.add_builtin("asin", |args| { /* ... */ });
    env.add_builtin("acos", |args| { /* ... */ });
    env.add_builtin("atan", |args| { /* ... */ });
    env.add_builtin("atan2", |args| { /* ... */ });
    env.add_builtin("log", |args| { /* ... */ });
    env.add_builtin("log10", |args| { /* ... */ });
    env.add_builtin("log2", |args| { /* ... */ });
    env.add_builtin("exp", |args| { /* ... */ });
    env.add_builtin("floor", |args| { /* ... */ });
    env.add_builtin("ceil", |args| { /* ... */ });
    env.add_builtin("round", |args| { /* ... */ });
    env.add_builtin("math_sum", |args| { /* ... */ });
    env.add_builtin("math_mean", |args| { /* ... */ });
    env.add_builtin("math_std", |args| { /* ... */ });
    env.add_builtin("math_min", |args| { /* ... */ });
    env.add_builtin("math_max", |args| { /* ... */ });
    env.add_builtin("math_random", |args| { Ok(Value::Float(rand::random())) });
    env.add_builtin("math_random_int", |args| {
        let min = args[0].as_int()?;
        let max = args[1].as_int()?;
        Ok(Value::Int(rand::random_range(min..=max)))
    });
    env.add_builtin("math_linspace", |args| { /* ... */ });
    env.add_builtin("math_pi", |_| Ok(Value::Float(std::f64::consts::PI)));
    env.add_builtin("math_e", |_| Ok(Value::Float(std::f64::consts::E)));

    // ── Array ─────────────────────────────────────
    env.add_builtin("len", |args| {
        match &args[0] {
            Value::Array(a) => Ok(Value::Int(a.len() as i64)),
            Value::String(s) => Ok(Value::Int(s.len() as i64)),
            Value::Map(m) => Ok(Value::Int(m.len() as i64)),
            Value::Tensor(t) => Ok(Value::Int(t.shape().len() as i64)),
            _ => Err(RuntimeError::TypeError("len() not supported".into())),
        }
    });

    env.add_builtin("push", |args| {
        let arr = args[0].as_array_mut()?;
        arr.push(args[1].clone());
        Ok(Value::Null)
    });

    env.add_builtin("pop", |args| {
        let arr = args[0].as_array_mut()?;
        Ok(arr.pop().unwrap_or(Value::Null))
    });

    env.add_builtin("contains", |args| {
        let arr = args[0].as_array()?;
        let val = &args[1];
        Ok(Value::Bool(arr.iter().any(|v| v == val)))
    });

    env.add_builtin("find", |args| {
        let arr = args[0].as_array()?;
        let val = &args[1];
        Ok(Value::Int(arr.iter().position(|v| v == val)
            .map(|p| p as i64)
            .unwrap_or(-1)))
    });

    env.add_builtin("range", |args| {
        let start = args.first().and_then(|a| a.as_int()).unwrap_or(0);
        let end = args.get(1).and_then(|a| a.as_int()).unwrap_or(start);
        let step = args.get(2).and_then(|a| a.as_int()).unwrap_or(1);
        let values: Vec<Value> = (start..end).step_by(step as usize)
            .map(Value::Int)
            .collect();
        Ok(Value::Array(values))
    });

    // ── String ────────────────────────────────────
    env.add_builtin("split", |args| {
        let s = args[0].as_string()?;
        let sep = args[1].as_string()?;
        Ok(Value::Array(s.split(sep.as_str())
            .map(|p| Value::String(p.into()))
            .collect()))
    });

    env.add_builtin("join", |args| {
        let arr = args[0].as_array()?;
        let sep = args[1].as_string()?;
        let strings: Vec<String> = arr.iter().map(|v| v.to_string()).collect();
        Ok(Value::String(strings.join(sep.as_str())))
    });

    env.add_builtin("trim", |args| {
        Ok(Value::String(args[0].as_string()?.trim().into()))
    });

    env.add_builtin("to_upper", |args| {
        Ok(Value::String(args[0].as_string()?.to_uppercase()))
    });

    env.add_builtin("to_lower", |args| {
        Ok(Value::String(args[0].as_string()?.to_lowercase()))
    });

    env.add_builtin("substring", |args| {
        let s = args[0].as_string()?;
        let start = args[1].as_int()? as usize;
        let end = args[2].as_int()? as usize;
        Ok(Value::String(s.get(start..end).unwrap_or("").into()))
    });

    env.add_builtin("replace", |args| {
        let s = args[0].as_string()?;
        let from = args[1].as_string()?;
        let to = args[2].as_string()?;
        Ok(Value::String(s.replace(from.as_str(), to.as_str())))
    });

    env.add_builtin("index_of", |args| {
        let s = args[0].as_string()?;
        let sub = args[1].as_string()?;
        Ok(Value::Int(s.find(sub.as_str()).map(|p| p as i64).unwrap_or(-1)))
    });

    env.add_builtin("starts_with", |args| {
        let s = args[0].as_string()?;
        let prefix = args[1].as_string()?;
        Ok(Value::Bool(s.starts_with(prefix.as_str())))
    });

    env.add_builtin("ends_with", |args| {
        let s = args[0].as_string()?;
        let suffix = args[1].as_string()?;
        Ok(Value::Bool(s.ends_with(suffix.as_str())))
    });

    // ── File I/O ──────────────────────────────────
    env.add_builtin("file_read", |args| {
        let path = args[0].as_string()?;
        Ok(Value::String(std::fs::read_to_string(path).unwrap_or_default()))
    });

    env.add_builtin("file_write", |args| {
        let path = args[0].as_string()?;
        let content = args[1].as_string()?;
        std::fs::write(path, content).map_err(|e| RuntimeError::IO(e.to_string()))?;
        Ok(Value::Null)
    });

    env.add_builtin("file_exists", |args| {
        let path = args[0].as_string()?;
        Ok(Value::Bool(std::path::Path::new(path).exists()))
    });

    // ── JSON ──────────────────────────────────────
    env.add_builtin("json_parse", |args| {
        let s = args[0].as_string()?;
        serde_json::from_str(&s)
            .map(|v| deserialize_json_value(v))
            .map_err(|e| RuntimeError::ParseError(e.to_string()))
    });

    env.add_builtin("json_stringify", |args| {
        let val = serialize_value(&args[0]);
        serde_json::to_string(&val)
            .map(Value::String)
            .map_err(|e| RuntimeError::Serialize(e.to_string()))
    });

    // ── Tensor ────────────────────────────────────
    env.add_builtin("tensor_zeros", |args| {
        let shape = args[0].as_int_array()?;
        let total: usize = shape.iter().map(|&s| s as usize).product();
        Ok(Value::Tensor(Tensor::zeros(shape)))
    });

    env.add_builtin("tensor_ones", |args| {
        let shape = args[0].as_int_array()?;
        Ok(Value::Tensor(Tensor::ones(shape)))
    });

    env.add_builtin("tensor_rand", |args| {
        let shape = args[0].as_int_array()?;
        Ok(Value::Tensor(Tensor::rand(shape)))
    });

    env.add_builtin("tensor_eye", |args| {
        let n = args[0].as_int()? as usize;
        Ok(Value::Tensor(Tensor::eye(n)))
    });

    env.add_builtin("tensor_shape", |args| {
        if let Value::Tensor(t) = &args[0] {
            Ok(Value::Array(t.shape().iter().map(|&s| Value::Int(s as i64)).collect()))
        } else {
            Err(RuntimeError::TypeError("tensor_shape needs tensor".into()))
        }
    });

    env.add_builtin("tensor_sum", |args| {
        if let Value::Tensor(t) = &args[0] {
            Ok(Value::Float(t.sum()))
        } else {
            Err(RuntimeError::TypeError("tensor_sum needs tensor".into()))
        }
    });

    // ── Computer Vision ────────────────────────────
    env.add_builtin("img_read", |args| {
        let path = args[0].as_string()?;
        let img = image::open(path).map_err(|e| RuntimeError::IO(e.to_string()))?;
        let rgb = img.to_rgb8();
        let (w, h) = rgb.dimensions();
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for pixel in rgb.pixels() {
            data.extend_from_slice(&pixel.0);
        }
        Ok(Value::Tensor(Tensor::from_shape([h as usize, w as usize, 3], data)))
    });

    env.add_builtin("img_write", |args| {
        if let Value::Tensor(t) = &args[0] {
            let path = args[1].as_string()?;
            let img = t.to_image()?;
            img.save(path).map_err(|e| RuntimeError::IO(e.to_string()))?;
        }
        Ok(Value::Null)
    });

    env.add_builtin("img_resize", |args| { /* ... */ });
    env.add_builtin("img_grayscale", |args| { /* ... */ });
    env.add_builtin("img_blur", |args| { /* ... */ });
    env.add_builtin("img_threshold", |args| { /* ... */ });
    env.add_builtin("img_flip", |args| { /* ... */ });
    env.add_builtin("img_crop", |args| { /* ... */ });
    env.add_builtin("img_rotate", |args| { /* ... */ });
    env.add_builtin("img_draw_rect", |args| { /* ... */ });
    env.add_builtin("img_edge_detect", |args| { /* ... */ });
    env.add_builtin("img_invert", |args| { /* ... */ });
    env.add_builtin("img_brightness", |args| { /* ... */ });
    env.add_builtin("img_contrast", |args| { /* ... */ });
    env.add_builtin("img_histogram", |args| { /* ... */ });

    // ── Webcam ────────────────────────────────────
    env.add_builtin("webcam_read", |args| {
        let index = args[0].as_int()? as u32;
        let frame = webcam::capture_frame(index)?;
        Ok(Value::Tensor(frame))
    });

    env.add_builtin("webcam_stream", |args| {
        let index = args[0].as_int()? as u32;
        let port = args[1].as_int()? as u16;
        webcam::start_mjpeg_stream(index, port);
        Ok(Value::Null)
    });

    env.add_builtin("webcam_list", |args| {
        let cameras = webcam::list_cameras()?;
        Ok(Value::Array(cameras.into_iter().map(Value::String).collect()))
    });

    // ── HTTP ──────────────────────────────────────
    env.add_builtin("http_get", |args| {
        let url = args[0].as_string()?;
        let resp = reqwest::blocking::get(url).map_err(|e| RuntimeError::IO(e.to_string()))?;
        let status = resp.status().as_u16() as i64;
        let body = resp.text().map_err(|e| RuntimeError::IO(e.to_string()))?;
        Ok(Value::Map(map! {
            "status".into() => Value::Int(status),
            "body".into() => Value::String(body),
        }))
    });

    env.add_builtin("http_post", |args| {
        let url = args[0].as_string()?;
        let body = serde_json::to_string(&serialize_value(&args[1])).unwrap_or_default();
        let client = reqwest::blocking::Client::new();
        let resp = client.post(url)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .map_err(|e| RuntimeError::IO(e.to_string()))?;
        let status = resp.status().as_u16() as i64;
        let body = resp.text().map_err(|e| RuntimeError::IO(e.to_string()))?;
        Ok(Value::Map(map! {
            "status".into() => Value::Int(status),
            "body".into() => Value::String(body),
        }))
    });

    // ── CSV ──────────────────────────────────────
    env.add_builtin("csv_read", |args| {
        let path = args[0].as_string()?;
        let mut reader = csv::Reader::from_path(path)
            .map_err(|e| RuntimeError::IO(e.to_string()))?;
        let headers = reader.headers().unwrap().clone();
        let mut rows = Vec::new();
        for result in reader.records() {
            let record = result.map_err(|e| RuntimeError::IO(e.to_string()))?;
            let mut map = HashMap::new();
            for (i, field) in record.iter().enumerate() {
                let val: Value = field.parse().unwrap_or_else(|_| Value::String(field.into()));
                map.insert(headers.get(i).unwrap().into(), val);
            }
            rows.push(Value::Map(map));
        }
        Ok(Value::Array(rows))
    });

    // ── Logging ──────────────────────────────────
    env.add_builtin("log_info", |args| { tracing::info!("{}", args[0]); Ok(Value::Null) });
    env.add_builtin("log_warn", |args| { tracing::warn!("{}", args[0]); Ok(Value::Null) });
    env.add_builtin("log_error", |args| { tracing::error!("{}", args[0]); Ok(Value::Null) });
    env.add_builtin("log_debug", |args| { tracing::debug!("{}", args[0]); Ok(Value::Null) });

    // ── System ────────────────────────────────────
    env.add_builtin("sleep", |args| {
        let ms = args[0].as_int()?;
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        Ok(Value::Null)
    });

    env.add_builtin("time_now", |_| {
        Ok(Value::Int(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap()
            .as_millis() as i64))
    });

    env.add_builtin("clock", |_| {
        Ok(Value::Float(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap()
                .as_secs_f64()
        ))
    });

    env.add_builtin("sys_exit", |args| {
        let code = args.first().and_then(|a| a.as_int()).unwrap_or(0);
        std::process::exit(code as i32)
    });

    // ... and many more builtins
}
```

---

## 10. Backend — JVM Compiler

**File:** `src/backend/jvm_backend.rs` + `src/backend/jvm/`

Compiles WClang AST → Java bytecode (.class files):

```rust
pub struct JvmCompiler {
    class_name: String,
    constant_pool: ConstantPool,
    methods: Vec<JvmMethod>,
    current_method: Option<MethodBuilder>,
}

impl JvmCompiler {
    pub fn compile(&mut self, program: &Program) -> Result<Vec<u8>, JvmError> {
        // Generate class header
        self.emit_class_header();

        // Compile each function as a static method
        for stmt in &program.statements {
            if let Stmt::Func { name, params, body, .. } = stmt {
                self.compile_function(name, params, body)?;
            }
        }

        // Generate bytecode
        self.generate_class_file()
    }

    fn compile_function(&mut self, name: &str, params: &[Param], body: &[Stmt]) -> Result<(), JvmError> {
        let mut mb = MethodBuilder::new(name, params.len());

        for stmt in body {
            self.compile_stmt(stmt, &mut mb)?;
        }

        mb.emit_return();
        self.methods.push(mb.build());
        Ok(())
    }

    fn emit_value(&mut self, expr: &Expr, mb: &mut MethodBuilder) -> Result<JvmType, JvmError> {
        match expr {
            Expr::Int(n) => {
                mb.emit_load_const(*n as i32);
                Ok(JvmType::Int)
            }
            Expr::String(s) => {
                let idx = self.constant_pool.add_string(s);
                mb.emit_load_string(idx);
                Ok(JvmType::Object("java/lang/String".into()))
            }
            Expr::Call { callee, args, .. } => {
                self.emit_call(callee, args, mb)
            }
            Expr::Binary { left, op, right } => {
                let lt = self.emit_value(left, mb)?;
                let rt = self.emit_value(right, mb)?;
                self.emit_binary_op(op, &lt, &rt, mb)
            }
        }
    }
}
```

---

## 11. Backend — C Code Generator

**File:** `src/backend/c_codegen.rs`

Generates C code from WClang AST:

```rust
pub struct CCodeGen {
    output: Vec<String>,
    indent: usize,
    temp_counter: usize,
}

impl CCodeGen {
    pub fn generate(&mut self, program: &Program) -> String {
        self.emit("#include <stdio.h>");
        self.emit("#include <stdlib.h>");
        self.emit("#include <string.h>");
        self.emit("#include <math.h>");
        self.emit("");

        // Generate type declarations
        for stmt in &program.statements {
            match stmt {
                Stmt::Struct { name, fields, .. } => {
                    self.emit_struct(name, fields);
                }
                Stmt::Enum { name, variants, .. } => {
                    self.emit_enum(name, variants);
                }
                _ => {}
            }
        }

        // Generate function implementations
        for stmt in &program.statements {
            if let Stmt::Func { name, params, return_type, body, .. } = stmt {
                self.emit_function(name, params, return_type, body);
            }
        }

        // Generate main
        self.emit("int main(int argc, char** argv) {");
        self.indent += 1;
        if let Some(main_fn) = program.statements.iter()
            .find(|s| matches!(s, Stmt::Func { name, .. } if name == "main"))
        {
            if let Stmt::Func { body, .. } = main_fn {
                for stmt in body {
                    self.emit_stmt(stmt);
                }
            }
        }
        self.indent -= 1;
        self.emit("return 0;");
        self.emit("}");

        self.output.join("\n")
    }

    fn emit_function(&mut self, name: &str, params: &[Param], ret: &Option<Type>, body: &[Stmt]) {
        let ret_type = ret.as_ref()
            .map(|t| self.to_c_type(t))
            .unwrap_or_else(|| "void".into());

        let params_str: Vec<String> = params.iter()
            .map(|p| format!("{} {}", self.to_c_type(&p.param_type), p.name))
            .collect();

        self.emit(&format!("{} {}({}) {{", ret_type, name, params_str.join(", ")));
        self.indent += 1;
        for stmt in body {
            self.emit_stmt(stmt);
        }
        self.indent -= 1;
        self.emit("}");
    }

    fn to_c_type(&self, t: &Type) -> String {
        match t {
            Type::Int => "int64_t".into(),
            Type::Float => "double".into(),
            Type::String => "char*".into(),
            Type::Bool => "int".into(),
            Type::Tensor => "double*".into(),
            Type::Array(_) => "void*".into(),
            _ => "void*".into(),
        }
    }
}
```

---

## 12. Safety — EMSE Proof Engine

**File:** `src/safety/proof_engine.rs`

### 12.1 Three Axioms

```rust
// ═══════════════════════════════════════════════════════════════
// AXIOM 1: EXCLUSIVITY
// ═══════════════════════════════════════════════════════════════
// At any program point, memory state S may contain EXACTLY 1
// mutable reference OR infinitely many shared references — never both.
//
// Formal: ∀b₁, b₂ ∈ B_active : (b₁.kind = Mut) ⟹ (b₂ = b₁ ∨ b₁ ∩ b₂ = ∅)
//
// Prevents: Data races, iterator invalidation
pub struct ExclusivityAxiom;

impl ExclusivityAxiom {
    pub fn verify(borrow_graph: &BorrowGraph) -> Result<(), SafetyViolation> {
        for (var_id, borrows) in &borrow_graph.active_borrows {
            let mutable_count = borrows.iter().filter(|b| b.kind == Mutable).count();
            let shared_count = borrows.iter().filter(|b| b.kind == Shared).count();

            if mutable_count > 1 {
                return Err(SafetyViolation::ExclusivityViolation {
                    var_id: var_id.clone(),
                    violation: "multiple mutable borrows".into(),
                });
            }
            if mutable_count == 1 && shared_count > 0 {
                return Err(SafetyViolation::ExclusivityViolation {
                    var_id: var_id.clone(),
                    violation: "mutable borrow coexists with shared borrow".into(),
                });
            }
        }
        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════
// AXIOM 2: MOVE SEMANTICS
// ═══════════════════════════════════════════════════════════════
// An entity X has exactly one Memory Owner.
// When ownership is transferred (Move), the original variable's
// ownership state becomes ⊥ (invalid).
//
// Formal: Move(X → Y) ⟹ O_state(X) = ⊥
//
// Prevents: Use-after-free, double-free, dangling pointers
pub struct MoveSemanticsAxiom;

impl MoveSemanticsAxiom {
    pub fn verify(ownership: &OwnershipTracker) -> Result<(), SafetyViolation> {
        for (var_id, state) in &ownership.var_states {
            if matches!(state, OwnershipState::Moved) {
                // Check no subsequent access
                if ownership.access_count.get(var_id).copied().unwrap_or(0) > 0 {
                    return Err(SafetyViolation::UseAfterMove {
                        var_id: var_id.clone(),
                    });
                }
            }
        }
        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════
// AXIOM 3: LIFETIME BOUNDS
// ═══════════════════════════════════════════════════════════════
// A borrow B from subject X must not outlive X.
//
// Formal: Lifetime(B) ⊆ Lifetime(X)
//
// Prevents: Dangling references, use-after-free via references
pub struct LifetimeBoundsAxiom;

impl LifetimeBoundsAxiom {
    pub fn verify(lifetimes: &LifetimeGraph) -> Result<(), SafetyViolation> {
        for borrow in lifetimes.borrows.values() {
            if borrow.lifetime_end > lifetimes.get_owner_lifetime(&borrow.var_id) {
                return Err(SafetyViolation::LifetimeViolation {
                    borrow_id: borrow.id,
                    var_id: borrow.var_id.clone(),
                    detail: format!(
                        "borrow lifetime [{}, {}) outlives owner [0, {})",
                        borrow.lifetime_start, borrow.lifetime_end,
                        lifetimes.get_owner_lifetime(&borrow.var_id)
                    ),
                });
            }
        }
        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════
// SAFETY CERTIFICATE
// ═══════════════════════════════════════════════════════════════
pub struct SafetyCertificate {
    pub function_name: String,
    pub timestamp: DateTime<Utc>,
    pub rules_verified: Vec<String>,
    pub axioms: Vec<String>,
}

pub struct ProofEngine {
    borrow_graph: BorrowGraph,
    ownership: OwnershipTracker,
    lifetimes: LifetimeGraph,
}

impl ProofEngine {
    pub fn verify_function(&mut self, ast: &[Stmt]) -> Result<SafetyCertificate, SafetyViolation> {
        // 1. Build borrow graph
        self.borrow_graph = BorrowGraph::from_ast(ast);

        // 2. Build ownership graph
        self.ownership = OwnershipTracker::from_ast(ast);

        // 3. Build lifetime intervals
        self.lifetimes = LifetimeGraph::from_ast(ast);

        // 4. Verify all three axioms
        ExclusivityAxiom::verify(&self.borrow_graph)?;
        MoveSemanticsAxiom::verify(&self.ownership)?;
        LifetimeBoundsAxiom::verify(&self.lifetimes)?;

        // 5. Generate certificate
        Ok(SafetyCertificate {
            function_name: "main".into(),
            timestamp: Utc::now(),
            rules_verified: vec![
                "TemporalSafety".into(),
                "AliasingXOR".into(),
                "MoveSemantics".into(),
            ],
            axioms: vec![
                "AXIOM-1_EXCLUSIVITY".into(),
                "AXIOM-2_MOVE_SEMANTICS".into(),
                "AXIOM-3_LIFETIME_BOUNDS".into(),
            ],
        })
    }
}
```

---

## 13. Runtime — Memory Management

**File:** `src/runtime/memory.rs` + `src/runtime/gc.rs`

### 13.1 Generational GC

```rust
pub struct GenerationalGC {
    // Three generations
    gen0: Gen0Heap,    // Nursery (bump-pointer)
    gen1: Gen1Heap,    // Young (free-list)
    gen2: Gen2Heap,    // Old (free-list + compact)

    // Write barrier state
    card_table: Vec<u8>,

    // Configuration
    promotion_threshold: usize,
    max_gc_passes: usize,
}

pub struct ObjectHeader {
    pub size: usize,
    pub generation: u8,
    pub marked: AtomicBool,
    pub survivors: AtomicUsize,
    pub finalizer: Option<fn(*mut u8)>,
    pub forwarding: Cell<*mut u8>,
}

impl GenerationalGC {
    pub fn allocate(&mut self, size: usize, finalizer: Option<fn(*mut u8)>) -> *mut u8 {
        let ptr = self.gen0.alloc(size);
        self.write_barrier(ptr);
        ptr
    }

    pub fn collect(&mut self) {
        // ── Mark phase ──────────────────────────────
        self.mark_phase();

        // ── Promote survivors ──────────────────────
        self.promote_survivors();

        // ── Sweep phase ─────────────────────────
        self.sweep_gen0();
        self.sweep_gen1();
        if self.gen2_should_compact() {
            self.compact_gen2();
        }
    }

    fn write_barrier(&mut self, ptr: *mut u8) {
        // Card table update for old→young references
        let card_idx = (ptr as usize) >> CARD_TABLE_LOG;
        self.card_table[card_idx] = DIRTY;
    }
}
```

### 13.2 Ownership Tracker (Runtime Borrow Simulation)

```rust
pub struct OwnershipTracker {
    states: HashMap<VarId, OwnershipState>,
    borrow_counts: HashMap<VarId, (usize, usize)>, // (shared_count, mutable_count)
}

impl OwnershipTracker {
    pub fn track_borrow(&mut self, var: &VarId, mutable: bool) -> Result<(), RuntimeError> {
        let counts = self.borrow_counts.entry(var.clone()).or_insert((0, 0));

        if mutable {
            if counts.0 > 0 || counts.1 > 0 {
                return Err(RuntimeError::BorrowError(
                    "Cannot mutably borrow while borrows exist".into()
                ));
            }
            counts.1 += 1;
        } else {
            if counts.1 > 0 {
                return Err(RuntimeError::BorrowError(
                    "Cannot immutably borrow while mutable borrow exists".into()
                ));
            }
            counts.0 += 1;
        }
        Ok(())
    }

    pub fn release_borrow(&mut self, var: &VarId, mutable: bool) {
        let counts = self.borrow_counts.get_mut(var).unwrap();
        if mutable { counts.1 -= 1; } else { counts.0 -= 1; }
    }
}
```

---

## 14. Runtime — Async/Tokio

**File:** `src/runtime/async_runtime.rs`

```rust
pub struct WClangAsyncRuntime {
    runtime: Runtime,
}

impl WClangAsyncRuntime {
    pub fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("wclang-worker")
            .build()
            .unwrap();
        WClangAsyncRuntime { runtime }
    }
}

pub async fn async_sleep(ms: u64) {
    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
}

pub async fn async_http_get(url: &str) -> Result<HttpResponse, reqwest::Error> {
    reqwest::get(url).await?.json::<serde_json::Value>().await?;
    reqwest::get(url).await?.text().await?;
    Ok(HttpResponse { /* ... */ })
}

pub async fn async_read_file(path: &str) -> Result<String, std::io::Error> {
    tokio::fs::read_to_string(path).await
}
```

---

## 15. Toolchain — Auto-Fix Engine

**File:** `src/tools/agent.rs` (458 lines)

```rust
pub struct AutoFixAgent {
    rules: Vec<FixRule>,
    llm_client: Option<LlmClient>,
}

pub struct FixRule {
    pattern: &'static str,
    suggestion: &'static str,
    fix: &'static str,
}

impl AutoFixAgent {
    pub fn fix(&self, source: &str, errors: &[CompileError]) -> Result<String, FixError> {
        let mut fixed = source.to_string();

        for error in errors {
            // Try rule-based fix first
            if let Some(fix) = self.try_rule_fixes(&fixed, error) {
                fixed = fix;
                continue;
            }

            // Try LLM fix for complex errors
            if let Some(client) = &self.llm_client {
                if let Some(fix) = self.try_llm_fix(&fixed, error, client).await {
                    fixed = fix;
                    continue;
                }
            }

            // Fallback: return error
            return Err(FixError::CannotFix(error.clone()));
        }

        Ok(fixed)
    }

    fn try_rule_fixes(&self, source: &str, error: &CompileError) -> Option<String> {
        for rule in &self.rules {
            if source.contains(rule.pattern) && error.message.contains(&rule.suggestion) {
                return Some(source.replace(rule.pattern, rule.fix));
            }
        }
        None
    }
}
```

---

## 16. Codebase Statistics

| Module | File | Lines | Chức năng |
|--------|------|-------|-----------|
| Frontend/Lexer | `lexer.rs` | ~580 | Tokenization |
| Frontend/Parser | `parser.rs` + submodules | ~1245 | Parsing |
| Frontend/AST | `ast.rs` | ~200 | Node definitions |
| Backend/Interpreter | `interpreter.rs` | ~1131 | Tree-walking execution |
| Backend/Builtins | `builtins.rs` | ~406 | 150+ native functions |
| Backend/Values | `values.rs` | ~170 | Runtime values & scoping |
| Midend/IR | `ir.rs` | ~285 | IR type definitions |
| Midend/Lowering | `lowering.rs` | ~723 | AST → IR conversion |
| Ownership | `borrow_checker.rs` | ~711 | Borrow checking |
| Safety | `proof_engine.rs` | ~40 | Safety certificates |
| Tools/AutoFix | `agent.rs` | ~458 | LLM + rule-based fix |
| CLI | `wc.rs` | ~209 | Command-line interface |
| **Tổng src/** | **~48 files** | **~7000+** | |
| **Tests** | **127 tests** | **~2000** | Unit + integration |
