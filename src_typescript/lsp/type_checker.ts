/**
 * WClang LSP Type Checker
 * 
 * This module provides type checking and symbol resolution for WClang,
 * supporting LSP features like hover, completion, and diagnostics.
 */

import { WClangNode, WClangDocument } from './parser.js';

// ============================================================================
// Type Definitions
// ============================================================================

export type WClangType =
  | PrimitiveType
  | ArrayType
  | TupleType
  | ObjectType
  | FunctionType
  | GenericType
  | UnionType
  | IntersectionType
  | TypeReference
  | OptionalType
  | NeverType
  | AnyType
  | VoidType
  | NeverType
  | DynamicType;

export interface PrimitiveType {
  kind: 'primitive';
  name: 'i8' | 'i16' | 'i32' | 'i64' | 'u8' | 'u16' | 'u32' | 'u64' | 'f32' | 'f64' | 'bool' | 'string' | 'char' | 'void' | 'nil' | 'int' | 'float';
}

export interface ArrayType {
  kind: 'array';
  elementType: WClangType;
  length?: number;
}

export interface TupleType {
  kind: 'tuple';
  elements: Array<{ name?: string; type: WClangType }>;
}

export interface ObjectType {
  kind: 'object';
  properties: Map<string, WClangType>;
  callSignature?: FunctionType;
  indexSignature?: { keyType: WClangType; valueType: WClangType };
}

export interface FunctionType {
  kind: 'function';
  parameters: Array<{ name: string; type: WClangType; optional: boolean }>;
  returnType: WClangType;
  genericParameters?: Array<{ name: string; extends?: WClangType }>;
}

export interface GenericType {
  kind: 'generic';
  name: string;
  arguments: WClangType[];
}

export interface UnionType {
  kind: 'union';
  types: WClangType[];
}

export interface IntersectionType {
  kind: 'intersection';
  types: WClangType[];
}

export interface TypeReference {
  kind: 'typeReference';
  name: string;
  uri?: string;
  symbolId?: string;
}

export interface OptionalType {
  kind: 'optional';
  type: WClangType;
}

export interface AnyType {
  kind: 'any';
}

export interface VoidType {
  kind: 'void';
}

export interface NeverType {
  kind: 'never';
}

export interface DynamicType {
  kind: 'dynamic';
}

// ============================================================================
// Type Error
// ============================================================================

export interface TypeError {
  code: string;
  message: string;
  line: number;
  column: number;
  length: number;
  severity: 'error' | 'warning';
  type?: string;
  codeUrl?: string;
}

export interface SymbolInfo {
  name: string;
  kind?: string;
  type: string;
  uri?: string;
  line: number;
  column: number;
  length: number;
  detail?: string;
  documentation?: string;
  deprecated?: boolean;
  accessibility?: 'public' | 'private' | 'protected';
  parameters?: Array<{ name: string; type: string; documentation?: string }>;
  signature?: string;
}

export interface SignatureInfo {
  label: string;
  documentation?: string;
  parameters: Array<{ label: string; documentation?: string }>;
}

export interface ReferenceLocation {
  uri?: string;
  line: number;
  column: number;
  length: number;
  kind?: 'reference' | 'definition' | 'declaration' | 'typeDefinition';
}

export interface HighlightLocation {
  line: number;
  column: number;
  length: number;
  kind: 'text' | 'read' | 'write';
}

// ============================================================================
// Symbol Table Entry
// ============================================================================

interface SymbolEntry {
  name: string;
  type: WClangType;
  node: WClangNode;
  scope: Scope;
  uri?: string;
  exported: boolean;
  deprecated: boolean;
  documentation?: string;
  accessibility?: 'public' | 'private' | 'protected';
}

interface Scope {
  name: string;
  parent?: Scope;
  symbols: Map<string, SymbolEntry>;
  startLine: number;
  endLine: number;
}

interface TypeAlias {
  name: string;
  type: WClangType;
  node: WClangNode;
}

interface ClassInfo {
  name: string;
  type: ObjectType;
  node: WClangNode;
  superTypes: TypeReference[];
  members: Map<string, SymbolEntry>;
  staticMembers: Map<string, SymbolEntry>;
  methods: Map<string, FunctionType>;
  properties: Map<string, WClangType>;
  constructor?: FunctionType;
}

interface FunctionInfo {
  name: string;
  type: FunctionType;
  node: WClangNode;
  capturedVariables: Set<string>;
  isGenerator: boolean;
  isAsync: boolean;
}

interface EnumMember {
  name: string;
  value: number | string;
  node: WClangNode;
}

// ============================================================================
// Type Checker
// ============================================================================

export class TypeChecker {
  private document: WClangDocument | null = null;
  private source: string = '';
  private errors: TypeError[] = [];
  private warnings: TypeError[] = [];

  // Symbol tables
  private globalScope: Scope;
  private currentScope: Scope;
  private typeAliases: Map<string, TypeAlias> = new Map();
  private classes: Map<string, ClassInfo> = new Map();
  private functions: Map<string, FunctionInfo> = new Map();
  private enums: Map<string, Map<string, EnumMember>> = new Map();
  private traits: Map<string, ObjectType> = new Map();

  // References
  private symbolReferences: Map<string, ReferenceLocation[]> = new Map();
  private nodeToSymbol: Map<string, SymbolEntry> = new Map();

