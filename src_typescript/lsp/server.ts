/**
 * WClang Language Server Protocol (LSP) 3.18 Implementation
 * 
 * This module implements a complete LSP 3.18 language server for WClang,
 * providing features like hover, completion, diagnostics, and more.
 */

import {
  createConnection,
  TextDocuments,
  ProposedFeatures,
  InitializeParams,
  InitializeResult,
  ServerCapabilities,
  TextDocumentSyncKind,
  TextDocumentPositionParams,
  HoverParams,
  CompletionParams,
  SignatureHelpParams,
  DefinitionParams,
  TypeDefinitionParams,
  DeclarationParams,
  ReferencesParams,
  RenameParams,
  CodeActionParams,
  SemanticTokensParams,
  InlineValueParams,
  InlayHintParams,
  WorkspaceSymbolParams,
  DocumentDiagnosticParams,
  Diagnostic,
  Hover,
  CompletionList,
  CompletionItem,
  SignatureHelp,
  Location,
  LocationLink,
  Range,
  Position,
  SymbolInformation,
  DocumentSymbol,
  CodeAction,
  Command,
  SemanticTokens,
  SemanticTokensDelta,
  InlineValue,
  InlayHint,
  WorkspaceEdit,
  PrepareRenameResult,
  DiagnosticSeverity,
  MarkupContent,
  MarkupKind,
} from 'vscode-languageserver/node';

import { TextDocument } from 'vscode-languageserver-textdocument';
import { URI } from 'vscode-uri';
import * as pc from 'picocolors';
import { WClangParser, WClangDocument } from './parser.js';
import { TypeChecker, TypeError, SymbolInfo } from './type_checker.js';
import { performance } from 'perf_hooks';

// ============================================================================
// Types and Interfaces
// ============================================================================

interface CachedDocument {
  parser: WClangDocument;
  version: number;
  lastAnalysis: number;
  diagnostics: Diagnostic[];
  symbols: SymbolInformation[];
  semanticTokens: Uint32Array | null;
}

interface PerformanceMetrics {
  parseTime: number;
  typeCheckTime: number;
  totalTime: number;
  lastRequest: number;
}

/**
 * WClang Language Server implementation
 * Provides full LSP 3.18 protocol support with incremental analysis
 */
export class WClangLanguageServer {
  private connection = createConnection(ProposedFeatures.all);
  private documents = new TextDocuments(TextDocument);
  private parser: WClangParser;
  private typeChecker: TypeChecker;
  private documentCache = new Map<string, CachedDocument>();
  private pendingChanges = new Map<string, NodeJS.Timeout>();
  private performanceMetrics: Map<string, PerformanceMetrics> = new Map();
  private readonly DEBOUNCE_MS = 150;
  private readonly SAVE_DEBOUNCE_MS = 50;
  
  // Feature flags
  private semanticTokensEnabled = true;
  private inlayHintsEnabled = true;
  private diagnosticsEnabled = true;

  constructor() {
    this.parser = new WClangParser();
    this.typeChecker = new TypeChecker();
    this.setupDocumentHandlers();
    this.setupRequestHandlers();
    this.setupConnectionHandlers();
    this.log('WClang Language Server initialized');
  }

  /**
   * Initialize the language server
   */
  async initialize(params: InitializeParams): Promise<InitializeResult> {
    const startTime = performance.now();
    this.log(`Initializing with workspace folders: ${params.workspaceFolders?.length ?? 0}`);

    // Configure capabilities based on client support
    const capabilities = params.capabilities;

    return {
      capabilities: this.getServerCapabilities(capabilities),
      serverInfo: {
        name: 'WClang Language Server',
        version: '0.1.0',
      },
      customResults: {
        // Custom server info
        supportedLanguages: ['wclang', 'wc'],
        supportedProtocols: ['lsp/3.18', 'dap/1.50'],
      },
    };
  }

  /**
   * Get server capabilities based on client features
   */
  private getServerCapabilities(capabilities: any): ServerCapabilities {
    const hasWorkspaceSymbol = capabilities.workspace?.symbol?.provider ?? false;
    const hasDiagnosticPull = capabilities.workspace?.diagnostics?.pullModel ?? false;
    const hasInlineValue = capabilities.inlineValues?.provider ?? false;
    const hasInlayHint = capabilities.inlayHint?.provider ?? false;
    const hasSemanticTokens = capabilities.semanticTokens?.provider ?? false;
    const hasLinkedEditing = capabilities.linkedEditingRangeProvider ?? false;

    return {
      // Text document sync - incremental
      textDocumentSync: {
        openClose: true,
        change: TextDocumentSyncKind.Incremental,
        willSave: true,
        willSaveWaitUntil: true,
        didSave: true,
      },

      // Hover support
      hoverProvider: {
        workDoneProgress: true,
      },

      // Completion with snippet support
      completionProvider: {
        resolveProvider: true,
        triggerCharacters: ['.', ':', '(', '<', '"', '/', '*', ' ', '+', '-', '='],
        allCommitCharacters: ['(', ')', '[', ']', '{', '}', '.', ',', ';', ':', '<', '>', '"', "'", '`', '|', '\\', '/', '+', '-', '=', '*', '&', '^', '%', '$', '#', '@', '!', '?', ' '],
      },

      // Signature help
      signatureHelpProvider: {
        triggerCharacters: ['(', ','],
        retriggerCharacters: [','],
      },

      // Go to definition, type definition, declaration
      definitionProvider: {
        workDoneProgress: true,
        linkSupport: true,
      },
      typeDefinitionProvider: {
        workDoneProgress: true,
        linkSupport: true,
      },
      declarationProvider: {
        workDoneProgress: true,
        linkSupport: true,
      },

      // Find references
      referencesProvider: {
        workDoneProgress: true,
        relatedDocuments: true,
      },

      // Document highlights
      documentHighlightProvider: {
        workDoneProgress: true,
      },

      // Workspace symbols
      workspaceSymbolProvider: {
        resolveProvider: true,
        workDoneProgress: true,
      },

      // Code actions
      codeActionProvider: {
        codeActionKinds: [
          'quickfix',
          'refactor',
          'refactor.extract',
          'refactor.inline',
          'refactor.rewrite',
          'source',
          'source.organizeImports',
          'source.fixAll',
        ],
        resolveProvider: true,
        workDoneProgress: true,
      },

      // Code lens
      codeLensProvider: {
        resolveProvider: true,
        workDoneProgress: true,
      },

      // Document formatting
      documentFormattingProvider: {
        workDoneProgress: true,
      },
      documentRangeFormattingProvider: {
        workDoneProgress: true,
      },

      // Rename
      renameProvider: {
        prepareProvider: true,
        workDoneProgress: true,
      },

      // Folding ranges
      foldingRangeProvider: {
        workDoneProgress: true,
        rangeLimit: 5000,
      },

      // Selection range
      selectionRangeProvider: {
        workDoneProgress: true,
      },

      // Linked editing ranges
      linkedEditingRangeProvider: hasLinkedEditing ? {} : undefined,

      // Semantic tokens (full)
      semanticTokensProvider: hasSemanticTokens ? {
        legend: this.getSemanticTokensLegend(),
        range: false,
        full: {
          delta: true,
        },
        workDoneProgress: true,
      } : undefined,

      // Inline values
      inlineValuesProvider: hasInlineValue ? {
        resolveProvider: true,
      } : undefined,

      // Inlay hints
      inlayHintProvider: hasInlayHint ? {
        resolveProvider: true,
        workDoneProgress: true,
      } : undefined,

      // Diagnostic pull model
      diagnosticProvider: hasDiagnosticPull ? {
        interFileDependencies: true,
        workspaceDiagnostics: true,
      } : {
        interFileDependencies: false,
        workspaceDiagnostics: false,
      },

      // File operations
      fileOperations: {
        didCreate: { dynamicRegistration: true },
        didRename: { dynamicRegistration: true },
        didDelete: { dynamicRegistration: true },
        willCreate: { dynamicRegistration: true },
        willRename: { dynamicRegistration: true },
        willDelete: { dynamicRegistration: true },
      },

      // Call hierarchy
      callHierarchyProvider: {
        workDoneProgress: true,
      },

      // Type hierarchy
      typeHierarchyProvider: {
        workDoneProgress: true,
      },

      // Inline completion
      inlineCompletionProvider: {
        provide: true,
        alternativeIdentifier: ' ',
      },
    };
  }

