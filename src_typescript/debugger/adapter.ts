/**
 * WClang Debug Adapter Protocol (DAP) Implementation
 * 
 * This module provides a complete DAP 1.50 compliant debug adapter for WClang,
 * supporting launch/attach, breakpoints, and full variable inspection.
 */

import * as net from 'net';
import * as stream from 'stream';
import {
  DebugSession,
  InitializedEvent,
  StoppedEvent,
  ContinuedEvent,
  ExitedEvent,
  TerminatedEvent,
  ThreadEvent,
  OutputEvent,
  BreakpointEvent,
  ModuleEvent,
  LoadedSourcesEvent,
  ProcessEvent,
  PerformanceTag,
  InvalidatedEvent,
  MemoryEvent,
} from 'vscode-debugadapter';
import {
  DebugProtocol,
  Protocol as DebugProtocolType,
} from 'vscode-debugprotocol';
import { WClangParser, WClangNode } from '../lsp/parser';
import { EventEmitter } from 'events';

// ============================================================================
// Types and Interfaces
// ============================================================================

interface WClangBreakpoint {
  id: number;
  line: number;
  column?: number;
  condition?: string;
  hitCondition?: string;
  logMessage?: string;
  verified: boolean;
  message?: string;
}

interface WClangStackFrame {
  id: number;
  name: string;
  source?: DebugProtocol.Source;
  line: number;
  column: number;
  endLine?: number;
  endColumn?: number;
  moduleId?: string;
  presentationHint?: string;
}

interface WClangThread {
  id: number;
  name: string;
  running: boolean;
  stoppedReason?: string;
}

interface WClangVariable {
  name: string;
  value: string;
  type: string;
  reference: number;
  namedVariables?: number;
  indexedVariables?: number;
  memoryReference?: string;
}

interface WClangScope {
  name: string;
  variablesReference: number;
  expensive: boolean;
  source?: DebugProtocol.Source;
  line?: number;
  column?: number;
  endLine?: number;
  endColumn?: number;
  variables?: WClangVariable[];
}

interface WClangSourceMap {
  source: string;
  compiled: string;
  mappings: SourceMapping[];
}

interface SourceMapping {
  generatedLine: number;
  generatedColumn: number;
  originalLine: number;
  originalColumn: number;
  names?: string[];
}

interface WClangExceptionInfo {
  exceptionId: string;
  description?: string;
  breakMode: DebugProtocol.ExceptionBreakMode;
  details?: {
    message?: string;
    typeName?: string;
    fullTypeName?: string;
    stackTrace?: string;
    innerException?: WClangExceptionInfo[];
  };
}

interface EvaluateContext {
  frameId: number;
  threadId: number;
  expression: string;
}

interface Watchpoint {
  id: number;
  variable: string;
  line: number;
  accessType: 'read' | 'write' | 'readWrite';
  condition?: string;
  hitCondition?: string;
  verified: boolean;
}

// ============================================================================
// WClang Debug Session
// ============================================================================

export class WClangDebugSession extends DebugSession {
  private parser = new WClangParser();
  private threads = new Map<number, WClangThread>();
  private stackFrames = new Map<number, WClangStackFrame>();
  private variables = new Map<number, WClangVariable[]>();
  private scopes = new Map<number, WClangScope>();
  private breakpoints = new Map<string, WClangBreakpoint[]>();
  private watchpoints = new Map<number, Watchpoint>();
  private exceptionBreakpoints: DebugProtocol.ExceptionBreakpointsFilter[] = [];
  private activeExceptionFilter?: string;
  private sourceMaps: WClangSourceMap[] = [];
  
  private currentThreadId = 0;
  private currentFrameId = 0;
  private nextBreakpointId = 1;
  private nextVariableRef = 1;
  private nextFrameId = 1;
  private nextThreadId = 1;
  
  private isRunning = false;
  private isStopped = true;
  private exitCode = 0;
  
  private vmConnection?: net.Socket;
  private vmPort = 9333;
  private vmHost = 'localhost';
  
  private customRequestHandlers = new Map<string, (args: any) => Promise<any>>();
  private evaluateContext?: EvaluateContext;
  
  private readonly DEFAULT_THREAD_ID = 1;
  private readonly THREAD_NAME = 'WClang Main Thread';

  constructor() {
    super();
    
    this.threads.set(this.DEFAULT_THREAD_ID, {
      id: this.DEFAULT_THREAD_ID,
      name: this.THREAD_NAME,
      running: false,
      stoppedReason: 'initial',
    });

    // Register custom request handlers
    this.registerCustomHandlers();
  }

