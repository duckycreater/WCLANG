# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.5.0] - 2026-05-11 — The Async & Multi-Module Language

### Added

- **Rust Port Complete**: The entire compiler (lexer, parser, type checker, interpreter, builtins) is now written in Rust. The legacy Python implementation has been removed.
- **Async Runtime**: Full Tokio integration with `async`/`await` support, channels, `spawn`, async file I/O, async HTTP
- **Structured Logging**: `tracing`-based logger with levels (TRACE, DEBUG, INFO, WARN, ERROR, FATAL)
- **WebSocket Support**: `tokio-tungstenite` integration for real-time bidirectional communication
- **Redis Client**: Full caching layer with strings, lists, sets, hashes, pub/sub
- **Testing Framework**: Complete test runner with assertions (`assert_eq`, `assert_ne`, `assert_true`, `assert_false`, `assert_contains`, `assert_throws`) and benchmarks
- **CI/CD Pipeline**: GitHub Actions workflows for CI, testing, and releases
- **Module Modularization**: Parser split into 4 submodules (declarations.rs, statements.rs, expressions.rs, type_checker.rs)
- **Hindley-Milner Type Checker**: Bidirectional type inference with 25+ WCType variants and generic instantiation
- **REPL**: Interactive Read-Eval-Print Loop with history and completion (~750 lines)
- **Code Formatter**: Pretty-printer for WClang source code (~295 lines)
- **Python Extension**: PyO3 extension module for embedding WClang in Python (~343 lines)
- **PyO3 Bridge**: Python interoperability in the polyglot layer (~597 lines)
- **Auto-Fix Agent**: Rule-based + LLM hybrid fixer with Groq/xAI API integration (~359 lines)
- **Ownership & Safety Modules**: `src/ownership/` and `src/safety/` with borrow checker and EMSE proof engine
- **New Demo Examples**: async_demo, logging_demo, redis_demo, websocket_demo, testing_demo, cv_demo, rest_api

### Changed

- **CLI**: Unified `wclang` command with `run`, `check`, `compile-jvm`, `compile-c`, `list-backends` subcommands
- **Type System**: Unified `WCType` enum replacing fragmented type variants
- **Error Diagnostics**: JSON diagnostics format for LSP compatibility
- **Project Structure**: Reorganized into 24+ top-level modules under `src/`

### Fixed

- Removed C compiler dependencies (sqlx, argon2) for GNU toolchain compatibility
- Fixed async_runtime.rs compilation errors (Pin import, tokio spawn_blocking API)

### Deprecated

- **Python Implementation**: The legacy Python-based compiler (lexer.py, parser.py, evaluator.py) has been removed. All code is now Rust.

---

## [0.4.0] - 2026-04-01

### Added

- **Computer Vision Module**: OpenCV-like functions — img_read, img_write, img_resize, img_grayscale, img_threshold, img_blur, img_flip, img_crop, img_rotate, img_draw_rect
- **Webcam Support**: nokhwa integration with MJPEG HTTP streaming (~30 FPS)
- **DataFrame/CSV Operations**: Pandas-like API — csv_read, csv_write, df_filter, df_sort, df_group, df_describe
- **HTTP Client**: reqwest integration — http_get, http_post, http_put, http_delete, http_download
- **Tensor Operations**: Native tensor system with matrix multiply (@), zeros, ones, rand, reshape, transpose, conv2d
- **Basic Web Server DSL**: Declarative HTTP routing in the language

### Changed

- Improved error messages
- Enhanced AI-powered error fixer

---

## [0.3.0] - 2026-03-15

### Added

- **Object-Oriented Programming**: Classes with fields, methods, constructor, inheritance (`extends`), `super.init()`, static methods
- **Pattern Matching**: `match` expressions with guards and struct/tuple variants
- **Traits and Generics**: Trait system with default implementations and generic type parameters
- **Enum Types**: Full algebraic data types with struct-like and tuple-like variants
- **Defer Statement**: RAII-style deferred execution for resource cleanup
- **Tuple Types**: First-class tuples with destructuring
- **Range Expressions**: Inclusive (`..`) and exclusive (`...`) range operators
- **Module System**: `import`, `from`, `use`, and `export` statements
- **Ownership/Borrowing Semantics**: Rust-style memory management with ownership rules, borrows, and moves

### Changed

- Lexer: Added 40+ new keywords (ownership, async, reactive, web keywords)
- Parser: Added grammar rules for traits, generics, enums, defer, ranges
- Type Checker: Added trait constraint checking and generic instantiation

---

## [0.2.0] - 2026-02-20

### Added

- **Immutability Enforcement**: Compiler strictly enforces `let` (immutable) vs `var` (mutable) semantics
- **Exhaustiveness Checking**: Match expressions verify all enum variants are covered
- **Dead Code Elimination**: Compiler detects and warns about unreachable code
- **Standard Library Expansion**: File system (fs), networking (net), stream abstractions (io)
- **Result Type**: `Result<T, E>` error handling model
- **OwnershipTracker**: Runtime borrow checker simulation
- **CLI Improvements**: Unified `wclang` command with subcommands

### Changed

- **Error Model**: Switched from panic-based to `Result<T, E>` based error handling
- **Lexer**: Added `var` keyword; removed `let mut` in favor of `var`

---

## [0.1.0] - 2026-01-01

### Added

- **Lexer**: Tokenizes source into 50+ token types
- **Recursive Descent Parser**: Parses expressions with Pratt parsing for operator precedence
- **Tree-Walking Interpreter**: Executes AST directly
- **Basic Types**: int, float, string, bool, null
- **Functions**: Function declarations with parameters and return types
- **Classes**: Class definitions with fields, methods, and constructor
- **Inheritance**: Single inheritance with `extends` keyword
- **Control Flow**: if/else, while, for, return, break, continue
- **Binary Expressions**: Arithmetic, comparison, and logical operators
- **Arrays and Maps**: Collection literals and indexing
- **Closures**: Anonymous functions with captured environment
- **String Methods**: length, split, join, substring, replace, contains
- **File I/O**: file_read, file_write
- **JSON**: json_parse, json_stringify
- **Basic Math**: abs, sqrt, pow, sin, cos, tan, floor, ceil, round
- **Pipe Operator**: Function composition via `|>`
- **VS Code Extension**: Syntax highlighting for `.wc` files

---

## Migration Guides

### Upgrading to 0.5.0

The async/await syntax has been updated:

```wclang
// Old syntax
async func fetch() { }

// New syntax
async fn fetch() -> string {
    return await http_get("https://api.example.com")["body"];
}
```

### Upgrading to 0.4.0

Image processing now uses tensors:

```wclang
// Same syntax as before
let img = img_read("photo.jpg");
let blurred = img_blur(img, 5);
```
