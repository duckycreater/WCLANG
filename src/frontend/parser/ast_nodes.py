# ast_nodes.py - WC Programming Language v1.0 - OFFICIAL & FINAL
# Tác giả: Minh Duc Nguyen
# Ngày hoàn thiện: December 02, 2025

from __future__ import annotations
from typing import List, Optional, Any, Union, Literal
from dataclasses import dataclass, field

# ============================
# BASE
# ============================

@dataclass(kw_only=True)
class ASTNode:
    line: int = 0
    column: int = 0
    attributes: List["AttributeNode"] = field(default_factory=list)

# ============================
# LITERALS
# ============================

@dataclass
class IntLiteral(ASTNode):
    value: int
    def __repr__(self): return f"{self.value}"

@dataclass
class FloatLiteral(ASTNode):
    value: float
    def __repr__(self): return f"{self.value}"

@dataclass
class StringLiteral(ASTNode):
    value: str  # đã unescaped
    def __repr__(self): return f'"{self.value}"'

@dataclass
class BoolLiteral(ASTNode):
    value: bool
    def __repr__(self): return "true" if self.value else "false"

@dataclass
class NullLiteral(ASTNode):
    def __repr__(self): return "null"

# ============================
# COLLECTIONS
# ============================

@dataclass
class ArrayLiteral(ASTNode):
    elements: List[Expr]
    def __repr__(self): return f"[{', '.join(map(str, self.elements))}]"

@dataclass
class MapLiteral(ASTNode):
    pairs: List[tuple[Union[str, Expr], Expr]]  # key có thể là string hoặc expr
    def __repr__(self):
        items = [f"{k}: {v}" if isinstance(k, str) else f'[{k}]: {v}' for k, v in self.pairs]
        return "{" + ", ".join(items) + "}"

# ============================
# EXPRESSIONS
# ============================

class Expr(ASTNode):
    pass

@dataclass
class Identifier(Expr):
    name: str
    def __repr__(self): return self.name

@dataclass
class BinaryOp(Expr):
    left: Expr
    op: str
    right: Expr
    def __repr__(self): return f"({self.left} {self.op} {self.right})"

@dataclass
class UnaryOp(Expr):
    op: str
    operand: Expr
    def __repr__(self): return f"{self.op}{self.operand}"

@dataclass
class Assignment(Expr):
    target: Expr
    op: str  # "=", "+=", "-=", "*=", "/="
    value: Expr
    def __repr__(self): return f"{self.target} {self.op} {self.value}"

@dataclass
class Call(Expr):
    callee: Expr
    args: List[Expr]
    type_args: List[Any] = field(default_factory=list) # List[Type] ideally
    def __repr__(self):
        targs = f"<{', '.join(map(str, self.type_args))}>" if self.type_args else ""
        return f"{self.callee}{targs}({', '.join(map(str, self.args))})"

@dataclass
class MemberAccess(Expr):
    obj: Expr
    member: str
    optional: bool = False
    def __repr__(self):
        chain = "?." if self.optional else "."
        return f"{self.obj}{chain}{self.member}"

@dataclass
class GenericInstantiation(Expr):
    target: Expr
    type_args: List[Any]
    def __repr__(self):
        targs = f"<{', '.join(map(str, self.type_args))}>"
        return f"{self.target}::{targs}"

@dataclass
class IndexAccess(Expr):
    obj: Expr
    index: Expr
    def __repr__(self): return f"{self.obj}[{self.index}]"

@dataclass
class TernaryExpr(Expr):
    cond: Expr
    then_expr: Expr
    else_expr: Expr
    def __repr__(self): return f"{self.cond} ? {self.then_expr} : {self.else_expr}"

@dataclass
class ElvisOp(Expr):
    expr: Expr
    fallback: Expr
    def __repr__(self): return f"{self.expr} ?: {self.fallback}"

@dataclass
class RangeExpr(Expr):
    start: Expr
    end: Expr
    inclusive: bool = True
    def __repr__(self): return f"{self.start}..{self.end}"

