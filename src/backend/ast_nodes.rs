// src/ast.rs
// WC Programming Language v1.0 - Official AST Definition (Rust)
// Tác giả: Minh Duc Nguyen
// Phiên bản cuối cùng: December 03, 2025
// ĐÃ THÊM ĐẦY ĐỦ serde::Serialize + serde::Deserialize
// SẴN SÀNG CHO: binary AST, LSP, debugger, wasm, network transfer, etc.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Program {
    Program(Vec<TopLevelDecl>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TopLevelDecl {
    FuncDecl(FuncDecl),
    StructDecl(StructDecl),
    ClassDecl(ClassDecl),
    ImportDecl(ImportDecl),
    ServerDecl(ServerDecl),
    TraitDecl(TraitDecl),
    ImplDecl(ImplDecl),
    EnumDecl(EnumDecl),
    ModuleDecl(ModuleDecl),
    UseDecl(UseDecl),
    MacroDecl(MacroDecl),
    CapabilityDecl(CapabilityDecl),
    ComponentDecl(ComponentDecl),
    SignalDecl(SignalDecl),
    AsyncFuncDecl(AsyncFuncDecl), // Wrapper
    Stmt(Stmt),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Box<Stmt>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalDecl {
    pub name: String,
    pub initial_value: Expr,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AsyncFuncDecl {
    pub func: FuncDecl,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraitDecl {
    pub name: String,
    pub methods: Vec<FuncDecl>,             // usually bodyless
    pub type_params: Vec<String>,           // Simplification: generic params are just names
    pub constraints: Vec<(String, String)>, // Simplification
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImplDecl {
    pub target_type: WCType,
    pub trait_name: Option<String>,
    pub methods: Vec<FuncDecl>,
    pub type_params: Vec<String>,
    pub constraints: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnumDecl {
    pub name: String,
    pub variants: Vec<EnumVariant>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<EnumField>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnumField {
    pub name: String,
    #[serde(rename = "type")]
    pub typ: String, // Parser stores type as string in variants for now
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleDecl {
    pub name: String,
    pub body: Vec<TopLevelDecl>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UseDecl {
    pub path: String,
    pub glob: bool,
    pub alias: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroDecl {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapabilityDecl {
    pub caps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttributeNode {
    pub name: String,
    pub args: Vec<String>, // Simplification: Args as strings
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FuncDecl {
    pub exported: bool,
    pub name: String,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub return_type: Option<WCType>,
    pub body: Box<Stmt>,
    #[serde(default)]
    pub attributes: Vec<AttributeNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MethodDecl {
    #[serde(rename = "override")]
    pub override_: bool,
    pub func_decl: FuncDecl,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub fields: Vec<(String, WCType)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClassDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub base: Option<String>,
    pub body: Vec<ClassMember>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClassMember {
    Field {
        name: String,
        typ: WCType,
        mutable: bool,
    },
    Method(MethodDecl),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportDecl {
    pub module: String,
    pub alias: Option<String>,
    pub names: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServerDecl {
    pub routes: Vec<RouteDecl>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteDecl {
    pub method: String,
    pub path: String,
    pub body: Box<Stmt>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub typ: WCType,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stmt {
    VarDecl {
        mutable: bool,
        name: String,
        type_ann: Option<WCType>,
        value: Expr,
    },
    ConstDecl {
        name: String,
        value: Expr,
    },
    Assignment {
        target: Expr,
        op: AssignOp,
        value: Expr,
    },
    ExprStmt(Expr),
    Block(Vec<Stmt>),
    If {
        cond: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    ForIn {
        var_name: String,
        iterable: Expr,
        body: Box<Stmt>,
    },
    Return(Option<Expr>),
    TryCatch {
        try_block: Box<Stmt>,
        catch_param: Option<Param>,
        catch_block: Box<Stmt>,
    },
    UnsafeBlock(Box<Stmt>),
    NoAllocBlock(Box<Stmt>),
    DeferStmt(Box<Stmt>),
    EffectStmt {
        body: Box<Stmt>,
        dependencies: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    IntLiteral(i64),
    FloatLiteral(f64),
    StringLiteral(String),
    BoolLiteral(bool),
    Null,
    ArrayLiteral(Vec<Expr>),
    MapLiteral(Vec<(MapKey, Expr)>),
    Identifier(String),
    Lambda {
        params: Vec<Param>,
        body: Box<Stmt>,
    },
    Binary {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        type_args: Vec<WCType>,
        args: Vec<Expr>,
    },
    MemberAccess {
        obj: Box<Expr>,
        member: String,
        optional: bool,
    },
    Index {
        obj: Box<Expr>,
        index: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Elvis {
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
    },
    ForceUnwrap(Box<Expr>),
    StructLiteral {
        name: String,
        type_args: Vec<WCType>,
        fields: Vec<(String, Expr)>,
    },
    TensorLiteral(Box<Expr>),
    MatchExpr {
        target: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    AwaitExpr(Box<Expr>),
    HtmlLiteral {
        tag: String,
        attributes: std::collections::HashMap<String, String>,
        children: Vec<Expr>,
    },
    Typeof(Box<Expr>),
    NewExpr {
        type_name: String,
        args: Vec<Expr>,
    },
    // Concurrency
    ScopeExpr(Box<Stmt>),
    SpawnExpr(Box<Stmt>),
    // Security
    SandboxExpr {
        caps: Vec<String>,
        body: Box<Stmt>,
    },
    // Memory/Safety
    BorrowExpr {
        target: Box<Expr>,
        mutable: bool,
    },
    MoveExpr(Box<Expr>),
    DropExpr(Box<Expr>),
    // Performance
    ComptimeExpr(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)] // Try to match Stmt or Expr
pub enum MatchBody {
    Stmt(Stmt),
    Expr(Expr),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchArm {
    pub pattern: String,
    pub guard: Option<Box<Expr>>,
    pub body: MatchBody,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MapKey {
    String(String),
    Expr(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Range,
    MatMul,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Not,
    ForceUnwrap,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WCType {
    Int,
    Float,
    Bool,
    String,
    Void,
    Null,
    Any,
    Array(Box<WCType>),
    Map(Box<WCType>, Box<WCType>),
    Tensor(Box<WCType>, Option<Vec<usize>>),
    Optional(Box<WCType>),
    Struct(String, Vec<WCType>),
    Class(String, Vec<WCType>),
    Func {
        params: Vec<WCType>,
        return_type: Box<WCType>,
    },
    Generic(String),
    Enum(String), // Enum name
}

// =============================================================================
// Display implementations (giữ nguyên đẹp như cũ)
// =============================================================================

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::IntLiteral(v) => write!(f, "{}", v),
            Expr::FloatLiteral(v) => write!(f, "{}", v),
            Expr::StringLiteral(s) => write!(f, "\"{}\"", s.escape_debug()),
            Expr::BoolLiteral(b) => write!(f, "{}", b),
            Expr::Null => write!(f, "null"),
            Expr::Identifier(name) => write!(f, "{}", name),
            Expr::ForceUnwrap(e) => write!(f, "{}!", e),
            Expr::MemberAccess {
                obj,
                member,
                optional,
            } => {
                let chain = if *optional { "?." } else { "." };
                write!(f, "{}{}{}", obj, chain, member)
            }
            Expr::Elvis { left, right } => write!(f, "{} ?: {}", left, right),
            Expr::Binary { left, op, right } => write!(f, "({} {} {})", left, op, right),
            Expr::Call {
                callee,
                type_args,
                args,
            } => {
                let targs = if type_args.is_empty() {
                    "".to_string()
                } else {
                    format!(
                        "<{}>",
                        type_args
                            .iter()
                            .map(|t| t.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                let args_str = args
                    .iter()
                    .map(|a| a.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "{}{}({})", callee, targs, args_str)
            }
            Expr::StructLiteral {
                name,
                type_args,
                fields,
            } => {
                let targs = if type_args.is_empty() {
                    "".to_string()
                } else {
                    format!(
                        "<{}>",
                        type_args
                            .iter()
                            .map(|t| t.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                let fields_str = fields
                    .iter()
                    .map(|(n, v)| format!("{}: {}", n, v))
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "{}{} {{ {} }}", name, targs, fields_str)
            }
            Expr::ScopeExpr(body) => write!(f, "scope {:?}", body),
            Expr::SpawnExpr(body) => write!(f, "spawn {:?}", body),
            Expr::SandboxExpr { caps, body } => write!(f, "sandbox({:?}) {:?}", caps, body),
            Expr::BorrowExpr { target, mutable } => write!(f, "&{}{}", if *mutable { "mut " } else { "" }, target),
            Expr::MoveExpr(target) => write!(f, "move({})", target),
            Expr::DropExpr(target) => write!(f, "drop({})", target),
            Expr::ComptimeExpr(body) => write!(f, "comptime {{ {} }}", body),
            Expr::NewExpr { type_name, args } => {
                let args_str = args
                    .iter()
                    .map(|a| a.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "new {}({})", type_name, args_str)
            }
            _ => write!(f, "{:?}", self),
        }
    }
}

impl fmt::Display for BinOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
                BinOp::Mod => "%",
                BinOp::Eq => "==",
                BinOp::Ne => "!=",
                BinOp::Lt => "<",
                BinOp::Le => "<=",
                BinOp::Gt => ">",
                BinOp::Ge => ">=",
                BinOp::And => "&&",
                BinOp::Or => "||",
                BinOp::Range => "..",
                BinOp::MatMul => "@",
            }
        )
    }
}

impl fmt::Display for WCType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WCType::Int => write!(f, "int"),
            WCType::Float => write!(f, "float"),
            WCType::Bool => write!(f, "bool"),
            WCType::String => write!(f, "string"),
            WCType::Void => write!(f, "void"),
            WCType::Null => write!(f, "null"),
            WCType::Any => write!(f, "any"),
            WCType::Optional(t) => write!(f, "{}?", t),
            WCType::Array(t) => write!(f, "Array<{}>", t),
            WCType::Map(k, v) => write!(f, "Map<{}, {}>", k, v),
            WCType::Tensor(t, shape) => {
                 if let Some(s) = shape {
                      write!(f, "Tensor<{}, {:?}>", t, s)
                 } else {
                      write!(f, "Tensor<{}>", t)
                 }
            }
            WCType::Struct(name, args) => {
                if args.is_empty() {
                    write!(f, "{}", name)
                } else {
                    write!(
                        f,
                        "{}<{}>",
                        name,
                        args.iter()
                            .map(|t| t.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            WCType::Class(name, args) => {
                if args.is_empty() {
                    write!(f, "{}", name)
                } else {
                    write!(
                        f,
                        "{}<{}>",
                        name,
                        args.iter()
                            .map(|t| t.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            WCType::Generic(name) => write!(f, "{}", name),
            WCType::Func {
                params,
                return_type,
            } => {
                write!(
                    f,
                    "({}) -> {}",
                    params
                        .iter()
                        .map(|p| p.to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    return_type
                )
            }
            WCType::Enum(name) => write!(f, "enum {}", name),
        }
    }
}