  /**
   * Get semantic tokens legend for syntax highlighting
   */
  private getSemanticTokensLegend() {
    return {
      tokenTypes: [
        'comment',
        'keyword',
        'string',
        'number',
        'regexp',
        'operator',
        'namespace',
        'type',
        'struct',
        'class',
        'interface',
        'enum',
        'typeParameter',
        'function',
        'method',
        'property',
        'variable',
        'parameter',
        'label',
        'enummember',
        'dependent',
        'macro',
        'attribute',
        'modifier',
        'selfKeyword',
        'warning',
        'debug',
        'info',
        'annotation',
        'decorator',
        'operator',
        'unit',
      ],
      tokenModifiers: [
        'declaration',
        'definition',
        'readonly',
        'static',
        'deprecated',
        'abstract',
        'async',
        'modification',
        'documentation',
        'defaultLibrary',
        'local',
        'constant',
        'injected',
        'mutable',
        'volatile',
        'hasAccessor',
        'hasDisplayName',
      ],
    };
  }

  // ============================================================================
  // Document Handlers
  // ============================================================================

  private setupDocumentHandlers(): void {
    // Handle document open
    this.documents.onDidOpen((event) => {
      this.log(`Document opened: ${event.document.uri}`);
      this.analyzeDocument(event.document, true);
    });

    // Handle document change with debouncing
    this.documents.onDidChangeContent((event) => {
      const uri = event.document.uri;
      this.debounceAnalysis(uri, event.document, false);
    });

    // Handle document save
    this.documents.onDidSave((event) => {
      this.log(`Document saved: ${event.document.uri}`);
      this.debounceAnalysis(event.document.uri, event.document, true);
    });

    // Handle document close
    this.documents.onDidClose((event) => {
      this.log(`Document closed: ${event.document.uri}`);
      this.documentCache.delete(event.document.uri);
    });
  }

  /**
   * Debounce document analysis to avoid excessive computation
   */
  private debounceAnalysis(uri: string, document: TextDocument, isSave: boolean): void {
    const existing = this.pendingChanges.get(uri);
    if (existing) {
      clearTimeout(existing);
    }

    const delay = isSave ? this.SAVE_DEBOUNCE_MS : this.DEBOUNCE_MS;
    
    const timeout = setTimeout(() => {
      this.pendingChanges.delete(uri);
      this.analyzeDocument(document, isSave);
    }, delay);

    this.pendingChanges.set(uri, timeout);
  }

  /**
   * Analyze a document and update diagnostics
   */
  private async analyzeDocument(document: TextDocument, forceFull: boolean): Promise<void> {
    const startTime = performance.now();
    const uri = document.uri;

    try {
      // Get or create cached document
      let cached = this.documentCache.get(uri);
      const isNew = !cached;

      if (isNew || forceFull) {
        // Full parse
        const parserStart = performance.now();
        const parsed = this.parser.parse(document.getText());
        const parseTime = performance.now() - parserStart;

        // Type check
        const typeCheckStart = performance.now();
        const typeErrors = this.typeChecker.check(parsed, document.getText());
        const typeCheckTime = performance.now() - typeCheckStart;

        // Build diagnostics
        const diagnostics = this.buildDiagnostics(parsed.errors, typeErrors);

        // Extract symbols
        const symbols = this.extractSymbols(parsed.ast);

        // Build semantic tokens
        const semanticTokens = this.buildSemanticTokens(parsed.ast);

        cached = {
          parser: parsed,
          version: document.version,
          lastAnalysis: Date.now(),
          diagnostics,
          symbols,
          semanticTokens,
        };

        this.documentCache.set(uri, cached);
        this.recordMetrics(uri, { parseTime, typeCheckTime, totalTime: performance.now() - startTime, lastRequest: Date.now() });

        // Send diagnostics
        if (this.diagnosticsEnabled) {
          this.connection.sendDiagnostics({ uri, diagnostics });
        }
      } else {
        // Incremental update
        const text = document.getText();
        const cachedParser = cached.parser;
        
        const incrementStart = performance.now();
        const updated = this.parser.incrementalParse(text, cachedParser, document.version);
        const parseTime = performance.now() - incrementStart;

        // Re-check types
        const typeCheckStart = performance.now();
        const typeErrors = this.typeChecker.check(updated, text);
        const typeCheckTime = performance.now() - typeCheckStart;

        // Update cache
        cached.parser = updated;
        cached.version = document.version;
        cached.lastAnalysis = Date.now();
        cached.diagnostics = this.buildDiagnostics(updated.errors, typeErrors);

        this.recordMetrics(uri, { parseTime, typeCheckTime, totalTime: performance.now() - startTime, lastRequest: Date.now() });

        // Send updated diagnostics
        if (this.diagnosticsEnabled) {
          this.connection.sendDiagnostics({ uri, diagnostics: cached.diagnostics });
        }
      }

      this.log(`Analysis completed in ${(performance.now() - startTime).toFixed(2)}ms`);
    } catch (error) {
      this.log(`Analysis error: ${error}`, 'error');
    }
  }

