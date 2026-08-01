/**
 * WClang LSP-Aware Parser
 * 
 * This module provides an incremental parser for WClang source code,
 * optimized for LSP features like hover, completion, and go-to-definition.
 */

import {
  Position,
  Range,
  DocumentSymbol,
  FoldingRange,
  SelectionRange,
  Location,
  LocationLink,
} from 'vscode-languageserver';

// ============================================================================
// AST Node Types
// ============================================================================

export type WClangNodeKind =
  // Declarations
  | 'program'
  | 'import'
  | 'function'
  | 'method'
  | 'constructor'
  | 'destructor'
  | 'class'
  | 'struct'
  | 'interface'
  | 'enum'
  | 'trait'
  | 'impl'
  | 'typeAlias'
  | 'constant'
  | 'variable'
  | 'parameter'
  | 'property'
  | 'field'
  | 'guard'
  // Statements
  | 'block'
  | 'if'
  | 'else'
  | 'match'
  | 'matchCase'
  | 'for'
  | 'while'
  | 'loop'
  | 'return'
  | 'break'
  | 'continue'
  | 'throw'
  | 'try'
  | 'catch'
  | 'expressionStatement'
  | 'assignment'
  | 'compoundAssignment'
  // Expressions
  | 'identifier'
  | 'literal'
  | 'string'
  | 'number'
  | 'boolean'
  | 'null'
  | 'array'
  | 'object'
  | 'tuple'
  | 'functionCall'
  | 'methodCall'
  | 'propertyAccess'
  | 'indexAccess'
  | 'binaryExpression'
  | 'unaryExpression'
  | 'prefixExpression'
  | 'postfixExpression'
  | 'conditionalExpression'
  | 'lambda'
  | 'await'
  | 'yield'
  | 'spawn'
  | 'pipe'
  | 'typeCast'
  | 'typeQuery'
  // Type annotations
  | 'typeReference'
  | 'genericType'
  | 'unionType'
  | 'intersectionType'
  | 'functionType'
  | 'tupleType'
  | 'optionalType'
  | 'arrayType'
  | 'mapType'
  // Other
  | 'comment'
  | 'docComment'
  | 'attribute'
  | 'decorator'
  | 'label'
  | 'error';

export interface WClangNode {
  id: string;
  type: WClangNodeKind;
  text?: string;
  value?: any;
  
  // Location info
  line: number;
  column: number;
  endLine: number;
  endColumn: number;
  offset: number;
  length: number;
  range?: Range;
  
  // Semantic info
  name?: string;
  symbol?: string;
  typeAnnotation?: string;
  
  // Parent/children
  parent?: WClangNode;
  children?: WClangNode[];
  
  // Attributes
  modifiers?: string[];
  deprecated?: boolean;
  async?: boolean;
  generator?: boolean;
  visibility?: 'public' | 'private' | 'protected' | 'internal';
  
  // Documentation
  docComment?: string;
  leadingTrivia?: WClangNode[];
  trailingTrivia?: WClangNode[];
  
  // Type info (populated by type checker)
  inferredType?: string;
  resolvedSymbol?: string;
  
  // Additional metadata
  metadata?: Record<string, any>;
}

export interface ParseError {
  code: string;
  message: string;
  line: number;
  column: number;
  length: number;
  related?: {
    uri?: string;
    range?: Range;
    message: string;
  };
}

export interface WClangDocument {
  ast: WClangNode;
  errors: ParseError[];
  tokens: WClangToken[];
  source: string;
  version?: number;
  parseTime?: number;
}

export interface WClangToken {
  type: WClangTokenType;
  text: string;
  line: number;
  column: number;
  offset: number;
  length: number;
}

export type WClangTokenType =
  | 'keyword'
  | 'identifier'
  | 'string'
  | 'number'
  | 'float'
  | 'boolean'
  | 'operator'
  | 'punctuation'
  | 'comment'
  | 'docComment'
  | 'whitespace'
  | 'newline'
  | 'attribute'
  | 'type'
  | 'annotation'
  | 'invalid';

interface Token {
  type: string;
  text: string;
  offset: number;
  length: number;
}

// ============================================================================
// WClang Parser
// ============================================================================

export class WClangParser {
  private tokenCache = new Map<string, WClangToken[]>();
  private astCache = new Map<string, WClangNode>();
  private docCommentCache = new Map<string, string>();
  
  private readonly MAX_CACHE_SIZE = 100;
  private readonly KEYWORDS = new Set([
    'fn', 'let', 'var', 'mut', 'const', 'if', 'else', 'match', 'for', 'while', 'loop',
    'return', 'break', 'continue', 'struct', 'class', 'interface', 'enum', 'trait',
    'impl', 'pub', 'use', 'mod', 'extern', 'async', 'await', 'try', 'catch',
    'throw', 'import', 'export', 'from', 'as', 'type', 'where', 'guard', 'defer',
    'spawn', 'join', 'select', 'lock', 'ref', 'move', 'yield', 'inline', 'noinline',
    'static', 'final', 'abstract', 'override', 'virtual', 'sealed', 'open',
    'mut', 'readonly', 'lazy', 'mutating', 'nonmutating', 'inout', 'owned',
    'borrow', 'weak', 'unowned', 'some', 'any', 'nil', 'true', 'false',
    'self', 'super', 'me', 'this', 'base', 'in', 'out', 'ref', 'by',
    'get', 'set', 'willSet', 'didSet', 'subscript', 'init', 'deinit',
  ]);

