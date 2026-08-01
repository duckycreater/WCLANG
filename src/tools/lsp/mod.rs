//! WClang Language Server Protocol (LSP) implementation.
//!
//! Provides IDE-facing features such as:
//!
//! * Diagnostics from lexer / parser / type-checker
//! * Document symbols (functions, classes, structs, variables)
//! * Go-to-definition, hover, and completion (initial scaffolding)
//!
//! The server speaks LSP over stdio using the `tower-lsp` framework. All
//! editor-facing glue types are re-exported from [`lsp-types`] and the
//! actual JSON-RPC 2.0 envelope types live in [`protocol`].
//!
//! This module is gated behind the `lsp` cargo feature, so the server
//! only ships in builds where the host has explicitly opted in:
//!
//! ```text
//! cargo build --features lsp
//! ```

pub mod completion;
pub mod diagnostics;
pub mod goto_def;
pub mod hover;
pub mod protocol;
pub mod server;
pub mod symbols;

pub use server::{LspServer, ServerCapabilities, ServerState};
