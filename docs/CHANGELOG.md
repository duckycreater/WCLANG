# Changelog

All notable changes to this project will be documented in this file.

## [2.0.0] - 2026-01-12
### Added
- **Immutability Enforcement**: Compiler now strictly enforces `let` vs `var` semantics. Assignments to immutable variables raise compile-time errors.
- **Exhaustiveness Checking**: `match` expressions now verify that all enum variants are covered. Missing variants result in a compilation error.
- **Dead Code Elimination**: The compiler detects unreachable code in blocks and issues semantic warnings. The code generator automatically optimizes this away from the final binary.
- **Standard Library Expansion**:
    - `wclang::fs`: File system operations (`File`, `read_string`, `write_string`).
    - `wclang::net`: Basic networking primitives (`TcpSocket`, `ServerSocket`).
    - `wclang::io`: Stream abstractions separated from FS.
- **CLI Improvements**: Unified `wclang` command with `check`, `build`, `test`, `fmt`, `repl`, `lsp`, and `doc` subcommands.

### Changed
- **Error Model**: Switched to `Result<T, E>` based error handling in the runtime.
- **Runtime**: `memory.rs` now includes an `OwnershipTracker` to simulate borrow checker rules at runtime if needed.

### Fixed
- **Parser**: Corrected `Assignment` node generation to prevent confusion with `BinaryOp`.
- **Project Generator**: Fixed initialization signature mismatch in `wclang.py`.