@dataclass
class LambdaExpr(Expr):
    params: List["Param"]
    body: Union["Block", Expr]  # single expr hoặc block
    def __repr__(self):
        p = ", ".join(str(param) for param in self.params)
        arrow = "=>"
        return f"({p}) {arrow} {self.body}"

@dataclass
class ForceUnwrap(Expr):
    expr: Expr
    def __repr__(self): return f"{self.expr}!"

@dataclass
class StructLiteral(Expr):
    name: str
    fields: List[tuple[str, Expr]]
    def __repr__(self):
        items = [f"{name}: {value}" for name, value in self.fields]
        return f"{self.name} {{ {', '.join(items)} }}"

@dataclass
class TensorLiteral(Expr):
    value: Expr
    def __repr__(self): return f"tensor {self.value}"

@dataclass
class HtmlLiteral(Expr):
    tag: str
    attrs: List[tuple[str, str]]
    children: List[Expr]
    def __repr__(self): return f"html<{self.tag}>..."

@dataclass
class TypeofExpr(Expr):
    expr: Expr
    def __repr__(self): return f"typeof({self.expr})"

@dataclass
class MacroDecl(ASTNode):
    name: str
    params: List[str]
    body: "Block"

@dataclass
class CapabilityDecl(ASTNode):
    capabilities: List[str]

@dataclass
class AttributeNode(ASTNode):
    name: str
    args: List[Expr]

# ============================
# DECLARATIONS & STATEMENTS
# ============================

@dataclass
class GenericParam(ASTNode):
    name: str
    bound: Optional[str] = None # e.g. T: Show
    def __repr__(self):
        b = f": {self.bound}" if self.bound else ""
        return f"{self.name}{b}"

@dataclass
class Constraint(ASTNode):
    param: str
    trait: str
    def __repr__(self): return f"{self.param}: {self.trait}"

@dataclass
class Param(ASTNode):
    name: str
    type_ann: Optional[str] = None
    def __repr__(self):
        return self.name if self.type_ann is None else f"{self.name}: {self.type_ann}"

@dataclass
class VarDecl(ASTNode):
    mutable: bool
    name: str
    type_ann: Optional[str]
    value: Expr
    def __repr__(self):
        kind = "var" if self.mutable else "let"
        typ = f": {self.type_ann}" if self.type_ann else ""
        return f"{kind} {self.name}{typ} = {self.value}"

@dataclass
class ConstDecl(ASTNode):
    name: str
    value: Expr
    def __repr__(self): return f"const {self.name} = {self.value}"

@dataclass
class FuncDecl(ASTNode):
    exported: bool
    name: Optional[str]
    params: List[Param]
    return_type: Optional[str]
    body: "Block"
    noalloc: bool = False
    type_params: List[GenericParam] = field(default_factory=list)
    constraints: List[Constraint] = field(default_factory=list)
    def __repr__(self):
        exp = "export " if self.exported else ""
        n = self.name or "<anonymous>"
        t_params = f"<{', '.join(map(str, self.type_params))}>" if self.type_params else ""
        p = ", ".join(map(str, self.params))
        ret = f" -> {self.return_type}" if self.return_type else ""
        where = f" where {', '.join(map(str, self.constraints))}" if self.constraints else ""
        alloc = "noalloc " if self.noalloc else ""
        return f"{exp}{alloc}func {n}{t_params}({p}){ret}{where} {self.body}"

@dataclass
class TraitDecl(ASTNode):
    """trait Name { func signatures... }"""
    name: str
    methods: List[FuncDecl]  # functions without body (usually)
    type_params: List[GenericParam] = field(default_factory=list)
    constraints: List[Constraint] = field(default_factory=list)
    def __repr__(self):
        t_params = f"<{', '.join(map(str, self.type_params))}>" if self.type_params else ""
        where = f" where {', '.join(map(str, self.constraints))}" if self.constraints else ""
        m = "\n    ".join(map(str, self.methods))
        return f"trait {self.name}{t_params}{where} {{\n    {m}\n}}"