  // Built-in types
  private readonly primitiveTypes = new Map<string, PrimitiveType>([
    ['i8', { kind: 'primitive', name: 'i8' }],
    ['i16', { kind: 'primitive', name: 'i16' }],
    ['i32', { kind: 'primitive', name: 'i32' }],
    ['i64', { kind: 'primitive', name: 'i64' }],
    ['u8', { kind: 'primitive', name: 'u8' }],
    ['u16', { kind: 'primitive', name: 'u16' }],
    ['u32', { kind: 'primitive', name: 'u32' }],
    ['u64', { kind: 'primitive', name: 'u64' }],
    ['f32', { kind: 'primitive', name: 'f32' }],
    ['f64', { kind: 'primitive', name: 'f64' }],
    ['float', { kind: 'primitive', name: 'float' }],
    ['int', { kind: 'primitive', name: 'int' }],
    ['bool', { kind: 'primitive', name: 'bool' }],
    ['string', { kind: 'primitive', name: 'string' }],
    ['char', { kind: 'primitive', name: 'char' }],
    ['void', { kind: 'primitive', name: 'void' }],
    ['nil', { kind: 'primitive', name: 'nil' }],
  ]);

  // Error codes
  private readonly errorCodes = {
    // Type inference errors
    T001: 'Cannot infer type',
    T002: 'Type annotation required',
    T003: 'Implicit any type',
    
    // Type mismatch errors
    T010: 'Type mismatch',
    T011: 'Expected type',
    T012: 'Got type',
    T013: 'Cannot assign to',
    
    // Operator errors
    T020: 'Invalid operand type',
    T021: 'Cannot apply operator',
    
    // Member access errors
    T030: 'Property does not exist',
    T031: 'Method does not exist',
    T032: 'Cannot access property',
    
    // Function errors
    T040: 'Missing argument',
    T041: 'Too many arguments',
    T042: 'Argument type mismatch',
    T043: 'Return type mismatch',
    
    // Declaration errors
    T050: 'Duplicate declaration',
    T051: 'Unknown type',
    T052: 'Undefined symbol',
    
    // Other errors
    T060: 'Invalid operation',
    T061: 'Null reference',
    T062: 'Division by zero',
  };

  constructor() {
    // Initialize global scope
    this.globalScope = this.createScope('global');
    this.currentScope = this.globalScope;

    // Add built-in types to global scope
    for (const [name, type] of this.primitiveTypes) {
      this.currentScope.symbols.set(name, {
        name,
        type,
        node: { id: '', type: 'typeReference', line: 0, column: 0, endLine: 0, endColumn: 0, offset: 0, length: 0 } as WClangNode,
        scope: this.globalScope,
        exported: true,
        deprecated: false,
      });
    }
  }

  /**
   * Check a document for type errors
   */
  check(document: WClangDocument, source: string): TypeError[] {
    const startTime = Date.now();
    
    this.document = document;
    this.source = source;
    this.errors = [];
    this.warnings = [];

    // Build symbol table
    this.buildSymbolTable(document.ast);

    // Type check
    this.typeCheckNode(document.ast);

    const allErrors = [...this.errors, ...this.warnings];
    
    return allErrors;
  }

  /**
   * Get the type of a node (for hover/completion)
   */
  getType(node: WClangNode): string | null {
    const symbol = this.nodeToSymbol.get(node.id);
    if (symbol) {
      return this.typeToString(symbol.type);
    }

    // Infer from node type
    switch (node.type) {
      case 'string':
        return 'string';
      case 'number':
        return 'int';
      case 'boolean':
        return 'bool';
      case 'identifier':
        return this.inferIdentifierType(node);
      case 'functionCall':
      case 'methodCall':
        return this.inferCallType(node);
      case 'lambda':
        return this.inferLambdaType(node);
      case 'array':
        return 'array';
      case 'object':
        return 'object';
      default:
        return node.typeAnnotation || null;
    }
  }

  /**
   * Get symbol information
   */
  getSymbolInfo(symbolId: string): SymbolInfo | null {
    const entry = this.nodeToSymbol.get(symbolId);
    if (!entry) return null;

    return {
      name: entry.name,
      kind: this.getKindFromType(entry.type),
      type: this.typeToString(entry.type),
      uri: entry.uri,
      line: entry.node.line,
      column: entry.node.column,
      length: entry.node.length,
      documentation: entry.documentation,
      deprecated: entry.deprecated,
      accessibility: entry.accessibility,
    };
  }

  /**
   * Resolve symbol at node
   */
  resolveSymbol(node: WClangNode): SymbolInfo | null {
    const symbol = this.nodeToSymbol.get(node.id);
    if (symbol) {
      return {
        name: symbol.name,
        type: this.typeToString(symbol.type),
        documentation: symbol.documentation,
        deprecated: symbol.deprecated,
        detail: this.getTypeDetail(symbol.type),
      };
    }

    // Try to resolve by name
    const name = node.name || node.text;
    if (name) {
      const resolved = this.lookupSymbol(name);
      if (resolved) {
        return {
          name: resolved.name,
          type: this.typeToString(resolved.type),
          line: resolved.node.line,
          column: resolved.node.column,
          length: resolved.node.length,
        };
      }
    }

    return null;
  }

  /**
   * Get definition location
   */
  getDefinition(node: WClangNode): ReferenceLocation | null {
    const symbol = this.nodeToSymbol.get(node.id);
    if (symbol) {
      return {
        uri: symbol.uri,
        line: symbol.node.line,
        column: symbol.node.column,
        length: symbol.node.length,
        kind: 'definition',
      };
    }

    const name = node.name || node.text;
    if (name) {
      const resolved = this.lookupSymbol(name);
      if (resolved) {
        return {
          uri: resolved.uri,
          line: resolved.node.line,
          column: resolved.node.column,
          length: resolved.node.length,
          kind: 'definition',
        };
      }
    }

    return null;
  }