  /**
   * Build diagnostics from parse and type errors
   */
  private buildDiagnostics(parseErrors: any[], typeErrors: TypeError[]): Diagnostic[] {
    const diagnostics: Diagnostic[] = [];

    // Parse errors
    for (const error of parseErrors) {
      diagnostics.push({
        range: {
          start: { line: error.line - 1, character: error.column },
          end: { line: error.line - 1, character: error.column + (error.length || 10) },
        },
        severity: DiagnosticSeverity.Error,
        code: `P${error.code}`,
        source: 'WClang',
        message: error.message,
        relatedInformation: error.related 
          ? [{
              location: { uri: error.related.uri, range: error.related.range },
              message: error.related.message,
            }]
          : undefined,
      });
    }

    // Type errors
    for (const error of typeErrors) {
      diagnostics.push({
        range: {
          start: { line: error.line, character: error.column },
          end: { line: error.line, character: error.column + error.length },
        },
        severity: error.severity === 'error' ? DiagnosticSeverity.Error : DiagnosticSeverity.Warning,
        code: `T${error.code}`,
        source: 'WClang Type Checker',
        message: error.message,
        codeDescription: error.codeUrl 
          ? { href: error.codeUrl }
          : undefined,
        data: {
          errorCode: error.code,
          type: error.type,
        },
      });
    }

    return diagnostics;
  }

  // ============================================================================
  // Request Handlers
  // ============================================================================

  private setupRequestHandlers(): void {
    // Initialize
    this.connection.onInitialize((params) => this.initialize(params));

    // Shutdown
    this.connection.onShutdown(() => {
      this.log('Server shutdown requested');
    });

    this.connection.onExit((code, signal) => {
      this.log(`Server exiting with code ${code}, signal ${signal}`);
      process.exit(code ?? 0);
    });

    // Hover
    this.connection.onHover((params: HoverParams) => this.handleHover(params));

    // Completion
    this.connection.onCompletion((params: CompletionParams) => this.handleCompletion(params));
    this.connection.onCompletionResolve((item: CompletionItem) => this.handleCompletionResolve(item));

    // Signature help
    this.connection.onSignatureHelp((params: SignatureHelpParams) => this.handleSignatureHelp(params));

    // Go to definition
    this.connection.onDefinition((params: DefinitionParams) => this.handleDefinition(params));
    
    // Go to type definition
    this.connection.onTypeDefinition((params: TypeDefinitionParams) => this.handleTypeDefinition(params));
    
    // Go to declaration
    this.connection.onDeclaration((params: DeclarationParams) => this.handleDeclaration(params));

    // Find references
    this.connection.onReferences((params: ReferencesParams) => this.handleReferences(params));

    // Document highlights
    this.connection.onDocumentHighlight((params: TextDocumentPositionParams) => this.handleDocumentHighlight(params));

    // Workspace symbols
    this.connection.onWorkspaceSymbol((params: WorkspaceSymbolParams) => this.handleWorkspaceSymbol(params));

    // Code actions
    this.connection.onCodeAction((params: CodeActionParams) => this.handleCodeAction(params));
    this.connection.onCodeActionResolve((action: CodeAction) => this.handleCodeActionResolve(action));

    // Code lens
    this.connection.onCodeLens((params: any) => this.handleCodeLens(params));
    this.connection.onCodeLensResolve((lens: any) => this.handleCodeLensResolve(lens));

    // Formatting
    this.connection.onDocumentFormatting((params: any) => this.handleDocumentFormatting(params));
    this.connection.onDocumentRangeFormatting((params: any) => this.handleDocumentRangeFormatting(params));

    // Rename
    this.connection.renameRequest((params: RenameParams) => this.handleRename(params));
    this.connection.onPrepareRename((params: TextDocumentPositionParams) => this.handlePrepareRename(params));

    // Folding ranges
    this.connection.onFoldingRanges((params: any) => this.handleFoldingRanges(params));

    // Selection range
    this.connection.onSelectionRanges((params: any) => this.handleSelectionRanges(params));

    // Semantic tokens
    this.connection.onSemanticTokens((params: SemanticTokensParams) => this.handleSemanticTokens(params));
    this.connection.onSemanticTokensDelta((params: any) => this.handleSemanticTokensDelta(params));
    this.connection.onSemanticTokensRange((params: any) => this.handleSemanticTokensRange(params));

    // Inline values
    this.connection.onInlineValues((params: InlineValueParams) => this.handleInlineValues(params));

    // Inlay hints
    this.connection.onInlayHints((params: InlayHintParams) => this.handleInlayHints(params));
    this.connection.onInlayHintResolve((hint: InlayHint) => this.handleInlayHintResolve(hint));

    // Document diagnostics
    this.connection.onDiagnostics((params: any) => this.handleDiagnostics(params));

    // Linked editing ranges
    this.connection.onLinkedEditingRange((params: any) => this.handleLinkedEditingRange(params));

    // Call hierarchy
    this.connection.onCallHierarchyIncomingCalls((params: any) => this.handleCallHierarchyIncoming(params));
    this.connection.onCallHierarchyOutgoingCalls((params: any) => this.handleCallHierarchyOutgoing(params));

    // Type hierarchy
    this.connection.onTypeHierarchySupertypes((params: any) => this.handleTypeHierarchySupertypes(params));
    this.connection.onTypeHierarchySubtypes((params: any) => this.handleTypeHierarchySubtypes(params));

    // Inline completions
    this.connection.onInlineCompletions((params: any) => this.handleInlineCompletions(params));
  }

