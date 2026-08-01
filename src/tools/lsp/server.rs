//! WClang Language Server entry point.
//!
//! The server is built on top of [`tower_lsp`] and speaks LSP over
//! stdio — the standard transport for editor integrations. It
//! advertises the set of [`ServerCapabilities`] required for an outline
//! view plus diagnostics, and delegates the actual work to the
//! per-feature modules under `super`.

use std::collections::HashMap;

use tower_lsp::jsonrpc::Result as LspResult;
use tower_lsp::lsp_types::{
    CompletionOptions, CompletionParams, CompletionResponse, DidChangeTextDocumentParams,
    DidOpenTextDocumentParams, DidSaveTextDocumentParams, DocumentSymbolParams,
    DocumentSymbolResponse, GotoDefinitionParams, GotoDefinitionResponse, HoverParams,
    InitializeParams, InitializeResult, OneOf, ServerCapabilities as LspServerCapabilities,
    ServerInfo, TextDocumentSyncCapability, TextDocumentSyncKind,
};
use tower_lsp::{Client, LanguageServer, LspService, Server};
use tracing::{debug, info};

use crate::frontend::ast::Program;
use crate::frontend::lexer::Lexer;
use crate::frontend::parser::Parser as WcParser;

use super::completion::completion;
use super::diagnostics::publish_diagnostics;
use super::goto_def::goto_definition;
use super::hover::hover;
use super::symbols::document_symbols;

// ---------------------------------------------------------------------------
// Public state types
// ---------------------------------------------------------------------------

/// Live document state, shared between the [`LspServer`] event loop
/// and any background helper that wants to inspect open files.
#[derive(Debug, Default)]
pub struct ServerState {
    /// Path → current buffer text. Mirrors what the client reports.
    pub documents: HashMap<tower_lsp::lsp_types::Url, String>,
    /// Path → last successful parse. Recomputed on every change so we
    /// can answer `documentSymbol` without re-parsing on the hot path.
    pub ast_cache: HashMap<tower_lsp::lsp_types::Url, Program>,
}

/// Capability advertisement the WClang server exposes to clients.
///
/// This is a thin configuration layer over
/// [`tower_lsp::lsp_types::ServerCapabilities`]. We hand-roll a struct
/// (rather than expose `lsp_types` directly) so the public surface
/// stays stable across `lsp-types` version bumps.
#[derive(Debug, Clone)]
pub struct ServerCapabilities {
    /// `textDocument/hover` is wired up to the stub [`super::hover`].
    pub hover_provider: bool,
    /// `textDocument/completion` advertises trigger characters.
    pub completion_provider: CompletionOptions,
    /// `textDocument/definition` is wired up to [`super::goto_def`].
    pub definition_provider: bool,
    /// `textDocument/documentSymbol` is fully implemented.
    pub document_symbol_provider: bool,
    /// Full-buffer document sync.
    pub document_sync: TextDocumentSyncCapability,
}

impl Default for ServerCapabilities {
    fn default() -> Self {
        Self {
            hover_provider: true,
            completion_provider: CompletionOptions {
                resolve_provider: Some(false),
                trigger_characters: Some(vec![".".into(), " ".into(), "\t".into()]),
                all_commit_characters: None,
                completion_item: None,
                work_done_progress_options: Default::default(),
            },
            definition_provider: true,
            document_symbol_provider: true,
            document_sync: TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL),
        }
    }
}

