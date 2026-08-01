/**
 * WClang VS Code Extension
 * 
 * This module provides the VS Code extension entry point for WClang,
 * integrating the language server, debugger, and other tooling.
 */

import * as vscode from 'vscode';
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
  TransportKind,
  Executable,
  DocumentFilter,
  RevealOutputChannelOn,
} from 'vscode-languageclient/node';
import {
  WClangDebugSession,
  WClangDebugAdapterDescriptorFactory,
  WClangDebugConfigurationProvider,
} from '../debugger/adapter.js';

// ============================================================================
// Extension Constants
// ============================================================================

const LANGUAGE_ID = 'wclang';
const DOCUMENT_SELECTOR: DocumentFilter[] = [
  { scheme: 'file', language: LANGUAGE_ID },
  { scheme: 'untitled', language: LANGUAGE_ID },
];

const CONFIG_PREFIX = 'wclang';
const LSP_COMMAND = 'wclang-lsp';
const DEBUG_TYPE = 'wclang';

// ============================================================================
// Extension State
// ============================================================================

let languageClient: LanguageClient | undefined;
let debugSession: WClangDebugSession | undefined;
let statusBarItem: vscode.StatusBarItem | undefined;
let outputChannel: vscode.OutputChannel | undefined;
let codeLensProvider: vscode.Disposable | undefined;
let inlayHintsProvider: vscode.Disposable | undefined;

// ============================================================================
// Extension Lifecycle
// ============================================================================

/**
 * Called when the extension is activated
 */
export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const startTime = Date.now();
  
  // Create output channel
  outputChannel = vscode.window.createOutputChannel('WClang');
  outputChannel.appendLine(`[${new Date().toISOString()}] WClang extension activating...`);

  try {
    // Register commands
    registerCommands(context);

    // Initialize language client
    await initializeLanguageClient(context);

    // Setup status bar
    setupStatusBar(context);

    // Register code lens provider
    registerCodeLensProvider(context);

    // Register inlay hints provider
    registerInlayHintsProvider(context);

    // Register configuration
    registerConfiguration(context);

    // Register debugger
    registerDebugger(context);

    // Register file decorations
    registerDecorations(context);

    // Register task provider
    registerTaskProvider(context);

    // Register terminal link provider
    registerTerminalLinkProvider(context);

    // Register workspace symbol provider
    registerWorkspaceSymbolProvider(context);

    const elapsed = Date.now() - startTime;
    outputChannel.appendLine(`[${new Date().toISOString()}] WClang extension activated in ${elapsed}ms`);
    
    // Show welcome message for first-time users
    showWelcomeMessage(context);
  } catch (error) {
    outputChannel.appendLine(`[${new Date().toISOString()}] Error activating extension: ${error}`);
    vscode.window.showErrorMessage(`Failed to activate WClang extension: ${error}`);
  }
}

/**
 * Called when the extension is deactivated
 */
export async function deactivate(): Promise<void> {
  outputChannel?.appendLine(`[${new Date().toISOString()}] WClang extension deactivating...`);

  try {
    // Stop language client
    if (languageClient) {
      await languageClient.stop();
      languageClient = undefined;
    }

    // Stop debug session
    if (debugSession) {
      await debugSession.stop();
      debugSession = undefined;
    }

    // Dispose resources
    statusBarItem?.dispose();
    codeLensProvider?.dispose();
    inlayHintsProvider?.dispose();

    outputChannel?.appendLine(`[${new Date().toISOString()}] WClang extension deactivated`);
    outputChannel?.dispose();
  } catch (error) {
    console.error('Error deactivating WClang extension:', error);
  }
}

// ============================================================================
// Language Client Setup
// ============================================================================

