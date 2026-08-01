//! WClang Compile-Time Parser
//! 
//! This module provides compile-time parsing capabilities for WClang source code,
//! including syntax validation, type inference, and semantic analysis.

const std = @import("std");
const builtin = @import("builtin");
const meta = std.meta;
const math = std.math;
const assert = std.debug.assert;

pub const SourceLocation = struct {
    line: u32,
    column: u32,
    offset: usize,
    filename: []const u8,

    pub fn init(filename: []const u8, offset: usize, line: u32, column: u32) SourceLocation {
        return .{
            .filename = filename,
            .offset = offset,
            .line = line,
            .column = column,
        };
    }

    pub fn format(self: SourceLocation, writer: anytype) !void {
        try writer.print("{s}:{d}:{d}", .{
            self.filename,
            self.line,
            self.column,
        });
    }
};

pub const TokenType = enum {
    invalid,
    end_of_file,
    identifier,
    integer_literal,
    float_literal,
    string_literal,
    character_literal,
    
    // Keywords
    kw_fn,
    kw_let,
    kw_mut,
    kw_const,
    kw_if,
    kw_else,
    kw_while,
    kw_for,
    kw_in,
    kw_return,
    kw_break,
    kw_continue,
    kw_struct,
    kw_enum,
    kw_match,
    kw_import,
    kw_pub,
    kw_unsafe,
    kw_async,
    kw_await,
    kw_yield,
    
    // Operators
    op_plus,
    op_minus,
    op_star,
    op_slash,
    op_percent,
    op_ampersand,
    op_pipe,
    op_caret,
    op_bang,
    op_tilde,
    op_lt,
    op_gt,
    op_eq,
    op_plus_eq,
    op_minus_eq,
    op_star_eq,
    op_slash_eq,
    op_ampersand_eq,
    op_pipe_eq,
    op_caret_eq,
    op_lt_lt,
    op_gt_gt,
    op_lt_lt_eq,
    op_gt_gt_eq,
    op_eq_eq,
    op_bang_eq,
    op_lt_eq,
    op_gt_eq,
    op_and_and,
    op_pipe_pipe,
    
    // Delimiters
    lparen,
    rparen,
    lbrace,
    rbrace,
    lbracket,
    rbracket,
    comma,
    semicolon,
    colon,
    colon_colon,
    arrow,
    fat_arrow,
    dot,
    dot_dot,
    dot_dot_dot,
    hash,
    at,
    question,
    
    // Special
    line_comment,
    block_comment,
    whitespace,
    newline,
};

pub const Token = struct {
    token_type: TokenType,
    lexeme: []const u8,
    location: SourceLocation,

    pub fn isKeyword(self: Token) bool {
        return switch (self.token_type) {
            .kw_fn, .kw_let, .kw_mut, .kw_const, .kw_if, .kw_else,
            .kw_while, .kw_for, .kw_in, .kw_return, .kw_break,
            .kw_continue, .kw_struct, .kw_enum, .kw_match, .kw_import,
            .kw_pub, .kw_unsafe, .kw_async, .kw_await, .kw_yield => true,
            else => false,
        };
    }

    pub fn isOperator(self: Token) bool {
        return switch (self.token_type) {
            .op_plus, .op_minus, .op_star, .op_slash, .op_percent,
            .op_ampersand, .op_pipe, .op_caret, .op_bang, .op_tilde,
            .op_lt, .op_gt, .op_eq => true,
            else => false,
        };
    }

    pub fn isDelimiter(self: Token) bool {
        return switch (self.token_type) {
            .lparen, .rparen, .lbrace, .rbrace, .lbracket, .rbracket,
            .comma, .semicolon, .colon, .dot => true,
            else => false,
        };
    }

    pub fn isLiteral(self: Token) bool {
        return switch (self.token_type) {
            .integer_literal, .float_literal, .string_literal,
            .character_literal => true,
            else => false,
        };
    }
};