  /**
   * Get type definition location
   */
  getTypeDefinition(node: WClangNode): ReferenceLocation | null {
    const symbol = this.nodeToSymbol.get(node.id);
    if (symbol) {
      const typeStr = this.typeToString(symbol.type);
      const typeSymbol = this.lookupSymbol(typeStr);
      if (typeSymbol) {
        return {
          uri: typeSymbol.uri,
          line: typeSymbol.node.line,
          column: typeSymbol.node.column,
          length: typeSymbol.node.length,
          kind: 'typeDefinition',
        };
      }
    }

    return null;
  }

  /**
   * Get declaration location
   */
  getDeclaration(node: WClangNode): ReferenceLocation | null {
    // For now, same as definition
    return this.getDefinition(node);
  }

  /**
   * Find all references to a symbol
   */
  findReferences(node: WClangNode, options?: { includeDeclaration?: boolean; excludeDeclarationsInStrings?: boolean; excludeDeclarationsInComments?: boolean }): ReferenceLocation[] {
    const symbol = this.nodeToSymbol.get(node.id);
    const symbolName = symbol?.name || node.name || node.text;

    if (!symbolName) return [];

    const references = this.symbolReferences.get(symbolName) || [];

    // Filter based on options
    let result = references;
    if (!options?.includeDeclaration) {
      result = result.filter(r => r.kind !== 'definition');
    }

    return result;
  }

  /**
   * Find document highlights
   */
  findDocumentHighlights(node: WClangNode): HighlightLocation[] {
    const symbol = this.nodeToSymbol.get(node.id);
    const symbolName = symbol?.name || node.name || node.text;

    if (!symbolName) return [];

    const references = this.symbolReferences.get(symbolName) || [];

    return references.map(ref => ({
      line: ref.line,
      column: ref.column,
      length: ref.length,
      kind: ref.kind === 'definition' || ref.kind === 'declaration' ? 'text' : 'read',
    }));
  }

  /**
   * Check if a node can be renamed
   */
  canRename(node: WClangNode): boolean {
    const symbol = this.nodeToSymbol.get(node.id);
    if (symbol) return true;

    const name = node.name || node.text;
    if (name && this.lookupSymbol(name)) return true;

    return false;
  }

  /**
   * Rename a symbol across the document
   */
  rename(node: WClangNode, newName: string): ReferenceLocation[] | null {
    const symbol = this.nodeToSymbol.get(node.id);
    const symbolName = symbol?.name || node.name || node.text;

    if (!symbolName) return null;

    const references = this.symbolReferences.get(symbolName) || [];

    // Add references with the new name
    return references.map(ref => ({
      ...ref,
      text: newName,
    }));
  }

  /**
   * Get signatures for function call
   */
  getSignatures(node: WClangNode): SignatureInfo[] {
    const signatures: SignatureInfo[] = [];

    // Find the function being called
    if (node.type === 'functionCall' || node.type === 'methodCall') {
      const funcName = node.name || this.getText(node);
      const funcInfo = this.functions.get(funcName);

      if (funcInfo) {
        signatures.push(this.functionTypeToSignature(funcInfo.type, funcName));
      }

      // Check for method calls on types
      const classInfo = this.classes.get(node.name || '');
      if (classInfo) {
        for (const [name, method] of classInfo.methods) {
          signatures.push(this.functionTypeToSignature(method, name));
        }
      }
    }

    return signatures;
  }

  // ============================================================================
  // Private Methods
  // ============================================================================

  private createScope(name: string, parent?: Scope): Scope {
    return {
      name,
      parent,
      symbols: new Map(),
      startLine: 0,
      endLine: Number.MAX_SAFE_INTEGER,
    };
  }

  private enterScope(scope: Scope): void {
    this.currentScope = scope;
  }

  private exitScope(): void {
    if (this.currentScope.parent) {
      this.currentScope = this.currentScope.parent;
    }
  }

  private declareSymbol(name: string, type: WClangType, node: WClangNode, options?: { exported?: boolean; documentation?: string; accessibility?: 'public' | 'private' | 'protected' }): void {
    // Check for duplicate
    const existing = this.lookupSymbol(name);
    if (existing) {
      this.errors.push({
        code: 'T050',
        message: `Duplicate declaration: ${name}`,
        line: node.line,
        column: node.column,
        length: node.length || 10,
        severity: 'error',
        codeUrl: 'https://docs.wclang.dev/errors/T050',
      });
      return;
    }

    const entry: SymbolEntry = {
      name,
      type,
      node,
      scope: this.currentScope,
      exported: options?.exported ?? false,
      deprecated: node.deprecated ?? false,
      documentation: options?.documentation,
      accessibility: options?.accessibility,
    };

    this.currentScope.symbols.set(name, entry);
    this.nodeToSymbol.set(node.id, entry);

    // Track references
    if (!this.symbolReferences.has(name)) {
      this.symbolReferences.set(name, []);
    }
    this.symbolReferences.get(name)!.push({
      line: node.line,
      column: node.column,
      length: node.length || name.length,
      kind: 'declaration',
    });
  }