@dataclass
class ImplDecl(ASTNode):
    """
    impl Trait for Type { ... }
    OR impl Type { ... } (extension methods / inherent impl)
    """
    target_type: str
    trait_name: Optional[str]
    methods: List[FuncDecl]
    type_params: List[GenericParam] = field(default_factory=list)
    constraints: List[Constraint] = field(default_factory=list)
    def __repr__(self):
        t_params = f"<{', '.join(map(str, self.type_params))}>" if self.type_params else ""
        where = f" where {', '.join(map(str, self.constraints))}" if self.constraints else ""
        m = "\n    ".join(map(str, self.methods))
        if self.trait_name:
            return f"impl{t_params} {self.trait_name} for {self.target_type}{where} {{\n    {m}\n}}"
        return f"impl{t_params} {self.target_type}{where} {{\n    {m}\n}}"

@dataclass
class MethodDecl(FuncDecl):
    override: bool = False
    def __repr__(self):
        ov = "override " if self.override else ""
        return super().__repr__().replace("func ", f"{ov}func ")

@dataclass
class ClassDecl(ASTNode):
    name: str
    base: Optional[str]
    body: "Block"
    type_params: List[GenericParam] = field(default_factory=list)
    constraints: List[Constraint] = field(default_factory=list)
    def __repr__(self):
        t_params = f"<{', '.join(map(str, self.type_params))}>" if self.type_params else ""
        base = f" extends {self.base}" if self.base else ""
        where = f" where {', '.join(map(str, self.constraints))}" if self.constraints else ""
        return f"class {self.name}{t_params}{base}{where} {self.body}"

@dataclass
class StructDecl(ASTNode):
    name: str
    fields: List[tuple[str, str]]  # (name, type_str)
    type_params: List[GenericParam] = field(default_factory=list)
    constraints: List[Constraint] = field(default_factory=list)
    def __repr__(self):
        f = ", ".join(f"{n}: {t}" for n, t in self.fields)
        return f"struct {self.name} {{ {f} }}"

@dataclass
class ImportDecl(ASTNode):
    module: str
    alias: Optional[str] = None
    names: Optional[List[str]] = None
    def __repr__(self):
        if self.names:
            n = ", ".join(self.names)
            return f"from {self.module} import {n}"
        elif self.alias:
            return f"import {self.module} as {self.alias}"
        else:
            return f"import {self.module}"

@dataclass
class RouteDecl(ASTNode):
    method: str
    path: str
    body: "Block"
    def __repr__(self): return f'route "{self.method}" "{self.path}" {self.body}'

@dataclass
class ServerDecl(ASTNode):
    routes: List[RouteDecl]
    def __repr__(self):
        r = "\n".join(str(x) for x in self.routes)
        return f"server {{\n{r}\n}}"

@dataclass
class ComponentDecl(ASTNode):
    name: str
    params: List[Param]
    body: "Block"
    def __repr__(self):
        p = ", ".join(str(param) for param in self.params)
        return f"component {self.name}({p}) {self.body}"

@dataclass
class UnsafeBlock(ASTNode):
    body: "Block"
    def __repr__(self): return f"unsafe {self.body}"

@dataclass
class NoAllocBlock(ASTNode):
    body: "Block"
    def __repr__(self): return f"noalloc {self.body}"

@dataclass
class TryCatchStmt(ASTNode):
    try_block: "Block"
    catch_param: Optional[Param]
    catch_block: "Block"

@dataclass
class IfStmt(ASTNode):
    cond: Expr
    then_branch: "Block"
    else_branch: Optional["Block"] = None
    def __repr__(self):
        els = f" else {self.else_branch}" if self.else_branch else ""
        return f"if {self.cond} {self.then_branch}{els}"

@dataclass
class WhileStmt(ASTNode):
    cond: Expr
    body: "Block"
    def __repr__(self): return f"while {self.cond} {self.body}"

@dataclass
class ForInStmt(ASTNode):
    var_name: str
    iterable: Expr
    body: "Block"
    def __repr__(self): return f"for {self.var_name} in {self.iterable} {self.body}"