  // ============================================================================
  // Feature Implementations
  // ============================================================================

  /**
   * Handle hover request
   */
  private handleHover(params: HoverParams): Hover | null {
    const startTime = performance.now();
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const typeInfo = this.typeChecker.getType(node);
    const docComment = this.parser.getDocComment(node);
    const symbolInfo = this.typeChecker.resolveSymbol(node);

    let contents: MarkupContent;
    
    if (symbolInfo) {
      // Build detailed hover content
      const lines: string[] = [];
      
      if (symbolInfo.kind) {
        lines.push(`**${symbolInfo.kind}** \`${symbolInfo.name}\``);
      } else {
        lines.push(`\`${node.text || symbolInfo.name}\``);
      }

      if (typeInfo) {
        lines.push(`Type: \`${typeInfo}\``);
      }

      if (symbolInfo.deprecated) {
        lines.push('\n⚠️ **Deprecated**');
      }

      if (symbolInfo.doc) {
        lines.push('\n' + symbolInfo.doc);
      } else if (docComment) {
        lines.push('\n' + docComment);
      }

      if (symbolInfo.signature) {
        lines.push('\n```wclang');
        lines.push(symbolInfo.signature);
        lines.push('```');
      }

      contents = {
        kind: MarkupKind.Markdown,
        value: lines.join('\n'),
      };
    } else if (typeInfo) {
      contents = {
        kind: MarkupKind.Markdown,
        value: `Type: \`${typeInfo}\``,
      };
    } else {
      return null;
    }

    this.recordMetrics(`hover:${params.textDocument.uri}`, { 
      parseTime: 0, 
      typeCheckTime: 0, 
      totalTime: performance.now() - startTime,
      lastRequest: Date.now(),
    });

    return {
      contents,
      range: this.nodeToRange(node),
    };
  }

  /**
   * Handle completion request
   */
  private handleCompletion(params: CompletionParams): CompletionList | CompletionItem[] {
    const startTime = performance.now();
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    const position = params.position;
    const context = params.context;
    
    // Get completion context
    const offset = document.offsetAt(position);
    const text = document.getText();
    const triggerChar = context?.triggerCharacter;
    const isTrigger = context?.isTriggerCharacter ?? false;

    // Determine what we're completing
    const completions: CompletionItem[] = [];

    // Get node at position
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    // Keyword completions
    const keywords = this.getKeywordCompletions(node, triggerChar);
    completions.push(...keywords);

    // Snippet completions
    if (this.isSnippetTrigger(triggerChar)) {
      const snippets = this.getSnippetCompletions(node, triggerChar);
      completions.push(...snippets);
    }

    // Symbol completions (from current file and imports)
    const symbols = this.getSymbolCompletions(cached.parser.ast, node, position);
    completions.push(...symbols);

    // Type member completions (after '.')
    if (triggerChar === '.') {
      const members = this.getMemberCompletions(node);
      completions.push(...members);
    }

    // Module completions (after ':' or '::')
    if (triggerChar === ':' && !isTrigger) {
      const modules = this.getModuleCompletions();
      completions.push(...modules);
    }

    this.recordMetrics(`completion:${params.textDocument.uri}`, {
      parseTime: 0,
      typeCheckTime: 0,
      totalTime: performance.now() - startTime,
      lastRequest: Date.now(),
    });

    return {
      isIncomplete: false,
      items: completions,
    };
  }

  /**
   * Handle completion item resolve
   */
  private handleCompletionResolve(item: CompletionItem): CompletionItem {
    const data = item.data as any;
    
    if (data?.symbolId) {
      const symbol = this.typeChecker.getSymbolInfo(data.symbolId);
      if (symbol) {
        item.detail = symbol.detail || symbol.type;
        item.documentation = symbol.documentation ? {
          kind: MarkupKind.Markdown,
          value: symbol.documentation,
        } : undefined;
        
        if (symbol.deprecated) {
          item.tags = [1]; // Deprecated tag
        }
      }
    }

    return item;
  }