async function initializeLanguageClient(context: vscode.ExtensionContext): Promise<void> {
  // Get server path
  const serverPath = getLanguageServerPath();
  const debugPort = getConfig<number>('debug.port', 9333);

  // Create server options
  const serverOptions: ServerOptions = {
    run: {
      command: 'node',
      args: [serverPath, '--debug', debugPort.toString()],
      transport: TransportKind.ipc,
    },
    debug: {
      command: 'node',
      args: [serverPath, '--debug', debugPort.toString()],
      transport: TransportKind.ipc,
      runtime: 'node',
    },
  };

  // Create client options
  const clientOptions: LanguageClientOptions = {
    documentSelector: DOCUMENT_SELECTOR,
    synchronize: {
      configurationSection: CONFIG_PREFIX,
      fileEvents: [
        vscode.workspace.createFileSystemWatcher('**/*.wc'),
        vscode.workspace.createFileSystemWatcher('**/*.wcl'),
      ],
    },
    initializationOptions: {
      capabilities: vscode.languages.protocolVersion,
      workspaceFolders: vscode.workspace.workspaceFolders?.map(f => ({ uri: f.uri.toString(), name: f.name })),
    },
    initializationFailedHandler: (error) => {
      outputChannel?.appendLine(`[${new Date().toISOString()}] Language server initialization failed: ${error}`);
      vscode.window.showErrorMessage(`WClang Language Server failed to initialize: ${error.message}`);
      return false;
    },
    middleware: {
      handleDiagnostics: (uri, diagnostics, next) => {
        // Filter diagnostics based on settings
        const enabled = getConfig<boolean>('diagnostics.enabled', true);
        if (!enabled) {
          return next(uri, []);
        }
        return next(uri, diagnostics);
      },
      provideHover: (document, position, token, next) => {
        // Add custom hover handling
        return next(document, position, token);
      },
      provideCompletionItem: async (document, position, context, token, next) => {
        // Add custom completion handling
        return next(document, position, context, token);
      },
    },
    revealOutputChannelOn: RevealOutputChannelOn.Info,
    errorHandler: {
      error: (error, message, count) => {
        outputChannel?.appendLine(`[${new Date().toISOString()}] Language server error: ${error}, message: ${message}, count: ${count}`);
        if (count > 10) {
          vscode.window.showWarningMessage('WClang Language Server is experiencing issues. Consider restarting it.');
        }
        return { action: 'continue' as const };
      },
      closed: () => {
        outputChannel?.appendLine(`[${new Date().toISOString()}] Language server connection closed`);
        return { action: 'restart' as const, message: 'Connection closed', count: 1 };
      },
    },
  };

  // Create and start client
  languageClient = new LanguageClient(LANGUAGE_ID, 'WClang Language Server', serverOptions, clientOptions);
  
  // Register client disposables
  context.subscriptions.push(languageClient);

  // Start the client
  await languageClient.start();
  
  // Wait for server initialization
  await languageClient.onReady();
  
  outputChannel.appendLine(`[${new Date().toISOString()}] Language server ready`);

  // Setup event handlers
  setupClientEventHandlers();
}

function setupClientEventHandlers(): void {
  if (!languageClient) return;

  // Handle server notifications
  languageClient.onNotification('wclang/status', (params: { message: string; type: 'info' | 'warning' | 'error' }) => {
    updateStatusBar(params.message);
  });

  languageClient.onNotification('wclang/progress', (params: { id: string; message: string; percentage?: number }) => {
    vscode.window.withProgress(
      { location: vscode.ProgressLocation.Window, title: `WClang: ${params.message}` },
      async (progress) => {
        if (params.percentage !== undefined) {
          progress.report({ message: params.message, increment: params.percentage });
        }
        await new Promise(resolve => setTimeout(resolve, 1000));
      }
    );
  });

  languageClient.onNotification('wclang/virtualDocument', (params: { uri: string; content: string }) => {
    // Handle virtual documents (e.g., compiled output preview)
    openVirtualDocument(params.uri, params.content);
  });
}

// ============================================================================
// Command Registration
// ============================================================================

