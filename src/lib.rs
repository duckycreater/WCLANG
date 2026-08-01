//! WClang - The Universal Programming Language
//!
//! A self-hosting, agentic language for systems, AI, CV, and web.

/// Frontend: lexer, parser, AST definitions
pub mod frontend;

/// Backend: VM, JIT, interpreter, code generation  
pub mod backend;

/// Ownership tracking & borrow checker
pub mod ownership;

/// Safety & proof engine
pub mod safety;

/// Formal verification: contracts, model checking
pub mod formal;

/// Explanation & visualization
pub mod explain;

/// Runtime: memory, async, networking, tensors
pub mod runtime;

/// ML: neural networks, optimizers, autograd
pub mod ml;

/// Data structures
pub mod data;

/// Distributed computing - cluster, actors, data sharding
pub mod distributed;

/// Testing infrastructure
pub mod testing;

/// Embedded & Mobile: bare-metal, WASM, FFI, targets
#[cfg(feature = "embedded")]
pub mod embedded;

/// GUI Framework: window, rendering, widgets, input
#[cfg(feature = "gui")]
pub mod gui;

/// Polyglot: multi-language interop (Python, Rust, C, JVM, WASM, etc.)
#[cfg(feature = "polyglot")]
pub mod polyglot;

// Re-export commonly used items
pub use frontend::lexer::Lexer;
pub use frontend::parser::Parser;
pub use backend::interpreter::Interpreter;
pub use backend::vm_runner::run_on_vm;

/// Tooling: agent (AI fix), formatter, linter, REPL, build
pub mod tools;

/// Midend: IR definitions and AST → IR lowering
pub mod midend;

/// Convenience: top-level compile pipeline.
pub mod pipeline;

/// Native AI types and runtime AI integration.
pub mod ai_native;