  private lookupSymbol(name: string): SymbolEntry | undefined {
    let scope: Scope | undefined = this.currentScope;
    while (scope) {
      const symbol = scope.symbols.get(name);
      if (symbol) return symbol;
      scope = scope.parent;
    }
    return undefined;
  }

  private recordReference(node: WClangNode, name: string, kind: 'reference' | 'definition' | 'declaration' | 'typeDefinition' = 'reference'): void {
    if (!this.symbolReferences.has(name)) {
      this.symbolReferences.set(name, []);
    }

    const refs = this.symbolReferences.get(name)!;
    
    // Avoid duplicate references at the same location
    const exists = refs.some(r => r.line === node.line && r.column === node.column);
    if (!exists) {
      refs.push({
        line: node.line,
        column: node.column,
        length: node.length || name.length,
        kind,
      });
    }
  }

  private buildSymbolTable(node: WClangNode): void {
    if (!node) return;

    switch (node.type) {
      case 'function':
      case 'method':
        this.declareFunction(node);
        break;
      case 'class':
      case 'struct':
        this.declareClass(node);
        break;
      case 'interface':
        this.declareInterface(node);
        break;
      case 'enum':
        this.declareEnum(node);
        break;
      case 'trait':
        this.declareTrait(node);
        break;
      case 'impl':
        this.declareImpl(node);
        break;
      case 'typeAlias':
        this.declareTypeAlias(node);
        break;
      case 'constant':
      case 'variable':
        this.declareVariable(node);
        break;
      case 'parameter':
        this.declareParameter(node);
        break;
      case 'property':
      case 'field':
        this.declareProperty(node);
        break;
      case 'import':
        this.processImport(node);
        break;
    }

    // Recurse
    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.buildSymbolTable(child);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
    visitChildren((node as any).parameters);
  }

  private declareFunction(node: WClangNode): void {
    const name = node.name || '<anonymous>';
    const params = this.extractParameters(node);
    const returnType = this.parseTypeAnnotation(node.typeAnnotation) || { kind: 'void' as const };

    const funcType: FunctionType = {
      kind: 'function',
      parameters: params,
      returnType,
    };

    const funcInfo: FunctionInfo = {
      name,
      type: funcType,
      node,
      capturedVariables: new Set(),
      isGenerator: false,
      isAsync: node.async ?? false,
    };

    this.functions.set(name, funcInfo);
    this.declareSymbol(name, funcType, node, { exported: node.modifiers?.includes('pub') });
  }

  private declareClass(node: WClangNode): void {
    const name = node.name || 'AnonymousClass';

    const classInfo: ClassInfo = {
      name,
      type: { kind: 'object', properties: new Map() },
      node,
      superTypes: [],
      members: new Map(),
      staticMembers: new Map(),
      methods: new Map(),
      properties: new Map(),
    };

    // Process members
    const members = (node as any).members as WClangNode[] | undefined;
    if (members) {
      for (const member of members) {
        if (member.type === 'function' || member.type === 'method') {
          const methodType = this.extractMethodType(member);
          classInfo.methods.set(member.name || '', methodType);
          classInfo.members.set(member.name || '', {
            name: member.name || '',
            type: methodType,
            node: member,
            scope: this.currentScope,
            exported: member.modifiers?.includes('pub') ?? true,
            deprecated: member.deprecated ?? false,
          });
        } else if (member.type === 'property' || member.type === 'field') {
          const propType = this.parseTypeAnnotation(member.typeAnnotation) || { kind: 'any' as const };
          classInfo.properties.set(member.name || '', propType);
        }
      }
    }

    classInfo.type = {
      kind: 'object',
      properties: classInfo.properties,
      callSignature: classInfo.methods.get('<init>') as FunctionType,
    };

    this.classes.set(name, classInfo);
    this.declareSymbol(name, classInfo.type, node);
  }

  private declareInterface(node: WClangNode): void {
    const name = node.name || 'AnonymousInterface';
    const interfaceType: ObjectType = { kind: 'object', properties: new Map() };

    const members = (node as any).members as WClangNode[] | undefined;
    if (members) {
      for (const member of members) {
        if (member.type === 'function' || member.type === 'method') {
          const methodType = this.extractMethodType(member);
          interfaceType.properties.set(member.name || '', methodType);
        } else if (member.type === 'property' || member.type === 'field') {
          const propType = this.parseTypeAnnotation(member.typeAnnotation) || { kind: 'any' as const };
          interfaceType.properties.set(member.name || '', propType);
        }
      }
    }

    this.traits.set(name, interfaceType);
    this.declareSymbol(name, interfaceType, node);
  }

  private declareEnum(node: WClangNode): void {
    const name = node.name || 'AnonymousEnum';
    const members = new Map<string, EnumMember>();

    const childMembers = node.children || (node as any).members || [];
    for (let i = 0; i < childMembers.length; i++) {
      const member = childMembers[i];
      if (member.type === 'identifier') {
        members.set(member.name || member.text || '', {
          name: member.name || member.text || '',
          value: i,
          node: member,
        });
      }
    }

    this.enums.set(name, members);

    const enumType: TypeReference = { kind: 'typeReference', name };
    this.declareSymbol(name, enumType, node);
  }

  private declareTrait(node: WClangNode): void {
    const name = node.name || 'AnonymousTrait';
    const traitType: ObjectType = { kind: 'object', properties: new Map() };

    const members = (node as any).members as WClangNode[] | undefined;
    if (members) {
      for (const member of members) {
        if (member.type === 'function' || member.type === 'method') {
          const methodType = this.extractMethodType(member);
          traitType.properties.set(member.name || '', methodType);
        }
      }
    }

    this.traits.set(name, traitType);
    this.declareSymbol(name, traitType, node);
  }