function registerCommands(context: vscode.ExtensionContext): void {
  // Restart language server
  const restartCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.restartServer`, async () => {
    outputChannel?.appendLine('Restarting language server...');
    
    if (languageClient) {
      await languageClient.stop();
    }
    
    await initializeLanguageClient(context);
    vscode.window.showInformationMessage('WClang Language Server restarted');
  });
  context.subscriptions.push(restartCommand);

  // Show type hierarchy
  const typeHierarchyCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.showTypeHierarchy`, async () => {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== LANGUAGE_ID) {
      vscode.window.showInformationMessage('Open a WClang file to show type hierarchy');
      return;
    }

    const position = editor.selection.active;
    const params = {
      textDocument: { uri: editor.document.uri.toString() },
      position: { line: position.line, character: position.character },
    };

    const types = await languageClient?.sendRequest<any[]>('typeHierarchy/supertypes', params);
    if (types && types.length > 0) {
      // Show type hierarchy view
      showTypeHierarchyView(types);
    } else {
      vscode.window.showInformationMessage('No type hierarchy found at cursor');
    }
  });
  context.subscriptions.push(typeHierarchyCommand);

  // Run tests
  const runTestsCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.runTests`, async () => {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== LANGUAGE_ID) {
      vscode.window.showInformationMessage('Open a WClang file to run tests');
      return;
    }

    const uri = editor.document.uri.toString();
    await runTestsInFile(uri);
  });
  context.subscriptions.push(runTestsCommand);

  // Run single test
  const runTestCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.runTest`, async (uri: string, node: any) => {
    await runTest(uri, node);
  });
  context.subscriptions.push(runTestCommand);

  // Add missing imports
  const addImportsCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.addMissingImports`, async () => {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== LANGUAGE_ID) return;

    const params = {
      textDocument: { uri: editor.document.uri.toString() },
      range: {
        start: { line: 0, character: 0 },
        end: { line: editor.document.lineCount, character: 0 },
      },
    };

    const edits = await languageClient?.sendRequest<vscode.WorkspaceEdit>('wclang/addMissingImports', params);
    if (edits && edits.changes) {
      await vscode.workspace.applyEdit(edits);
    }
  });
  context.subscriptions.push(addImportsCommand);

  // Organize imports
  const organizeImportsCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.organizeImports`, async () => {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== LANGUAGE_ID) return;

    await vscode.commands.executeCommand('editor.action.organizeImports');
  });
  context.subscriptions.push(organizeImportsCommand);

  // Auto fix
  const autoFixCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.autoFix`, async (uri: string, range: vscode.Range) => {
    const params = {
      textDocument: { uri },
      range: { start: { line: range.start.line, character: range.start.character }, end: { line: range.end.line, character: range.end.character } },
    };

    const edits = await languageClient?.sendRequest<vscode.WorkspaceEdit>('wclang/autoFix', params);
    if (edits && edits.changes) {
      await vscode.workspace.applyEdit(edits);
    }
  });
  context.subscriptions.push(autoFixCommand);

  // Add type annotation
  const addTypeAnnotationCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.addTypeAnnotation`, async (uri: string, range: vscode.Range) => {
    const params = {
      textDocument: { uri },
      range: { start: { line: range.start.line, character: range.start.character }, end: { line: range.end.line, character: range.end.character } },
    };

    const edits = await languageClient?.sendRequest<vscode.WorkspaceEdit>('wclang/addTypeAnnotation', params);
    if (edits && edits.changes) {
      await vscode.workspace.applyEdit(edits);
    }
  });
  context.subscriptions.push(addTypeAnnotationCommand);

  // Extract function
  const extractFunctionCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.extractFunction`, async (uri: string, range: vscode.Range) => {
    const params = {
      textDocument: { uri },
      range: { start: { line: range.start.line, character: range.start.character }, end: { line: range.end.line, character: range.end.character } },
    };

    const result = await languageClient?.sendRequest<any>('wclang/extractFunction', params);
    if (result?.edit) {
      await vscode.workspace.applyEdit(result.edit);
    }
  });
  context.subscriptions.push(extractFunctionCommand);

  // Inline variable
  const inlineVariableCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.inlineVariable`, async (uri: string, range: vscode.Range) => {
    const params = {
      textDocument: { uri },
      range: { start: { line: range.start.line, character: range.start.character }, end: { line: range.end.line, character: range.end.character } },
    };

    const result = await languageClient?.sendRequest<any>('wclang/inlineVariable', params);
    if (result?.edit) {
      await vscode.workspace.applyEdit(result.edit);
    }
  });
  context.subscriptions.push(inlineVariableCommand);

  // Show implementations
  const showImplsCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.showImplementations`, async (uri: string, node: any) => {
    const params = { textDocument: { uri }, position: { line: node.line, character: node.column } };
    const locations = await languageClient?.sendRequest<vscode.Location[]>('implementation', params);
    
    if (locations && locations.length > 0) {
      await vscode.commands.executeCommand('editor.action.showReferences', vscode.Uri.parse(uri), new vscode.Position(node.line, node.column), locations);
    }
  });
  context.subscriptions.push(showImplsCommand);

  // Compile
  const compileCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.compile`, async () => {
    await compileCurrentFile();
  });
  context.subscriptions.push(compileCommand);

  // Run
  const runCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.run`, async () => {
    await runCurrentFile();
  });
  context.subscriptions.push(runCommand);

  // Debug
  const debugCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.debug`, async () => {
    await debugCurrentFile();
  });
  context.subscriptions.push(debugCommand);

  // Show output
  const showOutputCommand = vscode.commands.registerCommand(`${CONFIG_PREFIX}.showOutput`, () => {
    outputChannel?.show();
  });
  context.subscriptions.push(showOutputCommand);
}