  private readonly OPERATORS = new Set([
    '+', '-', '*', '/', '%', '=', '==', '!=', '<', '>', '<=', '>=',
    '&&', '||', '!', '~', '&', '|', '^', '<<', '>>', '>>>',
    '+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '<<=', '>>=', '>>>=',
    '++', '--', '=>', '->', '::', '?', '??', '?.', '...', '..<',
    '===', '!==', '=~', '!~', '=~=', '!~=',
  ]);

  /**
   * Parse source text into an AST
   */
  parse(source: string, version?: number): WClangDocument {
    const startTime = Date.now();
    
    // Tokenize
    const tokens = this.tokenize(source);
    
    // Parse to AST
    const ast = this.parseProgram(tokens, source);
    
    // Post-process
    this.attachParentReferences(ast);
    this.extractDocComments(ast, source);
    
    const parseTime = Date.now() - startTime;
    
    const document: WClangDocument = {
      ast,
      errors: this.getErrors(),
      tokens,
      source,
      version,
      parseTime,
    };
    
    // Update caches
    this.updateCaches(source, tokens, ast);
    
    return document;
  }

  /**
   * Perform incremental parse using cached AST
   */
  incrementalParse(
    newSource: string,
    cached: WClangDocument,
    newVersion?: number
  ): WClangDocument {
    const startTime = Date.now();
    
    // Quick check if content actually changed
    if (newSource === cached.source) {
      return { ...cached, version: newVersion };
    }
    
    // Get changed regions
    const changes = this.computeChanges(cached.source, newSource);
    
    // Determine if incremental is worth it (for small changes, full parse is faster)
    if (changes.length > 10 || this.estimateChangeImpact(changes, newSource) > 0.5) {
      return this.parse(newSource, newVersion);
    }
    
    // Perform incremental tokenization
    const tokens = this.incrementalTokenize(newSource, cached.tokens, changes);
    
    // Perform incremental parsing
    const ast = this.incrementalParseAST(tokens, newSource, cached.ast, changes);
    
    // Clear error state and re-parse
    this.clearErrors();
    this.reParseForErrors(tokens);
    
    this.attachParentReferences(ast);
    this.extractDocComments(ast, newSource);
    
    const parseTime = Date.now() - startTime;
    
    const document: WClangDocument = {
      ast,
      errors: this.getErrors(),
      tokens,
      source: newSource,
      version: newVersion,
      parseTime,
    };
    
    // Update caches
    this.updateCaches(newSource, tokens, ast);
    
    return document;
  }

  /**
   * Find the AST node at a specific offset
   */
  findNodeAtOffset(root: WClangNode, offset: number): WClangNode | null {
    if (!this.isInRange(root, offset)) {
      return null;
    }

    // Check children first (deepest match wins)
    if (root.children) {
      for (const child of root.children) {
        const found = this.findNodeAtOffset(child, offset);
        if (found) {
          return found;
        }
      }
    }

    // Check statements
    if (root.statements) {
      for (const stmt of root.statements) {
        const found = this.findNodeAtOffset(stmt, offset);
        if (found) {
          return found;
        }
      }
    }

    // Check members
    if (root.members) {
      for (const member of root.members) {
        const found = this.findNodeAtOffset(member, offset);
        if (found) {
          return found;
        }
      }
    }

    // Return this node if in range
    if (this.isInRange(root, offset)) {
      return root;
    }

    return null;
  }

  /**
   * Get the doc comment associated with a node
   */
  getDocComment(node: WClangNode): string | null {
    if (node.docComment) {
      return node.docComment;
    }

    // Check leading trivia for doc comments
    if (node.leadingTrivia) {
      for (const trivia of node.leadingTrivia) {
        if (trivia.type === 'docComment') {
          return trivia.text || trivia.value;
        }
      }
    }

    // Look up in cache
    const nodeId = node.id;
    if (this.docCommentCache.has(nodeId)) {
      return this.docCommentCache.get(nodeId) || null;
    }

    return null;
  }

  /**
   * Get folding ranges for the document
   */
  getFoldingRanges(ast: WClangNode): FoldingRange[] {
    const ranges: FoldingRange[] = [];

    this.collectFoldingRanges(ast, ranges);

    return ranges;
  }

  /**
   * Get selection ranges at given positions
   */
  getSelectionRanges(ast: WClangNode, offsets: number[]): SelectionRange[] {
    const ranges: SelectionRange[] = [];

    for (const offset of offsets) {
      const node = this.findNodeAtOffset(ast, offset);
      if (node) {
        const range = this.nodeToRange(node);
        ranges.push({ range });
      }
    }

    return ranges;
  }

  /**
   * Find type annotation nodes for inlay hints
   */
  findTypeAnnotationNodes(ast: WClangNode): WClangNode[] {
    const nodes: WClangNode[] = [];
    this.collectTypeAnnotations(ast, nodes);
    return nodes;
  }

  /**
   * Find parameter nodes for inlay hints
   */
  findParameterNodes(ast: WClangNode): WClangNode[] {
    const nodes: WClangNode[] = [];
    this.collectParameters(ast, nodes);
    return nodes;
  }

  /**
   * Find test nodes for code lenses
   */
  findTestNodes(ast: WClangNode): WClangNode[] {
    const nodes: WClangNode[] = [];
    this.collectTestNodes(ast, nodes);
    return nodes;
  }

  /**
   * Find impl nodes for code lenses
   */
  findImplNodes(ast: WClangNode): WClangNode[] {
    const nodes: WClangNode[] = [];
    this.collectImplNodes(ast, nodes);
    return nodes;
  }

  // ============================================================================
  // Private Methods
  // ============================================================================