@dataclass
class ReturnStmt(ASTNode):
    value: Optional[Expr] = None
    def __repr__(self):
        return "return" if self.value is None else f"return {self.value}"

@dataclass
class ExprStmt(ASTNode):
    expr: Expr
    def __repr__(self): return f"{self.expr};"

# ============================
# BLOCK & PROGRAM
# ============================

@dataclass
class Block(ASTNode):
    statements: List[ASTNode] = field(default_factory=list)
    def __repr__(self):
        if not self.statements:
            return "{ }"
        lines = []
        for stmt in self.statements:
            s = str(stmt).replace("\n", "\n    ")
            lines.append("    " + s)
        return "{\n" + "\n".join(lines) + "\n}"

@dataclass
class Program(ASTNode):
    statements: List[ASTNode]
    def __repr__(self):
        return "\n".join(str(s) for s in self.statements) + ("\n" if self.statements else "")

# ============================
# MEMORY & SAFETY
# ============================

@dataclass
class DeferStmt(ASTNode):
    """RAII-style cleanup: defer { cleanup_code }"""
    body: "Block"
    def __repr__(self): return f"defer {self.body}"

@dataclass
class DropExpr(ASTNode):
    """Explicit destructor call: drop(resource)"""
    target: Expr
    def __repr__(self): return f"drop({self.target})"

@dataclass
class BorrowExpr(ASTNode):
    """Borrowing: &x or &mut x"""
    target: Expr
    mutable: bool = False
    def __repr__(self): return f"&{'mut ' if self.mutable else ''}{self.target}"

@dataclass
class MoveExpr(ASTNode):
    """Explicit move: move(x)"""
    target: Expr
    def __repr__(self): return f"move({self.target})"

@dataclass
class NewExpr(ASTNode):
    """Explicit heap allocation: new T(args)"""
    type_name: str # Type to allocate
    args: List[Expr]
    def __repr__(self):
        a = ", ".join(map(str, self.args))
        return f"new {self.type_name}({a})"

# ============================
# TYPE SYSTEM (ADT & Pattern Matching)
# ============================

@dataclass
class EnumDecl(ASTNode):
    """Algebraic Data Type declaration"""
    name: str
    type_params: List[str]
    variants: List["EnumVariant"]
    def __repr__(self):
        v = ", ".join(str(x) for x in self.variants)
        return f"enum {self.name} {{ {v} }}"

@dataclass
class EnumVariant(ASTNode):
    """Enum variant: Some(T), None, Ok(T), Err(E)"""
    name: str
    fields: List[tuple[str, str]]  # (name, type) for named fields, or just types
    def __repr__(self): 
        if self.fields:
            f = ", ".join(n if not t else f"{n}: {t}" for n, t in self.fields)
            return f"{self.name}({f})"
        return self.name

@dataclass
class MatchExpr(ASTNode):
    """Pattern matching expression"""
    target: Expr
    arms: List["MatchArm"]
    def __repr__(self):
        arms = " ".join(str(a) for a in self.arms)
        return f"match {self.target} {{ {arms} }}"

@dataclass
class MatchArm(ASTNode):
    """Match arm: pattern => body"""
    pattern: "Pattern"
    guard: Optional[Expr]  # optional guard: if cond
    body: Union[Expr, "Block"]
    def __repr__(self):
        g = f" if {self.guard}" if self.guard else ""
        return f"{self.pattern}{g} => {self.body}"

@dataclass
class Pattern(ASTNode):
    """Pattern for matching"""
    kind: str  # "literal", "identifier", "constructor", "wildcard", "tuple"
    value: Any  # depends on kind
    def __repr__(self): return str(self.value)

@dataclass
class TypeAlias(ASTNode):
    """Type alias: type UserId = int"""
    name: str
    target: str
    def __repr__(self): return f"type {self.name} = {self.target}"

# ============================
# ASYNC & REACTIVE
# ============================

@dataclass
class AsyncFuncDecl(ASTNode):
    """async func foo() -> T"""
    func: "FuncDecl"
    def __repr__(self): return f"async {self.func}"

