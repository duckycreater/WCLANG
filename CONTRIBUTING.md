# Contributing to WClang

Thank you for your interest in contributing to WClang!

## Getting Started

### Prerequisites

- Rust 1.70+ (stable)
- Git

### Setting Up Development Environment

```bash
# Clone the repository
git clone https://github.com/duckycreater/WCLANG.git
cd WClang

# Build the project
cargo build --release

# Run the CLI
cargo run -- run examples/showcase_v3.wc
# Or after install:
./target/release/wclang --help

# Run tests
cargo test --all
```

### Code Style

- Follow Rust idioms and best practices
- Run `cargo fmt` before committing
- Run `cargo clippy` to catch common mistakes
- Write tests for new features

### Commit Messages

We follow [Conventional Commits](https://www.conventionalcommits.org/):

```
feat: add new feature
fix: fix a bug
docs: update documentation
test: add tests
refactor: refactor code
chore: update dependencies
```

## Project Structure

```
wclang/
├── Cargo.toml              # Project manifest (v0.5.0)
├── src/
│   ├── bin/wc.rs          # CLI entry point
│   ├── lib.rs             # Library root
│   ├── frontend/          # Lexer, Parser, AST, Type Checker
│   │   ├── lexer.rs      # Fast lexer (~580 lines)
│   │   ├── parser.rs     # Parser core
│   │   ├── ast.rs        # AST node definitions
│   │   ├── declarations.rs # Fn/class/enum/trait parsing
│   │   ├── statements.rs  # If/while/for/match parsing
│   │   ├── expressions.rs # Binary/lambda/call parsing
│   │   └── type_checker.rs # Hindley-Milner inference
│   ├── midend/           # IR lowering (placeholder)
│   ├── backend/          # Interpreters, code generators
│   │   ├── interpreter.rs # Tree-walking interpreter
│   │   ├── builtins.rs   # 150+ built-in functions
│   │   ├── values.rs     # Runtime value types
│   │   ├── c_codegen.rs  # C code generation
│   │   └── jvm_backend.rs # JVM bytecode backend
│   ├── ownership/        # Borrow checker
│   │   ├── borrow_checker.rs
│   │   ├── ownership_graph.rs
│   │   └── borrow_intervals.rs
│   ├── safety/           # EMSE proof engine
│   │   ├── proof_engine.rs
│   │   └── safety_rules.rs
│   ├── runtime/           # Standard library
│   │   ├── tensor.rs     # 70+ tensor operations
│   │   └── async_runtime.rs # Tokio async runtime
│   ├── ml/               # ML (autograd, ONNX stable)
│   ├── cv/                # Computer vision (image, video stable)
│   ├── data/              # Data science (DataFrame stable)
│   ├── game/              # Game (ECS stable)
│   ├── embedded/          # Embedded (bare-metal stable)
│   ├── polyglot/          # Language bridges (Python stable)
│   ├── tools/             # REPL, formatter, agent stable
│   └── testing/           # Test runner
├── docs/                  # Documentation
├── examples/               # ~95 WClang example programs
└── projects/             # 8 domain-specific templates
```

## CLI Commands

```bash
wclang run <file.wc>        # Run program (interpreter)
wclang check <file.wc>     # Parse and type-check
wclang compile-jvm <file>  # Compile to JVM bytecode
wclang compile-c <file>    # Compile to C source
wclang list-backends       # Show available backends
```

Note: `wclang fix`, `wclang lower`, `wclang build`, `wclang check --explain` are documented but may require additional setup.

## Running Tests

```bash
# Run all tests
cargo test --all

# Run with output
cargo test --all -- --nocapture

# Run specific test
cargo test test_name
```

## Building

```bash
# Debug build
cargo build

# Release build
cargo build --release

# Check formatting
cargo fmt --all -- --check
```

## Module Implementation Status

| Module Category | Status |
|----------------|--------|
| **Core Compiler** (frontend, interpreter, builtins, ownership, safety) | ✅ Fully implemented |
| **ML** (autograd, ONNX) | ✅ Substantial implementation |
| **CV** (image, video) | ✅ Substantial implementation |
| **Data** (DataFrame) | ✅ Substantial implementation |
| **Game** (ECS) | ✅ Substantial implementation |
| **Embedded** (bare-metal) | ✅ Substantial implementation |
| **Polyglot** (Python bridge) | ✅ Substantial implementation |
| **Distributed** (cluster, actors) | ⚠️ Architecture defined, partial stubs |
| **Scientific** (calculus) | ⚠️ Partial implementation |
| **Tools** (REPL, formatter) | ⚠️ REPL/formatter stable, others stubs |
| **Midend/IR** | ⚠️ Types defined, lowering.rs is placeholder |
| **IDE/GUI/Mobile** | ⚠️ Stubs |

## Submitting Changes

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'feat: add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## Reporting Issues

Please include:
- Rust version (`rustc --version`)
- WClang version (if applicable)
- Minimal reproducible example
- Expected behavior vs actual behavior

## License

By contributing, you agree that your contributions will be licensed under the MIT License.