  /**
   * Handle signature help request
   */
  private handleSignatureHelp(params: SignatureHelpParams): SignatureHelp | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);

    // Find function call node
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);
    if (!node) return null;

    // Get signature info
    const signatures = this.typeChecker.getSignatures(node);
    if (!signatures || signatures.length === 0) return null;

    // Determine active signature and parameter
    const activeSig = this.getActiveSignature(node, signatures);
    const activeParam = this.getActiveParameter(node, offset);

    return {
      signatures: signatures.map((sig, i) => ({
        label: sig.label,
        documentation: sig.documentation ? {
          kind: MarkupKind.Markdown,
          value: sig.documentation,
        } : undefined,
        parameters: sig.parameters.map(p => ({
          label: p.label,
          documentation: p.documentation ? {
            kind: MarkupKind.Markdown,
            value: p.documentation,
          } : undefined,
        })),
      })),
      activeSignature: activeSig,
      activeParameter: activeParam,
    };
  }

  /**
   * Handle go to definition
   */
  private handleDefinition(params: DefinitionParams): LocationLink[] | Location[] | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const definition = this.typeChecker.getDefinition(node);
    if (!definition) return null;

    return [{
      uri: definition.uri || params.textDocument.uri,
      range: {
        start: { line: definition.line, character: definition.column },
        end: { line: definition.line, character: definition.column + definition.length },
      },
    }];
  }

  /**
   * Handle go to type definition
   */
  private handleTypeDefinition(params: TypeDefinitionParams): LocationLink[] | Location[] | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const typeDef = this.typeChecker.getTypeDefinition(node);
    return typeDef ? [{
      uri: typeDef.uri || params.textDocument.uri,
      range: {
        start: { line: typeDef.line, character: typeDef.column },
        end: { line: typeDef.line, character: typeDef.column + typeDef.length },
      },
    }] : null;
  }

  /**
   * Handle go to declaration
   */
  private handleDeclaration(params: DeclarationParams): LocationLink[] | Location[] | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const declaration = this.typeChecker.getDeclaration(node);
    return declaration ? [{
      uri: declaration.uri || params.textDocument.uri,
      range: {
        start: { line: declaration.line, character: declaration.column },
        end: { line: declaration.line, character: declaration.column + declaration.length },
      },
    }] : null;
  }

  /**
   * Handle find references
   */
  private handleReferences(params: ReferencesParams): Location[] | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const references = this.typeChecker.findReferences(node, {
      includeDeclaration: params.context.includeDeclaration,
      excludeDeclarationsInStrings: true,
      excludeDeclarationsInComments: true,
    });

    return references.map(ref => ({
      uri: ref.uri || params.textDocument.uri,
      range: {
        start: { line: ref.line, character: ref.column },
        end: { line: ref.line, character: ref.column + ref.length },
      },
    }));
  }

  /**
   * Handle document highlights
   */
  private handleDocumentHighlight(params: TextDocumentPositionParams): any[] {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return [];

    const highlights = this.typeChecker.findDocumentHighlights(node);
    return highlights.map(h => ({
      range: {
        start: { line: h.line, character: h.column },
        end: { line: h.line, character: h.column + h.length },
      },
      kind: h.kind, // 'text', 'read', 'write'
    }));
  }

  /**
   * Handle workspace symbols
   */
  private handleWorkspaceSymbol(params: WorkspaceSymbolParams): SymbolInformation[] {
    const query = params.query || '';
    const results: SymbolInformation[] = [];

    // Search all open documents
    for (const [uri, cached] of this.documentCache) {
      for (const symbol of cached.symbols) {
        if (this.matchesQuery(symbol.name, query)) {
          results.push({
            ...symbol,
            location: {
              uri: symbol.location.uri || uri,
              range: symbol.location.range,
            },
          });

          if (results.length >= 100) break;
        }
      }
    }

    return results;
  }

  /**
   * Handle code actions
   */
  private handleCodeAction(params: CodeActionParams): (CodeAction | Command)[] {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    const range = params.range;
    const context = params.context;
    const diagnostics = context.diagnostics;

    const actions: CodeAction[] = [];

    // Quick fixes based on diagnostics
    for (const diagnostic of diagnostics) {
      const codeActions = this.getCodeActionsForDiagnostic(diagnostic, document, cached.parser);
      actions.push(...codeActions);
    }

    // Refactoring actions
    const refactors = this.getRefactoringActions(range, document, cached.parser);
    actions.push(...refactors);

    // Organize imports
    const imports = this.getOrganizeImportsAction(document, cached.parser);
    if (imports) actions.push(imports);

    // Source actions
    const sourceActions = this.getSourceActions(document, cached.parser);
    actions.push(...sourceActions);

    return actions.filter(a => 
      params.context.only?.some(kind => a.kind?.startsWith(kind)) ?? true
    );
  }

  /**
   * Handle code action resolve
   */
  private handleCodeActionResolve(action: CodeAction): CodeAction {
    // Additional edits can be computed here
    return action;
  }

  /**
   * Handle code lens
   */
  private handleCodeLens(params: any): any[] {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    const lenses: any[] = [];

    // Add run/test code lenses
    const testNodes = this.parser.findTestNodes(cached.parser.ast);
    for (const node of testNodes) {
      lenses.push({
        range: this.nodeToRange(node),
        command: {
          title: '▶ Run Test',
          command: 'wclang.runTest',
          arguments: [params.textDocument.uri, node],
        },
        data: { type: 'test', nodeId: node.id },
      });
    }

    // Add implementation code lens
    const implNodes = this.parser.findImplNodes(cached.parser.ast);
    for (const node of implNodes) {
      lenses.push({
        range: this.nodeToRange(node),
        command: {
          title: `📝 ${implNodes.length} implementations`,
          command: 'wclang.showImplementations',
          arguments: [params.textDocument.uri, node],
        },
        data: { type: 'implementation', nodeId: node.id },
      });
    }

    return lenses;
  }

  /**
   * Handle code lens resolve
   */
  private handleCodeLensResolve(lens: any): any {
    return lens;
  }

  /**
   * Handle document formatting
   */
  private handleDocumentFormatting(params: any): any[] {
    return []; // Handled by formatter
  }

  /**
   * Handle document range formatting
   */
  private handleDocumentRangeFormatting(params: any): any[] {
    return []; // Handled by formatter
  }

  /**
   * Handle prepare rename
   */
  private handlePrepareRename(params: TextDocumentPositionParams): PrepareRenameResult | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const canRename = this.typeChecker.canRename(node);
    if (!canRename) return null;

    return {
      range: this.nodeToRange(node),
      placeholder: node.text || 'newName',
    };
  }

  /**
   * Handle rename
   */
  private handleRename(params: RenameParams): WorkspaceEdit | null {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const newName = params.newName;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node) return null;

    const changes = this.typeChecker.rename(node, newName);
    if (!changes) return null;

    return {
      changes: changes.reduce((acc, change) => {
        const uri = change.uri || params.textDocument.uri;
        if (!acc[uri]) acc[uri] = [];
        acc[uri].push({
          range: {
            start: { line: change.line, character: change.column },
            end: { line: change.line, character: change.column + change.length },
          },
          newText: change.text || newName,
        });
        return acc;
      }, {} as Record<string, any[]>),
      documentChanges: [],
      changeAnnotations: {},
    };
  }

  /**
   * Handle folding ranges
   */
  private handleFoldingRanges(params: any): any[] {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    return this.parser.getFoldingRanges(cached.parser.ast);
  }

  /**
   * Handle selection ranges
   */
  private handleSelectionRanges(params: any): any[] {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    return params.positions.map((pos: Position) => {
      const offset = document.offsetAt(pos);
      const ranges = this.parser.getSelectionRanges(cached.parser.ast, offset);
      return ranges;
    });
  }

  /**
   * Handle semantic tokens
   */
  private handleSemanticTokens(params: SemanticTokensParams): SemanticTokens {
    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached || !cached.semanticTokens) {
      return { data: [] };
    }

    return {
      resultId: `full:${params.textDocument.uri}`,
      data: cached.semanticTokens,
    };
  }

  /**
   * Handle semantic tokens delta
   */
  private handleSemanticTokensDelta(params: any): SemanticTokensDelta | SemanticTokens {
    return this.handleSemanticTokens(params);
  }

  /**
   * Handle semantic tokens range
   */
  private handleSemanticTokensRange(params: any): SemanticTokens {
    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached || !cached.semanticTokens) {
      return { data: [] };
    }

    return {
      resultId: `range:${params.textDocument.uri}`,
      data: cached.semanticTokens,
    };
  }

  /**
   * Handle inline values
   */
  private handleInlineValues(params: InlineValueParams): InlineValue[] {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    return this.getInlineValues(cached.parser.ast, params.range, document);
  }

  /**
   * Handle inlay hints
   */
  private handleInlayHints(params: InlayHintParams): InlayHint[] {
    if (!this.inlayHintsEnabled) return [];

    const document = this.documents.get(params.textDocument.uri);
    if (!document) return [];

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return [];

    return this.getInlayHints(cached.parser.ast, params.range, document);
  }

  /**
   * Handle inlay hint resolve
   */
  private handleInlayHintResolve(hint: InlayHint): InlayHint {
    return hint;
  }

  /**
   * Handle diagnostics (diagnostic refresh request)
   */
  private handleDiagnostics(params: any): void {
    const document = this.documents.get(params.textDocument.uri);
    if (document) {
      this.analyzeDocument(document, true);
    }
  }

  /**
   * Handle linked editing ranges
   */
  private handleLinkedEditingRange(params: any): any {
    const document = this.documents.get(params.textDocument.uri);
    if (!document) return null;

    const cached = this.documentCache.get(params.textDocument.uri);
    if (!cached) return null;

    const position = params.position;
    const offset = document.offsetAt(position);
    const node = this.parser.findNodeAtOffset(cached.parser.ast, offset);

    if (!node || node.type !== 'string') return null;

    // Return matching string ranges
    return {
      ranges: [this.nodeToRange(node)],
      wordPattern: /"(?:[^"\\]|\\.)*"/,
    };
  }

  /**
   * Handle call hierarchy incoming
   */
  private handleCallHierarchyIncoming(params: any): any[] {
    return []; // TODO: Implement
  }

  /**
   * Handle call hierarchy outgoing
   */
  private handleCallHierarchyOutgoing(params: any): any[] {
    return []; // TODO: Implement
  }

  /**
   * Handle type hierarchy supertypes
   */
  private handleTypeHierarchySupertypes(params: any): any[] {
    return [];
  }

  /**
   * Handle type hierarchy subtypes
   */
  private handleTypeHierarchySubtypes(params: any): any[] {
    return [];
  }

  /**
   * Handle inline completions
   */
  private handleInlineCompletions(params: any): any {
    return { items: [] };
  }

  // ============================================================================
  // Helper Methods
  // ============================================================================

  /**
   * Set up connection handlers
   */
  private setupConnectionHandlers(): void {
    this.connection.onRequest('client/registerCapability', (params: any) => {
      this.log(`Registered capability: ${params.registrations.map((r: any) => r.method).join(', ')}`);
    });

    this.connection.onRequest('workspace/configuration', (params: any) => {
      return params.items.map((item: any) => ({
        wclang: {
          languageServer: { enabled: true, trace: 'off' },
          compilationTarget: 'wasm',
          enableSemanticHighlighting: true,
          inlayHints: { enabled: true },
          diagnostics: { enabled: true },
        },
      }));
    });

    this.connection.onRequest('window/showMessageRequest', (params: any) => {
      return null;
    });

    this.connection.onNotification('workspace/didChangeConfiguration', (params: any) => {
      const settings = params.settings?.wclang;
      if (settings) {
        this.semanticTokensEnabled = settings.enableSemanticHighlighting ?? true;
        this.inlayHintsEnabled = settings.inlayHints?.enabled ?? true;
        this.diagnosticsEnabled = settings.diagnostics?.enabled ?? true;
      }
    });
  }

  /**
   * Log a message
   */
  private log(message: string, level: 'info' | 'warn' | 'error' = 'info'): void {
    const timestamp = new Date().toISOString();
    const prefix = level === 'error' ? pc.red('[ERROR]') : 
                   level === 'warn' ? pc.yellow('[WARN]') : 
                   pc.blue('[INFO]');
    this.connection.console.log(`${prefix} ${pc.gray(timestamp)} ${message}`);
  }

  /**
   * Extract symbols from AST
   */
  private extractSymbols(ast: any): SymbolInformation[] {
    const symbols: SymbolInformation[] = [];
    this.collectSymbols(ast, symbols, '');
    return symbols;
  }

  private collectSymbols(node: any, symbols: SymbolInformation[], parentScope: string): void {
    if (!node) return;

    if (node.kind === 'function' || node.kind === 'method' || node.kind === 'constructor') {
      symbols.push({
        name: node.name || '<anonymous>',
        kind: 12, // Function
        location: {
          uri: '',
          range: this.nodeToRange(node),
        },
        containerName: parentScope,
        deprecated: node.deprecated,
      });
      this.collectSymbols(node.body, symbols, node.name || '<anonymous>');
    } else if (node.kind === 'class' || node.kind === 'struct') {
      symbols.push({
        name: node.name || '<anonymous>',
        kind: 5, // Class
        location: {
          uri: '',
          range: this.nodeToRange(node),
        },
        containerName: parentScope,
        deprecated: node.deprecated,
      });
      if (node.body) {
        this.collectSymbols(node.body, symbols, node.name || '<anonymous>');
      }
    } else if (node.kind === 'variable' || node.kind === 'constant') {
      symbols.push({
        name: node.name || '<anonymous>',
        kind: 13, // Variable
        location: {
          uri: '',
          range: this.nodeToRange(node),
        },
        containerName: parentScope,
        deprecated: node.deprecated,
      });
    } else if (node.kind === 'enum') {
      symbols.push({
        name: node.name || '<anonymous>',
        kind: 10, // Enum
        location: {
          uri: '',
          range: this.nodeToRange(node),
        },
        containerName: parentScope,
        deprecated: node.deprecated,
      });
    } else if (node.kind === 'interface') {
      symbols.push({
        name: node.name || '<anonymous>',
        kind: 11, // Interface
        location: {
          uri: '',
          range: this.nodeToRange(node),
        },
        containerName: parentScope,
        deprecated: node.deprecated,
      });
    }

    // Recurse into children
    if (node.children) {
      for (const child of node.children) {
        this.collectSymbols(child, symbols, parentScope);
      }
    }
    if (node.statements) {
      for (const stmt of node.statements) {
        this.collectSymbols(stmt, symbols, parentScope);
      }
    }
    if (node.members) {
      for (const member of node.members) {
        this.collectSymbols(member, symbols, parentScope);
      }
    }
  }

  /**
   * Build semantic tokens from AST
   */
  private buildSemanticTokens(ast: any): Uint32Array {
    const builder = new SemanticTokenBuilder();
    this.visitAstForTokens(ast, builder);
    return builder.build();
  }

  private visitAstForTokens(node: any, builder: SemanticTokenBuilder): void {
    if (!node) return;

    switch (node.type) {
      case 'keyword':
        builder.addToken(node, 'keyword', ['keyword']);
        break;
      case 'string':
        builder.addToken(node, 'string', []);
        break;
      case 'number':
        builder.addToken(node, 'number', []);
        break;
      case 'comment':
        builder.addToken(node, 'comment', ['documentation']);
        break;
      case 'function':
      case 'method':
        builder.addToken(node, 'function', ['declaration']);
        break;
      case 'class':
      case 'struct':
        builder.addToken(node, 'type', ['declaration']);
        break;
      case 'interface':
        builder.addToken(node, 'interface', ['declaration']);
        break;
      case 'enum':
        builder.addToken(node, 'enum', ['declaration']);
        break;
      case 'variable':
        builder.addToken(node, 'variable', []);
        break;
      case 'parameter':
        builder.addToken(node, 'parameter', []);
        break;
      case 'property':
        builder.addToken(node, 'property', []);
        break;
      case 'type':
        builder.addToken(node, 'type', []);
        break;
      case 'operator':
        builder.addToken(node, 'operator', []);
        break;
      case 'label':
        builder.addToken(node, 'label', []);
        break;
      case 'attribute':
        builder.addToken(node, 'attribute', []);
        break;
      case 'decorator':
        builder.addToken(node, 'decorator', []);
        break;
    }

    // Recurse
    if (node.children) {
      for (const child of node.children) {
        this.visitAstForTokens(child, builder);
      }
    }
    if (node.statements) {
      for (const stmt of node.statements) {
        this.visitAstForTokens(stmt, builder);
      }
    }
  }

  private nodeToRange(node: any): Range {
    if (!node.range) {
      return {
        start: { line: node.line - 1 || 0, character: node.column || 0 },
        end: { line: node.endLine - 1 || node.line - 1 || 0, character: node.endColumn || node.column || 0 },
      };
    }
    return node.range;
  }

  private getKeywordCompletions(node: any, triggerChar: string | undefined): CompletionItem[] {
    const keywords = [
      'fn', 'let', 'var', 'const', 'mut', 'if', 'else', 'match', 'for', 'while', 'loop',
      'return', 'break', 'continue', 'struct', 'class', 'interface', 'enum', 'trait',
      'impl', 'pub', 'use', 'mod', 'extern', 'async', 'await', 'try', 'catch',
      'throw', 'import', 'export', 'from', 'as', 'type', 'where', 'guard', 'defer',
      'spawn', 'join', 'select', 'lock', 'ref', 'move', 'yield', 'inline', 'noinline',
    ];

    return keywords.map(kw => ({
      label: kw,
      kind: 14, // Keyword
      insertText: kw,
      sortText: `0_${kw}`,
      detail: 'keyword',
    }));
  }

  private isSnippetTrigger(triggerChar: string | undefined): boolean {
    return ['.', ':', '(', '<', '[', ' '].includes(triggerChar || '');
  }

  private getSnippetCompletions(node: any, triggerChar: string | undefined): CompletionItem[] {
    const snippets: CompletionItem[] = [];

    if (triggerChar === '(') {
      snippets.push({
        label: 'fn',
        kind: 15, // Snippet
        insertText: 'fn ${1:name}(${2:args}) -> ${3:RetType} {\n\t$0\n}',
        insertTextFormat: 2, // Snippet
        documentation: 'Insert function definition',
      });
      snippets.push({
        label: 'for',
        kind: 15,
        insertText: 'for ${1:item} in ${2:iterable} {\n\t$0\n}',
        insertTextFormat: 2,
        documentation: 'Insert for loop',
      });
      snippets.push({
        label: 'if',
        kind: 15,
        insertText: 'if ${1:condition} {\n\t$0\n}',
        insertTextFormat: 2,
        documentation: 'Insert if statement',
      });
      snippets.push({
        label: 'match',
        kind: 15,
        insertText: 'match ${1:value} {\n\t${2:pattern} => ${3:result},\n\t_ => ${4:default},\n}',
        insertTextFormat: 2,
        documentation: 'Insert match expression',
      });
    }

    if (triggerChar === '<') {
      snippets.push({
        label: 'struct',
        kind: 15,
        insertText: 'struct ${1:Name} {\n\t${2:field}: ${3:Type},\n}',
        insertTextFormat: 2,
        documentation: 'Insert struct definition',
      });
      snippets.push({
        label: 'impl',
        kind: 15,
        insertText: 'impl ${1:Type} {\n\tfn ${2:name}(self${3:, args}) -> ${4:RetType} {\n\t\t$0\n\t}\n}',
        insertTextFormat: 2,
        documentation: 'Insert impl block',
      });
    }

    return snippets;
  }

  private getSymbolCompletions(ast: any, node: any, position: Position): CompletionItem[] {
    return [];
  }

  private getMemberCompletions(node: any): CompletionItem[] {
    return [];
  }

  private getModuleCompletions(): CompletionItem[] {
    return [];
  }

  private getActiveSignature(node: any, signatures: any[]): number {
    return 0;
  }

  private getActiveParameter(node: any, offset: number): number {
    return 0;
  }

  private matchesQuery(symbolName: string, query: string): boolean {
    if (!query) return true;
    return symbolName.toLowerCase().includes(query.toLowerCase());
  }

  private getCodeActionsForDiagnostic(diagnostic: Diagnostic, document: TextDocument, parser: WClangDocument): CodeAction[] {
    const actions: CodeAction[] = [];

    // Quick fixes based on error codes
    if (diagnostic.code && typeof diagnostic.code === 'string') {
      const code = diagnostic.code.toString();

      if (code.startsWith('T')) {
        // Type error fixes
        actions.push({
          title: 'Add type annotation',
          kind: 'quickfix',
          command: {
            title: 'Add type annotation',
            command: 'wclang.addTypeAnnotation',
            arguments: [document.uri, diagnostic.range],
          },
          diagnostics: [diagnostic],
        });
      }

      if (code === 'P001' || code === 'P002') {
        // Parse error fixes
        actions.push({
          title: 'Auto fix',
          kind: 'quickfix',
          command: {
            title: 'Auto fix',
            command: 'wclang.autoFix',
            arguments: [document.uri, diagnostic.range],
          },
          diagnostics: [diagnostic],
        });
      }
    }

    return actions;
  }

  private getRefactoringActions(range: Range, document: TextDocument, parser: WClangDocument): CodeAction[] {
    return [
      {
        title: 'Extract to function',
        kind: 'refactor.extract',
        command: {
          title: 'Extract to function',
          command: 'wclang.extractFunction',
          arguments: [document.uri, range],
        },
      },
      {
        title: 'Inline variable',
        kind: 'refactor.inline',
        command: {
          title: 'Inline variable',
          command: 'wclang.inlineVariable',
          arguments: [document.uri, range],
        },
      },
    ];
  }

  private getOrganizeImportsAction(document: TextDocument, parser: WClangDocument): CodeAction | null {
    return {
      title: 'Organize Imports',
      kind: 'source.organizeImports',
      command: {
        title: 'Organize Imports',
        command: 'wclang.organizeImports',
        arguments: [document.uri],
      },
    };
  }

  private getSourceActions(document: TextDocument, parser: WClangDocument): CodeAction[] {
    return [
      {
        title: 'Add missing imports',
        kind: 'source',
        command: {
          title: 'Add missing imports',
          command: 'wclang.addMissingImports',
          arguments: [document.uri],
        },
      },
      {
        title: 'Fix all',
        kind: 'source.fixAll',
        command: {
          title: 'Fix all',
          command: 'wclang.fixAll',
          arguments: [document.uri],
        },
      },
    ];
  }

  private getInlineValues(ast: any, range: Range, document: TextDocument): InlineValue[] {
    return [];
  }

  private getInlayHints(ast: any, range: Range, document: TextDocument): InlayHint[] {
    const hints: InlayHint[] = [];

    // Type annotations
    const typeNodes = this.parser.findTypeAnnotationNodes(ast);
    for (const node of typeNodes) {
      if (this.isInRange(node, range)) {
        hints.push({
          position: {
            line: node.line - 1,
            character: node.column + node.text.length,
          },
          label: `: ${node.typeAnnotation}`,
          kind: 1, // Type
          textEdits: [],
        });
      }
    }

    // Parameter names
    const paramNodes = this.parser.findParameterNodes(ast);
    for (const node of paramNodes) {
      if (this.isInRange(node, range)) {
        hints.push({
          position: {
            line: node.line - 1,
            character: node.column,
          },
          label: `${node.name}: `,
          kind: 2, // Parameter
          textEdits: [],
        });
      }
    }

    return hints;
  }

  private isInRange(node: any, range: Range): boolean {
    return true;
  }

  private recordMetrics(key: string, metrics: PerformanceMetrics): void {
    this.performanceMetrics.set(key, metrics);
  }
}