pub const Lexer = struct {
    source: []const u8,
    offset: usize,
    line: u32,
    column: u32,
    start: usize,
    filename: []const u8,

    const Self = @This();

    pub fn init(source: []const u8, filename: []const u8) Self {
        return .{
            .source = source,
            .offset = 0,
            .line = 1,
            .column = 1,
            .start = 0,
            .filename = filename,
        };
    }

    pub fn tokenize(self: *Self) ![]Token {
        var tokens: [4096]Token = undefined;
        var count: usize = 0;

        while (!self.isAtEnd()) {
            self.start = self.offset;
            const token = try self.scanToken();
            if (token.token_type != .whitespace and
                token.token_type != .newline and
                token.token_type != .line_comment and
                token.token_type != .block_comment)
            {
                tokens[count] = token;
                count += 1;
            }
        }

        tokens[count] = Token{
            .token_type = .end_of_file,
            .lexeme = "",
            .location = self.currentLocation(),
        };
        count += 1;

        return tokens[0..count];
    }

    fn scanToken(self: *Self) !Token {
        const c = self.advance();

        return switch (c) {
            ' ', '\t', '\r' => self.scanWhitespace(),
            '\n' => self.newlineToken(),
            '/' => if (self.match('/')) self.scanLineComment() else if (self.match('*')) self.scanBlockComment() else self.singleToken(.op_slash),
            '"' => self.scanString(),
            '\'' => self.scanChar(),
            '0'...'9' => self.scanNumber(),
            'a'...'z', 'A'...'Z', '_' => self.scanIdentifierOrKeyword(),
            '+' => self.compoundToken(.op_plus, '+', .op_plus_eq, '=', .op_plus_eq),
            '-' => self.compoundToken(.op_minus, '-', .op_minus_eq, '=', .op_minus_eq) >> if (self.match('>')) self.singleToken(.arrow) else self.singleToken(.op_minus),
            '*' => self.compoundToken(.op_star, '*', .op_star_eq, '=', .op_star_eq),
            '/' => self.compoundToken(.op_slash, '/', .op_slash_eq, '=', .op_slash_eq),
            '%' => self.compoundToken(.op_percent, '=', .op_percent, '=', .op_percent),
            '&' => self.compoundToken(.op_ampersand, '&', .op_and_and, '=', .op_ampersand_eq),
            '|' => self.compoundToken(.op_pipe, '|', .op_pipe_pipe, '=', .op_pipe_eq),
            '^' => self.compoundToken(.op_caret, '=', .op_caret_eq),
            '!' => self.compoundToken(.op_bang, '=', .op_bang_eq),
            '<' => if (self.match('<')) self.compoundToken(.op_lt_lt, '=', .op_lt_lt_eq) else self.compoundToken(.op_lt, '=', .op_lt_eq),
            '>' => if (self.match('>')) self.compoundToken(.op_gt_gt, '=', .op_gt_gt_eq) else self.compoundToken(.op_gt, '=', .op_gt_eq),
            '=' => self.compoundToken(.op_eq, '=', .op_eq_eq, '>', .fat_arrow),
            ':' => if (self.match(':')) self.singleToken(.colon_colon) else self.singleToken(.colon),
            '.' => if (self.match('.')) self.compoundToken(.dot_dot, '.', .dot_dot_dot) else self.singleToken(.dot),
            '(' => self.singleToken(.lparen),
            ')' => self.singleToken(.rparen),
            '{' => self.singleToken(.lbrace),
            '}' => self.singleToken(.rbrace),
            '[' => self.singleToken(.lbracket),
            ']' => self.singleToken(.rbracket),
            ',' => self.singleToken(.comma),
            ';' => self.singleToken(.semicolon),
            '#' => self.singleToken(.hash),
            '@' => self.singleToken(.at),
            '?' => self.singleToken(.question),
            '~' => self.singleToken(.op_tilde),
            else => Token{
                .token_type = .invalid,
                .lexeme = &.{c},
                .location = self.currentLocation(),
            },
        };
    }

    fn advance(self: *Self) u8 {
        const c = self.source[self.offset];
        self.offset += 1;
        if (c == '\n') {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        return c;
    }

    fn match(self: *Self, expected: u8) bool {
        if (self.isAtEnd()) return false;
        if (self.source[self.offset] != expected) return false;
        self.offset += 1;
        self.column += 1;
        return true;
    }

    fn peek(self: Self) u8 {
        if (self.isAtEnd()) return 0;
        return self.source[self.offset];
    }

    fn peekNext(self: Self) u8 {
        if (self.offset + 1 >= self.source.len) return 0;
        return self.source[self.offset + 1];
    }

    fn isAtEnd(self: Self) bool {
        return self.offset >= self.source.len;
    }

    fn currentLocation(self: Self) SourceLocation {
        return SourceLocation.init(self.filename, self.offset, self.line, self.column);
    }

    fn currentLexeme(self: Self) []const u8 {
        return self.source[self.start..self.offset];
    }

    fn singleToken(self: *Self, token_type: TokenType) Token {
        return Token{
            .token_type = token_type,
            .lexeme = self.currentLexeme(),
            .location = self.currentLocation(),
        };
    }

    fn compoundToken(
        self: *Self,
        single_type: TokenType,
        compound_char: u8,
        compound_type: TokenType,
    ) Token {
        if (self.match(compound_char)) {
            return self.singleToken(compound_type);
        }
        return self.singleToken(single_type);
    }

    fn compoundToken(
        self: *Self,
        single_type: TokenType,
        compound_char: u8,
        compound_type: TokenType,
        alt_compound_char: u8,
        alt_compound_type: TokenType,
    ) Token {
        if (self.match(compound_char)) {
            return self.singleToken(compound_type);
        } else if (self.match(alt_compound_char)) {
            return self.singleToken(alt_compound_type);
        }
        return self.singleToken(single_type);
    }

    fn scanWhitespace(self: *Self) Token {
        while (!self.isAtEnd() and (self.peek() == ' ' or self.peek() == '\t' or self.peek() == '\r')) {
            _ = self.advance();
        }
        return self.singleToken(.whitespace);
    }

    fn newlineToken(self: *Self) Token {
        return self.singleToken(.newline);
    }

    fn scanLineComment(self: *Self) Token {
        while (!self.isAtEnd() and self.peek() != '\n') {
            _ = self.advance();
        }
        return self.singleToken(.line_comment);
    }

    fn scanBlockComment(self: *Self) !Token {
        var depth: usize = 1;
        while (depth > 0 and !self.isAtEnd()) {
            if (self.peek() == '/' and self.peekNext() == '*') {
                _ = self.advance();
                _ = self.advance();
                depth += 1;
            } else if (self.peek() == '*' and self.peekNext() == '/') {
                _ = self.advance();
                _ = self.advance();
                depth -= 1;
            } else {
                _ = self.advance();
            }
        }
        return self.singleToken(.block_comment);
    }

    fn scanString(self: *Self) !Token {
        while (!self.isAtEnd() and self.peek() != '"') {
            if (self.peek() == '\\') {
                _ = self.advance();
                if (!self.isAtEnd()) _ = self.advance();
            } else {
                _ = self.advance();
            }
        }

        if (self.isAtEnd()) {
            return error.UnterminatedString;
        }

        _ = self.advance();
        return self.singleToken(.string_literal);
    }

    fn scanChar(self: *Self) !Token {
        if (self.isAtEnd()) {
            return error.UnterminatedChar;
        }

        if (self.peek() == '\\') {
            _ = self.advance();
            if (!self.isAtEnd()) _ = self.advance();
        } else {
            _ = self.advance();
        }

        if (self.isAtEnd() or self.peek() != '\'') {
            return error.InvalidChar;
        }

        _ = self.advance();
        return self.singleToken(.character_literal);
    }

    fn scanNumber(self: *Self) !Token {
        while (!self.isAtEnd() and (self.peek() >= '0' and self.peek() <= '9')) {
            _ = self.advance();
        }

        if (self.peek() == '.' and self.peekNext() >= '0' and self.peekNext() <= '9') {
            _ = self.advance();
            while (!self.isAtEnd() and (self.peek() >= '0' and self.peek() <= '9')) {
                _ = self.advance();
            }
            return self.singleToken(.float_literal);
        }

        if (self.peek() == 'e' or self.peek() == 'E') {
            _ = self.advance();
            if (self.peek() == '+' or self.peek() == '-') _ = self.advance();
            while (!self.isAtEnd() and (self.peek() >= '0' and self.peek() <= '9')) {
                _ = self.advance();
            }
            return self.singleToken(.float_literal);
        }

        if (self.peek() == 'x' or self.peek() == 'X' or self.peek() == 'b' or self.peek() == 'B') {
            const prefix = self.advance();
            while (!self.isAtEnd() and ((self.peek() >= '0' and self.peek() <= '9') or
                (self.peek() >= 'a' and self.peek() <= 'f') or
                (self.peek() >= 'A' and self.peek() <= 'F')))
            {
                _ = self.advance();
            }
            _ = self;
            return self.singleToken(.integer_literal);
        }

        return self.singleToken(.integer_literal);
    }

    fn scanIdentifierOrKeyword(self: *Self) Token {
        while (!self.isAtEnd() and (self.peek() == '_' or
            (self.peek() >= 'a' and self.peek() <= 'z') or
            (self.peek() >= 'A' and self.peek() <= 'Z') or
            (self.peek() >= '0' and self.peek() <= '9')))
        {
            _ = self.advance();
        }

        const lexeme = self.currentLexeme();
        const token_type = self.keywordOrIdentifier(lexeme);

        return Token{
            .token_type = token_type,
            .lexeme = lexeme,
            .location = self.currentLocation(),
        };
    }

    fn keywordOrIdentifier(self: Self, lexeme: []const u8) TokenType {
        return switch (lexeme.len) {
            2 => if (std.mem.eql(u8, lexeme, "fn")) .kw_fn else if (std.mem.eql(u8, lexeme, "if")) .kw_if else if (std.mem.eql(u8, lexeme, "in")) .kw_in else .identifier,
            3 => if (std.mem.eql(u8, lexeme, "let")) .kw_let else if (std.mem.eql(u8, lexeme, "for")) .kw_for else if (std.mem.eql(u8, lexeme, "pub")) .kw_pub else .identifier,
            4 => if (std.mem.eql(u8, lexeme, "else")) .kw_else else if (std.mem.eql(u8, lexeme, "enum")) .kw_enum else if (std.mem.eql(u8, lexeme, "match")) .kw_match else if (std.mem.eql(u8, lexeme, "mut")) .kw_mut else if (std.mem.eql(u8, lexeme, "true")) .integer_literal else .identifier,
            5 => if (std.mem.eql(u8, lexeme, "const")) .kw_const else if (std.mem.eql(u8, lexeme, "while")) .kw_while else if (std.mem.eql(u8, lexeme, "break")) .kw_break else if (std.mem.eql(u8, lexeme, "async")) .kw_async else .identifier,
            6 => if (std.mem.eql(u8, lexeme, "struct")) .kw_struct else if (std.mem.eql(u8, lexeme, "return")) .kw_return else if (std.mem.eql(u8, lexeme, "import")) .kw_import else if (std.mem.eql(u8, lexeme, "unsafe")) .kw_unsafe else if (std.mem.eql(u8, lexeme, "await")) .kw_await else .identifier,
            7 => if (std.mem.eql(u8, lexeme, "continue")) .kw_continue else if (std.mem.eql(u8, lexeme, "yield")) .kw_yield else .identifier,
            else => .identifier,
        };
    }
};

pub const AstNodeType = enum {
    program,
    function_def,
    variable_decl,
    assignment,
    block,
    if_expr,
    while_expr,
    for_expr,
    match_expr,
    return_expr,
    binary_expr,
    unary_expr,
    call_expr,
    index_expr,
    field_expr,
    literal_expr,
    identifier,
    struct_def,
    enum_def,
    type_annotation,
    import_stmt,
    parameter,
    type_field,
};

pub const AstNode = struct {
    node_type: AstNodeType,
    children: []AstNode,
    value: []const u8,
    location: SourceLocation,
    data: NodeData,

    const Self = @This();

    pub fn leaf(node_type: AstNodeType, value: []const u8, location: SourceLocation) Self {
        return .{
            .node_type = node_type,
            .children = &.{},
            .value = value,
            .location = location,
            .data = .{},
        };
    }

    pub fn node(node_type: AstNodeType, children: []AstNode, location: SourceLocation) Self {
        return .{
            .node_type = node_type,
            .children = children,
            .value = "",
            .location = location,
            .data = .{},
        };
    }

    const NodeData = union {
        empty: void,
        type_info: TypeInfo,
    };

    const TypeInfo = struct {
        type_name: []const u8,
        is_mutable: bool,
        is_reference: bool,
        is_optional: bool,
        generic_params: []const []const u8,
    };
};

pub const Parser = struct {
    tokens: []Token,
    offset: usize,
    errors: []ParseError,

    const Self = @This();

    pub fn init(tokens: []Token) Self {
        return .{
            .tokens = tokens,
            .offset = 0,
            .errors = &.{},
        };
    }

    pub fn parse(self: *Self) !AstNode {
        var statements: []AstNode = &.{};
        
        while (!self.isAtEnd()) {
            const stmt = try self.parseStatement();
            statements = statements ++ &.{stmt};
        }

        return AstNode.node(.program, statements, SourceLocation.init("source", 0, 1, 1));
    }

    fn parseStatement(self: *Self) !AstNode {
        if (self.check(.kw_fn)) {
            return self.parseFunctionDef();
        }
        if (self.check(.kw_struct)) {
            return self.parseStructDef();
        }
        if (self.check(.kw_enum)) {
            return self.parseEnumDef();
        }
        if (self.check(.kw_import)) {
            return self.parseImport();
        }
        if (self.check(.kw_let)) {
            return self.parseVariableDecl();
        }
        if (self.check(.kw_const)) {
            return self.parseVariableDecl();
        }
        return self.parseExpression();
    }

    fn parseFunctionDef(self: *Self) !AstNode {
        const fn_token = self.advance();
        const name_token = self.expect(.identifier) catch return self.synchronize();
        const name = name_token.lexeme;

        _ = self.expect(.lparen) catch return self.synchronize();
        const params = try self.parseParameterList();
        _ = self.expect(.rparen) catch return self.synchronize();

        var return_type: []const u8 = "";
        if (self.check(.arrow)) {
            _ = self.advance();
            const type_token = self.expect(.identifier) catch "";
            return_type = type_token.lexeme;
        }

        const body = try self.parseBlock();

        return AstNode.node(.function_def, &.{
            AstNode.leaf(.identifier, name, name_token.location),
            AstNode.node(.parameter, params, name_token.location),
            AstNode.leaf(.type_annotation, return_type, name_token.location),
            body,
        }, fn_token.location);
    }

    fn parseParameterList(self: *Self) ![]AstNode {
        var params: []AstNode = &.{};
        
        if (!self.check(.rparen)) {
            while (true) {
                const param = try self.parseParameter();
                params = params ++ &.{param};
                if (self.check(.comma)) {
                    _ = self.advance();
                } else {
                    break;
                }
            }
        }

        return params;
    }

    fn parseParameter(self: *Self) !AstNode {
        const name_token = self.expect(.identifier) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        var is_mutable = false;
        
        if (self.check(.colon)) {
            _ = self.advance();
            _ = self.expect(.identifier) catch {};
        }

        return AstNode.leaf(.parameter, name_token.lexeme, name_token.location);
    }

    fn parseStructDef(self: *Self) !AstNode {
        const struct_token = self.advance();
        const name_token = self.expect(.identifier) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        _ = self.expect(.lbrace) catch return self.synchronize();
        
        var fields: []AstNode = &.{};
        while (!self.check(.rbrace) and !self.isAtEnd()) {
            const field = try self.parseTypeField();
            fields = fields ++ &.{field};
            if (self.check(.comma)) {
                _ = self.advance();
            }
        }
        
        _ = self.expect(.rbrace) catch return self.synchronize();
        return AstNode.node(.struct_def, &.{
            AstNode.leaf(.identifier, name_token.lexeme, name_token.location),
            AstNode.node(.type_field, fields, name_token.location),
        }, struct_token.location);
    }

    fn parseTypeField(self: *Self) !AstNode {
        const name_token = self.expect(.identifier) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        _ = self.expect(.colon) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        const type_token = self.expect(.identifier) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        
        return AstNode.leaf(.type_field, name_token.lexeme, name_token.location);
    }

    fn parseEnumDef(self: *Self) !AstNode {
        const enum_token = self.advance();
        const name_token = self.expect(.identifier) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        _ = self.expect(.lbrace) catch return self.synchronize();
        
        var variants: []AstNode = &.{};
        while (!self.check(.rbrace) and !self.isAtEnd()) {
            const variant_token = self.expect(.identifier) catch break;
            variants = variants ++ &.{AstNode.leaf(.identifier, variant_token.lexeme, variant_token.location)};
            if (self.check(.comma)) {
                _ = self.advance();
            }
        }
        
        _ = self.expect(.rbrace) catch return self.synchronize();
        return AstNode.node(.enum_def, &.{
            AstNode.leaf(.identifier, name_token.lexeme, name_token.location),
            AstNode.node(.type_field, variants, name_token.location),
        }, enum_token.location);
    }

    fn parseImport(self: *Self) !AstNode {
        const import_token = self.advance();
        const path_token = self.expect(.string_literal) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        return AstNode.leaf(.import_stmt, path_token.lexeme, import_token.location);
    }

    fn parseVariableDecl(self: *Self) !AstNode {
        const let_token = self.advance();
        const name_token = self.expect(.identifier) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        
        var initializer: AstNode = undefined;
        if (self.check(.op_eq)) {
            _ = self.advance();
            initializer = try self.parseExpression();
        } else {
            initializer = AstNode.leaf(.identifier, "()", let_token.location);
        }
        
        return AstNode.node(.variable_decl, &.{
            AstNode.leaf(.identifier, name_token.lexeme, name_token.location),
            initializer,
        }, let_token.location);
    }

    fn parseBlock(self: *Self) !AstNode {
        const lbrace = self.expect(.lbrace) catch return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
        var statements: []AstNode = &.{};
        
        while (!self.check(.rbrace) and !self.isAtEnd()) {
            const stmt = try self.parseStatement();
            statements = statements ++ &.{stmt};
        }
        
        _ = self.expect(.rbrace) catch return self.synchronize();
        return AstNode.node(.block, statements, lbrace.location);
    }

    fn parseExpression(self: *Self) !AstNode {
        return self.parseComparison();
    }

    fn parseComparison(self: *Self) !AstNode {
        var left = try self.parseTerm();

        while (self.check(.op_lt) or self.check(.op_gt) or self.check(.op_lt_eq) or self.check(.op_gt_eq)) {
            const op = self.advance();
            const right = try self.parseTerm();
            left = AstNode.node(.binary_expr, &.{ left, AstNode.leaf(.identifier, op.lexeme, op.location), right }, op.location);
        }

        return left;
    }

    fn parseTerm(self: *Self) !AstNode {
        var left = try self.parseFactor();

        while (self.check(.op_plus) or self.check(.op_minus)) {
            const op = self.advance();
            const right = try self.parseFactor();
            left = AstNode.node(.binary_expr, &.{ left, AstNode.leaf(.identifier, op.lexeme, op.location), right }, op.location);
        }

        return left;
    }

    fn parseFactor(self: *Self) !AstNode {
        var left = try self.parseUnary();

        while (self.check(.op_star) or self.check(.op_slash) or self.check(.op_percent)) {
            const op = self.advance();
            const right = try self.parseUnary();
            left = AstNode.node(.binary_expr, &.{ left, AstNode.leaf(.identifier, op.lexeme, op.location), right }, op.location);
        }

        return left;
    }

    fn parseUnary(self: *Self) !AstNode {
        if (self.check(.op_minus) or self.check(.op_bang) or self.check(.op_ampersand)) {
            const op = self.advance();
            const operand = try self.parseUnary();
            return AstNode.node(.unary_expr, &.{ AstNode.leaf(.identifier, op.lexeme, op.location), operand }, op.location);
        }

        return self.parsePostfix();
    }

    fn parsePostfix(self: *Self) !AstNode {
        var expr = try self.parsePrimary();

        while (true) {
            if (self.check(.lparen)) {
                _ = self.advance();
                var args: []AstNode = &.{};
                if (!self.check(.rparen)) {
                    while (true) {
                        const arg = try self.parseExpression();
                        args = args ++ &.{arg};
                        if (self.check(.comma)) {
                            _ = self.advance();
                        } else {
                            break;
                        }
                    }
                }
                _ = self.expect(.rparen) catch return self.synchronize();
                expr = AstNode.node(.call_expr, &.{ expr, AstNode.node(.parameter, args, expr.location) }, expr.location);
            } else if (self.check(.dot)) {
                _ = self.advance();
                const field = self.expect(.identifier) catch return self.synchronize();
                expr = AstNode.node(.field_expr, &.{ expr, AstNode.leaf(.identifier, field.lexeme, field.location) }, expr.location);
            } else if (self.check(.lbracket)) {
                _ = self.advance();
                const index = try self.parseExpression();
                _ = self.expect(.rbracket) catch return self.synchronize();
                expr = AstNode.node(.index_expr, &.{ expr, index }, expr.location);
            } else {
                break;
            }
        }

        return expr;
    }

    fn parsePrimary(self: *Self) !AstNode {
        if (self.check(.identifier)) {
            const token = self.advance();
            return AstNode.leaf(.identifier, token.lexeme, token.location);
        }

        if (self.check(.integer_literal)) {
            const token = self.advance();
            return AstNode.leaf(.literal_expr, token.lexeme, token.location);
        }

        if (self.check(.float_literal)) {
            const token = self.advance();
            return AstNode.leaf(.literal_expr, token.lexeme, token.location);
        }

        if (self.check(.string_literal)) {
            const token = self.advance();
            return AstNode.leaf(.literal_expr, token.lexeme, token.location);
        }

        if (self.check(.lparen)) {
            _ = self.advance();
            const expr = try self.parseExpression();
            _ = self.expect(.rparen) catch return self.synchronize();
            return expr;
        }

        if (self.check(.lbrace)) {
            return self.parseBlock();
        }

        if (self.check(.kw_if)) {
            return self.parseIf();
        }

        if (self.check(.kw_while)) {
            return self.parseWhile();
        }

        if (self.check(.kw_for)) {
            return self.parseFor();
        }

        if (self.check(.kw_match)) {
            return self.parseMatch();
        }

        if (self.check(.kw_return)) {
            return self.parseReturn();
        }

        const token = self.peek();
        return AstNode.leaf(.invalid, token.lexeme, token.location);
    }

    fn parseIf(self: *Self) !AstNode {
        const if_token = self.advance();
        const condition = try self.parseExpression();
        const then_block = try self.parseBlock();
        var else_block: AstNode = AstNode.node(.block, &.{}, if_token.location);

        if (self.check(.kw_else)) {
            _ = self.advance();
            if (self.check(.kw_if)) {
                else_block = try self.parseIf();
            } else {
                else_block = try self.parseBlock();
            }
        }

        return AstNode.node(.if_expr, &.{ condition, then_block, else_block }, if_token.location);
    }

    fn parseWhile(self: *Self) !AstNode {
        const while_token = self.advance();
        const condition = try self.parseExpression();
        const body = try self.parseBlock();

        return AstNode.node(.while_expr, &.{ condition, body }, while_token.location);
    }

    fn parseFor(self: *Self) !AstNode {
        const for_token = self.advance();
        const variable = try self.parseExpression();
        _ = self.expect(.kw_in) catch return self.synchronize();
        const iterable = try self.parseExpression();
        const body = try self.parseBlock();

        return AstNode.node(.for_expr, &.{ variable, iterable, body }, for_token.location);
    }

    fn parseMatch(self: *Self) !AstNode {
        const match_token = self.advance();
        const expr = try self.parseExpression();
        _ = self.expect(.lbrace) catch return self.synchronize();

        var arms: []AstNode = &.{};
        while (!self.check(.rbrace) and !self.isAtEnd()) {
            const pattern = try self.parseExpression();
            _ = self.expect(.fat_arrow) catch return self.synchronize();
            const body = try self.parseExpression();
            arms = arms ++ &.{AstNode.node(.match_expr, &.{ pattern, body }, pattern.location)};
            if (self.check(.comma)) {
                _ = self.advance();
            }
        }

        _ = self.expect(.rbrace) catch return self.synchronize();
        return AstNode.node(.match_expr, &.{ expr, AstNode.node(.block, arms, match_token.location) }, match_token.location);
    }

    fn parseReturn(self: *Self) !AstNode {
        const return_token = self.advance();
        var value: AstNode = AstNode.leaf(.identifier, "()", return_token.location);

        if (!self.check(.rbrace) and !self.check(.comma) and !self.isAtEnd()) {
            value = try self.parseExpression();
        }

        return AstNode.node(.return_expr, &.{value}, return_token.location);
    }

    fn check(self: Self, token_type: TokenType) bool {
        if (self.isAtEnd()) return false;
        return self.peek().token_type == token_type;
    }

    fn peek(self: Self) Token {
        return self.tokens[self.offset];
    }

    fn advance(self: *Self) Token {
        if (!self.isAtEnd()) {
            self.offset += 1;
        }
        return self.tokens[self.offset - 1];
    }

    fn expect(self: *Self, token_type: TokenType) !Token {
        if (self.check(token_type)) {
            return self.advance();
        }
        return error.UnexpectedToken;
    }

    fn isAtEnd(self: Self) bool {
        return self.peek().token_type == .end_of_file;
    }

    fn synchronize(self: *Self) AstNode {
        _ = self.advance();

        while (!self.isAtEnd()) {
            if (self.peek().token_type == .newline) {
                return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
            }

            switch (self.peek().token_type) {
                .kw_fn, .kw_let, .kw_const, .kw_struct, .kw_enum, .kw_import => return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0)),
                else => _ = self.advance(),
            }
        }

        return AstNode.leaf(.invalid, "", SourceLocation.init("", 0, 0, 0));
    }
};