  private tokenize(source: string): WClangToken[] {
    const tokens: WClangToken[] = [];
    let offset = 0;
    let line = 1;
    let column = 1;

    while (offset < source.length) {
      const char = source[offset];
      const startOffset = offset;
      const startLine = line;
      const startColumn = column;

      // Whitespace
      if (this.isWhitespace(char)) {
        offset++;
        column++;
        continue;
      }

      // Newline
      if (char === '\n' || char === '\r') {
        tokens.push({
          type: 'newline',
          text: char,
          line,
          column,
          offset,
          length: 1,
        });
        if (char === '\r' && source[offset + 1] === '\n') {
          offset++;
        }
        offset++;
        line++;
        column = 1;
        continue;
      }

      // Comment
      if (char === '/' && (source[offset + 1] === '/' || source[offset + 1] === '*')) {
        const token = this.readComment(source, offset, line, column);
        tokens.push(token);
        offset += token.length;
        line += (token.text.match(/\n/g) || []).length;
        column = token.text.endsWith('\n') ? 1 : column + token.length;
        continue;
      }

      // Doc comment
      if (char === '#' && source[offset + 1] === '#') {
        const token = this.readDocComment(source, offset, line, column);
        tokens.push(token);
        offset += token.length;
        continue;
      }

      // String
      if (char === '"' || char === "'" || char === '`') {
        const token = this.readString(source, offset, line, column, char);
        tokens.push(token);
        offset += token.length;
        column += token.length;
        continue;
      }

      // Attribute
      if (char === '@') {
        const token = this.readAttribute(source, offset, line, column);
        tokens.push(token);
        offset += token.length;
        column += token.length;
        continue;
      }

      // Number
      if (this.isDigit(char) || (char === '.' && this.isDigit(source[offset + 1]))) {
        const token = this.readNumber(source, offset, line, column);
        tokens.push(token);
        offset += token.length;
        column += token.length;
        continue;
      }

      // Identifier or keyword
      if (this.isAlpha(char) || char === '_' || char === '$') {
        const token = this.readIdentifier(source, offset, line, column);
        tokens.push(token);
        offset += token.length;
        column += token.length;
        continue;
      }

      // Operator or punctuation
      const op = this.readOperator(source, offset);
      if (op) {
        tokens.push({
          type: this.OPERATORS.has(op) ? 'operator' : 'punctuation',
          text: op,
          line,
          column,
          offset,
          length: op.length,
        });
        offset += op.length;
        column += op.length;
        continue;
      }

      // Unknown character - skip
      tokens.push({
        type: 'invalid',
        text: char,
        line,
        column,
        offset,
        length: 1,
      });
      offset++;
      column++;
    }

    return tokens;
  }

  private readComment(source: string, offset: number, line: number, column: number): WClangToken {
    if (source[offset + 1] === '/') {
      // Line comment
      let end = offset + 2;
      while (end < source.length && source[end] !== '\n') {
        end++;
      }
      return {
        type: 'comment',
        text: source.substring(offset, end),
        line,
        column,
        offset,
        length: end - offset,
      };
    } else {
      // Block comment
      let end = offset + 2;
      let depth = 1;
      while (end < source.length && depth > 0) {
        if (source[end] === '/' && source[end + 1] === '*') {
          depth++;
          end += 2;
        } else if (source[end] === '*' && source[end + 1] === '/') {
          depth--;
          end += 2;
        } else {
          end++;
        }
      }
      return {
        type: 'comment',
        text: source.substring(offset, end),
        line,
        column,
        offset,
        length: end - offset,
      };
    }
  }

  private readDocComment(source: string, offset: number, line: number, column: number): WClangToken {
    let end = offset + 2;
    while (end < source.length && source[end] !== '\n') {
      end++;
    }
    return {
      type: 'docComment',
      text: source.substring(offset, end),
      line,
      column,
      offset,
      length: end - offset,
    };
  }

  private readString(source: string, offset: number, line: number, column: number, quote: string): WClangToken {
    let end = offset + 1;
    let escaped = false;

    while (end < source.length) {
      if (escaped) {
        escaped = false;
        end++;
        continue;
      }
      if (source[end] === '\\') {
        escaped = true;
        end++;
        continue;
      }
      if (source[end] === quote) {
        end++;
        break;
      }
      if (source[end] === '\n' && quote !== '`') {
        break;
      }
      end++;
    }

    return {
      type: 'string',
      text: source.substring(offset, end),
      line,
      column,
      offset,
      length: end - offset,
    };
  }

  private readAttribute(source: string, offset: number, line: number, column: number): WClangToken {
    let end = offset + 1;
    while (end < source.length && (this.isAlphaNumeric(source[end]) || source[end] === '_' || source[end] === '.')) {
      end++;
    }
    return {
      type: 'attribute',
      text: source.substring(offset, end),
      line,
      column,
      offset,
      length: end - offset,
    };
  }

  private readNumber(source: string, offset: number, line: number, column: number): WClangToken {
    let end = offset;
    let hasDecimal = false;
    let hasExponent = false;

    // Hex prefix
    if (source[end] === '0' && (source[end + 1] === 'x' || source[end + 1] === 'X')) {
      end += 2;
      while (end < source.length && this.isHexDigit(source[end])) {
        end++;
      }
    } else if (source[end] === '0' && (source[end + 1] === 'b' || source[end + 1] === 'B')) {
      end += 2;
      while (end < source.length && (source[end] === '0' || source[end] === '1')) {
        end++;
      }
    } else {
      while (end < source.length && this.isDigit(source[end])) {
        end++;
      }
      if (source[end] === '.' && this.isDigit(source[end + 1])) {
        hasDecimal = true;
        end++;
        while (end < source.length && this.isDigit(source[end])) {
          end++;
        }
      }
      if (source[end] === 'e' || source[end] === 'E') {
        hasExponent = true;
        end++;
        if (source[end] === '+' || source[end] === '-') {
          end++;
        }
        while (end < source.length && this.isDigit(source[end])) {
          end++;
        }
      }
    }

    return {
      type: hasDecimal || hasExponent ? 'float' : 'number',
      text: source.substring(offset, end),
      line,
      column,
      offset,
      length: end - offset,
    };
  }