  private declareImpl(node: WClangNode): void {
    // Implementation block - members are processed with the class
    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.buildSymbolTable(child);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private declareTypeAlias(node: WClangNode): void {
    const name = node.name || node.text || 'AnonymousType';
    const actualType = this.parseTypeAnnotation(node.typeAnnotation);

    if (actualType) {
      this.typeAliases.set(name, { name, type: actualType, node });
      this.declareSymbol(name, actualType, node);
    }
  }

  private declareVariable(node: WClangNode): void {
    const name = node.name || 'anonymous';
    const varType = this.parseTypeAnnotation(node.typeAnnotation) || { kind: 'any' as const };

    this.declareSymbol(name, varType, node, {
      exported: node.modifiers?.includes('pub'),
    });
  }

  private declareParameter(node: WClangNode): void {
    const name = node.name || 'param';
    const paramType = this.parseTypeAnnotation(node.typeAnnotation) || { kind: 'any' as const };

    this.declareSymbol(name, paramType, node);
  }

  private declareProperty(node: WClangNode): void {
    const name = node.name || 'property';
    const propType = this.parseTypeAnnotation(node.typeAnnotation) || { kind: 'any' as const };

    this.declareSymbol(name, propType, node, {
      exported: node.modifiers?.includes('pub'),
    });
  }

  private processImport(node: WClangNode): void {
    // Import processing would resolve imported modules
    // For now, just track the import
  }

  private typeCheckNode(node: WClangNode): void {
    if (!node) return;

    switch (node.type) {
      case 'function':
      case 'method':
        this.typeCheckFunction(node);
        break;
      case 'variable':
      case 'constant':
        this.typeCheckAssignment(node);
        break;
      case 'assignment':
        this.typeCheckAssignment(node);
        break;
      case 'binaryExpression':
        this.typeCheckBinaryExpression(node);
        break;
      case 'functionCall':
      case 'methodCall':
        this.typeCheckCall(node);
        break;
      case 'return':
        this.typeCheckReturn(node);
        break;
      case 'if':
        this.typeCheckIf(node);
        break;
      case 'for':
        this.typeCheckFor(node);
        break;
      case 'while':
        this.typeCheckWhile(node);
        break;
      case 'match':
        this.typeCheckMatch(node);
        break;
      case 'identifier':
        this.typeCheckIdentifier(node);
        break;
      case 'propertyAccess':
        this.typeCheckPropertyAccess(node);
        break;
    }

    // Recurse
    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.typeCheckNode(child);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private typeCheckFunction(node: WClangNode): void {
    const name = node.name || '<anonymous>';
    const funcInfo = this.functions.get(name);

    if (funcInfo) {
      // Check return statements
      const returnType = this.inferReturnType(node);
      const declaredReturn = funcInfo.type.returnType;

      if (!this.isAssignable(returnType, declaredReturn)) {
        this.errors.push({
          code: 'T043',
          message: `Return type mismatch: expected ${this.typeToString(declaredReturn)}, got ${this.typeToString(returnType)}`,
          line: node.line,
          column: node.column,
          length: node.length || 10,
          severity: 'error',
        });
      }
    }

    // Type check body
    const body = (node as any).statements as WClangNode[] | undefined ||
                 (node as any).children as WClangNode[] | undefined;
    if (body) {
      this.enterScope(this.createScope(name, this.currentScope));
      for (const stmt of body) {
        this.typeCheckNode(stmt);
      }
      this.exitScope();
    }
  }

  private typeCheckAssignment(node: WClangNode): void {
    const targetType = this.inferType(node);
    const valueNode = node.children?.[0];
    const valueType = valueNode ? this.inferType(valueNode) : { kind: 'any' as const };

    if (!this.isAssignable(valueType, targetType)) {
      this.errors.push({
        code: 'T013',
        message: `Cannot assign ${this.typeToString(valueType)} to ${this.typeToString(targetType)}`,
        line: node.line,
        column: node.column,
        length: node.length || 10,
        severity: 'error',
      });
    }
  }

  private typeCheckBinaryExpression(node: WClangNode): void {
    const leftType = node.children?.[0] ? this.inferType(node.children[0]) : { kind: 'any' as const };
    const rightType = node.children?.[1] ? this.inferType(node.children[1]) : { kind: 'any' as const };

    // Type check based on operator
    const operator = (node as any).operator || '=';

    if (['+', '-', '*', '/', '%'].includes(operator)) {
      if (!this.isNumeric(leftType) || !this.isNumeric(rightType)) {
        this.errors.push({
          code: 'T020',
          message: `Operator ${operator} requires numeric operands`,
          line: node.line,
          column: node.column,
          length: node.length || 10,
          severity: 'error',
        });
      }
    } else if (['==', '!=', '<', '>', '<=', '>='].includes(operator)) {
      if (!this.isComparable(leftType) || !this.isComparable(rightType)) {
        this.errors.push({
          code: 'T020',
          message: `Operator ${operator} requires comparable operands`,
          line: node.line,
          column: node.column,
          length: node.length || 10,
          severity: 'error',
        });
      }
    }
  }

  private typeCheckCall(node: WClangNode): void {
    const funcName = node.name || 'anonymous';
    const funcInfo = this.functions.get(funcName);

    if (!funcInfo) {
      // Check if it's a method call
      const classInfo = this.classes.get(funcName);
      if (classInfo?.constructor) {
        this.validateCallArguments(node, classInfo.constructor);
      }
      return;
    }

    this.validateCallArguments(node, funcInfo.type);
  }

  private validateCallArguments(node: WClangNode, funcType: FunctionType): void {
    const args = node.children || [];
    const params = funcType.parameters;

    // Check argument count
    const requiredParams = params.filter(p => !p.optional).length;
    if (args.length < requiredParams) {
      this.errors.push({
        code: 'T040',
        message: `Missing ${requiredParams - args.length} argument(s)`,
        line: node.line,
        column: node.column,
        length: node.length || 10,
        severity: 'error',
      });
    }

    if (args.length > params.length) {
      this.errors.push({
        code: 'T041',
        message: `Too many arguments: expected ${params.length}, got ${args.length}`,
        line: node.line,
        column: node.column,
        length: node.length || 10,
        severity: 'error',
      });
    }

    // Check argument types
    for (let i = 0; i < Math.min(args.length, params.length); i++) {
      const argType = this.inferType(args[i]);
      const paramType = params[i].type;

      if (!this.isAssignable(argType, paramType)) {
        this.errors.push({
          code: 'T042',
          message: `Argument ${i + 1} type mismatch: expected ${this.typeToString(paramType)}, got ${this.typeToString(argType)}`,
          line: args[i].line,
          column: args[i].column,
          length: args[i].length || 10,
          severity: 'error',
        });
      }
    }
  }

  private typeCheckReturn(node: WClangNode): void {
    // Return type checking is handled in typeCheckFunction
  }

  private typeCheckIf(node: WClangNode): void {
    // Check condition type
    const condition = node.children?.[0];
    if (condition) {
      const condType = this.inferType(condition);
      if (!this.isBoolean(condType) && !this.isOptional(condType)) {
        this.warnings.push({
          code: 'T010',
          message: `If condition should be boolean, got ${this.typeToString(condType)}`,
          line: condition.line,
          column: condition.column,
          length: condition.length || 10,
          severity: 'warning',
        });
      }
    }
  }

  private typeCheckFor(node: WClangNode): void {
    // For loop type checking
  }

  private typeCheckWhile(node: WClangNode): void {
    // While loop type checking
  }

  private typeCheckMatch(node: WClangNode): void {
    // Match expression type checking
    const subjectType = node.children?.[0] ? this.inferType(node.children[0]) : { kind: 'any' as const };

    // Check that all cases return compatible types
    const cases = node.children?.slice(1) || [];
    if (cases.length > 0) {
      const firstCaseType = cases[0].children?.[0] ? this.inferType(cases[0].children[0]) : { kind: 'any' as const };

      for (let i = 1; i < cases.length; i++) {
        const caseType = cases[i].children?.[0] ? this.inferType(cases[i].children[0]) : { kind: 'any' as const };
        if (!this.isAssignable(firstCaseType, caseType) && !this.isAssignable(caseType, firstCaseType)) {
          this.warnings.push({
            code: 'T010',
            message: `Match case ${i + 1} returns incompatible type`,
            line: cases[i].line,
            column: cases[i].column,
            length: cases[i].length || 10,
            severity: 'warning',
          });
        }
      }
    }
  }

  private typeCheckIdentifier(node: WClangNode): void {
    const name = node.name || node.text;
    if (!name) return;

    const symbol = this.lookupSymbol(name);
    if (!symbol) {
      this.errors.push({
        code: 'T052',
        message: `Undefined symbol: ${name}`,
        line: node.line,
        column: node.column,
        length: node.length || name.length,
        severity: 'error',
      });
    } else {
      this.recordReference(node, name, 'reference');
    }
  }

  private typeCheckPropertyAccess(node: WClangNode): void {
    const object = node.children?.[0];
    const property = node.name || node.text;

    if (!object || !property) return;

    const objectType = this.inferType(object);

    if (objectType.kind === 'object' || objectType.kind === 'typeReference') {
      const typeName = objectType.kind === 'typeReference' ? objectType.name : '';
      const classInfo = this.classes.get(typeName);

      if (classInfo) {
        if (!classInfo.properties.has(property) && !classInfo.methods.has(property)) {
          this.errors.push({
            code: 'T030',
            message: `Property '${property}' does not exist on type '${typeName}'`,
            line: node.line,
            column: node.column,
            length: node.length || property.length,
            severity: 'error',
          });
        }
      }
    }
  }

  // ============================================================================
  // Type Inference
  // ============================================================================

  private inferType(node: WClangNode): WClangType {
    switch (node.type) {
      case 'string':
        return { kind: 'primitive', name: 'string' };
      case 'number':
        return { kind: 'primitive', name: 'int' };
      case 'boolean':
        return { kind: 'primitive', name: 'bool' };
      case 'null':
        return { kind: 'primitive', name: 'nil' };
      case 'array':
        return {
          kind: 'array',
          elementType: node.children?.[0] ? this.inferType(node.children[0]) : { kind: 'any' as const },
        };
      case 'object':
        return { kind: 'object', properties: new Map() };
      case 'identifier':
        return this.inferIdentifierType(node);
      case 'functionCall':
      case 'methodCall':
        return this.inferCallType(node);
      case 'lambda':
        return this.inferLambdaType(node);
      case 'binaryExpression':
        return this.inferBinaryType(node);
      case 'conditionalExpression':
        return this.inferConditionalType(node);
      default:
        return node.typeAnnotation ? this.parseTypeAnnotation(node.typeAnnotation) : { kind: 'any' as const };
    }
  }

  private inferIdentifierType(node: WClangNode): WClangType {
    const name = node.name || node.text;
    if (!name) return { kind: 'any' as const };

    const symbol = this.lookupSymbol(name);
    if (symbol) {
      this.recordReference(node, name, 'reference');
      return symbol.type;
    }

    return { kind: 'any' as const };
  }

  private inferCallType(node: WClangNode): WClangType {
    const funcName = node.name || 'anonymous';
    const funcInfo = this.functions.get(funcName);

    if (funcInfo) {
      return funcInfo.type.returnType;
    }

    return { kind: 'any' as const };
  }

  private inferLambdaType(node: WClangNode): FunctionType {
    const params = node.children?.filter(c => c.type === 'parameter').map(p => ({
      name: p.name || 'param',
      type: this.parseTypeAnnotation(p.typeAnnotation) || { kind: 'any' as const },
      optional: false,
    })) || [];

    const body = node.children?.find(c => c.type !== 'parameter');
    const returnType = body ? this.inferType(body) : { kind: 'void' as const };

    return {
      kind: 'function',
      parameters: params,
      returnType,
    };
  }

  private inferBinaryType(node: WClangNode): WClangType {
    const leftType = node.children?.[0] ? this.inferType(node.children[0]) : { kind: 'any' as const };
    const rightType = node.children?.[1] ? this.inferType(node.children[1]) : { kind: 'any' as const };
    const operator = (node as any).operator;

    if (['+', '-', '*', '/', '%'].includes(operator)) {
      if (this.isNumeric(leftType) && this.isNumeric(rightType)) {
        return leftType; // Return wider type
      }
    } else if (['==', '!=', '<', '>', '<=', '>='].includes(operator)) {
      return { kind: 'primitive', name: 'bool' };
    } else if (['&&', '||'].includes(operator)) {
      return { kind: 'primitive', name: 'bool' };
    }

    return { kind: 'any' as const };
  }

  private inferConditionalType(node: WClangNode): WClangType {
    const thenType = node.children?.[1] ? this.inferType(node.children[1]) : { kind: 'any' as const };
    const elseType = node.children?.[2] ? this.inferType(node.children[2]) : { kind: 'any' as const };

    if (this.isAssignable(thenType, elseType)) return elseType;
    if (this.isAssignable(elseType, thenType)) return thenType;

    return { kind: 'union', types: [thenType, elseType] };
  }

  private inferReturnType(node: WClangNode): WClangType {
    const statements = (node as any).statements as WClangNode[] | undefined ||
                       (node as any).children as WClangNode[] | undefined;

    if (!statements) return { kind: 'void' as const };

    // Find last return statement
    for (let i = statements.length - 1; i >= 0; i--) {
      if (statements[i].type === 'return') {
        return statements[i].children?.[0] ? this.inferType(statements[i].children[0]) : { kind: 'void' as const };
      }
    }

    return { kind: 'void' as const };
  }

  // ============================================================================
  // Type Comparison and Assignment
  // ============================================================================

  private isAssignable(source: WClangType, target: WClangType): boolean {
    if (target.kind === 'any' || source.kind === 'any') return true;
    if (target.kind === 'never') return false;
    if (target.kind === 'void' && source.kind === 'void') return true;

    if (target.kind === 'primitive' && source.kind === 'primitive') {
      return target.name === source.name || target.name === 'int' && source.name === 'i32' ||
             target.name === 'float' && source.name === 'f64';
    }

    if (target.kind === 'optional') {
      return this.isAssignable(source, target.type) || source.kind === 'nil';
    }

    if (source.kind === 'optional') {
      return this.isAssignable(source.type, target);
    }

    if (target.kind === 'union') {
      return target.types.some(t => this.isAssignable(source, t));
    }

    if (source.kind === 'union') {
      return source.types.every(s => this.isAssignable(s, target));
    }

    if (target.kind === 'typeReference' && source.kind === 'typeReference') {
      return target.name === source.name;
    }

    if (target.kind === 'object' && source.kind === 'object') {
      for (const [key, valueType] of target.properties) {
        if (!source.properties.has(key)) {
          if (valueType.kind !== 'optional') return false;
        } else if (!this.isAssignable(source.properties.get(key)!, valueType)) {
          return false;
        }
      }
      return true;
    }

    return target.kind === source.kind;
  }

  private isNumeric(type: WClangType): boolean {
    if (type.kind === 'primitive') {
      return ['i8', 'i16', 'i32', 'i64', 'u8', 'u16', 'u32', 'u64', 'f32', 'f64', 'int', 'float'].includes(type.name);
    }
    return false;
  }

  private isBoolean(type: WClangType): boolean {
    return type.kind === 'primitive' && type.name === 'bool';
  }

  private isComparable(type: WClangType): boolean {
    return this.isNumeric(type) || type.kind === 'primitive' && ['string', 'char'].includes(type.name);
  }

  private isOptional(type: WClangType): boolean {
    return type.kind === 'optional' || type.kind === 'primitive' && type.name === 'nil';
  }

  // ============================================================================
  // Type String Conversion
  // ============================================================================

  private typeToString(type: WClangType): string {
    switch (type.kind) {
      case 'primitive':
        return type.name;
      case 'array':
        return `Array<${this.typeToString(type.elementType)}>`;
      case 'tuple':
        return `(${type.elements.map(e => e.name ? `${e.name}: ${this.typeToString(e.type)}` : this.typeToString(e.type)).join(', ')})`;
      case 'object':
        return `{ ${Array.from(type.properties.entries()).map(([k, v]) => `${k}: ${this.typeToString(v)}`).join('; ')} }`;
      case 'function':
        return `fn(${type.parameters.map(p => `${p.name}: ${this.typeToString(p.type)}`).join(', ')}) -> ${this.typeToString(type.returnType)}`;
      case 'generic':
        return `${type.name}<${type.arguments.map(a => this.typeToString(a)).join(', ')}>`;
      case 'union':
        return type.types.map(t => this.typeToString(t)).join(' | ');
      case 'intersection':
        return type.types.map(t => this.typeToString(t)).join(' & ');
      case 'typeReference':
        return type.name;
      case 'optional':
        return `${this.typeToString(type.type)}?`;
      case 'any':
        return 'any';
      case 'void':
        return 'void';
      case 'never':
        return 'never';
      case 'dynamic':
        return 'dynamic';
      default:
        return 'unknown';
    }
  }

  private parseTypeAnnotation(annotation: string | undefined): WClangType | null {
    if (!annotation) return null;

    const trimmed = annotation.trim();

    // Primitive types
    if (this.primitiveTypes.has(trimmed)) {
      return this.primitiveTypes.get(trimmed)!;
    }

    // Optional type
    if (trimmed.endsWith('?')) {
      const inner = trimmed.slice(0, -1);
      const innerType = this.parseTypeAnnotation(inner);
      if (innerType) {
        return { kind: 'optional', type: innerType };
      }
    }

    // Array type
    if (trimmed.startsWith('[') && trimmed.endsWith(']')) {
      const inner = trimmed.slice(1, -1);
      const elementType = this.parseTypeAnnotation(inner);
      return { kind: 'array', elementType: elementType || { kind: 'any' as const } };
    }

    // Generic type
    if (trimmed.includes('<')) {
      const match = trimmed.match(/^([^<]+)<(.+)>$/);
      if (match) {
        const name = match[1];
        const argsStr = match[2];
        const args = this.parseTypeArguments(argsStr);
        return { kind: 'generic', name, arguments: args };
      }
    }

    // Function type
    if (trimmed.startsWith('fn(')) {
      const match = trimmed.match(/^fn\(([^)]*)\)\s*(?:->\s*(.+))?$/);
      if (match) {
        const paramsStr = match[1];
        const returnStr = match[2];
        const params = this.parseTypeParameters(paramsStr);
        const returnType = returnStr ? this.parseTypeAnnotation(returnStr) || { kind: 'void' as const } : { kind: 'void' as const };
        return { kind: 'function', parameters: params, returnType };
      }
    }

    // Union type
    if (trimmed.includes('|')) {
      const types = trimmed.split('|').map(t => this.parseTypeAnnotation(t.trim())).filter((t): t is WClangType => t !== null);
      if (types.length > 0) {
        return { kind: 'union', types };
      }
    }

    // Type reference
    return { kind: 'typeReference', name: trimmed };
  }

  private parseTypeArguments(argsStr: string): WClangType[] {
    return argsStr.split(',').map(arg => this.parseTypeAnnotation(arg.trim())).filter((t): t is WClangType => t !== null);
  }

  private parseTypeParameters(paramsStr: string): Array<{ name: string; type: WClangType; optional: boolean }> {
    if (!paramsStr.trim()) return [];

    return paramsStr.split(',').map(param => {
      const [name, typeStr] = param.split(':').map(s => s.trim());
      const type = this.parseTypeAnnotation(typeStr) || { kind: 'any' as const };
      return { name: name || 'param', type, optional: false };
    });
  }

  // ============================================================================
  // Helper Methods
  // ============================================================================

  private extractParameters(node: WClangNode): Array<{ name: string; type: WClangType; optional: boolean }> {
    const params: Array<{ name: string; type: WClangType; optional: boolean }> = [];
    const paramNodes = (node as any).parameters as WClangNode[] | undefined || node.children?.filter(c => c.type === 'parameter') || [];

    for (const param of paramNodes) {
      params.push({
        name: param.name || 'param',
        type: this.parseTypeAnnotation(param.typeAnnotation) || { kind: 'any' as const },
        optional: false,
      });
    }

    return params;
  }

  private extractMethodType(node: WClangNode): FunctionType {
    return {
      kind: 'function',
      parameters: this.extractParameters(node),
      returnType: this.parseTypeAnnotation(node.typeAnnotation) || { kind: 'void' as const },
    };
  }

  private functionTypeToSignature(funcType: FunctionType, name: string): SignatureInfo {
    const params = funcType.parameters.map(p => ({
      label: p.optional ? `${p.name}?` : p.name,
    }));

    return {
      label: `${name}(${params.map(p => p.label).join(', ')}) -> ${this.typeToString(funcType.returnType)}`,
      parameters: params,
    };
  }

  private getKindFromType(type: WClangType): string {
    switch (type.kind) {
      case 'function':
        return 'function';
      case 'object':
        return 'class';
      case 'typeReference':
        return 'type';
      default:
        return 'variable';
    }
  }

  private getTypeDetail(type: WClangType): string {
    if (type.kind === 'function') {
      return this.typeToString(type);
    }
    return this.typeToString(type);
  }

  private getText(node: WClangNode): string {
    return node.text || node.name || '';
  }
}