@dataclass
class AwaitExpr(ASTNode):
    """await expression"""
    target: Expr
    def __repr__(self): return f"await {self.target}"

@dataclass
class SpawnExpr(ASTNode):
    """spawn task: spawn { ... }"""
    body: "Block"
    def __repr__(self): return f"spawn {self.body}"

@dataclass
class ScopeExpr(ASTNode):
    """scope { ... }"""
    body: "Block"
    def __repr__(self): return f"scope {self.body}"


@dataclass
class SignalDecl(ASTNode):
    """Reactive signal: signal count = 0"""
    name: str
    initial_value: Expr
    def __repr__(self): return f"signal {self.name} = {self.initial_value}"

@dataclass
class EffectStmt(ASTNode):
    """Reactive effect: effect { ... }"""
    body: "Block"
    dependencies: List[str] = field(default_factory=list)
    def __repr__(self): return f"effect {self.body}"

# ============================
# METAPROGRAMMING
# ============================

@dataclass
class AttributeNode(ASTNode):
    """Attribute: @inline, @derive(Debug)"""
    name: str
    args: List[Any] = field(default_factory=list)
    def __repr__(self):
        if self.args:
            return f"@{self.name}({', '.join(map(str, self.args))})"
        return f"@{self.name}"

@dataclass
class MacroDecl(ASTNode):
    """Macro declaration"""
    name: str
    params: List[str]
    body: Any  # AST template
    def __repr__(self): return f"macro {self.name}!(...)"

@dataclass
class MacroInvoke(ASTNode):
    """Macro invocation: println!(...)"""
    name: str
    args: List[Any]
    def __repr__(self): return f"{self.name}!({', '.join(map(str, self.args))})"

# ============================
# PERFORMANCE
# ============================

@dataclass
class ComptimeExpr(ASTNode):
    """Compile-time evaluation: comptime { expr }"""
    body: Expr
    def __repr__(self): return f"comptime {{ {self.body} }}"

@dataclass
class InlineHint(ASTNode):
    """Inline hint for functions"""
    kind: str  # "inline", "noinline", "always_inline"
    target: "FuncDecl"
    def __repr__(self): return f"@{self.kind} {self.target}"

# ============================
# SECURITY
# ============================

@dataclass
class CapabilityDecl(ASTNode):
    """capability net, fs"""
    names: List[str]
    def __repr__(self): return f"capability {', '.join(self.names)}"

@dataclass
class SandboxExpr(ASTNode):
    """sandbox(caps) { body }"""
    caps: List[str]
    body: "Block"
    def __repr__(self): return f"sandbox({', '.join(self.caps)}) {self.body}"


# ============================
# MODULE SYSTEM
# ============================

@dataclass
class ModuleDecl(ASTNode):
    """Module declaration: module foo"""
    name: str
    body: List[ASTNode]
    visibility: str = "private"  # "public", "private", "internal"
    def __repr__(self): return f"module {self.name} {{ ... }}"

@dataclass
class UseDecl(ASTNode):
    """Use declaration: use std::io::*"""
    path: List[str]
    alias: Optional[str] = None
    glob: bool = False
    def __repr__(self):
        p = "::".join(self.path)
        if self.glob:
            return f"use {p}::*"
        if self.alias:
            return f"use {p} as {self.alias}"
        return f"use {p}"


@dataclass
class CatchClause(ASTNode):
    param: str
    body: "Block"
    def __repr__(self): return f"catch ({self.param}) {self.body}"

@dataclass
class TryExpr(ASTNode):
    body: "Block"
    catch_clause: Optional["CatchClause"] = None
    finally_body: Optional["Block"] = None
    def __repr__(self):
        c = f" {self.catch_clause}" if self.catch_clause else ""
        f = f" finally {self.finally_body}" if self.finally_body else ""
        return f"try {self.body}{c}{f}"

@dataclass
class ThrowExpr(ASTNode):
    value: Expr
    def __repr__(self): return f"throw {self.value}"