// ============================================================================
// Code Lens Provider
// ============================================================================

function registerCodeLensProvider(context: vscode.ExtensionContext): void {
  codeLensProvider = vscode.languages.registerCodeLensProvider(DOCUMENT_SELECTOR, {
    provideCodeLenses: async (document, token) => {
      if (!languageClient?.isReady()) return [];

      const params = { textDocument: { uri: document.uri.toString() } };
      const lenses = await languageClient.sendRequest<any[]>('codeLens/provider', params, token);

      return lenses.map(lens => {
        const range = new vscode.Range(
          lens.range.start.line,
          lens.range.start.character,
          lens.range.end.line,
          lens.range.end.character
        );

        return new vscode.CodeLens(range, {
          title: lens.command.title,
          command: lens.command.command,
          arguments: lens.command.arguments,
        });
      });
    },
    resolveCodeLens: async (codeLens, token) => {
      const params = { textDocument: codeLens.range, data: codeLens.command?.arguments };
      const resolved = await languageClient?.sendRequest<any>('codeLens/resolve', params, token);
      
      if (resolved) {
        codeLens.command = {
          title: resolved.command?.title || codeLens.command?.title || '',
          command: resolved.command?.command || '',
          arguments: resolved.command?.arguments,
        };
      }
      
      return codeLens;
    },
  });

  context.subscriptions.push(codeLensProvider);
}

// ============================================================================
// Inlay Hints Provider
// ============================================================================

function registerInlayHintsProvider(context: vscode.ExtensionContext): void {
  inlayHintsProvider = vscode.languages.registerInlayHintsProvider(DOCUMENT_SELECTOR, {
    provideInlayHints: async (document, range, token) => {
      const enabled = getConfig<boolean>('inlayHints.enabled', true);
      if (!enabled || !languageClient?.isReady()) return [];

      const params = {
        textDocument: { uri: document.uri.toString() },
        range: {
          start: { line: range.start.line, character: range.start.character },
          end: { line: range.end.line, character: range.end.character },
        },
      };

      const hints = await languageClient.sendRequest<any[]>('inlayHint/provider', params, token);

      return hints.map(hint => {
        const position = new vscode.Position(hint.position.line, hint.position.character);
        return new vscode.InlayHint(
          position,
          hint.label,
          hint.kind === 1 ? vscode.InlayHintKind.Type : vscode.InlayHintKind.Parameter
        );
      });
    },
    resolveInlayHint: async (hint, token) => {
      const resolved = await languageClient?.sendRequest<any>('inlayHint/resolve', { label: hint.label }, token);
      if (resolved) {
        hint.tooltip = resolved.tooltip;
      }
      return hint;
    },
  });

  context.subscriptions.push(inlayHintsProvider);
}