  private readIdentifier(source: string, offset: number, line: number, column: number): WClangToken {
    let end = offset;
    while (end < source.length && (this.isAlphaNumeric(source[end]) || source[end] === '_' || source[end] === '$')) {
      end++;
    }
    const text = source.substring(offset, end);
    return {
      type: this.KEYWORDS.has(text) ? 'keyword' : 'identifier',
      text,
      line,
      column,
      offset,
      length: end - offset,
    };
  }

  private readOperator(source: string, offset: number): string | null {
    const threeChar = source.substring(offset, offset + 3);
    const twoChar = source.substring(offset, offset + 2);
    const oneChar = source[offset];

    // Check for 3-character operators
    const threeCharOps = ['===', '!==', '...', '..<', '=>', '->', '::', '>>=', '<<=', '>>>'];
    if (threeCharOps.includes(threeChar)) {
      return threeChar;
    }

    // Check for 2-character operators
    const twoCharOps = ['==', '!=', '<=', '>=', '&&', '||', '++', '--', '+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '<<', '>>', '??', '?.', '=~', '!~'];
    if (twoCharOps.includes(twoChar)) {
      return twoChar;
    }

    // Check for 1-character operators/punctuation
    if ('+-*/%=<>!&|^~?:;,.()[]{}@#`\'"'.includes(oneChar)) {
      return oneChar;
    }

    return null;
  }

  private parseProgram(tokens: WClangToken[], source: string): WClangNode {
    let pos = 0;
    
    const program: WClangNode = {
      id: this.generateId(),
      type: 'program',
      line: 1,
      column: 1,
      endLine: 1,
      endColumn: 1,
      offset: 0,
      length: source.length,
      children: [],
    };

    const statements: WClangNode[] = [];

    while (pos < tokens.length) {
      const token = tokens[pos];
      
      // Skip whitespace and comments
      if (token.type === 'whitespace' || token.type === 'newline' || token.type === 'comment' || token.type === 'docComment') {
        pos++;
        continue;
      }

      try {
        const stmt = this.parseStatement(tokens, pos, source);
        if (stmt) {
          statements.push(stmt);
          pos = stmt._endPos || pos + 1;
        } else {
          pos++;
        }
      } catch (e) {
        // Error recovery - skip token and continue
        pos++;
      }
    }

    program.children = statements;
    this.computeRanges(program, source);
    
    return program;
  }

  private parseStatement(tokens: WClangToken[], pos: number, source: string): WClangNode | null {
    if (pos >= tokens.length) return null;

    const token = tokens[pos];

    // Function declaration: fn name(...)
    if (token.type === 'keyword' && token.text === 'fn') {
      return this.parseFunctionDeclaration(tokens, pos, source);
    }

    // Let/var/const declaration
    if (token.type === 'keyword' && ['let', 'var', 'const', 'mut'].includes(token.text)) {
      return this.parseVariableDeclaration(tokens, pos, source);
    }

    // Struct declaration
    if (token.type === 'keyword' && ['struct', 'class', 'interface', 'enum', 'trait'].includes(token.text)) {
      return this.parseTypeDeclaration(tokens, pos, source);
    }

    // Import/use statement
    if (token.type === 'keyword' && ['import', 'use', 'from'].includes(token.text)) {
      return this.parseImportStatement(tokens, pos, source);
    }

    // If statement
    if (token.type === 'keyword' && token.text === 'if') {
      return this.parseIfStatement(tokens, pos, source);
    }

    // Match statement
    if (token.type === 'keyword' && token.text === 'match') {
      return this.parseMatchStatement(tokens, pos, source);
    }

    // For/while/loop
    if (token.type === 'keyword' && ['for', 'while', 'loop'].includes(token.text)) {
      return this.parseLoopStatement(tokens, pos, source);
    }

    // Return statement
    if (token.type === 'keyword' && token.text === 'return') {
      return this.parseReturnStatement(tokens, pos, source);
    }

    // Expression statement
    return this.parseExpressionStatement(tokens, pos, source);
  }

  private parseFunctionDeclaration(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'function',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      name: '',
      modifiers: [],
    };

    let i = pos;

    // fn keyword
    i++;

    // Async modifier
    if (tokens[i]?.text === 'async') {
      node.modifiers?.push('async');
      node.async = true;
      i++;
    }

    // Function name
    if (tokens[i]?.type === 'identifier') {
      node.name = tokens[i].text;
      i++;
    }

    // Parameters
    if (tokens[i]?.text === '(') {
      const params = this.parseParameterList(tokens, i, source);
      node.children = params.children;
      i = params._endPos || i + 1;
    }

    // Return type
    if (tokens[i]?.text === '->') {
      i++;
      if (tokens[i]) {
        node.typeAnnotation = this.parseType(tokens, i);
        i++;
      }
    }

    // Body
    if (tokens[i]?.text === '{') {
      const body = this.parseBlock(tokens, i, source);
      node.children?.push(body);
      i = body._endPos || i + 1;
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseVariableDeclaration(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: tokens[pos].text === 'const' ? 'constant' : 'variable',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      name: '',
    };

    let i = pos;

    // keyword
    i++;

    // Variable name
    if (tokens[i]?.type === 'identifier') {
      node.name = tokens[i].text;
      i++;
    }

    // Type annotation
    if (tokens[i]?.text === ':') {
      i++;
      node.typeAnnotation = this.parseType(tokens, i);
      while (i < tokens.length && tokens[i].offset < (node.offset || 0) + node.length + 100) {
        if (tokens[i].type !== 'whitespace') break;
        i++;
        if (tokens[i]?.type === 'identifier' || tokens[i]?.text === ':') break;
        i++;
      }
    }

    // Initializer
    if (tokens[i]?.text === '=') {
      i++;
      const value = this.parseExpression(tokens, i, source);
      if (value) {
        node.children = [value];
        i = value._endPos || i + 1;
      }
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseTypeDeclaration(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const kind = tokens[pos].text as 'struct' | 'class' | 'interface' | 'enum' | 'trait';
    const startToken = tokens[pos];
    
    const node: WClangNode = {
      id: this.generateId(),
      type: kind,
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      name: '',
      members: [],
    };

    let i = pos;

    // Keyword
    i++;

    // Name
    if (tokens[i]?.type === 'identifier') {
      node.name = tokens[i].text;
      i++;
    }

    // Generic parameters
    if (tokens[i]?.text === '<') {
      i++;
      // Skip generic params for now
      while (i < tokens.length && tokens[i]?.text !== '>') {
        i++;
      }
      i++;
    }

    // Heritage (extends/implements)
    while (i < tokens.length && ['extends', 'implements', ':'].includes(tokens[i]?.text || '')) {
      i++;
      if (tokens[i]?.type === 'identifier') {
        i++;
      }
    }

    // Body
    if (tokens[i]?.text === '{') {
      i++;
      while (i < tokens.length && tokens[i]?.text !== '}') {
        const member = this.parseStatement(tokens, i, source);
        if (member) {
          node.members?.push(member);
          i = member._endPos || i + 1;
        } else {
          i++;
        }
      }
      if (tokens[i]?.text === '}') {
        i++;
      }
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseImportStatement(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'import',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
    };

    let i = pos;

    // import/use keyword
    i++;

    // Path
    while (i < tokens.length && tokens[i]?.text !== ';' && tokens[i]?.text !== '\n') {
      if (tokens[i]?.type === 'string' || tokens[i]?.type === 'identifier') {
        if (!node.text) {
          node.text = tokens[i].text;
        } else {
          node.text += tokens[i].text;
        }
      }
      i++;
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseIfStatement(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'if',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos;

    // if keyword
    i++;

    // Condition
    const condition = this.parseExpression(tokens, i, source);
    if (condition) {
      node.children = [condition];
      i = condition._endPos || i + 1;
    }

    // Then branch
    if (tokens[i]?.text === '{') {
      const thenBranch = this.parseBlock(tokens, i, source);
      node.children?.push(thenBranch);
      i = thenBranch._endPos || i + 1;
    }

    // Else branch
    if (tokens[i]?.text === 'else') {
      i++;
      if (tokens[i]?.text === '{') {
        const elseBranch = this.parseBlock(tokens, i, source);
        const elseNode: WClangNode = {
          id: this.generateId(),
          type: 'else',
          line: tokens[i - 1].line,
          column: tokens[i - 1].column,
          offset: tokens[i - 1].offset,
          length: 0,
          endLine: tokens[i - 1].line,
          endColumn: tokens[i - 1].column,
          children: [elseBranch],
        };
        node.children?.push(elseNode);
        i = elseBranch._endPos || i + 1;
      } else if (tokens[i]?.text === 'if') {
        const elseIf = this.parseIfStatement(tokens, i, source);
        node.children?.push(elseIf);
        i = elseIf._endPos || i + 1;
      }
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseMatchStatement(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'match',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos;

    // match keyword
    i++;

    // Subject expression
    const subject = this.parseExpression(tokens, i, source);
    if (subject) {
      node.children = [subject];
      i = subject._endPos || i + 1;
    }

    // Cases
    if (tokens[i]?.text === '{') {
      i++;
      while (i < tokens.length && tokens[i]?.text !== '}') {
        const caseNode = this.parseMatchCase(tokens, i, source);
        if (caseNode) {
          node.children?.push(caseNode);
          i = caseNode._endPos || i + 1;
        } else {
          i++;
        }
      }
      if (tokens[i]?.text === '}') {
        i++;
      }
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseMatchCase(tokens: WClangToken[], pos: number, source: string): WClangNode | null {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'matchCase',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos;

    // Pattern
    while (i < tokens.length && tokens[i]?.text !== '=>' && tokens[i]?.text !== ',') {
      i++;
    }

    // Arrow
    if (tokens[i]?.text === '=>') {
      i++;
    }

    // Body
    const body = this.parseExpression(tokens, i, source);
    if (body) {
      node.children = [body];
      i = body._endPos || i + 1;
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseLoopStatement(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const kind = tokens[pos].text as 'for' | 'while' | 'loop';
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: kind,
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos;
    i++;

    // For loop has a pattern
    if (kind === 'for') {
      while (i < tokens.length && tokens[i]?.text !== 'in') {
        i++;
      }
      if (tokens[i]?.text === 'in') {
        i++;
      }
      // Iterable
      while (i < tokens.length && tokens[i]?.text !== '{') {
        i++;
      }
    } else {
      // While has condition
      const condition = this.parseExpression(tokens, i, source);
      if (condition) {
        node.children = [condition];
        i = condition._endPos || i + 1;
      }
    }

    // Body
    if (tokens[i]?.text === '{') {
      const body = this.parseBlock(tokens, i, source);
      node.children?.push(body);
      i = body._endPos || i + 1;
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseReturnStatement(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'return',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
    };

    let i = pos + 1;

    // Expression
    if (tokens[i] && tokens[i].text !== ';' && tokens[i].text !== '\n') {
      const value = this.parseExpression(tokens, i, source);
      if (value) {
        node.children = [value];
        i = value._endPos || i + 1;
      }
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseExpressionStatement(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const expr = this.parseExpression(tokens, pos, source);
    return expr || this.createErrorNode(tokens[pos], source);
  }

  private parseExpression(tokens: WClangToken[], pos: number, source: string): WClangNode | null {
    if (pos >= tokens.length) return null;

    const token = tokens[pos];

    // Identifier
    if (token.type === 'identifier') {
      const node: WClangNode = {
        id: this.generateId(),
        type: 'identifier',
        text: token.text,
        name: token.text,
        line: token.line,
        column: token.column,
        offset: token.offset,
        length: token.length,
        endLine: token.line,
        endColumn: token.column + token.length,
      };

      // Check for method call
      let i = pos + 1;
      if (tokens[i]?.text === '(') {
        return this.parseCallExpression(tokens, pos, source);
      }

      (node as any)._endPos = pos + 1;
      return node;
    }

    // String literal
    if (token.type === 'string') {
      return {
        id: this.generateId(),
        type: 'string',
        text: token.text,
        value: this.unescapeString(token.text),
        line: token.line,
        column: token.column,
        offset: token.offset,
        length: token.length,
        endLine: token.line,
        endColumn: token.column + token.length,
        _endPos: pos + 1,
      } as WClangNode;
    }

    // Number literal
    if (token.type === 'number' || token.type === 'float') {
      return {
        id: this.generateId(),
        type: 'number',
        text: token.text,
        value: parseFloat(token.text),
        line: token.line,
        column: token.column,
        offset: token.offset,
        length: token.length,
        endLine: token.line,
        endColumn: token.column + token.length,
        _endPos: pos + 1,
      } as WClangNode;
    }

    // Boolean
    if (token.type === 'keyword' && ['true', 'false'].includes(token.text)) {
      return {
        id: this.generateId(),
        type: 'boolean',
        text: token.text,
        value: token.text === 'true',
        line: token.line,
        column: token.column,
        offset: token.offset,
        length: token.length,
        endLine: token.line,
        endColumn: token.column + token.length,
        _endPos: pos + 1,
      } as WClangNode;
    }

    // Parenthesized expression
    if (token.text === '(') {
      return this.parseParenthesizedExpression(tokens, pos, source);
    }

    // Lambda
    if (token.text === '|') {
      return this.parseLambdaExpression(tokens, pos, source);
    }

    return null;
  }

  private parseCallExpression(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'functionCall',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      name: startToken.text,
      children: [],
    };

    let i = pos;

    // Function name
    i++;

    // Arguments
    if (tokens[i]?.text === '(') {
      i++;
      while (i < tokens.length && tokens[i]?.text !== ')') {
        const arg = this.parseExpression(tokens, i, source);
        if (arg) {
          node.children?.push(arg);
          i = arg._endPos || i + 1;
        } else {
          i++;
        }
        if (tokens[i]?.text === ',') {
          i++;
        }
      }
      if (tokens[i]?.text === ')') {
        i++;
      }
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseParenthesizedExpression(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'expressionStatement',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos + 1;

    while (i < tokens.length && tokens[i]?.text !== ')') {
      const expr = this.parseExpression(tokens, i, source);
      if (expr) {
        node.children?.push(expr);
        i = expr._endPos || i + 1;
      } else {
        i++;
      }
      if (tokens[i]?.text === ',') {
        i++;
      }
    }

    if (tokens[i]?.text === ')') {
      i++;
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseLambdaExpression(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'lambda',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos;
    i++; // |

    // Parameters
    while (i < tokens.length && tokens[i]?.text !== '|') {
      if (tokens[i]?.type === 'identifier') {
        const param: WClangNode = {
          id: this.generateId(),
          type: 'parameter',
          name: tokens[i].text,
          line: tokens[i].line,
          column: tokens[i].column,
          offset: tokens[i].offset,
          length: tokens[i].length,
          endLine: tokens[i].line,
          endColumn: tokens[i].column + tokens[i].length,
        };
        node.children?.push(param);
      }
      i++;
      if (tokens[i]?.text === ',') i++;
    }

    if (tokens[i]?.text === '|') i++;

    // Arrow
    if (tokens[i]?.text === '->') i++;

    // Body
    const body = this.parseExpression(tokens, i, source);
    if (body) {
      node.children?.push(body);
      i = body._endPos || i + 1;
    }

    (node as any)._endPos = i;
    return node;
  }

  private parseParameterList(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'block',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
    };

    let i = pos + 1; // Skip (

    while (i < tokens.length && tokens[i]?.text !== ')') {
      if (tokens[i]?.type === 'identifier') {
        const param: WClangNode = {
          id: this.generateId(),
          type: 'parameter',
          name: tokens[i].text,
          line: tokens[i].line,
          column: tokens[i].column,
          offset: tokens[i].offset,
          length: tokens[i].length,
          endLine: tokens[i].line,
          endColumn: tokens[i].column + tokens[i].length,
        };

        // Type annotation
        let j = i + 1;
        if (tokens[j]?.text === ':') {
          j++;
          param.typeAnnotation = this.parseType(tokens, j);
        }

        node.children?.push(param);
        i = j;
      }

      if (tokens[i]?.text === ',') i++;
      i++;
    }

    if (tokens[i]?.text === ')') {
      (node as any)._endPos = i + 1;
    }

    return node;
  }

  private parseBlock(tokens: WClangToken[], pos: number, source: string): WClangNode {
    const startToken = tokens[pos];
    const node: WClangNode = {
      id: this.generateId(),
      type: 'block',
      line: startToken.line,
      column: startToken.column,
      offset: startToken.offset,
      length: 0,
      endLine: startToken.line,
      endColumn: startToken.column,
      children: [],
      statements: [],
    };

    let i = pos + 1; // Skip {

    while (i < tokens.length && tokens[i]?.text !== '}') {
      const stmt = this.parseStatement(tokens, i, source);
      if (stmt) {
        node.children?.push(stmt);
        node.statements?.push(stmt);
        i = stmt._endPos || i + 1;
      } else {
        i++;
      }
    }

    if (tokens[i]?.text === '}') {
      (node as any)._endPos = i + 1;
    }

    return node;
  }

  private parseType(tokens: WClangToken[], pos: number): string {
    let type = '';
    let i = pos;

    while (i < tokens.length) {
      const token = tokens[i];
      if (!token || token.type === 'whitespace' || token.type === 'newline' ||
          token.text === ',' || token.text === ')' || token.text === '{' ||
          token.text === ';' || token.text === '=') {
        break;
      }
      type += token.text;
      i++;
    }

    return type.trim();
  }

  private unescapeString(str: string): string {
    return str
      .replace(/\\n/g, '\n')
      .replace(/\\t/g, '\t')
      .replace(/\\r/g, '\r')
      .replace(/\\"/g, '"')
      .replace(/\\'/g, "'")
      .replace(/\\\\/g, '\\');
  }

  private createErrorNode(token: WClangToken | undefined, source: string): WClangNode {
    if (!token) {
      return {
        id: this.generateId(),
        type: 'error',
        line: 1,
        column: 1,
        endLine: 1,
        endColumn: 1,
        offset: 0,
        length: 0,
      };
    }

    return {
      id: this.generateId(),
      type: 'error',
      text: token.text,
      line: token.line,
      column: token.column,
      offset: token.offset,
      length: token.length,
      endLine: token.line,
      endColumn: token.column + token.length,
    };
  }

  // ============================================================================
  // Cache and Error Management
  // ============================================================================

  private errors: ParseError[] = [];

  private clearErrors(): void {
    this.errors = [];
  }

  private addError(code: string, message: string, line: number, column: number, length: number): void {
    this.errors.push({ code, message, line, column, length });
  }

  private getErrors(): ParseError[] {
    return [...this.errors];
  }

  private updateCaches(source: string, tokens: WClangToken[], ast: WClangNode): void {
    // Token cache
    const sourceHash = this.hashSource(source);
    this.tokenCache.set(sourceHash, tokens);

    // AST cache
    this.astCache.set(sourceHash, ast);

    // Prune caches if too large
    if (this.tokenCache.size > this.MAX_CACHE_SIZE) {
      const keys = Array.from(this.tokenCache.keys());
      for (const key of keys.slice(0, 10)) {
        this.tokenCache.delete(key);
        this.astCache.delete(key);
      }
    }
  }

  private hashSource(source: string): string {
    let hash = 0;
    for (let i = 0; i < source.length; i++) {
      const char = source.charCodeAt(i);
      hash = ((hash << 5) - hash) + char;
      hash = hash & hash;
    }
    return hash.toString(36);
  }

  private computeChanges(oldSource: string, newSource: string): Array<{ start: number; end: number; newLength: number }> {
    const changes: Array<{ start: number; end: number; newLength: number }> = [];

    // Simple line-based diff
    const oldLines = oldSource.split('\n');
    const newLines = newSource.split('\n');

    let i = 0;
    while (i < Math.max(oldLines.length, newLines.length)) {
      const oldLine = oldLines[i] || '';
      const newLine = newLines[i] || '';

      if (oldLine !== newLine) {
        let end = i;
        while (end < Math.max(oldLines.length, newLines.length)) {
          const nextOldLine = oldLines[end + 1] || '';
          const nextNewLine = newLines[end + 1] || '';
          if (nextOldLine === nextNewLine) break;
          end++;
        }

        changes.push({
          start: oldLines.slice(0, i).join('\n').length + i,
          end: oldLines.slice(0, end + 1).join('\n').length + end,
          newLength: newLines.slice(0, Math.max(i + 1, newLines.length)).join('\n').length + Math.max(i, newLines.length - 1),
        });
      }

      i++;
    }

    return changes;
  }

  private estimateChangeImpact(changes: Array<{ start: number; end: number; newLength: number }>, source: string): number {
    let totalChanged = 0;
    for (const change of changes) {
      totalChanged += change.newLength - (change.end - change.start);
    }
    return totalChanged / source.length;
  }

  private incrementalTokenize(newSource: string, oldTokens: WClangToken[], changes: Array<{ start: number; end: number; newLength: number }>): WClangToken[] {
    // For simplicity, just re-tokenize the whole thing
    // A production implementation would be smarter
    return this.tokenize(newSource);
  }

  private incrementalParseAST(tokens: WClangToken[], newSource: string, oldAst: WClangNode, changes: Array<{ start: number; end: number; newLength: number }>): WClangNode {
    // For now, just re-parse the whole thing
    // A production implementation would do true incremental parsing
    return this.parseProgram(tokens, newSource);
  }

  private reParseForErrors(tokens: WClangToken[]): void {
    // In a full implementation, this would check for syntax errors
  }

  // ============================================================================
  // Utility Methods
  // ============================================================================

  private attachParentReferences(node: WClangNode, parent?: WClangNode): void {
    node.parent = parent;

    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.attachParentReferences(child, node);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
    visitChildren((node as any).parameters);
  }

  private extractDocComments(node: WClangNode, source: string): void {
    // Extract doc comments from previous lines
    const lines = source.split('\n');
    let currentLine = node.line - 2;

    while (currentLine >= 0) {
      const line = lines[currentLine];
      const trimmed = line.trim();

      if (trimmed.startsWith('###') || trimmed.startsWith('##')) {
        // Found a doc comment
        node.docComment = trimmed.replace(/^#+\s*/, '');
        break;
      }

      if (trimmed.length > 0 && !trimmed.startsWith('//')) {
        break;
      }

      currentLine--;
    }

    // Recurse
    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.extractDocComments(child, source);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private computeRanges(node: WClangNode, source: string): void {
    if (node.children && node.children.length > 0) {
      const first = node.children[0];
      const last = node.children[node.children.length - 1];

      node.offset = first.offset;
      node.line = first.line;
      node.column = first.column;

      const lastChild = last as any;
      if (lastChild.endOffset !== undefined) {
        node.length = lastChild.endOffset - node.offset;
        node.endLine = lastChild.endLine || lastChild.line;
        node.endColumn = lastChild.endColumn || lastChild.column;
      }
    }

    if (!node.range) {
      node.range = this.nodeToRange(node);
    }

    // Recurse
    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.computeRanges(child, source);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private isInRange(node: WClangNode, offset: number): boolean {
    const start = node.offset || 0;
    const end = (node.offset || 0) + (node.length || 0);
    return offset >= start && offset <= end;
  }

  private nodeToRange(node: WClangNode): Range {
    return {
      start: { line: node.line - 1, character: node.column },
      end: { line: (node.endLine || node.line) - 1, character: node.endColumn || node.column },
    };
  }

  private collectFoldingRanges(node: WClangNode, ranges: FoldingRange[]): void {
    if (!node) return;

    // Block folding
    if (node.type === 'block' && node.children && node.children.length > 0) {
      const first = node.children[0];
      const last = node.children[node.children.length - 1];
      if (first && last) {
        ranges.push({
          startLine: first.line - 1,
          startCharacter: first.column,
          endLine: (last.endLine || last.line) - 1,
          endCharacter: last.endColumn || last.column,
          kind: 'region',
        });
      }
    }

    // Type declaration folding
    if (['class', 'struct', 'interface', 'enum', 'trait', 'impl'].includes(node.type) && (node as any).members) {
      const members = (node as any).members as WClangNode[];
      if (members.length > 0) {
        const first = members[0];
        const last = members[members.length - 1];
        ranges.push({
          startLine: first.line - 1,
          startCharacter: first.column,
          endLine: (last.endLine || last.line) - 1,
          endCharacter: last.endColumn || last.column,
          kind: 'region',
        });
      }
    }

    // Comment folding
    if (node.type === 'comment' && node.text) {
      const lines = node.text.split('\n');
      if (lines.length > 2) {
        ranges.push({
          startLine: node.line - 1,
          startCharacter: node.column,
          endLine: node.line + lines.length - 2,
          endCharacter: lines[lines.length - 1].length,
          kind: 'comment',
        });
      }
    }

    // Recurse
    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.collectFoldingRanges(child, ranges);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private collectTypeAnnotations(node: WClangNode, results: WClangNode[]): void {
    if (node.typeAnnotation) {
      results.push(node);
    }

    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.collectTypeAnnotations(child, results);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
    visitChildren((node as any).parameters);
  }

  private collectParameters(node: WClangNode, results: WClangNode[]): void {
    if (node.type === 'parameter') {
      results.push(node);
    }

    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.collectParameters(child, results);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).parameters);
  }

  private collectTestNodes(node: WClangNode, results: WClangNode[]): void {
    if (node.type === 'function' && node.name?.startsWith('test_')) {
      results.push(node);
    }

    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.collectTestNodes(child, results);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private collectImplNodes(node: WClangNode, results: WClangNode[]): void {
    if (node.type === 'impl') {
      results.push(node);
    }

    const visitChildren = (children: WClangNode[] | undefined) => {
      if (children) {
        for (const child of children) {
          this.collectImplNodes(child, results);
        }
      }
    };

    visitChildren(node.children);
    visitChildren((node as any).statements);
    visitChildren((node as any).members);
  }

  private generateId(): string {
    return Math.random().toString(36).substring(2, 15);
  }

  private isWhitespace(char: string): boolean {
    return char === ' ' || char === '\t';
  }

  private isDigit(char: string): boolean {
    return char >= '0' && char <= '9';
  }

  private isHexDigit(char: string): boolean {
    return (char >= '0' && char <= '9') || (char >= 'a' && char <= 'f') || (char >= 'A' && char <= 'F');
  }

  private isAlpha(char: string): boolean {
    return (char >= 'a' && char <= 'z') || (char >= 'A' && char <= 'Z') || char === '_' || char === '$';
  }

  private isAlphaNumeric(char: string): boolean {
    return this.isAlpha(char) || this.isDigit(char);
  }
}
