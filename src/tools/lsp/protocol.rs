//! LSP protocol glue.
//!
//! This module exposes two layers:
//!
//! 1. The thin **JSON-RPC 2.0 envelopes** (`RequestMessage`,
//!    `ResponseMessage`, `NotificationMessage`) used by the LSP framing
//!    specification. Most code is free to ignore these because
//!    [`tower_lsp`] handles the framing internally, but we expose them
//!    for debugging and for callers that want to construct raw messages.
//!
//! 2. Re-exports of the LSP data-model primitives from
//!    [`tower_lsp::lsp_types`] — `Position`, `Range`, `Location`,
//!    `TextDocumentIdentifier`, `TextDocumentPositionParams` — together
//!    with a convenience [`LspMethod`] enum that names every request /
//!    notification we currently know how to dispatch.

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ---------------------------------------------------------------------------
// JSON-RPC 2.0 envelopes
// ---------------------------------------------------------------------------

/// Identifier for an outstanding JSON-RPC request.
///
/// LSP allows integer, string, or null IDs. We model the common case
/// (monotonically increasing integers) but accept arbitrary JSON in case
/// a future client wants strings.
pub type RequestId = Value;

/// Outgoing JSON-RPC request envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestMessage {
    /// Always the literal string `"2.0"` for JSON-RPC 2.0.
    pub jsonrpc: String,
    /// Method name, e.g. `"textDocument/completion"`.
    pub method: String,
    /// Request identifier, used to match the eventual response.
    pub id: RequestId,
    /// Parameters payload. Shape depends on `method`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl RequestMessage {
    /// Build a new request envelope carrying `params`.
    pub fn new(id: impl Into<RequestId>, method: impl Into<String>, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id: id.into(),
            method: method.into(),
            params: Some(params),
        }
    }
}

/// Outgoing JSON-RPC response envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseMessage {
    pub jsonrpc: String,
    pub id: RequestId,
    /// Successful result payload. Mutually exclusive with `error`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Error payload. Mutually exclusive with `result`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ResponseError>,
}

/// Error object returned inside a JSON-RPC response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseError {
    pub code: i32,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl ResponseMessage {
    /// Construct a successful response.
    pub fn ok(id: impl Into<RequestId>, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id: id.into(),
            result: Some(result),
            error: None,
        }
    }

    /// Construct an error response.
    pub fn err(id: impl Into<RequestId>, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id: id.into(),
            result: None,
            error: Some(ResponseError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

/// JSON-RPC notification (no `id`, no response expected).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationMessage {
    pub jsonrpc: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl NotificationMessage {
    pub fn new(method: impl Into<String>, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            method: method.into(),
            params: Some(params),
        }
    }
}

// ---------------------------------------------------------------------------
// LSP method names — compile-time enum covering every method we handle.
// ---------------------------------------------------------------------------

/// Enumeration of LSP methods the WClang server is wired up to handle.
///
/// The string values match the canonical method names from the LSP
/// specification and are what `tower_lsp::Client` dispatches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LspMethod {
    /// Initial handshake from the client.
    Initialize,
    /// Ack from the client once `Initialize` has been processed.
    Initialized,
    /// Graceful shutdown request.
    Shutdown,
    /// Force the server to exit.
    Exit,
    /// `textDocument/didOpen` — a buffer was opened in the editor.
    TextDocumentDidOpen,
    /// `textDocument/didChange` — incremental buffer edits.
    TextDocumentDidChange,
    /// `textDocument/didSave` — a buffer was persisted to disk.
    TextDocumentDidSave,
    /// `textDocument/completion` — list of completion items.
    TextDocumentCompletion,
    /// `textDocument/hover` — show type info at the caret.
    TextDocumentHover,
    /// `textDocument/definition` — go to definition.
    TextDocumentDefinition,
    /// `textDocument/documentSymbol` — outline / breadcrumb view.
    TextDocumentDocumentSymbol,
}

impl LspMethod {
    /// Canonical method string, as found on the wire.
    pub fn as_str(&self) -> &'static str {
        match self {
            LspMethod::Initialize => "initialize",
            LspMethod::Initialized => "initialized",
            LspMethod::Shutdown => "shutdown",
            LspMethod::Exit => "exit",
            LspMethod::TextDocumentDidOpen => "textDocument/didOpen",
            LspMethod::TextDocumentDidChange => "textDocument/didChange",
            LspMethod::TextDocumentDidSave => "textDocument/didSave",
            LspMethod::TextDocumentCompletion => "textDocument/completion",
            LspMethod::TextDocumentHover => "textDocument/hover",
            LspMethod::TextDocumentDefinition => "textDocument/definition",
            LspMethod::TextDocumentDocumentSymbol => "textDocument/documentSymbol",
        }
    }

    /// Best-effort parse of a method name. Returns `None` for methods
    /// the server does not handle.
    pub fn from_method(s: &str) -> Option<Self> {
        Some(match s {
            "initialize" => LspMethod::Initialize,
            "initialized" => LspMethod::Initialized,
            "shutdown" => LspMethod::Shutdown,
            "exit" => LspMethod::Exit,
            "textDocument/didOpen" => LspMethod::TextDocumentDidOpen,
            "textDocument/didChange" => LspMethod::TextDocumentDidChange,
            "textDocument/didSave" => LspMethod::TextDocumentDidSave,
            "textDocument/completion" => LspMethod::TextDocumentCompletion,
            "textDocument/hover" => LspMethod::TextDocumentHover,
            "textDocument/definition" => LspMethod::TextDocumentDefinition,
            "textDocument/documentSymbol" => LspMethod::TextDocumentDocumentSymbol,
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Re-exports of commonly used LSP data-model primitives.
// ---------------------------------------------------------------------------

// Re-export from `tower_lsp::lsp_types` (which is `lsp-types` v0.95)
// so that downstream modules all see the same types as `tower-lsp`'s
// RPC machinery. Importing `lsp_types` directly would pull in a
// different copy and produce type-mismatch errors.
pub use tower_lsp::lsp_types::{
    CompletionOptions, Diagnostic, DocumentSymbol, Location, Position, Range,
    TextDocumentIdentifier, TextDocumentPositionParams, TextEdit, Url,
};