// ============================================================================
// Configuration
// ============================================================================

function registerConfiguration(context: vscode.ExtensionContext): void {
  // Watch for configuration changes
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration(`${CONFIG_PREFIX}.languageServer`)) {
        outputChannel?.appendLine('Language server configuration changed, restarting...');
        vscode.commands.executeCommand(`${CONFIG_PREFIX}.restartServer`);
      }

      if (event.affectsConfiguration(`${CONFIG_PREFIX}.inlayHints`)) {
        // Trigger inlay hints refresh
        vscode.commands.executeCommand('editor.action.inlayHints.refresh');
      }
    })
  );

  // Register configuration listeners
  vscode.workspace.onDidChangeTextDocument(event => {
    if (event.document.languageId === LANGUAGE_ID) {
      const formattingProvider = getConfig<string>('formatting.provider', 'wclang');
      if (formattingProvider === 'wclang' && event.contentChanges.length > 0) {
        // Trigger format on save if configured
      }
    }
  });
}

function getConfig<T>(key: string, defaultValue: T): T {
  const config = vscode.workspace.getConfiguration(CONFIG_PREFIX);
  return config.get<T>(key, defaultValue);
}

// ============================================================================
// Debugger Registration
// ============================================================================

function registerDebugger(context: vscode.ExtensionContext): void {
  // Register debug configuration provider
  const configProvider = new WClangDebugConfigurationProvider();
  context.subscriptions.push(
    vscode.debug.registerDebugConfigurationProvider(DEBUG_TYPE, configProvider)
  );

  // Register debug adapter descriptor factory
  const adapterFactory = new WClangDebugAdapterDescriptorFactory(context);
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory(DEBUG_TYPE, adapterFactory)
  );

  // Register debug adapter tracker factory
  const trackerFactory = new WClangDebugTrackerFactory();
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterTrackerFactory(DEBUG_TYPE, trackerFactory)
  );

  // Register debug completion provider
  context.subscriptions.push(
    vscode.languages.registerCompletionItemProvider(DOCUMENT_SELECTOR, {
      provideCompletionItems: async (document, position, token, context) => {
        if (!vscode.debug.activeDebugSession || vscode.debug.activeDebugSession.type !== DEBUG_TYPE) {
          return [];
        }

        const response = await vscode.debug.activeDebugSession.customRequest('completions', {
          textDocument: { uri: document.uri.toString() },
          position: { line: position.line, character: position.character },
          context: context,
        }, token);

        return (response.items || []).map((item: any) => {
          const completionItem = new vscode.CompletionItem(item.label, item.kind);
          completionItem.detail = item.detail;
          completionItem.documentation = item.documentation;
          completionItem.insertText = item.insertText;
          completionItem.sortText = item.sortText;
          completionItem.filterText = item.filterText;
          completionItem.preselect = item.preselect;
          return completionItem;
        });
      },
    })
  );

  // Handle debug session events
  vscode.debug.onDidStartDebugSession(session => {
    outputChannel?.appendLine(`[${new Date().toISOString()}] Debug session started: ${session.name}`);
    updateStatusBar('Debugging');
  });

  vscode.debug.onDidTerminateDebugSession(session => {
    outputChannel?.appendLine(`[${new Date().toISOString()}] Debug session terminated: ${session.name}`);
    updateStatusBar('');
  });

  vscode.debug.onDidChangeActiveDebugSession(session => {
    if (session) {
      outputChannel?.appendLine(`[${new Date().toISOString()}] Active debug session: ${session.name}`);
    }
  });
}

// ============================================================================
// Decorations
// ============================================================================

