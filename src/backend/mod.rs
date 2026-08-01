//! Backend module - compilers, VM, and code generation

pub mod values;
pub mod environment;
pub mod builtins;
pub mod interpreter;
pub mod ast_nodes;
pub mod ffi;
pub mod runtime_host;

// VM (using actual file)
pub mod vm;
pub mod vm_runner;

// JIT compiler (stub)
pub mod jit;

// Bytecode compiler (stub)
pub mod bytecode_compiler;

// LLVM backend (stub)
pub mod llvm_backend;
pub mod llvm;

// WASM backend
pub mod wasm_backend;

// CLR backend (stub)
pub mod clr_backend;
pub mod clr;

// C code generation
pub mod c_codegen;

// JVM backend - implementation
pub mod jvm;

// JVM backend - public API and CLI
pub mod jvm_backend;

// CUDA backend - GPU code generation (gated behind the `gpu` feature so that
// non-Linux / no-driver builds stay cheap).
#[cfg(feature = "gpu")]
pub mod cuda;
