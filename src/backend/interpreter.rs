use crate::frontend::ast::{Program, BlockItem, Stmt, Expr, Lit, Decl, Block};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum RuntimeVal {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Null,
    Function(String, Vec<String>, Block),
}

impl std::fmt::Display for RuntimeVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeVal::Int(v) => write!(f, "{}", v),
            RuntimeVal::Float(v) => write!(f, "{}", v),
            RuntimeVal::String(v) => write!(f, "{}", v),
            RuntimeVal::Bool(v) => write!(f, "{}", v),
            RuntimeVal::Null => write!(f, "null"),
            RuntimeVal::Function(name, _, _) => write!(f, "<func {}>", name),
        }
    }
}

pub struct Environment {
    parent: Option<Box<Environment>>,
    variables: HashMap<String, RuntimeVal>,
}

impl Environment {
    pub fn new() -> Self {
        Environment {
            parent: None,
            variables: HashMap::new(),
        }
    }

    pub fn new_with_parent(parent: Environment) -> Self {
        Environment {
            parent: Some(Box::new(parent)),
            variables: HashMap::new(),
        }
    }

    pub fn define(&mut self, name: String, value: RuntimeVal) {
        self.variables.insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<RuntimeVal> {
        if let Some(val) = self.variables.get(name) {
            Some(val.clone())
        } else if let Some(parent) = &self.parent {
            parent.get(name)
        } else {
            None
        }
    }
}

pub struct Interpreter {
    env: Environment,
}

impl Interpreter {
    pub fn new() -> Self {
        let mut env = Environment::new();
        // Register built-ins
        env.define("print".to_string(), RuntimeVal::Null); // Handled explicitly in evaluate_expr
        env.define("input".to_string(), RuntimeVal::Null); // Handled explicitly
        env.define("to_int".to_string(), RuntimeVal::Null);
        env.define("to_string".to_string(), RuntimeVal::Null);
        env.define("len".to_string(), RuntimeVal::Null);

        Interpreter {
            env,
        }
    }

    pub fn interpret(&mut self, program: &Program) -> Result<(), String> {
        // First pass: declarations
        for node in &program.statements {
            self.execute_block_item(&node.node)?;
        }

        // Second pass: find and execute `main` if it exists
        if let Some(RuntimeVal::Function(_, _, body)) = self.env.get("main") {
            for node in &body.statements {
                self.execute_block_item(&node.node)?;
            }
        }

        Ok(())
    }

    fn execute_block_item(&mut self, item: &BlockItem) -> Result<Option<RuntimeVal>, String> {
        match item {
            BlockItem::Stmt(stmt) => self.execute_stmt(stmt),
            BlockItem::Expr(expr) => {
                self.evaluate_expr(expr)?;
                Ok(None)
            },
            BlockItem::Decl(decl) => {
                match decl {
                    Decl::Func(f) => {
                        let name = f.name.clone().unwrap();
                        let params = f.params.iter().map(|p| p.name.clone()).collect();
                        self.env.define(name.clone(), RuntimeVal::Function(name, params, f.body.clone()));
                        Ok(None)
                    }
                    _ => Ok(None) // Other decls not supported in simple interpreter
                }
            }
        }
    }