function registerDecorations(context: vscode.ExtensionContext): void {
  const deprecatedDecoration = vscode.window.createTextEditorDecorationType({
    textDecoration: 'line-through',
    color: new vscode.ThemeColor('editorWarning.foreground'),
  });

  const errorDecoration = vscode.window.createTextEditorDecorationType({
    backgroundColor: new vscode.ThemeColor('editorWarning.background'),
    border: '1px solid',
    borderColor: new vscode.ThemeColor('editorWarning.border'),
  });

  context.subscriptions.push(deprecatedDecoration, errorDecoration);

  vscode.window.onDidChangeVisibleTextEditors(editors => {
    for (const editor of editors) {
      if (editor.document.languageId === LANGUAGE_ID) {
        updateDecorations(editor, deprecatedDecoration, errorDecoration);
      }
    }
  });

  vscode.workspace.onDidChangeTextDocument(event => {
    if (event.document.languageId === LANGUAGE_ID) {
      const editor = vscode.window.visibleTextEditors.find(e => e.document === event.document);
      if (editor) {
        updateDecorations(editor, deprecatedDecoration, errorDecoration);
      }
    }
  });
}

async function updateDecorations(
  editor: vscode.TextEditor,
  deprecatedDecoration: vscode.TextEditorDecorationType,
  errorDecoration: vscode.TextEditorDecorationType
): Promise<void> {
  const document = editor.document;
  const diagnostics = vscode.languages.getDiagnostics(document.uri);

  const deprecatedRanges: vscode.Range[] = [];
  const errorRanges: vscode.Range[] = [];

  for (const diagnostic of diagnostics) {
    if (diagnostic.source === 'WClang Type Checker' && diagnostic.tags?.includes(vscode.DiagnosticTag.Deprecated)) {
      deprecatedRanges.push(diagnostic.range);
    } else if (diagnostic.severity === vscode.DiagnosticSeverity.Error) {
      errorRanges.push(diagnostic.range);
    }
  }

  editor.setDecorations(deprecatedDecoration, deprecatedRanges);
  editor.setDecorations(errorDecoration, errorRanges);
}

// ============================================================================
// Task Provider
// ============================================================================

function registerTaskProvider(context: vscode.ExtensionContext): void {
  const taskProvider = vscode.tasks.registerTaskProvider('wclang', {
    provideTasks: async (token) => {
      return getBuildTasks();
    },
    resolveTask: async (task, token) => {
      return task;
    },
  });

  context.subscriptions.push(taskProvider);
}

function getBuildTasks(): vscode.Task[] {
  const tasks: vscode.Task[] = [];

  // Build task
  const buildTask = new vscode.Task(
    { type: 'wclang', task: 'build' },
    vscode.TaskScope.Workspace,
    'Build',
    'wclang',
    new vscode.ShellExecution('wc --build'),
    '$wclang'
  );
  buildTask.group = vscode.TaskGroup.Build;
  tasks.push(buildTask);

  // Run task
  const runTask = new vscode.Task(
    { type: 'wclang', task: 'run' },
    vscode.TaskScope.Workspace,
    'Run',
    'wclang',
    new vscode.ShellExecution('wc --run'),
    '$wclang'
  );
  runTask.group = vscode.TaskGroup.Test;
  tasks.push(runTask);

  return tasks;
}

// ============================================================================
// Terminal Link Provider
// ============================================================================

function registerTerminalLinkProvider(context: vscode.ExtensionContext): void {
  const linkProvider = vscode.window.registerTerminalLinkProvider({
    provideTerminalLinks: (context, token) => {
      const links: vscode.TerminalLink[] = [];
      const regex = /([A-Z]:\\[^:]+):(\d+):(\d+)/g;
      let match;

      while ((match = regex.exec(context.text)) !== null) {
        links.push({
          start: match.index,
          length: match[0].length,
          tooltip: 'Go to location',
          data: { file: match[1], line: parseInt(match[2]), column: parseInt(match[3]) },
        });
      }

      return links;
    },
    handleTerminalLink: (link) => {
      const data = link.data as { file: string; line: number; column: number };
      const uri = vscode.Uri.file(data.file);
      vscode.window.showTextDocument(uri, {
        selection: new vscode.Range(data.line - 1, data.column - 1, data.line - 1, data.column),
      });
    },
  });

  context.subscriptions.push(linkProvider);
}