impl From<&ServerCapabilities> for LspServerCapabilities {
    fn from(value: &ServerCapabilities) -> Self {
        Self {
            hover_provider: Some(value.hover_provider.into()),
            completion_provider: Some(value.completion_provider.clone()),
            definition_provider: Some(OneOf::Left(value.definition_provider)),
            document_symbol_provider: Some(OneOf::Left(value.document_symbol_provider)),
            text_document_sync: Some(value.document_sync.clone()),
            ..Default::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Top-level server
// ---------------------------------------------------------------------------

/// Top-level LSP server. Holds shared state, the capability
/// configuration, and the [`tower_lsp::Client`] used for outgoing
/// notifications.
#[derive(Debug)]
pub struct LspServer {
    /// Shared mutable state. Wrapped in a `parking_lot::Mutex` because
    /// `tower_lsp` dispatches requests via a `Send + Sync` trait
    /// object.
    pub state: parking_lot::Mutex<ServerState>,
    /// Capability advertisement handed back during `initialize`.
    pub capabilities: ServerCapabilities,
    /// Tower-LSP client used to push diagnostics back to the editor.
    pub client: Client,
}

impl LspServer {
    /// Build a fresh server carrying the requested capabilities. The
    /// `Client` is normally injected by `tower_lsp` via the
    /// `LspService::new` closure; this constructor exists for tests
    /// and for the `run_stdio` helper below, which calls it from
    /// inside that closure.
    pub fn new(capabilities: ServerCapabilities, client: Client) -> Self {
        Self {
            state: parking_lot::Mutex::new(ServerState::default()),
            capabilities,
            client,
        }
    }

    /// Run the server over stdio, blocking until the client requests
    /// `shutdown` followed by `exit`.
    ///
    /// Returns `Err(_)` only if the JSON-RPC loop terminates
    /// abnormally. A normal `Exit` notification produces `Ok(())`.
    ///
    /// The `Client` required to publish diagnostics is wired up inside
    /// the `LspService::new` closure, so this is a static method
    /// rather than an instance method — we need to construct the
    /// server after the framework hands us the client.
    pub async fn run_stdio(capabilities: ServerCapabilities) -> Result<(), String> {
        let (service, socket) = LspService::build(move |client| LspServer::new(capabilities, client))
            .finish();
        Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
            .serve(service)
            .await;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// `LanguageServer` implementation
// ---------------------------------------------------------------------------

#[tower_lsp::async_trait]
impl LanguageServer for LspServer {
    async fn initialize(&self, _params: InitializeParams) -> LspResult<InitializeResult> {
        info!("WClang LSP: received initialize");
        let caps: LspServerCapabilities = (&self.capabilities).into();
        Ok(InitializeResult {
            capabilities: caps,
            server_info: Some(ServerInfo {
                name: "wclang-lsp".into(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn shutdown(&self) -> LspResult<()> {
        info!("WClang LSP: shutdown requested");
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let text = params.text_document.text;
        {
            let mut s = self.state.lock();
            s.documents.insert(uri.clone(), text.clone());
            if let Some(program) = parse_program(&text) {
                s.ast_cache.insert(uri.clone(), program);
            } else {
                s.ast_cache.remove(&uri);
            }
        }
        let diagnostics = publish_diagnostics(&uri, &text);
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        // We request full-sync, so `content_changes` always contains
        // exactly one entry holding the entire buffer.
        let text = params
            .content_changes
            .into_iter()
            .next()
            .map(|c| c.text)
            .unwrap_or_default();
        {
            let mut s = self.state.lock();
            s.documents.insert(uri.clone(), text.clone());
            if let Some(program) = parse_program(&text) {
                s.ast_cache.insert(uri.clone(), program);
            } else {
                s.ast_cache.remove(&uri);
            }
        }
        let diagnostics = publish_diagnostics(&uri, &text);
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
    }

    async fn did_save(&self, _params: DidSaveTextDocumentParams) {
        // Nothing extra to do on save — `did_change` already
        // re-parses the buffer and re-publishes diagnostics. The hook
        // exists so future semantic-token or format-on-save logic has
        // a place to land.
        debug!("did_save received");
    }

    async fn completion(&self, params: CompletionParams) -> LspResult<Option<CompletionResponse>> {
        let _ = self.state.lock();
        let items = completion(params);
        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn hover(&self, params: HoverParams) -> LspResult<Option<tower_lsp::lsp_types::Hover>> {
        let _ = self.state.lock();
        Ok(hover(params))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> LspResult<Option<GotoDefinitionResponse>> {
        let _ = self.state.lock();
        Ok(goto_definition(params).map(GotoDefinitionResponse::Scalar))
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> LspResult<Option<DocumentSymbolResponse>> {
        let uri = params.text_document.uri.clone();
        let program = {
            let s = self.state.lock();
            s.ast_cache.get(&uri).cloned()
        };
        let program = program.or_else(|| {
            let text = self.state.lock().documents.get(&uri).cloned();
            text.and_then(|t| parse_program(&t))
        });
        Ok(program.map(|p| {
            let symbols: Vec<tower_lsp::lsp_types::DocumentSymbol> =
                document_symbols(&p).into_iter().collect();
            DocumentSymbolResponse::Nested(symbols)
        }))
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Parse `source` into a [`Program`], swallowing the error and
/// returning `None` so the caller can use it for caching decisions
/// without pattern-matching.
fn parse_program(source: &str) -> Option<Program> {
    let mut lexer = Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => {
            debug!("lexer error: {}", e);
            return None;
        }
    };
    let mut parser = WcParser::new_with_source(tokens, source.to_string());
    parser.parse().ok()
}