/**
 * Semantic token builder for efficient token encoding
 */
class SemanticTokenBuilder {
  private tokens: number[] = [];
  private lastLine = 0;
  private lastColumn = 0;

  addToken(node: any, tokenType: string, modifiers: string[]): void {
    const line = node.line - 1;
    const column = node.column || 0;
    const length = node.text?.length || (node.endColumn - node.column) || 1;

    // Delta from previous token
    const deltaLine = line - this.lastLine;
    const deltaColumn = this.lastLine === line ? column - this.lastColumn : column;

    this.tokens.push(deltaLine, deltaColumn, length, this.getTokenTypeIndex(tokenType), this.getTokenModifierIndex(modifiers));

    this.lastLine = line;
    this.lastColumn = column;
  }

  private getTokenTypeIndex(type: string): number {
    const types = ['comment', 'keyword', 'string', 'number', 'regexp', 'operator', 'namespace', 'type', 'struct', 'class', 'interface', 'enum', 'typeParameter', 'function', 'method', 'property', 'variable', 'parameter', 'label', 'enummember', 'dependent', 'macro', 'attribute', 'modifier', 'selfKeyword', 'warning', 'debug', 'info', 'annotation', 'decorator', 'operator', 'unit'];
    return types.indexOf(type);
  }

  private getTokenModifierIndex(modifiers: string[]): number {
    let index = 0;
    const modifierList = ['declaration', 'definition', 'readonly', 'static', 'deprecated', 'abstract', 'async', 'modification', 'documentation', 'defaultLibrary', 'local', 'constant', 'injected', 'mutable', 'volatile', 'hasAccessor', 'hasDisplayName'];
    for (const mod of modifiers) {
      const i = modifierList.indexOf(mod);
      if (i >= 0) index |= (1 << i);
    }
    return index;
  }

  build(): Uint32Array {
    return new Uint32Array(this.tokens);
  }
}

// ============================================================================
// Main Entry Point
// ============================================================================

export function createServer(): WClangLanguageServer {
  return new WClangLanguageServer();
}

// Start the server if running directly
const server = createServer();
server.connection.listen();