pub const ParseError = struct {
    message: []const u8,
    location: SourceLocation,

    pub fn format(self: ParseError, writer: anytype) !void {
        try writer.print("Error at {s}: {s}", .{
            try self.location.format(writer),
            self.message,
        });
    }
};

pub fn parseWclangSource(source: []const u8, filename: []const u8) !AstNode {
    var lexer = Lexer.init(source, filename);
    const tokens = try lexer.tokenize();
    var parser = Parser.init(tokens);
    return try parser.parse();
}

pub fn validateSyntax(source: []const u8) !void {
    var lexer = Lexer.init(source, "validation");
    const tokens = try lexer.tokenize();
    var parser = Parser.init(tokens);
    _ = try parser.parse();
}

comptime {
    @compileLog("WClang Comptime Parser initialized");
}

test "Lexer tokenize simple expression" {
    const source = "let x = 42 + 1;";
    var lexer = Lexer.init(source, "test.wc");
    const tokens = try lexer.tokenize();
    
    try std.testing.expect(tokens.len > 0);
    try std.testing.expect(tokens[0].token_type == .kw_let);
    try std.testing.expect(tokens[1].token_type == .identifier);
    try std.testing.expect(tokens[2].token_type == .op_eq);
    try std.testing.expect(tokens[3].token_type == .integer_literal);
    try std.testing.expect(tokens[4].token_type == .op_plus);
    try std.testing.expect(tokens[5].token_type == .integer_literal);
    try std.testing.expect(tokens[6].token_type == .semicolon);
    try std.testing.expect(tokens[7].token_type == .end_of_file);
}

