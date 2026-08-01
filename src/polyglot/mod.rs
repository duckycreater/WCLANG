// src/polyglot/mod.rs
//! # WClang Polyglot Engine
//!
//! The universal polyglot layer that enables WClang to seamlessly
//! communicate with any programming language ecosystem.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      WCLANG POLYGLOT ENGINE                      │
//! │                                                                  │
//! │  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐          │
//! │  │  Python  │ │   Rust   │ │  C/C++   │ │   Java   │          │
//! │  │  Bridge  │ │  Bridge  │ │  Bridge  │ │  Bridge  │          │
//! │  └────┬─────┘ └────┬─────┘ └────┬─────┘ └────┬─────┘          │
//! │       │            │            │            │                  │
//! │  ┌────▼────────────▼────────────▼────────────▼─────┐           │
//! │  │              UNIVERSAL FFI LAYER                  │           │
//! │  │  • Type marshaling  • Object pooling             │           │
//! │  │  • Memory management • GC synchronization         │           │
//! │  │  • Async bridges     • Error propagation         │           │
//! │  └────────────────────────┬─────────────────────────┘           │
//! │                           │                                      │
//! │  ┌────────────────────────▼─────────────────────────┐             │
//! │  │         RUNTIME VALUE INTERCHANGE (RVI)          │            │
//! │  │  JSON-RPC 2.0 | Cap'n Proto | FlatBuffers      │            │
//! │  └─────────────────────────────────────────────────┘             │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Supported Languages
//!
//! | Language | Status | Protocol | Speed |
//! |----------|--------|---------|-------|
//! | Python   | Stable | C API / PyO3 | Fast |
//! | Rust     | Stable | Direct | Fastest |
//! | C/C++    | Stable | libffi | Fast |
//! | Java     | Beta   | JNI | Medium |
//! | JS/WASM  | Beta   | WASM ABI | Fast |
//! | Lua      | Beta   | Lua C API | Fast |
//! | Julia    | Alpha  | ccall | Fast |
//! | R        | Alpha  | .C / Rcpp | Medium |
//! | Go       | Alpha  | cgo / c-shared | Medium |
//! | Swift    | Alpha  | C Interop | Fast |
//! | Zig      | Alpha  | C ABI | Fast |
//! | .NET/C#  | Alpha  | C++/CLI bridge | Medium |
//! | Fortran  | Alpha  | ISO_C_Binding | Fast |
//!
//! ## Example Usage
//!
//! ```wclang
//! // Import from Python
//! from python "numpy" as np
//! from python "sklearn" as sklearn
//!
//! // Import from Rust
//! from rust "crate://my_rust_lib" as rust
//!
//! // Import from C
//! from c "mylib.h" with { prefix: "lib" }
//!
//! // Import from JS
//! from wasm "my_module.wasm" as wasm_mod
//!
//! // Create hybrid AI pipeline
//! let data = np.load("dataset.csv")
//! let model = rust.train_model(data)
//! let pred = sklearn.predict(model, data)
//! ```

pub mod ffi;
pub mod runtime_value;
pub mod type_registry;
pub mod marshaling;
pub mod error_handling;

pub mod bridges;
pub mod languages;

// Re-exports
pub use ffi::*;
pub use runtime_value::*;
pub use type_registry::*;
// Note: Don't re-export marshaling::* to avoid conflicts with runtime_value::From implementations
pub use error_handling::*;