// ============================================================================
// Workspace Symbol Provider
// ============================================================================

function registerWorkspaceSymbolProvider(context: vscode.ExtensionContext): void {
  const symbolProvider = vscode.languages.registerWorkspaceSymbolProvider(DOCUMENT_SELECTOR, {
    provideWorkspaceSymbols: async (query, token) => {
      if (!languageClient?.isReady()) return [];

      const params = { query };
      const symbols = await languageClient.sendRequest<vscode.SymbolInformation[]>('workspace/symbol', params, token);

      return symbols.map(symbol => {
        const location = new vscode.Location(
          vscode.Uri.parse(symbol.location.uri),
          new vscode.Range(
            symbol.location.range.start.line,
            symbol.location.range.start.character,
            symbol.location.range.end.line,
            symbol.location.range.end.character
          )
        );

        const item = new vscode.WorkspaceSymbol(
          symbol.name,
          symbol.kind ? new vscode.SymbolKind(symbol.kind) : vscode.SymbolKind.Function,
          location
        );
        item.detail = symbol.containerName;
        return item;
      });
    },
    resolveWorkspaceSymbol: async (symbol, token) => {
      if (!languageClient?.isReady()) return symbol;

      const params = { symbol: { name: symbol.name, location: { uri: symbol.location.uri.toString(), range: symbol.location.range } } };
      const resolved = await languageClient.sendRequest<vscode.WorkspaceSymbol>('workspaceSymbol/resolve', params, token);

      if (resolved) {
        symbol.detail = resolved.detail;
        symbol.documentation = resolved.documentation;
      }

      return symbol;
    },
  });

  context.subscriptions.push(symbolProvider);
}

// ============================================================================
// Status Bar
// ============================================================================

function setupStatusBar(context: vscode.ExtensionContext): void {
  statusBarItem = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 100);
  statusBarItem.text = 'WClang';
  statusBarItem.tooltip = 'WClang Language Server';
  statusBarItem.command = `${CONFIG_PREFIX}.showOutput`;
  statusBarItem.show();

  context.subscriptions.push(statusBarItem);
}

function updateStatusBar(message: string): void {
  if (statusBarItem) {
    if (message) {
      statusBarItem.text = `WClang: ${message}`;
    } else {
      statusBarItem.text = 'WClang';
    }
  }
}

// ============================================================================
// Helper Functions
// ============================================================================

function getLanguageServerPath(): string {
  const extPath = vscode.extensions.getExtension('wclang.vscode-wclang')?.extensionPath;
  if (!extPath) {
    throw new Error('WClang extension path not found');
  }
  return `${extPath}/dist/lsp/server.js`;
}

function showWelcomeMessage(context: vscode.ExtensionContext): void {
  const shownKey = 'welcomeShown';
  const globalState = context.globalState;
  
  if (!globalState.get(shownKey)) {
    vscode.window.showInformationMessage(
      'Welcome to WClang! Open a .wc file to get started.',
      'Open Documentation"
    ).then(selection => {
      if (selection === 'Open Documentation') {
        vscode.env.openExternal(vscode.Uri.parse('https://docs.wclang.dev'));
      }
    });
    
    globalState.update(shownKey, true);
  }
}

async function openVirtualDocument(uri: string, content: string): Promise<void> {
  const document = await vscode.workspace.openDraft(vscode.Uri.parse(uri), {
    preview: true,
    viewColumn: vscode.ViewColumn.Beside,
  });
  
  const edit = new vscode.WorkspaceEdit();
  edit.replace(
    document.uri,
    new vscode.Range(0, 0, document.lineCount, 0),
    content
  );
  await vscode.workspace.applyEdit(edit);
}

async function runTestsInFile(uri: string): Promise<void> {
  const params = { textDocument: { uri } };
  const tests = await languageClient?.sendRequest<any[]>('wclang/listTests', params);
  
  if (!tests || tests.length === 0) {
    vscode.window.showInformationMessage('No tests found in file');
    return;
  }

  // Run all tests
  await vscode.debug.startDebugging(undefined, {
    type: DEBUG_TYPE,
    name: 'Run Tests',
    request: 'launch',
    program: uri,
    tests: tests.map(t => t.name),
  });
}