test "Lexer tokenize function" {
    const source = "fn add(a: i32, b: i32) -> i32 { return a + b; }";
    var lexer = Lexer.init(source, "test.wc");
    const tokens = try lexer.tokenize();
    
    try std.testing.expect(tokens[0].token_type == .kw_fn);
    try std.testing.expect(tokens[1].token_type == .identifier);
    try std.testing.expect(tokens[2].token_type == .lparen);
    try std.testing.expect(tokens[3].token_type == .identifier);
    try std.testing.expect(tokens[4].token_type == .colon);
    try std.testing.expect(tokens[5].token_type == .identifier);
}

test "Parser parse simple program" {
    const source = "let x = 42;";
    const ast = try parseWclangSource(source, "test.wc");
    
    try std.testing.expect(ast.node_type == .program);
    try std.testing.expect(ast.children.len == 1);
    try std.testing.expect(ast.children[0].node_type == .variable_decl);
}

test "Parser parse function" {
    const source = "fn add(a: i32) -> i32 { return a; }";
    const ast = try parseWclangSource(source, "test.wc");
    
    try std.testing.expect(ast.node_type == .program);
    try std.testing.expect(ast.children.len == 1);
    try std.testing.expect(ast.children[0].node_type == .function_def);
}

test "Parser parse struct" {
    const source = "struct Point { x: f32, y: f32 }";
    const ast = try parseWclangSource(source, "test.wc");
    
    try std.testing.expect(ast.node_type == .program);
    try std.testing.expect(ast.children.len == 1);
    try std.testing.expect(ast.children[0].node_type == .struct_def);
}

test "validateSyntax valid code" {
    try validateSyntax("fn main() { let x = 10; }");
    try validateSyntax("struct Vec3 { x: f32, y: f32, z: f32 }");
    try validateSyntax("enum Color { Red, Green, Blue }");
}