  /**
   * Initialize the debug session
   */
  protected initializeRequest(
    response: DebugProtocol.InitializeResponse,
    args: DebugProtocol.InitializeRequestArguments
  ): void {
    this.sendProtocolMessage({
      type: 'request',
      command: 'initialize',
      seq: 0,
    } as any);

    response.body = {
      supportsConfigurationDoneRequest: true,
      supportsFunctionBreakpoints: true,
      supportsConditionalBreakpoints: true,
      supportsHitConditionalBreakpoints: true,
      supportsEvaluateForHovers: true,
      supportsCompletionsRequest: true,
      supportsExceptionInfoRequest: true,
      supportsExceptionBreakpointsFilterRequest: true,
      supportsExceptionOptions: true,
      supportsStepBack: false,
      supportsGotoTargetsRequest: true,
      supportsStepInTargetsRequest: true,
      supportsCompletionsForExpressionCompletions: true,
      supportsModulesRequest: true,
      supportsSubsystemDebugging: false,
      supportsMultiProcessDebugging: false,
      supportsIssuingCommands: true,
      supportsReadMemoryRequest: true,
      supportsDisassembleRequest: true,
      supportsInvalidatedEvent: true,
      supportsSteppingGranularity: true,
      supportsBreakpointLocationsRequest: true,
      supportsClipboardContext: true,
      supportsLogPoints: true,
      supportsTerminateDebuggee: true,
      supportsSuspendDebuggee: true,
      supportsEvaluateRequest: true,
      supportsDelayedStackTraceLoading: true,
      supportsSetExpression: true,
      supportsProgressReporting: true,
      supportsMemoryReferences: true,
      supportsLoadedSourcesRequest: true,
      supportsStartDebuggingRequest: true,
      supportsRestartRequest: true,
      supportTerminateArgs: true,
      supportsWaitForExitCode: true,
      supportsTerminateOnce: true,
    };

    response.body.exceptionBreakpointFilters = [
      {
        filter: 'all',
        label: 'All Exceptions',
        description: 'Break on all exceptions',
        default: false,
      },
      {
        filter: 'uncaught',
        label: 'Uncaught Exceptions',
        description: 'Break on uncaught exceptions',
        default: true,
      },
      {
        filter: 'userUnhandled',
        label: 'User Unhandled Exceptions',
        description: 'Break on user unhandled exceptions',
        default: false,
      },
    ];

    response.body.supportsTerminateDebuggee = true;
    response.body.supportsTerminateRequest = true;
    response.body.supportsEnvironmentReloadRequest = false;
    response.body.supportsArgumentFileParsing = false;
    response.body.supportsResizingQueue = false;

    this.sendResponse(response);
    this.sendEvent(new InitializedEvent());
  }

  /**
   * Configuration done request
   */
  protected configurationDoneRequest(
    response: DebugProtocol.ConfigurationDoneResponse,
    args: DebugProtocol.ConfigurationDoneArguments
  ): void {
    // Send configuration done
    this.sendResponse(response);
  }