async function runTest(uri: string, node: any): Promise<void> {
  await vscode.debug.startDebugging(undefined, {
    type: DEBUG_TYPE,
    name: 'Run Test',
    request: 'launch',
    program: uri,
    test: node.name,
  });
}

async function compileCurrentFile(): Promise<void> {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== LANGUAGE_ID) return;

  const uri = editor.document.uri.toString();
  const outputChannel = getOutputChannel();
  
  outputChannel.appendLine(`[${new Date().toISOString()}] Compiling ${uri}...`);
  
  try {
    const result = await languageClient?.sendRequest<any>('wclang/compile', { textDocument: { uri } });
    
    if (result?.success) {
      outputChannel.appendLine(`[${new Date().toISOString()}] Compilation successful`);
      vscode.window.showInformationMessage('Compilation successful');
    } else {
      outputChannel.appendLine(`[${new Date().toISOString()}] Compilation failed: ${result?.error}`);
      vscode.window.showErrorMessage(`Compilation failed: ${result?.error}`);
    }
  } catch (error) {
    outputChannel.appendLine(`[${new Date().toISOString()}] Compilation error: ${error}`);
    vscode.window.showErrorMessage(`Compilation error: ${error}`);
  }
}

async function runCurrentFile(): Promise<void> {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== LANGUAGE_ID) return;

  const uri = editor.document.uri.toString();
  
  await vscode.debug.startDebugging(undefined, {
    type: DEBUG_TYPE,
    name: 'Run',
    request: 'launch',
    program: uri,
  });
}

async function debugCurrentFile(): Promise<void> {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== LANGUAGE_ID) return;

  const uri = editor.document.uri.toString();
  
  await vscode.debug.startDebugging(undefined, {
    type: DEBUG_TYPE,
    name: 'Debug',
    request: 'launch',
    program: uri,
    stopOnEntry: true,
  });
}

function getOutputChannel(): vscode.OutputChannel {
  if (!outputChannel) {
    outputChannel = vscode.window.createOutputChannel('WClang');
  }
  return outputChannel;
}

function showTypeHierarchyView(types: any[]): void {
  const items = types.map(type => {
    const label = type.name || 'Unknown';
    const detail = type.detail || '';
    return { label, detail, type };
  });

  vscode.window.showQuickPick(items, { placeHolder: 'Select a type' }).then(selected => {
    if (selected) {
      const location = selected.type.location;
      if (location) {
        vscode.window.showTextDocument(
          vscode.Uri.parse(location.uri),
          { selection: new vscode.Range(
            location.range.start.line,
            location.range.start.character,
            location.range.end.line,
            location.range.end.character
          )}
        );
      }
    }
  });
}

// ============================================================================
// Debug Tracker Factory
// ============================================================================

class WClangDebugTrackerFactory implements vscode.DebugAdapterTrackerFactory {
  createDebugAdapterTracker(session: vscode.DebugSession): vscode.ProviderResult<vscode.DebugAdapterTracker> {
    return {
      onWillStartSession: () => {
        outputChannel?.appendLine(`[${new Date().toISOString()}] Debug adapter starting: ${session.id}`);
      },
      onWillStopSession: () => {
        outputChannel?.appendLine(`[${new Date().toISOString()}] Debug adapter stopping: ${session.id}`);
      },
      onError: (error: Error) => {
        outputChannel?.appendLine(`[${new Date().toISOString()}] Debug adapter error: ${error.message}`);
      },
      onWillReceiveMessage: (message: any) => {
        if (message.command === 'initialize') {
          outputChannel?.appendLine(`[${new Date().toISOString()}] Debug: initialize request`);
        }
      },
      onDidSendMessage: (message: any) => {
        if (message.type === 'response' && message.command) {
          outputChannel?.appendLine(`[${new Date().toISOString()}] Debug: ${message.command} response (${message.success ? 'ok' : 'error'})`);
        }
      },
    };
  }
}
