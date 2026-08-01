use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct AttributeNode {
    pub name: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct ASTNode<T> {
    pub span: Span,
    pub attributes: Vec<AttributeNode>,
    pub node: T,
}

#[derive(Debug, Clone)]
pub enum Lit {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Null,
    Array(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Literal(Lit),
    Identifier(String),
    BinaryOp(Box<Expr>, String, Box<Expr>),
    UnaryOp(String, Box<Expr>),
    Assignment(Box<Expr>, String, Box<Expr>),
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        type_args: Vec<String>,
    },
    MemberAccess {
        obj: Box<Expr>,
        member: String,
        optional: bool,
    },
    IndexAccess {
        obj: Box<Expr>,
        index: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Elvis {
        expr: Box<Expr>,
        fallback: Box<Expr>,
    },
    ArraySlice {
        obj: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    PointerDereference(Box<Expr>),
    AddressOf(Box<Expr>),
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },
    Lambda {
        params: Vec<Param>,
        body: Box<ExprOrBlock>,
    },
    ForceUnwrap(Box<Expr>),
    GenericInstantiation {
        target: Box<Expr>,
        type_args: Vec<String>,
    },
    StructLiteral {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    TensorLiteral(Box<Expr>),
    HtmlLiteral {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<Expr>,
    },
    Typeof(Box<Expr>),
    Match {
        target: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Await(Box<Expr>),
    Borrow {
        target: Box<Expr>,
        mutable: bool,
    },
    Move(Box<Expr>),
    Drop(Box<Expr>),
    New {
        type_name: String,
        args: Vec<Expr>,
    },
    Comptime(Box<Expr>),
    Spawn(Block),
    Scope(Block),
    Sandbox {
        caps: Vec<String>,
        body: Block,
    }
}

#[derive(Debug, Clone)]
pub enum ExprOrBlock {
    Expr(Expr),
    Block(Block),
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: ExprOrBlock,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    Literal(Lit),
    Identifier(String),
    Constructor(String, Vec<Pattern>),
    Wildcard,
    Tuple(Vec<Pattern>),
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub type_ann: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GenericParam {
    pub name: String,
    pub bound: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Constraint {
    pub param: String,
    pub trait_name: String,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    VarDecl {
        mutable: bool,
        name: String,
        type_ann: Option<String>,
        value: Expr,
    },
    ConstDecl {
        name: String,
        value: Expr,
    },
    ExprStmt(Expr),
    If {
        cond: Expr,
        then_branch: Block,
        else_branch: Option<Block>,
    },
    While {
        cond: Expr,
        body: Block,
    },
    ForIn {
        var_name: String,
        iterable: Expr,
        body: Block,
    },
    Return(Option<Expr>),
    TryCatch {
        try_block: Block,
        catch_param: Option<Param>,
        catch_block: Option<Block>,
        finally_block: Option<Block>, // Used primarily by newer syntax TryExpr
    },
    UnsafeBlock(Block),
    Throw(Expr),
    Defer(Block),
    Effect {
        body: Block,
        dependencies: Vec<String>,
    },
    Signal {
        name: String,
        initial_value: Expr,
    },
}

#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<ASTNode<BlockItem>>,
}

#[derive(Debug, Clone)]
pub enum BlockItem {
    Stmt(Stmt),
    Expr(Expr),
    Decl(Decl), // Classes, functions etc can be declared inside blocks
}

#[derive(Debug, Clone)]
pub enum Decl {
    Func(FuncDecl),
    Class(ClassDecl),
    Struct(StructDecl),
    Trait(TraitDecl),
    Impl(ImplDecl),
    Enum(EnumDecl),
    Module {
        name: String,
        body: Vec<ASTNode<Decl>>,
        visibility: String,
    },
    Import {
        module: String,
        alias: Option<String>,
        names: Option<Vec<String>>,
    },
    Use {
        path: Vec<String>,
        alias: Option<String>,
        glob: bool,
    },
    TypeAlias {
        name: String,
        target: String,
    },
    Server {
        routes: Vec<RouteDecl>,
    },
    Component {
        name: String,
        params: Vec<Param>,
        body: Block,
    },
    Macro {
        name: String,
        params: Vec<String>,
        body: String, // Treat macro body as token stream or string for now
    },
    Capability {
        names: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub struct FuncDecl {
    pub exported: bool,
    pub name: Option<String>,
    pub params: Vec<Param>,
    pub return_type: Option<String>,
    pub body: Block,
    pub noalloc: bool,
    pub is_async: bool,
    pub is_override: bool,
    pub type_params: Vec<GenericParam>,
    pub constraints: Vec<Constraint>,
}

#[derive(Debug, Clone)]
pub struct ClassDecl {
    pub name: String,
    pub base: Option<String>,
    pub body: Block,
    pub type_params: Vec<GenericParam>,
    pub constraints: Vec<Constraint>,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub fields: Vec<(String, String)>,
    pub type_params: Vec<GenericParam>,
    pub constraints: Vec<Constraint>,
}

#[derive(Debug, Clone)]
pub struct TraitDecl {
    pub name: String,
    pub methods: Vec<FuncDecl>,
    pub type_params: Vec<GenericParam>,
    pub constraints: Vec<Constraint>,
}

#[derive(Debug, Clone)]
pub struct ImplDecl {
    pub target_type: String,
    pub trait_name: Option<String>,
    pub methods: Vec<FuncDecl>,
    pub type_params: Vec<GenericParam>,
    pub constraints: Vec<Constraint>,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub variants: Vec<EnumVariant>,
}

#[derive(Debug, Clone)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct RouteDecl {
    pub method: String,
    pub path: String,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub statements: Vec<ASTNode<BlockItem>>,
}