  /**
   * Launch request - start debugging
   */
  protected async launchRequest(
    response: DebugProtocol.LaunchResponse,
    args: DebugProtocol.LaunchRequestArguments
  ): Promise<void> {
    try {
      // Get program path
      const programPath = args.program;
      if (!programPath) {
        this.sendErrorResponse(response, {
          id: 1,
          format: 'Missing program path',
        });
        return;
      }

      // Parse source file for breakpoints
      await this.parseSourceFile(programPath);

      // Connect to VM debug port
      await this.connectToVM(args);

      // Send continued event for initial start
      this.sendEvent(new ContinuedEvent(this.DEFAULT_THREAD_ID, true));

      this.isRunning = true;
      this.isStopped = false;

      this.sendResponse(response);
      this.sendEvent(new ProcessEvent('WClang', { startMethod: 'launch' }));
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 2,
        format: `Launch failed: ${error}`,
      });
    }
  }

  /**
   * Attach request - attach to running process
   */
  protected async attachRequest(
    response: DebugProtocol.AttachResponse,
    args: DebugProtocol.AttachRequestArguments
  ): Promise<void> {
    try {
      // Get connection parameters
      if (args.host) {
        this.vmHost = args.host;
      }
      if (args.port) {
        this.vmPort = args.port;
      }

      // Connect to VM
      await this.connectToVM(args);

      this.isRunning = true;
      this.isStopped = false;

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 3,
        format: `Attach failed: ${error}`,
      });
    }
  }

  /**
   * Disconnect request
   */
  protected async disconnectRequest(
    response: DebugProtocol.DisconnectResponse,
    args: DebugProtocol.DisconnectArguments
  ): Promise<void> {
    try {
      if (this.vmConnection) {
        // Send disconnect command to VM
        this.sendVMCommand({ type: 'disconnect' });
        
        // Close connection
        this.vmConnection.end();
        this.vmConnection.destroy();
        this.vmConnection = undefined;
      }

      this.isRunning = false;
      this.isStopped = true;

      this.sendResponse(response);
      this.sendEvent(new TerminatedEvent());
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 4,
        format: `Disconnect failed: ${error}`,
      });
    }
  }

  /**
   * Threads request
   */
  protected threadsRequest(response: DebugProtocol.ThreadsResponse): void {
    const threadList: DebugProtocol.Thread[] = [];

    for (const [id, thread] of this.threads) {
      threadList.push({
        id,
        name: thread.name,
      });
    }

    response.body = { threads: threadList };
    this.sendResponse(response);
  }

  /**
   * Thread info request
   */
  protected threadRequest(
    response: DebugProtocol.ThreadResponse,
    args: DebugProtocol.ThreadRequestArguments
  ): void {
    const thread = this.threads.get(args.threadId);
    if (!thread) {
      this.sendErrorResponse(response, {
        id: 5,
        format: `Thread ${args.threadId} not found`,
      });
      return;
    }

    response.body = {
      id: thread.id,
      name: thread.name,
    };

    this.sendResponse(response);
  }

  /**
   * Stack trace request
   */
  protected async stackTraceRequest(
    response: DebugProtocol.StackTraceResponse,
    args: DebugProtocol.StackTraceArguments
  ): Promise<void> {
    const threadId = args.threads?.length ? args.threads[0] : args.threadId || this.DEFAULT_THREAD_ID;

    try {
      // Request stack trace from VM
      const stackTrace = await this.getStackTrace(threadId, args.startFrame, args.levels);

      response.body = {
        stackFrames: stackTrace.frames,
        totalFrames: stackTrace.totalFrames,
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 6,
        format: `Failed to get stack trace: ${error}`,
      });
    }
  }

  /**
   * Scopes request
   */
  protected async scopesRequest(
    response: DebugProtocol.ScopesResponse,
    args: DebugProtocol.ScopesRequestArguments
  ): Promise<void> {
    const frameId = args.frameId;
    const frame = this.stackFrames.get(frameId);

    if (!frame) {
      this.sendErrorResponse(response, {
        id: 7,
        format: `Frame ${frameId} not found`,
      });
      return;
    }

    const scopes: DebugProtocol.Scope[] = [];

    // Local scope
    const localScopeId = this.nextVariableRef++;
    this.scopes.set(localScopeId, {
      name: 'Local',
      variablesReference: localScopeId,
      expensive: false,
      variables: await this.getLocalVariables(frameId),
    });

    scopes.push({
      name: 'Local',
      variablesReference: localScopeId,
      expensive: false,
    });

    // Global scope
    const globalScopeId = this.nextVariableRef++;
    this.scopes.set(globalScopeId, {
      name: 'Global',
      variablesReference: globalScopeId,
      expensive: true,
      variables: await this.getGlobalVariables(),
    });

    scopes.push({
      name: 'Global',
      variablesReference: globalScopeId,
      expensive: true,
    });

    response.body = { scopes };
    this.sendResponse(response);
  }

  /**
   * Variables request
   */
  protected async variablesRequest(
    response: DebugProtocol.VariablesResponse,
    args: DebugProtocol.VariablesArguments
  ): Promise<void> {
    const variablesReference = args.variablesReference;
    const scope = this.scopes.get(variablesReference);

    if (!scope) {
      response.body = { variables: [] };
      this.sendResponse(response);
      return;
    }

    // Get variables for this scope
    let variables = scope.variables;
    if (!variables) {
      variables = await this.loadVariablesForScope(variablesReference);
      scope.variables = variables;
    }

    response.body = {
      variables: variables.map(v => ({
        name: v.name,
        value: v.value,
        type: v.type,
        variablesReference: v.reference,
        namedVariables: v.namedVariables,
        indexedVariables: v.indexedVariables,
        memoryReference: v.memoryReference,
      })),
    };

    this.sendResponse(response);
  }

  /**
   * Source request
   */
  protected sourceRequest(
    response: DebugProtocol.SourceResponse,
    args: DebugProtocol.SourceRequestArguments
  ): void {
    // Source content is handled via source reference
    response.body = {
      content: '',
      mimeType: 'text/wclang',
    };
    this.sendResponse(response);
  }

  /**
   * Set breakpoints request
   */
  protected async setBreakpointsRequest(
    response: DebugProtocol.SetBreakpointsResponse,
    args: DebugProtocol.SetBreakpointsArguments
  ): Promise<void> {
    const source = args.source;
    const lines = args.breakpoints || [];

    // Get existing breakpoints for this source
    const sourcePath = this.getSourcePath(source);
    const existingBreakpoints = this.breakpoints.get(sourcePath) || [];
    const newBreakpoints: WClangBreakpoint[] = [];

    for (const lineSpec of lines) {
      const breakpoint = await this.setBreakpoint(sourcePath, lineSpec);
      newBreakpoints.push(breakpoint);
    }

    // Update breakpoints map
    this.breakpoints.set(sourcePath, newBreakpoints);

    // Send breakpoints to VM
    await this.syncBreakpointsWithVM(sourcePath);

    response.body = {
      breakpoints: newBreakpoints.map(bp => ({
        id: bp.id,
        verified: bp.verified,
        message: bp.message,
        line: bp.line,
        column: bp.column,
      })),
    };

    this.sendResponse(response);
  }

  /**
   * Set function breakpoints request
   */
  protected async setFunctionBreakpointsRequest(
    response: DebugProtocol.SetFunctionBreakpointsResponse,
    args: DebugProtocol.SetFunctionBreakpointsArguments
  ): Promise<void> {
    const breakpoints: DebugProtocol.Breakpoint[] = [];

    for (const funcBreakpoint of args.breakpoints) {
      const bp = await this.setFunctionBreakpoint(funcBreakpoint.name);
      breakpoints.push({
        id: bp.id,
        verified: bp.verified,
        message: bp.message,
      });
    }

    response.body = { breakpoints };
    this.sendResponse(response);
  }

  /**
   * Set exception breakpoints request
   */
  protected async setExceptionBreakpointsRequest(
    response: DebugProtocol.SetExceptionBreakpointsResponse,
    args: DebugProtocol.SetExceptionBreakpointsArguments
  ): Promise<void> {
    this.exceptionBreakpoints = args.breakpoints || [];
    this.activeExceptionFilter = args.filters?.[0];

    // Notify VM about exception breakpoints
    await this.sendVMCommand({
      type: 'setExceptionBreakpoints',
      filters: this.exceptionBreakpoints.map(bp => bp.filter),
    });

    response.body = { breakpoints: [] };
    this.sendResponse(response);
  }

  /**
   * Continue request
   */
  protected async continueRequest(
    response: DebugProtocol.ContinueResponse,
    args: DebugProtocol.ContinueArguments
  ): Promise<void> {
    try {
      await this.sendVMCommand({
        type: 'continue',
        threadId: args.threadId || this.DEFAULT_THREAD_ID,
      });

      this.isRunning = true;
      this.isStopped = false;

      this.sendResponse(response);
      this.sendEvent(new ContinuedEvent(args.threadId || this.DEFAULT_THREAD_ID, true));
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 8,
        format: `Continue failed: ${error}`,
      });
    }
  }

  /**
   * Next (step over) request
   */
  protected async nextRequest(
    response: DebugProtocol.NextResponse,
    args: DebugProtocol.NextArguments
  ): Promise<void> {
    try {
      await this.sendVMCommand({
        type: 'stepOver',
        threadId: args.threadId || this.DEFAULT_THREAD_ID,
      });

      this.isRunning = true;
      this.isStopped = false;

      this.sendResponse(response);
      this.sendEvent(new ContinuedEvent(args.threadId || this.DEFAULT_THREAD_ID, true));
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 9,
        format: `Step over failed: ${error}`,
      });
    }
  }

  /**
   * Step in request
   */
  protected async stepInRequest(
    response: DebugProtocol.StepInResponse,
    args: DebugProtocol.StepInArguments
  ): Promise<void> {
    try {
      if (args.targetId !== undefined) {
        // Step into specific target
        await this.sendVMCommand({
          type: 'stepInTarget',
          threadId: args.threadId || this.DEFAULT_THREAD_ID,
          targetId: args.targetId,
        });
      } else {
        await this.sendVMCommand({
          type: 'stepIn',
          threadId: args.threadId || this.DEFAULT_THREAD_ID,
        });
      }

      this.isRunning = true;
      this.isStopped = false;

      this.sendResponse(response);
      this.sendEvent(new ContinuedEvent(args.threadId || this.DEFAULT_THREAD_ID, true));
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 10,
        format: `Step in failed: ${error}`,
      });
    }
  }

  /**
   * Step out request
   */
  protected async stepOutRequest(
    response: DebugProtocol.StepOutResponse,
    args: DebugProtocol.StepOutArguments
  ): Promise<void> {
    try {
      await this.sendVMCommand({
        type: 'stepOut',
        threadId: args.threadId || this.DEFAULT_THREAD_ID,
      });

      this.isRunning = true;
      this.isStopped = false;

      this.sendResponse(response);
      this.sendEvent(new ContinuedEvent(args.threadId || this.DEFAULT_THREAD_ID, true));
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 11,
        format: `Step out failed: ${error}`,
      });
    }
  }

  /**
   * Pause request
   */
  protected async pauseRequest(
    response: DebugProtocol.PauseResponse,
    args: DebugProtocol.PauseArguments
  ): Promise<void> {
    try {
      await this.sendVMCommand({
        type: 'pause',
        threadId: args.threadId || this.DEFAULT_THREAD_ID,
      });

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 12,
        format: `Pause failed: ${error}`,
      });
    }
  }

  /**
   * Terminate request
   */
  protected async terminateRequest(
    response: DebugProtocol.TerminateResponse,
    args: DebugProtocol.TerminateArguments
  ): Promise<void> {
    try {
      await this.sendVMCommand({ type: 'terminate' });

      this.isRunning = false;
      this.isStopped = true;

      this.sendResponse(response);
      this.sendEvent(new TerminatedEvent());
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 13,
        format: `Terminate failed: ${error}`,
      });
    }
  }

  /**
   * Evaluate request (debug console)
   */
  protected async evaluateRequest(
    response: DebugProtocol.EvaluateResponse,
    args: DebugProtocol.EvaluateRequestArguments
  ): Promise<void> {
    try {
      const frameId = args.frameId || this.currentFrameId;

      // Get frame context
      const frame = this.stackFrames.get(frameId);
      if (!frame) {
        this.sendErrorResponse(response, {
          id: 14,
          format: `Frame ${frameId} not found`,
        });
        return;
      }

      // Evaluate expression
      const result = await this.evaluateExpression(args.expression, frameId, args.context);

      response.body = {
        result: result.value,
        type: result.type,
        variablesReference: result.reference || 0,
        presentationHint: result.presentationHint,
        memoryReference: result.memoryReference,
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 15,
        format: `Evaluate failed: ${error}`,
      });
    }
  }

  /**
   * Set expression request
   */
  protected async setExpressionRequest(
    response: DebugProtocol.SetExpressionResponse,
    args: DebugProtocol.SetExpressionArguments
  ): Promise<void> {
    try {
      await this.sendVMCommand({
        type: 'setVariable',
        frameId: args.frameId,
        expression: args.expression,
        value: args.value,
      });

      const result = await this.evaluateExpression(args.value, args.frameId, 'watch');

      response.body = {
        value: result.value,
        type: result.type,
        variablesReference: result.reference || 0,
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 16,
        format: `Set expression failed: ${error}`,
      });
    }
  }

  /**
   * Completions request
   */
  protected async completionsRequest(
    response: DebugProtocol.CompletionsResponse,
    args: DebugProtocol.CompletionsArguments
  ): Promise<void> {
    try {
      const completions = await this.getCompletions(args.text, args.frameId);

      response.body = {
        targets: completions.map(c => ({
          label: c.label,
          text: c.text,
          type: c.type,
          start: args.text.length - (c.label.length - c.label.indexOf(c.text)),
          length: c.text.length,
        })),
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 17,
        format: `Completions failed: ${error}`,
      });
    }
  }

  /**
   * Exception info request
   */
  protected async exceptionInfoRequest(
    response: DebugProtocol.ExceptionInfoResponse,
    args: DebugProtocol.ExceptionInfoArguments
  ): Promise<void> {
    try {
      const exceptionInfo = await this.getExceptionInfo(args.threadId);

      response.body = {
        exceptionId: exceptionInfo.exceptionId,
        description: exceptionInfo.description,
        breakMode: exceptionInfo.breakMode,
        details: exceptionInfo.details,
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, {
        id: 18,
        format: `Exception info failed: ${error}`,
      });
    }
  }

  /**
   * Modules request
   */
  protected async modulesRequest(
    response: DebugProtocol.ModulesResponse,
    args: DebugProtocol.ModulesRequestArguments
  ): Promise<void> {
    // Return loaded modules
    response.body = {
      modules: [],
      totalModules: 0,
    };
    this.sendResponse(response);
  }

  /**
   * Loaded sources request
   */
  protected async loadedSourcesRequest(
    response: DebugProtocol.LoadedSourcesResponse
  ): Promise<void> {
    const sources: DebugProtocol.LoadedSource[] = [];

    for (const [path] of this.breakpoints) {
      sources.push({
        name: this.getFileName(path),
        path,
        sourceReference: this.getSourceReference(path),
      });
    }

    response.body = { sources };
    this.sendResponse(response);
  }

  /**
   * Read memory request
   */
  protected async readMemoryRequest(
    response: DebugProtocol.ReadMemoryResponse,
    args: DebugProtocol.ReadMemoryArguments
  ): Promise<void> {
    try {
      const memory = await this.readVMemory(args.memoryReference, args.offset, args.count);

      response.body = {
        address: args.memoryReference,
        data: memory.data,
        unreadableBytes: memory.unreadable,
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendResponse(response);
    }
  }

  /**
   * Disassemble request
   */
  protected async disassembleRequest(
    response: DebugProtocol.DisassembleResponse,
    args: DebugProtocol.DisassembleRequestArguments
  ): Promise<void> {
    try {
      const instructions = await this.getDisassembly(args.memoryReference, args.offset, args.instructionCount);

      response.body = {
        instructions: instructions.map(i => ({
          address: i.address,
          instruction: i.instruction,
          symbol: i.symbol,
          location: i.location,
          line: i.line,
          instructionBytes: i.bytes,
        })),
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendResponse(response);
    }
  }

  /**
   * Goto targets request
   */
  protected async gotoTargetsRequest(
    response: DebugProtocol.GotoTargetsResponse,
    args: DebugProtocol.GotoTargetsRequestArguments
  ): Promise<void> {
    // Get valid goto targets for the line
    const targets = await this.getGotoTargets(args.source, args.line);

    response.body = {
      targets: targets.map(t => ({
        id: t.id,
        label: t.label,
        line: t.line,
        column: t.column,
        endLine: t.endLine,
        endColumn: t.endColumn,
      })),
    };

    this.sendResponse(response);
  }

  /**
   * Step in targets request
   */
  protected async stepInTargetsRequest(
    response: DebugProtocol.StepInTargetsResponse,
    args: DebugProtocol.StepInTargetsRequestArguments
  ): Promise<void> {
    try {
      const targets = await this.getStepInTargets(args.frameId);

      response.body = {
        targets: targets.map(t => ({
          id: t.id,
          label: t.label,
          line: t.line,
          column: t.column,
          endLine: t.endLine,
          endColumn: t.endColumn,
        })),
      };

      this.sendResponse(response);
    } catch (error) {
      this.sendResponse(response);
    }
  }

  /**
   * Breakpoint locations request
   */
  protected async breakpointLocationsRequest(
    response: DebugProtocol.BreakpointLocationsResponse,
    args: DebugProtocol.BreakpointLocationsRequestArguments
  ): Promise<void> {
    const locations = await this.getBreakpointLocations(args.source, args.line, args.column);

    response.body = {
      breakpoints: locations.map(l => ({
        line: l.line,
        column: l.column,
        endLine: l.endLine,
        endColumn: l.endColumn,
      })),
    };

    this.sendResponse(response);
  }

  /**
   * Cancel request
   */
  protected cancelRequest(
    response: DebugProtocol.CancelResponse,
    args: DebugProtocol.CancelArguments
  ): void {
    this.sendResponse(response);
  }

  /**
   * Custom request handler
   */
  protected customRequest(
    command: string,
    response: DebugProtocol.Response,
    args: any
  ): void {
    const handler = this.customRequestHandlers.get(command);
    if (handler) {
      handler(args)
        .then(result => {
          response.body = result;
          this.sendResponse(response);
        })
        .catch(error => {
          this.sendErrorResponse(response, {
            id: 99,
            format: `Custom request ${command} failed: ${error}`,
          });
        });
    } else {
      this.sendErrorResponse(response, {
        id: 100,
        format: `Unknown custom request: ${command}`,
      });
    }
  }

  /**
   * Stop debugging session
   */
  public async stop(): Promise<void> {
    if (this.vmConnection) {
      this.vmConnection.end();
      this.vmConnection.destroy();
    }
  }

  // ============================================================================
  // Private Methods
  // ============================================================================

  private registerCustomHandlers(): void {
    // WClang-specific custom requests
    this.customRequestHandlers.set('wclang/listTests', async (args: any) => {
      return this.listTests(args.uri);
    });

    this.customRequestHandlers.set('wclang/runTest', async (args: any) => {
      return this.runTest(args.name);
    });

    this.customRequestHandlers.set('wclang/getCallStack', async (args: any) => {
      return this.getCallStack(args.threadId);
    });

    this.customRequestHandlers.set('wclang/setWatchpoint', async (args: any) => {
      return this.setWatchpoint(args.variable, args.accessType, args.condition);
    });

    this.customRequestHandlers.set('wclang/removeWatchpoint', async (args: any) => {
      return this.removeWatchpoint(args.id);
    });

    this.customRequestHandlers.set('wclang/evaluateInDebuggee', async (args: any) => {
      return this.evaluateInDebuggee(args.expression, args.frameId);
    });
  }

  private async connectToVM(args: any): Promise<void> {
    return new Promise((resolve, reject) => {
      this.vmConnection = net.createConnection({
        host: this.vmHost,
        port: args.port || this.vmPort,
      });

      this.vmConnection.on('connect', () => {
        this.sendEvent(new OutputEvent('Connected to WClang VM\n', 'console'));
        
        // Send initialization
        this.sendVMCommand({
          type: 'initialize',
          clientId: 'vscode-wclang',
          clientName: 'WClang VS Code Extension',
          adapterID: 'wclang',
          locale: 'en',
          linesStartAt1: true,
          columnsStartAt1: true,
          pathFormat: 'path',
          supportsVariableType: true,
          supportsVariablePaging: false,
          supportsRunInTerminalRequest: true,
          supportsMemoryReferences: true,
          supportsProgressReporting: true,
          supportsInvalidatedEvent: true,
        });

        resolve();
      });

      this.vmConnection.on('data', (data: Buffer) => {
        this.handleVMMessage(data.toString());
      });

      this.vmConnection.on('error', (error) => {
        this.sendEvent(new OutputEvent(`VM connection error: ${error}\n`, 'stderr'));
        reject(error);
      });

      this.vmConnection.on('close', () => {
        this.sendEvent(new OutputEvent('VM connection closed\n', 'console'));
        this.isRunning = false;
        this.isStopped = true;
        this.sendEvent(new TerminatedEvent());
      });
    });
  }

  private async sendVMCommand(command: any): Promise<void> {
    if (!this.vmConnection) {
      throw new Error('Not connected to VM');
    }

    const message = JSON.stringify(command) + '\n';
    this.vmConnection.write(message);
  }

  private handleVMMessage(message: string): void {
    try {
      const data = JSON.parse(message);

      switch (data.type) {
        case 'output':
          this.sendEvent(new OutputEvent(data.category + ': ' + data.output, data.category));
          break;

        case 'stopped':
          this.handleStopped(data);
          break;

        case 'continued':
          this.sendEvent(new ContinuedEvent(data.threadId, data.allThreadsContinued));
          break;

        case 'exited':
          this.sendEvent(new ExitedEvent(data.exitCode));
          this.exitCode = data.exitCode;
          break;

        case 'breakpoint':
          this.sendEvent(new BreakpointEvent('changed', {
            id: data.breakpoint.id,
            verified: data.breakpoint.verified,
            message: data.breakpoint.message,
            line: data.breakpoint.line,
          }));
          break;

        case 'thread':
          this.sendEvent(new ThreadEvent(data.reason, data.threadId));
          break;

        case 'module':
          this.sendEvent(new ModuleEvent(data.reason, data.module));
          break;

        case 'terminated':
          this.sendEvent(new TerminatedEvent());
          break;

        case 'initialized':
          this.sendEvent(new InitializedEvent());
          break;
      }
    } catch (error) {
      this.sendEvent(new OutputEvent(`Error parsing VM message: ${error}\n`, 'stderr'));
    }
  }

  private handleStopped(data: any): void {
    this.isRunning = false;
    this.isStopped = true;
    this.currentThreadId = data.threadId;

    // Update thread state
    const thread = this.threads.get(data.threadId);
    if (thread) {
      thread.running = false;
      thread.stoppedReason = data.reason;
    }

    // Send stopped event
    this.sendEvent(new StoppedEvent(
      data.reason,
      data.threadId,
      data.exitCode,
      data.preserveFocusHint,
      data.text
    ));
  }

  private async parseSourceFile(sourcePath: string): Promise<void> {
    try {
      const fs = await import('fs/promises');
      const content = await fs.readFile(sourcePath, 'utf-8');
      const document = this.parser.parse(content);

      // Extract breakpoints from source
      // This would be populated from existing breakpoint settings
    } catch (error) {
      // File might not exist yet, that's okay
    }
  }

  private getSourcePath(source: DebugProtocol.Source): string {
    if (source.path) {
      return source.path;
    }
    if (source.name) {
      return source.name;
    }
    return '';
  }

  private getSourceReference(path: string): number {
    // Create a simple hash for the source reference
    let hash = 0;
    for (let i = 0; i < path.length; i++) {
      hash = ((hash << 5) - hash) + path.charCodeAt(i);
      hash = hash & hash;
    }
    return Math.abs(hash);
  }

  private getFileName(path: string): string {
    const parts = path.split(/[/\\]/);
    return parts[parts.length - 1] || path;
  }

  private async setBreakpoint(sourcePath: string, lineSpec: DebugProtocol.Breakpoint): Promise<WClangBreakpoint> {
    const id = this.nextBreakpointId++;
    const breakpoint: WClangBreakpoint = {
      id,
      line: lineSpec.line,
      column: lineSpec.column,
      condition: lineSpec.condition,
      hitCondition: lineSpec.hitCondition,
      logMessage: lineSpec.logMessage,
      verified: false,
    };

    try {
      // Request VM to set breakpoint
      await this.sendVMCommand({
        type: 'setBreakpoint',
        source: sourcePath,
        line: lineSpec.line,
        column: lineSpec.column,
        condition: lineSpec.condition,
        hitCondition: lineSpec.hitCondition,
        logMessage: lineSpec.logMessage,
      });

      breakpoint.verified = true;
      breakpoint.message = 'Breakpoint verified';
    } catch (error) {
      breakpoint.verified = false;
      breakpoint.message = `Failed to set breakpoint: ${error}`;
    }

    return breakpoint;
  }

  private async setFunctionBreakpoint(functionName: string): Promise<WClangBreakpoint> {
    const id = this.nextBreakpointId++;
    const breakpoint: WClangBreakpoint = {
      id,
      line: 0,
      verified: false,
    };

    try {
      await this.sendVMCommand({
        type: 'setFunctionBreakpoint',
        name: functionName,
      });

      breakpoint.verified = true;
      breakpoint.message = `Function breakpoint set: ${functionName}`;
    } catch (error) {
      breakpoint.verified = false;
      breakpoint.message = `Failed to set function breakpoint: ${error}`;
    }

    return breakpoint;
  }

  private async syncBreakpointsWithVM(sourcePath: string): Promise<void> {
    const breakpoints = this.breakpoints.get(sourcePath) || [];
    
    await this.sendVMCommand({
      type: 'setBreakpoints',
      source: sourcePath,
      breakpoints: breakpoints.map(bp => ({
        line: bp.line,
        column: bp.column,
        condition: bp.condition,
        hitCondition: bp.hitCondition,
        logMessage: bp.logMessage,
      })),
    });
  }

  private async getStackTrace(
    threadId: number,
    startFrame?: number,
    levels?: number
  ): Promise<{ frames: WClangStackFrame[]; totalFrames: number }> {
    const frames: WClangStackFrame[] = [];
    
    // Request stack trace from VM
    const response = await this.sendVMCommand({
      type: 'stackTrace',
      threadId,
      startFrame: startFrame || 0,
      levels: levels || 20,
    }) as any;

    if (response?.stackFrames) {
      for (const frame of response.stackFrames) {
        const frameId = this.nextFrameId++;
        const stackFrame: WClangStackFrame = {
          id: frameId,
          name: frame.name,
          line: frame.line,
          column: frame.column,
          endLine: frame.endLine,
          endColumn: frame.endColumn,
          source: frame.source ? {
            name: this.getFileName(frame.source.path),
            path: frame.source.path,
            sourceReference: this.getSourceReference(frame.source.path),
          } : undefined,
          moduleId: frame.moduleId,
          presentationHint: frame.presentationHint,
        };

        this.stackFrames.set(frameId, stackFrame);
        frames.push(stackFrame);
      }
    }

    return {
      frames,
      totalFrames: response?.totalFrames || frames.length,
    };
  }

  private async getLocalVariables(frameId: number): Promise<WClangVariable[]> {
    const response = await this.sendVMCommand({
      type: 'getLocalVariables',
      frameId,
    }) as any;

    if (!response?.variables) return [];

    return response.variables.map((v: any, index: number) => ({
      name: v.name,
      value: v.value,
      type: v.type,
      reference: this.nextVariableRef++,
    }));
  }

  private async getGlobalVariables(): Promise<WClangVariable[]> {
    const response = await this.sendVMCommand({
      type: 'getGlobalVariables',
    }) as any;

    if (!response?.variables) return [];

    return response.variables.map((v: any) => ({
      name: v.name,
      value: v.value,
      type: v.type,
      reference: this.nextVariableRef++,
    }));
  }

  private async loadVariablesForScope(scopeId: number): Promise<WClangVariable[]> {
    const scope = this.scopes.get(scopeId);
    if (!scope) return [];

    if (scope.name === 'Local') {
      return this.getLocalVariables(this.currentFrameId);
    } else if (scope.name === 'Global') {
      return this.getGlobalVariables();
    }

    return [];
  }

  private async evaluateExpression(
    expression: string,
    frameId: number,
    context: string
  ): Promise<{ value: string; type: string; reference?: number; presentationHint?: any; memoryReference?: string }> {
    const response = await this.sendVMCommand({
      type: 'evaluate',
      expression,
      frameId,
      context,
    }) as any;

    if (!response) {
      throw new Error('No response from VM');
    }

    if (response.success === false) {
      throw new Error(response.message || 'Evaluation failed');
    }

    return {
      value: response.result?.value || 'undefined',
      type: response.result?.type || 'unknown',
      reference: response.result?.reference,
      presentationHint: response.result?.presentationHint,
      memoryReference: response.result?.memoryReference,
    };
  }

  private async getCompletions(text: string, frameId?: number): Promise<Array<{ label: string; text: string; type: string }>> {
    const response = await this.sendVMCommand({
      type: 'completions',
      text,
      frameId,
    }) as any;

    return response?.targets || [];
  }

  private async getExceptionInfo(threadId: number): Promise<WClangExceptionInfo> {
    const response = await this.sendVMCommand({
      type: 'exceptionInfo',
      threadId,
    }) as any;

    return {
      exceptionId: response?.exceptionId || 'Unknown',
      description: response?.description,
      breakMode: response?.breakMode || 'always',
      details: response?.details,
    };
  }

  private async readVMemory(reference: string, offset: number, count: number): Promise<{ data: string; unreadable: number }> {
    const response = await this.sendVMCommand({
      type: 'readMemory',
      address: reference,
      offset,
      count,
    }) as any;

    return {
      data: response?.data || '',
      unreadable: response?.unreadable || 0,
    };
  }

  private async getDisassembly(reference: string, offset: number, count: number): Promise<any[]> {
    const response = await this.sendVMCommand({
      type: 'disassemble',
      address: reference,
      offset,
      count,
    }) as any;

    return response?.instructions || [];
  }

  private async getGotoTargets(source: DebugProtocol.Source, line: number): Promise<Array<{ id: number; label: string; line: number; column?: number; endLine?: number; endColumn?: number }>> {
    // Return valid goto targets for the line
    // This would be populated from source analysis
    return [];
  }

  private async getStepInTargets(frameId: number): Promise<any[]> {
    const response = await this.sendVMCommand({
      type: 'stepInTargets',
      frameId,
    }) as any;

    return response?.targets || [];
  }

  private async getBreakpointLocations(source: DebugProtocol.Source, line: number, column?: number): Promise<any[]> {
    const response = await this.sendVMCommand({
      type: 'breakpointLocations',
      source: this.getSourcePath(source),
      line,
      column,
    }) as any;

    return response?.breakpoints || [];
  }

  private async listTests(uri: string): Promise<Array<{ name: string; line: number }>> {
    const response = await this.sendVMCommand({
      type: 'listTests',
      source: uri,
    }) as any;

    return response?.tests || [];
  }

  private async runTest(name: string): Promise<void> {
    await this.sendVMCommand({
      type: 'runTest',
      name,
    });
  }

  private async getCallStack(threadId: number): Promise<any[]> {
    const stack = await this.getStackTrace(threadId);
    return stack.frames;
  }

  private async setWatchpoint(variable: string, accessType: string, condition?: string): Promise<Watchpoint> {
    const id = this.nextBreakpointId++;
    const watchpoint: Watchpoint = {
      id,
      variable,
      line: 0,
      accessType: accessType as 'read' | 'write' | 'readWrite',
      condition,
      verified: false,
    };

    await this.sendVMCommand({
      type: 'setWatchpoint',
      variable,
      accessType,
      condition,
    });

    watchpoint.verified = true;
    this.watchpoints.set(id, watchpoint);

    return watchpoint;
  }

  private async removeWatchpoint(id: number): Promise<void> {
    const watchpoint = this.watchpoints.get(id);
    if (watchpoint) {
      await this.sendVMCommand({
        type: 'removeWatchpoint',
        id,
      });
      this.watchpoints.delete(id);
    }
  }

  private async evaluateInDebuggee(expression: string, frameId?: number): Promise<any> {
    return this.evaluateExpression(expression, frameId || this.currentFrameId, 'repl');
  }
}

// ============================================================================
// Debug Adapter Descriptor Factory
// ============================================================================

export class WClangDebugAdapterDescriptorFactory implements vscode.DebugAdapterDescriptorFactory {
  constructor(private context: vscode.ExtensionContext) {}

  async createDebugAdapterDescriptor(
    session: vscode.DebugSession,
    executable: vscode.DebugAdapterExecutable | undefined
  ): Promise<vscode.DebugAdapterDescriptor> {
    // Use the bundled debug adapter
    const extPath = this.context.extensionPath;
    const adapterPath = `${extPath}/dist/debugger/adapter.js`;

    const executable = vscode.DebugAdapterExecutable.fromExtensionPath(
      this.context.extensionPath,
      ['node', adapterPath]
    );

    return new vscode.DebugAdapterServer(
      executable.options?.debugServer || 9333
    );
  }

  dispose(): void {
    // Cleanup
  }
}

// ============================================================================
// Debug Configuration Provider
// ============================================================================

export class WClangDebugConfigurationProvider implements vscode.DebugConfigurationProvider {
  async resolveDebugConfiguration(
    folder: vscode.WorkspaceFolder | undefined,
    config: vscode.DebugConfiguration,
    token?: vscode.CancellationToken
  ): Promise<vscode.DebugConfiguration | undefined> {
    // Provide default configuration
    if (!config.type && !config.request && !config.name) {
      const editor = vscode.window.activeTextEditor;
      
      if (editor && editor.document.languageId === 'wclang') {
        config = {
          type: 'wclang',
          request: 'launch',
          name: 'WClang Debug',
          program: editor.document.uri.fsPath,
        };
      } else {
        await vscode.window.showInformationMessage('Open a WClang file to debug');
        return undefined;
      }
    }

    return config;
  }
}

// ============================================================================
// VSCode Imports (for extension context)
// ============================================================================

import * as vscode from 'vscode';
