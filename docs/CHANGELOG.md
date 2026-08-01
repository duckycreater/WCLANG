# Changelog — WClang

All notable changes to this project are documented in this file.
This project adheres to [Semantic Versioning](https://semver.org/).

---

## [4.0.0] — May 2026 — The Multi-Paradigm Language

### Added

- **7 Pillar Architecture**: Unified Systems Programming, Tensor Math/AI, Computer Vision, Web Server DSL, Data Science, Functional Programming, and Reactive UI in one language
- **Auto-Fix Compiler** (`wclang fix`): Rule-based engine with 18+ error patterns and LLM fallback (Groq API) for automatic error correction
- **EMSE — Explainable Memory Safety Engine**: Formal proof engine with 3 axioms (Exclusivity, Move Semantics, Lifetime Bounds), safety certificate generation, and counterexample output
- **150+ Built-in Functions**: Full standard library covering Math, Array, String, Map, JSON, CSV/DataFrame, Tensor, Computer Vision, HTTP, Redis, Logging
- **Native Computer Vision**: Built-in image processing (img_read, img_write, conv2d, img_resize, img_grayscale, img_threshold, img_blur, img_flip, img_crop, img_rotate, img_draw_rect, webcam_read, webcam_stream) — no OpenCV dependency
- **MJPEG HTTP Streaming**: Real-time webcam streaming via multipart/x-mixed-replace at ~30 FPS
- **Async Runtime**: Full Tokio-based async/await with channels, spawn, async file I/O, async HTTP
- **Structured Logging**: tracing-based logger with levels (trace, debug, info, warn, error) and structured fields
- **WebSocket Support**: Real-time bidirectional communication with channels and broadcast
- **Redis Cache Client**: Full Redis API including strings, lists, sets, hashes, pub/sub
- **Testing Framework**: Test runner, assertions (assert_eq, assert_ne, assert_true, assert_false, assert_contains, assert_throws), and benchmarking
- **CI/CD Pipeline**: GitHub Actions workflows for CI and release automation
- **Hindley-Milner Type Inference**: Bidirectional type checking with 25+ WCType variants and generic instantiation
- **IR Lowering**: AST → SSA-style IR with CFG basic blocks for if/else, while, for-in, match
- **Borrow Checker**: AST-walking static analyzer detecting 4 borrow error types: Use-After-Move, Conflicting Borrow, Move-While-Borrowed, Double Mutable Borrow
- **Proof Engine**: Static verification generating SafetyCertificate and ProofTree based on borrow tracker data
- **Reactive UI (WIP)**: Signal/effect primitives and HTML DSL for declarative UI
- **Performance Attributes**: `@inline`, `@noinline`, `@noalloc`, `@pure`, `comptime {}` for compile-time evaluation
- **Security Sandbox**: Capability-based sandboxing with fine-grained permission control
- **CLI Subcommands**: `run`, `check`, `check --explain` (WIP), `fix`, `lower` (WIP), `build` (WIP), `compile-jvm`, `compile-c`, `list-backends`

### Changed

- **Parser**: Completely rewritten from Python to Rust; modularized into 4 submodules (declarations.rs, statements.rs, expressions.rs)
- **Interpreter**: Two-pass execution model (declarations → execution)
- **Type System**: Unified WCType enum replacing fragmented type variants
- **Error Diagnostics**: JSON diagnostics format for LSP compatibility

### Fixed

- **Assignment Bug**: Corrected `Assignment` node generation to prevent confusion with `BinaryOp`
- **Project Generator**: Fixed initialization signature mismatch in `wclang.py` (legacy Python version)
- **Parser Module Exports**: Fixed module re-exports in parser submodules

### Deprecated

- **Python Implementation**: The legacy Python-based compiler (lexer.py, parser.py, evaluator.py) has been removed. All code is now Rust.

---

## [3.0.0] — March 2026 — The Compiler Language

### Added

- **Ownership/Borrowing Semantics**: Rust-style memory management with ownership rules, borrows, and moves at the language level
- **Pattern Matching**: Exhaustive match expressions with guards and struct/tuple variants
- **Traits and Generics**: Trait system with default implementations and generic type parameters
- **Enum Types**: Full algebraic data types with struct-like and tuple-like variants
- **Defer Statement**: RAII-style deferred execution for resource cleanup
- **Tuple Types**: First-class tuples with destructuring
- **Range Expressions**: Inclusive (`..`) and exclusive (`...`) range operators
- **Module System**: Import, from, use, and export statements for code organization
- **Static Methods**: Class-level methods callable without instantiation
- **Super Constructor Calls**: `super.init()` support in class inheritance

### Changed

- **Lexer**: Added 40+ new keywords (ownership, async, reactive, web keywords)
- **Parser**: Added grammar rules for traits, generics, enums, defer, ranges
- **Type Checker**: Added trait constraint checking and generic instantiation

---

## [2.0.0] — January 2026 — The Structured Language

### Added

- **Immutability Enforcement**: Compiler strictly enforces `let` (immutable) vs `var` (mutable) semantics
- **Exhaustiveness Checking**: Match expressions verify all enum variants are covered
- **Dead Code Elimination**: Compiler detects and warns about unreachable code
- **Standard Library Expansion**:
  - `fs`: File system operations (read_string, write_string, mkdir, rm)
  - `net`: Basic networking (TcpSocket, ServerSocket)
  - `io`: Stream abstractions separated from FS
- **CLI Improvements**: Unified `wclang` command with `check`, `build`, `test`, `fmt`, `repl`, `lsp`, `doc` subcommands
- **Result Type**: Result<T, E> error handling model in the runtime
- **OwnershipTracker**: Runtime borrow checker simulation

### Changed

- **Error Model**: Switched from panic-based to Result<T, E> based error handling in the runtime
- **Lexer**: Added `var` keyword and removed `let mut` in favor of `var`

### Fixed

- **Assignment Node**: Corrected `Assignment` node generation
- **Project Generator**: Fixed initialization signature mismatch in `wclang.py`

---

## [1.0.0] — December 2025 — The Basic Language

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