    fn execute_stmt(&mut self, stmt: &Stmt) -> Result<Option<RuntimeVal>, String> {
        match stmt {
            Stmt::VarDecl { name, value, .. } => {
                let val = self.evaluate_expr(value)?;
                self.env.define(name.clone(), val);
                Ok(None)
            }
            Stmt::ExprStmt(expr) => {
                self.evaluate_expr(expr)?;
                Ok(None)
            }
            Stmt::If { cond, then_branch, else_branch } => {
                let condition = self.evaluate_expr(cond)?;
                let is_true = match condition {
                    RuntimeVal::Bool(b) => b,
                    _ => return Err("If condition must evaluate to a boolean".to_string()),
                };

                if is_true {
                    for node in &then_branch.statements {
                        if let Some(ret) = self.execute_block_item(&node.node)? {
                            return Ok(Some(ret));
                        }
                    }
                } else if let Some(els) = else_branch {
                    for node in &els.statements {
                        if let Some(ret) = self.execute_block_item(&node.node)? {
                            return Ok(Some(ret));
                        }
                    }
                }
                Ok(None)
            }
            Stmt::UnsafeBlock(body) => {
                for node in &body.statements {
                    if let Some(ret) = self.execute_block_item(&node.node)? {
                        return Ok(Some(ret));
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn evaluate_expr(&mut self, expr: &Expr) -> Result<RuntimeVal, String> {
        match expr {
            Expr::Literal(lit) => match lit {
                Lit::Int(v) => Ok(RuntimeVal::Int(*v)),
                Lit::Float(v) => Ok(RuntimeVal::Float(*v)),
                Lit::String(v) => Ok(RuntimeVal::String(v.clone())),
                Lit::Bool(v) => Ok(RuntimeVal::Bool(*v)),
                Lit::Null => Ok(RuntimeVal::Null),
                Lit::Array(_) => Ok(RuntimeVal::String("[Array Representation]".to_string())),
                Lit::Map(_) => Ok(RuntimeVal::String("{Map Representation}".to_string())),
            },
            Expr::TensorLiteral(_) => Ok(RuntimeVal::String("<Tensor Data>".to_string())),
            Expr::HtmlLiteral { tag, .. } => Ok(RuntimeVal::String(format!("<{} ...>...</{}>", tag, tag))),
            Expr::ArraySlice { .. } => Ok(RuntimeVal::String("[Array Slice]".to_string())),
            Expr::PointerDereference(_) => Ok(RuntimeVal::String("*Deref".to_string())),
            Expr::AddressOf(_) => Ok(RuntimeVal::String("&Address".to_string())),
            Expr::New { type_name, .. } => Ok(RuntimeVal::String(format!("<Instance of {}>", type_name))),
            Expr::Identifier(name) => {
                self.env.get(name).ok_or_else(|| format!("Undefined variable '{}'", name))
            }
            Expr::Assignment(left, _op, right) => {
                // For MVP, assume left is always Identifier
                if let Expr::Identifier(name) = &**left {
                    let val = self.evaluate_expr(right)?;
                    if !self.env.values.contains_key(name) && self.env.parent.is_none() {
                        return Err(format!("Undefined variable '{}'", name));
                    }
                    self.env.assign(name.clone(), val.clone())?;
                    Ok(val)
                } else {
                    Err("Invalid assignment target".to_string())
                }
            }
            Expr::BinaryOp(left, op, right) => {
                let l = self.evaluate_expr(left)?;
                let r = self.evaluate_expr(right)?;

                match (l, op.as_str(), r) {
                    (RuntimeVal::Int(a), "+", RuntimeVal::Int(b)) => Ok(RuntimeVal::Int(a + b)),
                    (RuntimeVal::Int(a), "-", RuntimeVal::Int(b)) => Ok(RuntimeVal::Int(a - b)),
                    (RuntimeVal::Int(a), "*", RuntimeVal::Int(b)) => Ok(RuntimeVal::Int(a * b)),
                    (RuntimeVal::Int(a), "/", RuntimeVal::Int(b)) => {
                        if b == 0 { return Err("Division by zero".to_string()); }
                        Ok(RuntimeVal::Int(a / b))
                    },
                    (RuntimeVal::Int(a), "%", RuntimeVal::Int(b)) => {
                        if b == 0 { return Err("Modulo by zero".to_string()); }
                        Ok(RuntimeVal::Int(a % b))
                    },
                    (RuntimeVal::Int(a), "==", RuntimeVal::Int(b)) => Ok(RuntimeVal::Bool(a == b)),
                    (RuntimeVal::Int(a), "!=", RuntimeVal::Int(b)) => Ok(RuntimeVal::Bool(a != b)),
                    (RuntimeVal::Int(a), "<", RuntimeVal::Int(b)) => Ok(RuntimeVal::Bool(a < b)),
                    (RuntimeVal::Int(a), "<=", RuntimeVal::Int(b)) => Ok(RuntimeVal::Bool(a <= b)),
                    (RuntimeVal::Int(a), ">", RuntimeVal::Int(b)) => Ok(RuntimeVal::Bool(a > b)),
                    (RuntimeVal::Int(a), ">=", RuntimeVal::Int(b)) => Ok(RuntimeVal::Bool(a >= b)),
                    (RuntimeVal::String(a), "+", RuntimeVal::String(b)) => Ok(RuntimeVal::String(format!("{}{}", a, b))),
                    (RuntimeVal::String(a), "==", RuntimeVal::String(b)) => Ok(RuntimeVal::Bool(a == b)),
                    (RuntimeVal::String(a), "!=", RuntimeVal::String(b)) => Ok(RuntimeVal::Bool(a != b)),
                    _ => Err(format!("Unsupported binary operation")),
                }
            }
            Expr::Call { callee, args, .. } => {
                let callee_val = self.evaluate_expr(callee)?;
                
                // Special case for built-ins
                if let Expr::Identifier(name) = &**callee {
                    if name == "print" {
                        if args.len() != 1 {
                            return Err("print expects exactly 1 argument".to_string());
                        }
                        let val = self.evaluate_expr(&args[0])?;
                        println!("{}", val);
                        return Ok(RuntimeVal::Null);
                    }
                    if name == "input" {
                        if args.len() > 1 {
                            return Err("input expects 0 or 1 argument".to_string());
                        }
                        if args.len() == 1 {
                            let prompt = self.evaluate_expr(&args[0])?;
                            use std::io::Write;
                            print!("{}", prompt);
                            std::io::stdout().flush().unwrap();
                        }
                        let mut user_input = String::new();
                        std::io::stdin().read_line(&mut user_input).unwrap();
                        return Ok(RuntimeVal::String(user_input.trim_end().to_string()));
                    }
                    if name == "to_int" {
                        if args.len() != 1 {
                            return Err("to_int expects exactly 1 argument".to_string());
                        }
                        let val = self.evaluate_expr(&args[0])?;
                        match val {
                            RuntimeVal::String(s) => match s.parse::<i64>() {
                                Ok(i) => return Ok(RuntimeVal::Int(i)),
                                Err(_) => return Err(format!("Cannot parse string '{}' to int", s)),
                            },
                            RuntimeVal::Int(i) => return Ok(RuntimeVal::Int(i)),
                            RuntimeVal::Float(f) => return Ok(RuntimeVal::Int(f as i64)),
                            _ => return Err("Unsupported type for to_int".to_string()),
                        }
                    }
                    if name == "to_string" {
                        if args.len() != 1 {
                            return Err("to_string expects exactly 1 argument".to_string());
                        }
                        let val = self.evaluate_expr(&args[0])?;
                        return Ok(RuntimeVal::String(format!("{}", val)));
                    }
                    if name == "len" {
                        if args.len() != 1 {
                            return Err("len expects exactly 1 argument".to_string());
                        }
                        let val = self.evaluate_expr(&args[0])?;
                        match val {
                            RuntimeVal::String(s) => return Ok(RuntimeVal::Int(s.len() as i64)),
                            _ => return Err("len() only supported for strings right now in MVP".to_string()),
                        }
                    }
                }

                match callee_val {
                    RuntimeVal::Function(_, params, body) => {
                        // Normally we'd create a new environment scope here, 
                        // but skipping for simple MVP AST inline engine.
                        for (i, arg) in args.iter().enumerate() {
                            let arg_val = self.evaluate_expr(arg)?;
                            self.env.define(params[i].clone(), arg_val);
                        }
                        for node in &body.statements {
                            self.execute_block_item(&node.node)?;
                        }
                        Ok(RuntimeVal::Null)
                    }
                    _ => Err("Can only call functions".to_string())
                }
            }
            _ => Err("Unsupported expression".to_string()),
        }
    }
}
