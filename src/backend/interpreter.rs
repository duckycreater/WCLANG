use crate::frontend::ast::{Program, BlockItem, Stmt, Expr, Lit, Decl, Block, ExprOrBlock, Pattern, ClassDecl, RouteDecl};
use std::collections::HashMap;
#[cfg(feature = "polyglot")]
use crate::polyglot::languages::PolyglotEngine;
#[cfg(feature = "polyglot")]
use crate::polyglot::runtime_value::RuntimeValue as PolyglotValue;
#[cfg(feature = "polyglot")]
use std::cell::RefCell;
#[cfg(feature = "polyglot")]
thread_local! {
    #[cfg(feature = "polyglot")]
    static POLYGLOT_ENGINE: RefCell<Option<PolyglotEngine>> = RefCell::new(None);
}

#[derive(Debug, Clone)]
pub enum RuntimeVal {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Null,
    Array(Vec<RuntimeVal>),
    Map(HashMap<String, RuntimeVal>),
    Function(String, Vec<String>, Block),
    Class(ClassDecl),
}

impl std::fmt::Display for RuntimeVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeVal::Int(v) => write!(f, "{}", v),
            RuntimeVal::Float(v) => {
                if *v == (*v as i64) as f64 && !v.is_infinite() && !v.is_nan() {
                    write!(f, "{:.1}", v)  // Force at least one decimal for whole floats
                } else {
                    write!(f, "{}", v)
                }
            }
            RuntimeVal::String(v) => write!(f, "{}", v),
            RuntimeVal::Bool(v) => write!(f, "{}", v),
            RuntimeVal::Null => write!(f, "null"),
            RuntimeVal::Array(items) => {
                write!(f, "[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            RuntimeVal::Map(m) => {
                write!(f, "{{")?;
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, "}}")
            }
            RuntimeVal::Function(name, _, _) => write!(f, "<func {}>", name),
            RuntimeVal::Class(c) => write!(f, "<class {}>", c.name),
        }
    }
}

impl RuntimeVal {
    fn is_truthy(&self) -> bool {
        match self {
            RuntimeVal::Bool(b) => *b,
            RuntimeVal::Null => false,
            RuntimeVal::Int(0) => false,
            RuntimeVal::String(s) => !s.is_empty(),
            RuntimeVal::Array(a) => !a.is_empty(),
            RuntimeVal::Map(m) => !m.is_empty(),
            _ => true,
        }
    }

    fn to_float(&self) -> Option<f64> {
        match self {
            RuntimeVal::Float(f) => Some(*f),
            RuntimeVal::Int(i) => Some(*i as f64),
            _ => None,
        }
    }
}

/// Signal that a `return` statement was executed.
#[derive(Debug)]
enum ControlFlow {
    Return(RuntimeVal),
    Break,
    Continue,
}

pub struct Environment {
    scopes: Vec<HashMap<String, RuntimeVal>>,
}

impl Environment {
    pub fn new() -> Self {
        Environment {
            scopes: vec![HashMap::new()],
        }
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    pub fn define(&mut self, name: String, value: RuntimeVal) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        }
    }

    pub fn get(&self, name: &str) -> Option<RuntimeVal> {
        for scope in self.scopes.iter().rev() {
            if let Some(val) = scope.get(name) {
                return Some(val.clone());
            }
        }
        None
    }

    pub fn assign(&mut self, name: &str, value: RuntimeVal) -> Result<(), String> {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return Ok(());
            }
        }
        Err(format!("Undefined variable '{}'", name))
    }
}

pub struct Interpreter {
    env: Environment,
}

impl Interpreter {
    pub fn new() -> Self {
        Interpreter {
            env: Environment::new(),
        }
    }

    #[cfg(feature = "polyglot")]
    fn init_polyglot_engine() {
        use std::cell::RefCell;
        use crate::polyglot::languages::PolyglotEngine;
        thread_local! {
            static POLYGLOT_ENGINE: RefCell<Option<PolyglotEngine>> = RefCell::new(None);
        }
        POLYGLOT_ENGINE.with(|engine| {
            let mut engine_ref = engine.borrow_mut();
            if engine_ref.is_none() {
                match PolyglotEngine::new() {
                    Ok(e) => *engine_ref = Some(e),
                    Err(e) => eprintln!("[Warning] Failed to init polyglot engine: {}", e),
                }
            }
        });
    }

    pub fn interpret(&mut self, program: &Program) -> Result<(), String> {
        // First pass: top-level declarations
        for node in &program.statements {
            match self.execute_block_item(&node.node) {
                Ok(_) => {}
                Err(e) => match e {
                    ExecError::Error(msg) => return Err(msg),
                    ExecError::Control(_) => {}
                }
            }
        }

        // Second pass: find and execute `main`
        if let Some(RuntimeVal::Function(_, params, body)) = self.env.get("main") {
            self.env.push_scope();
            match self.execute_block(&body) {
                Ok(_) => {}
                Err(ExecError::Control(ControlFlow::Return(_))) => {}
                Err(ExecError::Error(msg)) => {
                    self.env.pop_scope();
                    return Err(msg);
                }
                Err(ExecError::Control(_)) => {}
            }
            self.env.pop_scope();
        }

        Ok(())
    }

    fn execute_block(&mut self, block: &Block) -> Result<Option<RuntimeVal>, ExecError> {
        for node in &block.statements {
            let result = self.execute_block_item(&node.node)?;
            if result.is_some() {
                return Ok(result);
            }
        }
        Ok(None)
    }

    fn execute_block_item(&mut self, item: &BlockItem) -> Result<Option<RuntimeVal>, ExecError> {
        match item {
            BlockItem::Stmt(stmt) => self.execute_stmt(stmt),
            BlockItem::Expr(expr) => {
                self.evaluate_expr(expr)?;
                Ok(None)
            }
            BlockItem::Decl(decl) => {
                match decl {
                    Decl::Func(f) => {
                        let name = f.name.clone().unwrap_or_default();
                        let params = f.params.iter().map(|p| p.name.clone()).collect();
                        self.env.define(name.clone(), RuntimeVal::Function(name, params, f.body.clone()));
                        Ok(None)
                    }
                    Decl::Class(c) => {
                        // Store class as a callable value
                        self.env.define(c.name.clone(), RuntimeVal::Class(c.clone()));
                        Ok(None)
                    }
                    Decl::Server { routes } => {
                        // Execute server declaration — register routes as functions
                        println!("🚀 Server initialized with {} route(s):", routes.len());
                        for route in routes {
                            let route_name = format!("__route_{}_{}", route.method, route.path.replace("/", "_"));
                            println!("  📍 {} {} → {}", route.method, route.path, route_name);
                            // Store route body as a function
                            self.env.define(route_name, RuntimeVal::Function(
                                format!("route:{} {}", route.method, route.path),
                                vec![],
                                route.body.clone(),
                            ));
                        }
                        Ok(None)
                    }
                    Decl::Component { name, params, body } => {
                        // Store component as a function
                        let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                        self.env.define(name.clone(), RuntimeVal::Function(name.clone(), param_names, body.clone()));
                        println!("🧩 Component '{}' registered", name);
                        Ok(None)
                    }
                    Decl::Import { module, alias, .. } => {
                        // Handle polyglot imports: import python "math"
                        let module_str = module.trim();
                        let langs = ["python", "py", "c", "cpp", "java", "wasm", "lua", "julia", "r", "go", "swift", "zig", "dotnet", "cs", "matlab", "m"];
                        let mut found_lang = None;
                        let mut actual_module = module_str.to_string();
                        for lang in langs {
                            if module_str.starts_with(&format!("{} ", lang)) {
                                found_lang = Some(lang);
                                actual_module = module_str[lang.len() + 1..].trim().trim_matches('"').trim_matches('\'').to_string();
                                break;
                            }
                        }
                        if let Some(lang) = found_lang {
                            #[cfg(feature = "polyglot")]
                            {
                                let display_name = alias.clone().unwrap_or_else(|| actual_module.clone());
                                Self::init_polyglot_engine();
                                let mut poly_result: Result<(), ExecError> = Err(ExecError::Error("Polyglot not initialized".to_string()));
                                POLYGLOT_ENGINE.with(|engine| {
                                    if let Some(ref mut e) = *engine.borrow_mut() {
                                        match e.import(lang, &actual_module, alias.as_deref()) {
                                            Ok(_value) => {
                                                self.env.define(display_name, RuntimeVal::Map(HashMap::new()));
                                                poly_result = Ok(());
                                            }
                                            Err(pe) => poly_result = Err(ExecError::Error(format!("Polyglot import '{}': {:?}", actual_module, pe))),
                                        }
                                    }
                                });
                                poly_result?;
                            }
                            #[cfg(not(feature = "polyglot"))]
                            {
                                let _ = (lang, &actual_module);
                                self.env.define(module.clone(), RuntimeVal::Map(HashMap::new()));
                                println!("[Note] Polyglot imports require --features polyglot");
                            }
                        } else {
                            self.env.define(module.clone(), RuntimeVal::Map(HashMap::new()));
                        }
                        Ok(None)
                    }
                    Decl::Enum(e) => {
                        // Define each variant as a string or constructor function
                        for variant in &e.variants {
                            let full_name = format!("{}::{}", e.name, variant.name);
                            if variant.fields.is_empty() {
                                self.env.define(full_name, RuntimeVal::String(format!("{}::{}", e.name, variant.name)));
                            } else {
                                // Variant with fields → constructor function
                                let field_names: Vec<String> = variant.fields.iter().map(|f| f.0.clone()).collect();
                                let body = Block { statements: vec![
                                    crate::frontend::ast::ASTNode {
                                        span: crate::frontend::ast::Span { line: 0, column: 0 },
                                        attributes: vec![],
                                        node: BlockItem::Stmt(Stmt::Return(Some(
                                            Expr::Literal(Lit::String(format!("{}::{}(...)", e.name, variant.name)))
                                        ))),
                                    }
                                ]};
                                self.env.define(full_name, RuntimeVal::Function(
                                    format!("{}::{}", e.name, variant.name),
                                    field_names,
                                    body,
                                ));
                            }
                        }
                        Ok(None)
                    }
                    Decl::Struct(s) => {
                        // Define struct as blueprint (a constructor function)
                        let field_names: Vec<String> = s.fields.iter().map(|f| f.0.clone()).collect();
                        // Create an init function that returns a Map
                        self.env.define(s.name.clone(), RuntimeVal::Function(
                            s.name.clone(),
                            field_names.clone(),
                            Block { statements: vec![] }, // placeholder — struct literal handles creation
                        ));
                        Ok(None)
                    }
                    _ => Ok(None) // TypeAlias, Use, Macro, Capability, Trait, Impl — acknowledged
                }
            }
        }
    }

    fn execute_stmt(&mut self, stmt: &Stmt) -> Result<Option<RuntimeVal>, ExecError> {
        match stmt {
            Stmt::VarDecl { name, value, .. } | Stmt::ConstDecl { name, value } => {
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
                if condition.is_truthy() {
                    self.env.push_scope();
                    let r = self.execute_block(then_branch);
                    self.env.pop_scope();
                    return r;
                } else if let Some(els) = else_branch {
                    self.env.push_scope();
                    let r = self.execute_block(els);
                    self.env.pop_scope();
                    return r;
                }
                Ok(None)
            }
            Stmt::While { cond, body } => {
                loop {
                    let condition = self.evaluate_expr(cond)?;
                    if !condition.is_truthy() { break; }
                    self.env.push_scope();
                    let r = self.execute_block(body);
                    self.env.pop_scope();
                    match r {
                        Ok(_) => {}
                        Err(ExecError::Control(ControlFlow::Break)) => break,
                        Err(ExecError::Control(ControlFlow::Continue)) => continue,
                        Err(e) => return Err(e),
                    }
                }
                Ok(None)
            }
            Stmt::ForIn { var_name, iterable, body } => {
                let iter_val = self.evaluate_expr(iterable)?;
                match iter_val {
                    RuntimeVal::Array(items) => {
                        for item in items {
                            self.env.push_scope();
                            self.env.define(var_name.clone(), item);
                            let r = self.execute_block(body);
                            self.env.pop_scope();
                            match r {
                                Ok(_) => {}
                                Err(ExecError::Control(ControlFlow::Break)) => break,
                                Err(ExecError::Control(ControlFlow::Continue)) => continue,
                                Err(e) => return Err(e),
                            }
                        }
                    }
                    _ => return Err(ExecError::Error("for..in requires an iterable (Array)".to_string())),
                }
                Ok(None)
            }
            Stmt::Return(val) => {
                let ret_val = if let Some(expr) = val {
                    self.evaluate_expr(expr)?
                } else {
                    RuntimeVal::Null
                };
                Err(ExecError::Control(ControlFlow::Return(ret_val)))
            }
            Stmt::UnsafeBlock(body) => {
                self.env.push_scope();
                let r = self.execute_block(body);
                self.env.pop_scope();
                r
            }
            Stmt::Defer(_) => Ok(None), // Simplified: defer is acknowledged but not executed at scope-end in this MVP
            Stmt::TryCatch { try_block, catch_param, catch_block, .. } => {
                self.env.push_scope();
                let r = self.execute_block(try_block);
                self.env.pop_scope();
                match r {
                    Ok(v) => Ok(v),
                    Err(ExecError::Error(msg)) => {
                        if let Some(cb) = catch_block {
                            self.env.push_scope();
                            if let Some(param) = catch_param {
                                self.env.define(param.name.clone(), RuntimeVal::String(msg));
                            }
                            let r = self.execute_block(cb);
                            self.env.pop_scope();
                            r
                        } else {
                            Ok(None)
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            Stmt::Throw(expr) => {
                let val = self.evaluate_expr(expr)?;
                Err(ExecError::Error(format!("{}", val)))
            }
            Stmt::Signal { name, initial_value } => {
                // Reactive signal: define variable with initial value
                let val = self.evaluate_expr(initial_value)?;
                self.env.define(name.clone(), val.clone());
                println!("⚡ Signal '{}' initialized = {}", name, val);
                Ok(None)
            }
            Stmt::Effect { body, .. } => {
                // Execute effect body immediately (reactive re-execution requires event loop)
                self.env.push_scope();
                let r = self.execute_block(body);
                self.env.pop_scope();
                match r {
                    Ok(_) => Ok(None),
                    Err(ExecError::Control(ControlFlow::Return(_))) => Ok(None),
                    Err(e) => Err(e),
                }
            }
        }
    }

    fn evaluate_expr(&mut self, expr: &Expr) -> Result<RuntimeVal, ExecError> {
        match expr {
            Expr::Literal(lit) => match lit {
                Lit::Int(v) => Ok(RuntimeVal::Int(*v)),
                Lit::Float(v) => Ok(RuntimeVal::Float(*v)),
                Lit::String(v) => Ok(RuntimeVal::String(v.clone())),
                Lit::Bool(v) => Ok(RuntimeVal::Bool(*v)),
                Lit::Null => Ok(RuntimeVal::Null),
                Lit::Array(items) => {
                    let mut vals = Vec::new();
                    for item in items {
                        vals.push(self.evaluate_expr(item)?);
                    }
                    Ok(RuntimeVal::Array(vals))
                }
                Lit::Map(pairs) => {
                    let mut map = HashMap::new();
                    for (key, val) in pairs {
                        let k = format!("{}", self.evaluate_expr(key)?);
                        let v = self.evaluate_expr(val)?;
                        map.insert(k, v);
                    }
                    Ok(RuntimeVal::Map(map))
                }
            },
            Expr::Identifier(name) => {
                self.env.get(name).ok_or_else(|| ExecError::Error(format!("Undefined variable '{}'", name)))
            }
            Expr::Assignment(left, op, right) => {
                let rval = self.evaluate_expr(right)?;
                match &**left {
                    Expr::Identifier(name) => {
                        let final_val = match op.as_str() {
                            "=" => rval,
                            "+=" => self.binary_op(&self.env.get(name).unwrap_or(RuntimeVal::Null), "+", &rval)?,
                            "-=" => self.binary_op(&self.env.get(name).unwrap_or(RuntimeVal::Null), "-", &rval)?,
                            "*=" => self.binary_op(&self.env.get(name).unwrap_or(RuntimeVal::Null), "*", &rval)?,
                            "/=" => self.binary_op(&self.env.get(name).unwrap_or(RuntimeVal::Null), "/", &rval)?,
                            _ => return Err(ExecError::Error(format!("Unknown assignment op '{}'", op))),
                        };
                        self.env.assign(name, final_val.clone()).map_err(|e| ExecError::Error(e))?;
                        Ok(final_val)
                    }
                    Expr::MemberAccess { obj, member, .. } => {
                        // Handle this.field = value and obj.field = value
                        match &**obj {
                            Expr::Identifier(obj_name) => {
                                if let Some(RuntimeVal::Map(mut map)) = self.env.get(obj_name) {
                                    map.insert(member.clone(), rval.clone());
                                    self.env.assign(obj_name, RuntimeVal::Map(map)).map_err(|e| ExecError::Error(e))?;
                                    Ok(rval)
                                } else {
                                    // Auto-create map for 'this' if it doesn't exist yet
                                    if obj_name == "this" {
                                        let mut map = HashMap::new();
                                        map.insert(member.clone(), rval.clone());
                                        // Try assign first, if fails, define
                                        if self.env.assign(obj_name, RuntimeVal::Map(map.clone())).is_err() {
                                            self.env.define(obj_name.to_string(), RuntimeVal::Map(map));
                                        }
                                        Ok(rval)
                                    } else {
                                        Err(ExecError::Error(format!("Cannot set field '{}' on non-object '{}'", member, obj_name)))
                                    }
                                }
                            }
                            _ => Err(ExecError::Error("Invalid member assignment target".to_string())),
                        }
                    }
                    Expr::IndexAccess { obj, index } => {
                        if let Expr::Identifier(name) = &**obj {
                            let idx = self.evaluate_expr(index)?;
                            if let Some(RuntimeVal::Array(mut arr)) = self.env.get(name) {
                                if let RuntimeVal::Int(i) = idx {
                                    let i = i as usize;
                                    if i < arr.len() {
                                        arr[i] = rval.clone();
                                        self.env.assign(name, RuntimeVal::Array(arr)).map_err(|e| ExecError::Error(e))?;
                                        return Ok(rval);
                                    }
                                }
                            }
                            if let Some(RuntimeVal::Map(mut map)) = self.env.get(name) {
                                let key = format!("{}", idx);
                                map.insert(key, rval.clone());
                                self.env.assign(name, RuntimeVal::Map(map)).map_err(|e| ExecError::Error(e))?;
                                return Ok(rval);
                            }
                        }
                        Err(ExecError::Error("Invalid index assignment target".to_string()))
                    }
                    _ => Err(ExecError::Error("Invalid assignment target".to_string())),
                }
            }
            Expr::UnaryOp(op, operand) => {
                let val = self.evaluate_expr(operand)?;
                match (op.as_str(), &val) {
                    ("-", RuntimeVal::Int(v)) => Ok(RuntimeVal::Int(-v)),
                    ("-", RuntimeVal::Float(v)) => Ok(RuntimeVal::Float(-v)),
                    ("!", RuntimeVal::Bool(v)) => Ok(RuntimeVal::Bool(!v)),
                    ("!", _) => Ok(RuntimeVal::Bool(!val.is_truthy())),
                    _ => Err(ExecError::Error(format!("Unsupported unary op '{}'", op))),
                }
            }
            Expr::BinaryOp(left, op, right) => {
                // Short-circuit for logical ops
                if op == "&&" {
                    let l = self.evaluate_expr(left)?;
                    if !l.is_truthy() { return Ok(RuntimeVal::Bool(false)); }
                    let r = self.evaluate_expr(right)?;
                    return Ok(RuntimeVal::Bool(r.is_truthy()));
                }
                if op == "||" {
                    let l = self.evaluate_expr(left)?;
                    if l.is_truthy() { return Ok(RuntimeVal::Bool(true)); }
                    let r = self.evaluate_expr(right)?;
                    return Ok(RuntimeVal::Bool(r.is_truthy()));
                }
                // Pipe operator: value |> func  →  func(value)
                if op == "|>" {
                    let input = self.evaluate_expr(left)?;
                    // Right side should be an identifier (function name) or call
                    match &**right {
                        Expr::Identifier(fname) => {
                            // Call fname(input)
                            if let Some(result) = self.call_builtin(fname, &[])? {
                                return Ok(result);
                            }
                            if let Some(RuntimeVal::Function(_, params, body)) = self.env.get(fname) {
                                self.env.push_scope();
                                if !params.is_empty() {
                                    self.env.define(params[0].clone(), input);
                                }
                                let result = self.execute_block(&body);
                                self.env.pop_scope();
                                return match result {
                                    Ok(_) => Ok(RuntimeVal::Null),
                                    Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                                    Err(e) => Err(e),
                                };
                            }
                            // Fallback: treat as string conversion if name is "toString" etc
                            match fname.as_str() {
                                "toString" | "to_string" => Ok(RuntimeVal::String(format!("{}", input))),
                                "println" | "print" => { println!("{}", input); Ok(RuntimeVal::Null) }
                                _ => Err(ExecError::Error(format!("Pipe target '{}' is not a function", fname))),
                            }
                        }
                        Expr::Call { callee, args, .. } => {
                            // func(args...) with input prepended
                            let callee_val = self.evaluate_expr(callee)?;
                            if let RuntimeVal::Function(_, params, body) = callee_val {
                                self.env.push_scope();
                                if !params.is_empty() {
                                    self.env.define(params[0].clone(), input);
                                }
                                for (i, arg) in args.iter().enumerate() {
                                    let arg_val = self.evaluate_expr(arg)?;
                                    if i + 1 < params.len() {
                                        self.env.define(params[i + 1].clone(), arg_val);
                                    }
                                }
                                let result = self.execute_block(&body);
                                self.env.pop_scope();
                                return match result {
                                    Ok(_) => Ok(RuntimeVal::Null),
                                    Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                                    Err(e) => Err(e),
                                };
                            }
                            Err(ExecError::Error("Pipe target is not callable".to_string()))
                        }
                        _ => {
                            // Fallback: evaluate rhs and try to call it
                            let rhs = self.evaluate_expr(right)?;
                            if let RuntimeVal::Function(_, params, body) = rhs {
                                self.env.push_scope();
                                if !params.is_empty() {
                                    self.env.define(params[0].clone(), input);
                                }
                                let result = self.execute_block(&body);
                                self.env.pop_scope();
                                match result {
                                    Ok(_) => Ok(RuntimeVal::Null),
                                    Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                                    Err(e) => Err(e),
                                }
                            } else {
                                Err(ExecError::Error("Pipe operator requires function on right side".to_string()))
                            }
                        }
                    }
                } else {
                    let l = self.evaluate_expr(left)?;
                    let r = self.evaluate_expr(right)?;
                    self.binary_op(&l, op, &r)
                }
            }
            Expr::Call { callee, args, .. } => {
                #[cfg(feature = "polyglot")]
                {
                    if let Expr::Identifier(name) = &**callee {
                        let langs = ["python", "py", "c", "cpp", "java", "wasm", "lua", "julia", "r", "go", "swift", "zig", "dotnet", "cs", "matlab", "m"];
                        if langs.iter().any(|l| name.starts_with(&format!("{}::", l))) {
                            Self::init_polyglot_engine();
                            let evaluated_args: Vec<RuntimeVal> = args.iter()
                                .map(|a| self.evaluate_expr(a).unwrap_or(RuntimeVal::Null))
                                .collect();
                            let polyglot_args: Vec<PolyglotValue> = evaluated_args.iter()
                                .map(|a| self.runtime_val_to_polyglot(a))
                                .collect();
                            let mut poly_result: Result<PolyglotValue, ExecError> = Err(ExecError::Error("Polyglot not initialized".to_string()));
                            POLYGLOT_ENGINE.with(|engine| {
                                if let Some(ref mut e) = *engine.borrow_mut() {
                                    poly_result = e.call(name, &polyglot_args).map_err(|pe| ExecError::Error(format!("Polyglot '{}': {:?}", name, pe)));
                                }
                            });
                            return poly_result.map(|v| self.polyglot_val_to_runtime(&v));
                        }
                    }
                }
                // Check built-in names first
                if let Expr::Identifier(name) = &**callee {
                    if let Some(result) = self.call_builtin(name, args)? {
                        return Ok(result);
                    }
                }
                // Member call: obj.method(args)
                if let Expr::MemberAccess { obj, member, .. } = &**callee {
                    #[cfg(feature = "polyglot")]
                    {
                        if let Expr::Identifier(obj_name) = &**obj {
                            let langs = ["python", "py", "c", "cpp", "java", "wasm", "lua", "julia", "r", "go", "swift", "zig", "dotnet", "cs", "matlab", "m"];
                            if langs.contains(&obj_name.as_str()) {
                                Self::init_polyglot_engine();
                                let evaluated_args: Vec<RuntimeVal> = args.iter()
                                    .map(|a| self.evaluate_expr(a).unwrap_or(RuntimeVal::Null))
                                    .collect();
                                let polyglot_args: Vec<PolyglotValue> = evaluated_args.iter()
                                    .map(|a| self.runtime_val_to_polyglot(a))
                                    .collect();
                                let func_path = format!("{}.{}", obj_name, member);
                                let mut poly_result: Result<PolyglotValue, ExecError> = Err(ExecError::Error("Polyglot not initialized".to_string()));
                                POLYGLOT_ENGINE.with(|engine| {
                                    if let Some(ref mut e) = *engine.borrow_mut() {
                                        poly_result = e.call(&func_path, &polyglot_args).map_err(|pe| ExecError::Error(format!("Polyglot '{}': {:?}", func_path, pe)));
                                    }
                                });
                                return poly_result.map(|v| self.polyglot_val_to_runtime(&v));
                            }
                        }
                    }
                    return self.call_member_func(obj, member, args);
                }

                let callee_val = self.evaluate_expr(callee)?;
                match callee_val {
                    RuntimeVal::Function(_, params, body) => {
                        self.env.push_scope();
                        for (i, arg) in args.iter().enumerate() {
                            let arg_val = self.evaluate_expr(arg)?;
                            if i < params.len() {
                                self.env.define(params[i].clone(), arg_val);
                            }
                        }
                        let result = self.execute_block(&body);
                        self.env.pop_scope();
                        match result {
                            Ok(_) => Ok(RuntimeVal::Null),
                            Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                            Err(e) => Err(e),
                        }
                    }
                    RuntimeVal::Class(class_decl) => {
                        // Class instantiation: ClassName(args...) → create instance
                        let mut instance = HashMap::new();
                        instance.insert("__class__".to_string(), RuntimeVal::String(class_decl.name.clone()));
                        
                        // Execute class body to find methods and var declarations
                        let instance_val = RuntimeVal::Map(instance);
                        self.env.push_scope();
                        self.env.define("this".to_string(), instance_val);
                        
                        // Process class body — register functions and var declarations
                        for stmt_node in &class_decl.body.statements {
                            match &stmt_node.node {
                                BlockItem::Decl(Decl::Func(f)) => {
                                    let fname = f.name.clone().unwrap_or_default();
                                    let fparams: Vec<String> = f.params.iter().map(|p| p.name.clone()).collect();
                                    self.env.define(fname.clone(), RuntimeVal::Function(fname, fparams, f.body.clone()));
                                }
                                BlockItem::Stmt(Stmt::VarDecl { name, value, .. }) => {
                                    let val = self.evaluate_expr(value)?;
                                    // Set on this
                                    if let Some(RuntimeVal::Map(mut m)) = self.env.get("this") {
                                        m.insert(name.clone(), val);
                                        let _ = self.env.assign("this", RuntimeVal::Map(m));
                                    }
                                }
                                _ => {}
                            }
                        }
                        
                        // Call init() if it exists
                        if let Some(RuntimeVal::Function(_, init_params, init_body)) = self.env.get("init") {
                            for (i, arg) in args.iter().enumerate() {
                                let arg_val = self.evaluate_expr(arg)?;
                                if i < init_params.len() {
                                    self.env.define(init_params[i].clone(), arg_val);
                                }
                            }
                            match self.execute_block(&init_body) {
                                Ok(_) => {}
                                Err(ExecError::Control(ControlFlow::Return(_))) => {}
                                Err(e) => { self.env.pop_scope(); return Err(e); }
                            }
                        }
                        
                        // Collect the final `this` value
                        let result = self.env.get("this").unwrap_or(RuntimeVal::Null);
                        
                        // Store methods into the instance map
                        if let RuntimeVal::Map(mut instance_map) = result {
                            // Embed methods into instance
                            for stmt_node in &class_decl.body.statements {
                                if let BlockItem::Decl(Decl::Func(f)) = &stmt_node.node {
                                    let fname = f.name.clone().unwrap_or_default();
                                    if fname != "init" {
                                        let fparams: Vec<String> = f.params.iter().map(|p| p.name.clone()).collect();
                                        instance_map.insert(
                                            format!("__method_{}", fname),
                                            RuntimeVal::Function(fname, fparams, f.body.clone()),
                                        );
                                    }
                                }
                            }
                            self.env.pop_scope();
                            Ok(RuntimeVal::Map(instance_map))
                        } else {
                            self.env.pop_scope();
                            Ok(result)
                        }
                    }
                    _ => Err(ExecError::Error(format!("'{}' is not callable", callee_val))),
                }
            }
            Expr::MemberAccess { obj, member, .. } => {
                let val = self.evaluate_expr(obj)?;
                match &val {
                    RuntimeVal::Map(m) => {
                        Ok(m.get(member).cloned().unwrap_or(RuntimeVal::Null))
                    }
                    RuntimeVal::Array(arr) => {
                        match member.as_str() {
                            "length" | "len" => Ok(RuntimeVal::Int(arr.len() as i64)),
                            _ => Ok(RuntimeVal::Null),
                        }
                    }
                    RuntimeVal::String(s) => {
                        match member.as_str() {
                            "length" | "len" => Ok(RuntimeVal::Int(s.len() as i64)),
                            _ => Ok(RuntimeVal::Null),
                        }
                    }
                    _ => Ok(RuntimeVal::Null),
                }
            }
            Expr::IndexAccess { obj, index } => {
                let o = self.evaluate_expr(obj)?;
                let i = self.evaluate_expr(index)?;
                match (&o, &i) {
                    (RuntimeVal::Array(arr), RuntimeVal::Int(idx)) => {
                        let idx = *idx as usize;
                        Ok(arr.get(idx).cloned().unwrap_or(RuntimeVal::Null))
                    }
                    (RuntimeVal::Map(m), _) => {
                        let key = format!("{}", i);
                        Ok(m.get(&key).cloned().unwrap_or(RuntimeVal::Null))
                    }
                    (RuntimeVal::String(s), RuntimeVal::Int(idx)) => {
                        let idx = *idx as usize;
                        Ok(s.chars().nth(idx).map(|c| RuntimeVal::String(c.to_string())).unwrap_or(RuntimeVal::Null))
                    }
                    _ => Err(ExecError::Error("Invalid index access".to_string())),
                }
            }
            Expr::ArraySlice { obj, start, end } => {
                let o = self.evaluate_expr(obj)?;
                if let RuntimeVal::Array(arr) = o {
                    let s = if let Some(se) = start {
                        if let RuntimeVal::Int(i) = self.evaluate_expr(se)? { i as usize } else { 0 }
                    } else { 0 };
                    let e = if let Some(ee) = end {
                        if let RuntimeVal::Int(i) = self.evaluate_expr(ee)? { i as usize } else { arr.len() }
                    } else { arr.len() };
                    let s = s.min(arr.len());
                    let e = e.min(arr.len());
                    Ok(RuntimeVal::Array(arr[s..e].to_vec()))
                } else {
                    Err(ExecError::Error("Slice only supported on arrays".to_string()))
                }
            }
            Expr::Range { start, end, inclusive } => {
                let s = self.evaluate_expr(start)?;
                let e = self.evaluate_expr(end)?;
                if let (RuntimeVal::Int(s), RuntimeVal::Int(e)) = (&s, &e) {
                    let end = if *inclusive { *e + 1 } else { *e };
                    let arr: Vec<RuntimeVal> = (*s..end).map(|i| RuntimeVal::Int(i)).collect();
                    Ok(RuntimeVal::Array(arr))
                } else {
                    Err(ExecError::Error("Range requires integer bounds".to_string()))
                }
            }
            Expr::Match { target, arms } => {
                let val = self.evaluate_expr(target)?;
                for arm in arms {
                    if self.match_pattern(&arm.pattern, &val) {
                        if let Some(guard) = &arm.guard {
                            let g = self.evaluate_expr(guard)?;
                            if !g.is_truthy() { continue; }
                        }
                        return match &arm.body {
                            ExprOrBlock::Expr(e) => self.evaluate_expr(e),
                            ExprOrBlock::Block(b) => {
                                self.env.push_scope();
                                let r = self.execute_block(b);
                                self.env.pop_scope();
                                match r {
                                    Ok(_) => Ok(RuntimeVal::Null),
                                    Err(ExecError::Control(ControlFlow::Return(v))) => Ok(v),
                                    Err(e) => Err(e),
                                }
                            }
                        };
                    }
                }
                Ok(RuntimeVal::Null)
            }
            Expr::StructLiteral { name: _, fields } => {
                let mut map = HashMap::new();
                for (fname, fval) in fields {
                    map.insert(fname.clone(), self.evaluate_expr(fval)?);
                }
                Ok(RuntimeVal::Map(map))
            }
            // Ownership/memory expressions that resolve to their inner value in the interpreter
            Expr::Borrow { target, .. } | Expr::Move(target) => self.evaluate_expr(target),
            Expr::Drop(_) => Ok(RuntimeVal::Null),
            Expr::AddressOf(inner) | Expr::PointerDereference(inner) => self.evaluate_expr(inner),
            Expr::Typeof(inner) => {
                let val = self.evaluate_expr(inner)?;
                let type_name = match val {
                    RuntimeVal::Int(_) => "int",
                    RuntimeVal::Float(_) => "float",
                    RuntimeVal::String(_) => "string",
                    RuntimeVal::Bool(_) => "bool",
                    RuntimeVal::Null => "null",
                    RuntimeVal::Array(_) => "array",
                    RuntimeVal::Map(_) => "map",
                    RuntimeVal::Function(..) => "function",
                    RuntimeVal::Class(_) => "class",
                };
                Ok(RuntimeVal::String(type_name.to_string()))
            }
            Expr::Await(inner) | Expr::Comptime(inner) | Expr::ForceUnwrap(inner) => self.evaluate_expr(inner),
            Expr::Scope(body) | Expr::Spawn(body) => {
                self.env.push_scope();
                let r = self.execute_block(body);
                self.env.pop_scope();
                match r {
                    Ok(_) => Ok(RuntimeVal::Null),
                    Err(ExecError::Control(ControlFlow::Return(v))) => Ok(v),
                    Err(e) => Err(e),
                }
            }
            Expr::Sandbox { body, .. } => {
                self.env.push_scope();
                let r = self.execute_block(body);
                self.env.pop_scope();
                match r {
                    Ok(_) => Ok(RuntimeVal::Null),
                    Err(ExecError::Control(ControlFlow::Return(v))) => Ok(v),
                    Err(e) => Err(e),
                }
            }
            Expr::TensorLiteral(inner) => self.evaluate_expr(inner),
            Expr::HtmlLiteral { tag, .. } => Ok(RuntimeVal::String(format!("<{}>...</{}>", tag, tag))),
            Expr::New { type_name, .. } => Ok(RuntimeVal::String(format!("<Instance of {}>", type_name))),
            Expr::GenericInstantiation { target, .. } => self.evaluate_expr(target),
            Expr::Ternary { cond, then_expr, else_expr } => {
                let c = self.evaluate_expr(cond)?;
                if c.is_truthy() { self.evaluate_expr(then_expr) } else { self.evaluate_expr(else_expr) }
            }
            Expr::Elvis { expr, fallback } => {
                let v = self.evaluate_expr(expr)?;
                if let RuntimeVal::Null = v { self.evaluate_expr(fallback) } else { Ok(v) }
            }
            Expr::Lambda { params, body } => {
                let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
                let block = match body.as_ref() {
                    ExprOrBlock::Block(b) => b.clone(),
                    ExprOrBlock::Expr(e) => Block {
                        statements: vec![crate::frontend::ast::ASTNode {
                            span: crate::frontend::ast::Span { line: 0, column: 0 },
                            attributes: vec![],
                            node: BlockItem::Stmt(Stmt::Return(Some(e.clone()))),
                        }],
                    },
                };
                Ok(RuntimeVal::Function("<lambda>".to_string(), param_names, block))
            }
            _ => Ok(RuntimeVal::Null),
        }
    }

    fn binary_op(&self, l: &RuntimeVal, op: &str, r: &RuntimeVal) -> Result<RuntimeVal, ExecError> {
        // String concatenation
        if op == "+" {
            if let (RuntimeVal::String(a), _) = (l, r) {
                return Ok(RuntimeVal::String(format!("{}{}", a, r)));
            }
            if let (_, RuntimeVal::String(b)) = (l, r) {
                return Ok(RuntimeVal::String(format!("{}{}", l, b)));
            }
        }

        // Int-Int ops
        if let (RuntimeVal::Int(a), RuntimeVal::Int(b)) = (l, r) {
            return match op {
                "+" => Ok(RuntimeVal::Int(a + b)),
                "-" => Ok(RuntimeVal::Int(a - b)),
                "*" => Ok(RuntimeVal::Int(a * b)),
                "/" => { if *b == 0 { return Err(ExecError::Error("Division by zero".to_string())); } Ok(RuntimeVal::Int(a / b)) }
                "%" => { if *b == 0 { return Err(ExecError::Error("Modulo by zero".to_string())); } Ok(RuntimeVal::Int(a % b)) }
                "==" => Ok(RuntimeVal::Bool(a == b)),
                "!=" => Ok(RuntimeVal::Bool(a != b)),
                "<" => Ok(RuntimeVal::Bool(a < b)),
                "<=" => Ok(RuntimeVal::Bool(a <= b)),
                ">" => Ok(RuntimeVal::Bool(a > b)),
                ">=" => Ok(RuntimeVal::Bool(a >= b)),
                _ => Err(ExecError::Error(format!("Unsupported op '{}' for int", op))),
            };
        }

        // Float or mixed int/float
        if let (Some(a), Some(b)) = (l.to_float(), r.to_float()) {
            return match op {
                "+" => Ok(RuntimeVal::Float(a + b)),
                "-" => Ok(RuntimeVal::Float(a - b)),
                "*" => Ok(RuntimeVal::Float(a * b)),
                "/" => { if b == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); } Ok(RuntimeVal::Float(a / b)) }
                "%" => Ok(RuntimeVal::Float(a % b)),
                "==" => Ok(RuntimeVal::Bool(a == b)),
                "!=" => Ok(RuntimeVal::Bool(a != b)),
                "<" => Ok(RuntimeVal::Bool(a < b)),
                "<=" => Ok(RuntimeVal::Bool(a <= b)),
                ">" => Ok(RuntimeVal::Bool(a > b)),
                ">=" => Ok(RuntimeVal::Bool(a >= b)),
                _ => Err(ExecError::Error(format!("Unsupported op '{}' for float", op))),
            };
        }

        // String comparison
        if let (RuntimeVal::String(a), RuntimeVal::String(b)) = (l, r) {
            return match op {
                "==" => Ok(RuntimeVal::Bool(a == b)),
                "!=" => Ok(RuntimeVal::Bool(a != b)),
                _ => Err(ExecError::Error(format!("Unsupported op '{}' for string", op))),
            };
        }

        // Bool comparison
        if let (RuntimeVal::Bool(a), RuntimeVal::Bool(b)) = (l, r) {
            return match op {
                "==" => Ok(RuntimeVal::Bool(a == b)),
                "!=" => Ok(RuntimeVal::Bool(a != b)),
                _ => Err(ExecError::Error(format!("Unsupported op '{}' for bool", op))),
            };
        }

        // Array concatenation
        if op == "+" {
            if let (RuntimeVal::Array(a), RuntimeVal::Array(b)) = (l, r) {
                let mut result = a.clone();
                result.extend(b.iter().cloned());
                return Ok(RuntimeVal::Array(result));
            }
        }

        Err(ExecError::Error(format!("Unsupported binary operation: {} {} {}", l, op, r)))
    }

    fn call_builtin(&mut self, name: &str, args: &[Expr]) -> Result<Option<RuntimeVal>, ExecError> {
        match name {
            "print" => {
                let mut parts = Vec::new();
                for arg in args {
                    parts.push(format!("{}", self.evaluate_expr(arg)?));
                }
                println!("{}", parts.join(" "));
                Ok(Some(RuntimeVal::Null))
            }
            "input" => {
                if !args.is_empty() {
                    let prompt = self.evaluate_expr(&args[0])?;
                    use std::io::Write;
                    print!("{}", prompt);
                    std::io::stdout().flush().unwrap();
                }
                let mut user_input = String::new();
                std::io::stdin().read_line(&mut user_input).unwrap();
                Ok(Some(RuntimeVal::String(user_input.trim_end().to_string())))
            }
            "to_int" => {
                if args.len() != 1 { return Err(ExecError::Error("to_int expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                match val {
                    RuntimeVal::String(s) => match s.trim().parse::<i64>() {
                        Ok(i) => Ok(Some(RuntimeVal::Int(i))),
                        Err(_) => Err(ExecError::Error(format!("Cannot parse '{}' to int", s))),
                    },
                    RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Int(i))),
                    RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Int(f as i64))),
                    RuntimeVal::Bool(b) => Ok(Some(RuntimeVal::Int(if b { 1 } else { 0 }))),
                    _ => Err(ExecError::Error("Unsupported type for to_int".to_string())),
                }
            }
            "to_float" => {
                if args.len() != 1 { return Err(ExecError::Error("to_float expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                match val {
                    RuntimeVal::String(s) => match s.trim().parse::<f64>() {
                        Ok(f) => Ok(Some(RuntimeVal::Float(f))),
                        Err(_) => Err(ExecError::Error(format!("Cannot parse '{}' to float", s))),
                    },
                    RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Float(i as f64))),
                    RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Float(f))),
                    _ => Err(ExecError::Error("Unsupported type for to_float".to_string())),
                }
            }
            "to_string" => {
                if args.len() != 1 { return Err(ExecError::Error("to_string expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                Ok(Some(RuntimeVal::String(format!("{}", val))))
            }
            "len" => {
                if args.len() != 1 { return Err(ExecError::Error("len expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                match val {
                    RuntimeVal::String(s) => Ok(Some(RuntimeVal::Int(s.len() as i64))),
                    RuntimeVal::Array(a) => Ok(Some(RuntimeVal::Int(a.len() as i64))),
                    RuntimeVal::Map(m) => Ok(Some(RuntimeVal::Int(m.len() as i64))),
                    _ => Err(ExecError::Error("len() not supported for this type".to_string())),
                }
            }
            "typeof" => {
                if args.len() != 1 { return Err(ExecError::Error("typeof expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let t = match val {
                    RuntimeVal::Int(_) => "int",
                    RuntimeVal::Float(_) => "float",
                    RuntimeVal::String(_) => "string",
                    RuntimeVal::Bool(_) => "bool",
                    RuntimeVal::Null => "null",
                    RuntimeVal::Array(_) => "array",
                    RuntimeVal::Map(_) => "map",
                    RuntimeVal::Function(..) => "function",
                    RuntimeVal::Class(_) => "class",
                };
                Ok(Some(RuntimeVal::String(t.to_string())))
            }
            "abs" => {
                if args.len() != 1 { return Err(ExecError::Error("abs expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                match val {
                    RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Int(i.abs()))),
                    RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Float(f.abs()))),
                    _ => Err(ExecError::Error("abs() requires a number".to_string())),
                }
            }
            "min" => {
                if args.len() != 2 { return Err(ExecError::Error("min expects 2 arguments".to_string())); }
                let a = self.evaluate_expr(&args[0])?;
                let b = self.evaluate_expr(&args[1])?;
                match (&a, &b) {
                    (RuntimeVal::Int(x), RuntimeVal::Int(y)) => Ok(Some(RuntimeVal::Int(*x.min(y)))),
                    _ => {
                        let af = a.to_float().unwrap_or(0.0);
                        let bf = b.to_float().unwrap_or(0.0);
                        Ok(Some(RuntimeVal::Float(af.min(bf))))
                    }
                }
            }
            "max" => {
                if args.len() != 2 { return Err(ExecError::Error("max expects 2 arguments".to_string())); }
                let a = self.evaluate_expr(&args[0])?;
                let b = self.evaluate_expr(&args[1])?;
                match (&a, &b) {
                    (RuntimeVal::Int(x), RuntimeVal::Int(y)) => Ok(Some(RuntimeVal::Int(*x.max(y)))),
                    _ => {
                        let af = a.to_float().unwrap_or(0.0);
                        let bf = b.to_float().unwrap_or(0.0);
                        Ok(Some(RuntimeVal::Float(af.max(bf))))
                    }
                }
            }
            "sqrt" => {
                if args.len() != 1 { return Err(ExecError::Error("sqrt expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("sqrt requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.sqrt())))
            }
            "sin" => {
                if args.len() != 1 { return Err(ExecError::Error("sin expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("sin requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.sin())))
            }
            "cos" => {
                if args.len() != 1 { return Err(ExecError::Error("cos expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("cos requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.cos())))
            }
            "pow" => {
                if args.len() != 2 { return Err(ExecError::Error("pow expects 2 arguments".to_string())); }
                let base = self.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
                let exp = self.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
                Ok(Some(RuntimeVal::Float(base.powf(exp))))
            }
            "floor" => {
                if args.len() != 1 { return Err(ExecError::Error("floor expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("floor requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.floor())))
            }
            "ceil" => {
                if args.len() != 1 { return Err(ExecError::Error("ceil expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("ceil requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.ceil())))
            }
            "round" => {
                if args.len() != 1 { return Err(ExecError::Error("round expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("round requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.round())))
            }
            "log" => {
                if args.len() != 1 { return Err(ExecError::Error("log expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("log requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.ln())))
            }
            "exp" => {
                if args.len() != 1 { return Err(ExecError::Error("exp expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("exp requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.exp())))
            }
            "asin" => {
                if args.len() != 1 { return Err(ExecError::Error("asin expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("asin requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.asin())))
            }
            "acos" => {
                if args.len() != 1 { return Err(ExecError::Error("acos expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("acos requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.acos())))
            }
            "atan" => {
                if args.len() != 1 { return Err(ExecError::Error("atan expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("atan requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.atan())))
            }
            "atan2" => {
                if args.len() != 2 { return Err(ExecError::Error("atan2 expects 2 arguments".to_string())); }
                let y = self.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
                let x = self.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
                Ok(Some(RuntimeVal::Float(y.atan2(x))))
            }
            "random" => {
                Ok(Some(RuntimeVal::Float(rand::random::<f64>())))
            }
            "math_sqrt" => {
                if args.len() != 1 { return Err(ExecError::Error("math_sqrt expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_sqrt requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.sqrt())))
            }
            "math_sin" => {
                if args.len() != 1 { return Err(ExecError::Error("math_sin expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_sin requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.sin())))
            }
            "math_cos" => {
                if args.len() != 1 { return Err(ExecError::Error("math_cos expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_cos requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.cos())))
            }
            "math_pow" => {
                if args.len() != 2 { return Err(ExecError::Error("math_pow expects 2 arguments".to_string())); }
                let base = self.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
                let exp = self.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
                Ok(Some(RuntimeVal::Float(base.powf(exp))))
            }
            "math_abs" => {
                if args.len() != 1 { return Err(ExecError::Error("math_abs expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                match val {
                    RuntimeVal::Int(i) => Ok(Some(RuntimeVal::Int(i.abs()))),
                    RuntimeVal::Float(f) => Ok(Some(RuntimeVal::Float(f.abs()))),
                    _ => Err(ExecError::Error("math_abs requires a number".to_string())),
                }
            }
            "math_random" => {
                Ok(Some(RuntimeVal::Float(rand::random::<f64>())))
            }
            "math_log" => {
                if args.len() != 1 { return Err(ExecError::Error("math_log expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_log requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.ln())))
            }
            "math_exp" => {
                if args.len() != 1 { return Err(ExecError::Error("math_exp expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_exp requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.exp())))
            }
            "math_ceil" => {
                if args.len() != 1 { return Err(ExecError::Error("math_ceil expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_ceil requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.ceil())))
            }
            "math_floor" => {
                if args.len() != 1 { return Err(ExecError::Error("math_floor expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_floor requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.floor())))
            }
            "math_round" => {
                if args.len() != 1 { return Err(ExecError::Error("math_round expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_round requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.round())))
            }
            "math_asin" => {
                if args.len() != 1 { return Err(ExecError::Error("math_asin expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_asin requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.asin())))
            }
            "math_acos" => {
                if args.len() != 1 { return Err(ExecError::Error("math_acos expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_acos requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.acos())))
            }
            "math_atan" => {
                if args.len() != 1 { return Err(ExecError::Error("math_atan expects 1 argument".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                let f = val.to_float().ok_or_else(|| ExecError::Error("math_atan requires number".to_string()))?;
                Ok(Some(RuntimeVal::Float(f.atan())))
            }
            "math_atan2" => {
                if args.len() != 2 { return Err(ExecError::Error("math_atan2 expects 2 arguments".to_string())); }
                let y = self.evaluate_expr(&args[0])?.to_float().unwrap_or(0.0);
                let x = self.evaluate_expr(&args[1])?.to_float().unwrap_or(0.0);
                Ok(Some(RuntimeVal::Float(y.atan2(x))))
            }
            "math_sum" => {
                if args.len() != 1 { return Err(ExecError::Error("math_sum expects 1 argument (array)".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                if let RuntimeVal::Array(arr) = val {
                    let sum: f64 = arr.iter().map(|v| v.to_float().unwrap_or(0.0)).sum();
                    Ok(Some(RuntimeVal::Float(sum)))
                } else {
                    Err(ExecError::Error("math_sum expects an array".to_string()))
                }
            }
            "math_mean" => {
                if args.len() != 1 { return Err(ExecError::Error("math_mean expects 1 argument (array)".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                if let RuntimeVal::Array(arr) = val {
                    if arr.is_empty() { return Ok(Some(RuntimeVal::Float(0.0))); }
                    let sum: f64 = arr.iter().map(|v| v.to_float().unwrap_or(0.0)).sum();
                    Ok(Some(RuntimeVal::Float(sum / arr.len() as f64)))
                } else {
                    Err(ExecError::Error("math_mean expects an array".to_string()))
                }
            }
            "math_min" => {
                if args.len() != 1 { return Err(ExecError::Error("math_min expects 1 argument (array)".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                if let RuntimeVal::Array(arr) = val {
                    if arr.is_empty() { return Ok(Some(RuntimeVal::Float(0.0))); }
                    let min = arr.iter().map(|v| v.to_float().unwrap_or(f64::MAX)).fold(f64::MAX, f64::min);
                    Ok(Some(RuntimeVal::Float(min)))
                } else {
                    Err(ExecError::Error("math_min expects an array".to_string()))
                }
            }
            "math_max" => {
                if args.len() != 1 { return Err(ExecError::Error("math_max expects 1 argument (array)".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                if let RuntimeVal::Array(arr) = val {
                    if arr.is_empty() { return Ok(Some(RuntimeVal::Float(0.0))); }
                    let max = arr.iter().map(|v| v.to_float().unwrap_or(f64::MIN)).fold(f64::MIN, f64::max);
                    Ok(Some(RuntimeVal::Float(max)))
                } else {
                    Err(ExecError::Error("math_max expects an array".to_string()))
                }
            }
            "math_std" => {
                if args.len() != 1 { return Err(ExecError::Error("math_std expects 1 argument (array)".to_string())); }
                let val = self.evaluate_expr(&args[0])?;
                if let RuntimeVal::Array(arr) = val {
                    if arr.is_empty() { return Ok(Some(RuntimeVal::Float(0.0))); }
                    let n = arr.len() as f64;
                    let mean: f64 = arr.iter().map(|v| v.to_float().unwrap_or(0.0)).sum::<f64>() / n;
                    let variance: f64 = arr.iter()
                        .map(|v| { let x = v.to_float().unwrap_or(0.0) - mean; x * x })
                        .sum::<f64>() / n;
                    Ok(Some(RuntimeVal::Float(variance.sqrt())))
                } else {
                    Err(ExecError::Error("math_std expects an array".to_string()))
                }
            }
            "push" => {
                if args.len() != 2 { return Err(ExecError::Error("push expects 2 arguments".to_string())); }
                if let Expr::Identifier(arr_name) = &args[0] {
                    let val = self.evaluate_expr(&args[1])?;
                    if let Some(RuntimeVal::Array(mut arr)) = self.env.get(arr_name) {
                        arr.push(val);
                        self.env.assign(arr_name, RuntimeVal::Array(arr)).map_err(|e| ExecError::Error(e))?;
                        return Ok(Some(RuntimeVal::Null));
                    }
                }
                Err(ExecError::Error("push: first argument must be an array variable".to_string()))
            }
            "pop" => {
                if args.len() != 1 { return Err(ExecError::Error("pop expects 1 argument".to_string())); }
                if let Expr::Identifier(arr_name) = &args[0] {
                    if let Some(RuntimeVal::Array(mut arr)) = self.env.get(arr_name) {
                        let popped = arr.pop().unwrap_or(RuntimeVal::Null);
                        self.env.assign(arr_name, RuntimeVal::Array(arr)).map_err(|e| ExecError::Error(e))?;
                        return Ok(Some(popped));
                    }
                }
                Err(ExecError::Error("pop: argument must be an array variable".to_string()))
            }
            "range" => {
                if args.len() < 1 || args.len() > 3 { return Err(ExecError::Error("range expects 1-3 arguments".to_string())); }
                let (start, end, step) = if args.len() == 1 {
                    let e = if let RuntimeVal::Int(i) = self.evaluate_expr(&args[0])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                    (0i64, e, 1i64)
                } else if args.len() == 2 {
                    let s = if let RuntimeVal::Int(i) = self.evaluate_expr(&args[0])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                    let e = if let RuntimeVal::Int(i) = self.evaluate_expr(&args[1])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                    (s, e, 1i64)
                } else {
                    let s = if let RuntimeVal::Int(i) = self.evaluate_expr(&args[0])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                    let e = if let RuntimeVal::Int(i) = self.evaluate_expr(&args[1])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                    let st = if let RuntimeVal::Int(i) = self.evaluate_expr(&args[2])? { i } else { return Err(ExecError::Error("range args must be ints".to_string())); };
                    (s, e, st)
                };
                let mut arr = Vec::new();
                let mut i = start;
                if step > 0 { while i < end { arr.push(RuntimeVal::Int(i)); i += step; } }
                else if step < 0 { while i > end { arr.push(RuntimeVal::Int(i)); i += step; } }
                Ok(Some(RuntimeVal::Array(arr)))
            }
            "contains" => {
                if args.len() != 2 { return Err(ExecError::Error("contains expects 2 arguments".to_string())); }
                let collection = self.evaluate_expr(&args[0])?;
                let needle = self.evaluate_expr(&args[1])?;
                match collection {
                    RuntimeVal::Array(arr) => {
                        let needle_str = format!("{}", needle);
                        let found = arr.iter().any(|item| format!("{}", item) == needle_str);
                        Ok(Some(RuntimeVal::Bool(found)))
                    }
                    RuntimeVal::String(s) => {
                        if let RuntimeVal::String(sub) = needle {
                            Ok(Some(RuntimeVal::Bool(s.contains(&sub))))
                        } else {
                            Ok(Some(RuntimeVal::Bool(false)))
                        }
                    }
                    _ => Ok(Some(RuntimeVal::Bool(false))),
                }
            }
            _ => Ok(None), // Not a builtin
        }
    }

    fn call_member_func(&mut self, obj: &Expr, method: &str, args: &[Expr]) -> Result<RuntimeVal, ExecError> {
        let obj_val = self.evaluate_expr(obj)?;
        match (&obj_val, method) {
            (RuntimeVal::Array(arr), "len" | "length") => Ok(RuntimeVal::Int(arr.len() as i64)),
            (RuntimeVal::String(s), "len" | "length") => Ok(RuntimeVal::Int(s.len() as i64)),
            (RuntimeVal::String(s), "to_upper" | "toUpperCase") => Ok(RuntimeVal::String(s.to_uppercase())),
            (RuntimeVal::String(s), "to_lower" | "toLowerCase") => Ok(RuntimeVal::String(s.to_lowercase())),
            (RuntimeVal::String(s), "trim") => Ok(RuntimeVal::String(s.trim().to_string())),
            (RuntimeVal::String(s), "contains") => {
                if args.len() == 1 {
                    if let RuntimeVal::String(sub) = self.evaluate_expr(&args[0])? {
                        return Ok(RuntimeVal::Bool(s.contains(&sub)));
                    }
                }
                Ok(RuntimeVal::Bool(false))
            }
            (RuntimeVal::String(s), "split") => {
                if args.len() == 1 {
                    if let RuntimeVal::String(delim) = self.evaluate_expr(&args[0])? {
                        let parts: Vec<RuntimeVal> = s.split(&delim).map(|p| RuntimeVal::String(p.to_string())).collect();
                        return Ok(RuntimeVal::Array(parts));
                    }
                }
                Ok(RuntimeVal::Array(vec![obj_val]))
            }
            (RuntimeVal::Array(arr), "push") => {
                if args.len() == 1 {
                    let val = self.evaluate_expr(&args[0])?;
                    let mut new_arr = arr.clone();
                    new_arr.push(val);
                    // Try to update original if it's an identifier
                    if let Expr::Identifier(name) = obj {
                        let _ = self.env.assign(name, RuntimeVal::Array(new_arr));
                    }
                }
                Ok(RuntimeVal::Null)
            }
            (RuntimeVal::Array(arr), "join") => {
                let sep = if args.len() == 1 {
                    if let RuntimeVal::String(s) = self.evaluate_expr(&args[0])? { s } else { ", ".to_string() }
                } else { ", ".to_string() };
                let s: Vec<String> = arr.iter().map(|v| format!("{}", v)).collect();
                Ok(RuntimeVal::String(s.join(&sep)))
            }
            (RuntimeVal::Map(m), _) => {
                // Check if this is a class instance with embedded methods
                let method_key = format!("__method_{}", method);
                if let Some(RuntimeVal::Function(_, params, body)) = m.get(&method_key) {
                    let params = params.clone();
                    let body = body.clone();
                    self.env.push_scope();
                    // Bind 'this' to the instance
                    self.env.define("this".to_string(), obj_val.clone());
                    // Bind method parameters
                    for (i, arg) in args.iter().enumerate() {
                        let arg_val = self.evaluate_expr(arg)?;
                        if i < params.len() {
                            self.env.define(params[i].clone(), arg_val);
                        }
                    }
                    let result = self.execute_block(&body);
                    self.env.pop_scope();
                    match result {
                        Ok(_) => Ok(RuntimeVal::Null),
                        Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                        Err(e) => Err(e),
                    }
                } else if let Some(val) = m.get(method) {
                    // Direct field access that returns a callable
                    if let RuntimeVal::Function(_, params, body) = val {
                        let params = params.clone();
                        let body = body.clone();
                        self.env.push_scope();
                        self.env.define("this".to_string(), obj_val.clone());
                        for (i, arg) in args.iter().enumerate() {
                            let arg_val = self.evaluate_expr(arg)?;
                            if i < params.len() {
                                self.env.define(params[i].clone(), arg_val);
                            }
                        }
                        let result = self.execute_block(&body);
                        self.env.pop_scope();
                        match result {
                            Ok(_) => Ok(RuntimeVal::Null),
                            Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                            Err(e) => Err(e),
                        }
                    } else {
                        Ok(val.clone())
                    }
                } else {
                    // Map builtins: keys(), values(), len()
                    match method {
                        "len" | "length" | "size" => Ok(RuntimeVal::Int(m.len() as i64)),
                        "keys" => {
                            let keys: Vec<RuntimeVal> = m.keys().map(|k| RuntimeVal::String(k.clone())).collect();
                            Ok(RuntimeVal::Array(keys))
                        }
                        "values" => {
                            let vals: Vec<RuntimeVal> = m.values().cloned().collect();
                            Ok(RuntimeVal::Array(vals))
                        }
                        "contains_key" | "has" => {
                            if args.len() == 1 {
                                let key = format!("{}", self.evaluate_expr(&args[0])?);
                                Ok(RuntimeVal::Bool(m.contains_key(&key)))
                            } else {
                                Ok(RuntimeVal::Bool(false))
                            }
                        }
                        _ => Ok(RuntimeVal::Null)
                    }
                }
            }
            _ => {
                // Try to find a user-defined function matching the pattern
                let func_name = method.to_string();
                if let Some(RuntimeVal::Function(_, params, body)) = self.env.get(&func_name) {
                    self.env.push_scope();
                    // First param is self/this
                    if !params.is_empty() {
                        self.env.define(params[0].clone(), obj_val);
                    }
                    for (i, arg) in args.iter().enumerate() {
                        let arg_val = self.evaluate_expr(arg)?;
                        if i + 1 < params.len() {
                            self.env.define(params[i + 1].clone(), arg_val);
                        }
                    }
                    let result = self.execute_block(&body);
                    self.env.pop_scope();
                    match result {
                        Ok(_) => Ok(RuntimeVal::Null),
                        Err(ExecError::Control(ControlFlow::Return(val))) => Ok(val),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(RuntimeVal::Null)
                }
            }
        }
    }

    fn match_pattern(&self, pattern: &Pattern, val: &RuntimeVal) -> bool {
        match pattern {
            Pattern::Wildcard => true,
            Pattern::Identifier(_) => true, // Identifiers always match (binding)
            Pattern::Literal(lit) => {
                match (lit, val) {
                    (Lit::Int(a), RuntimeVal::Int(b)) => a == b,
                    (Lit::Float(a), RuntimeVal::Float(b)) => a == b,
                    (Lit::String(a), RuntimeVal::String(b)) => a == b,
                    (Lit::Bool(a), RuntimeVal::Bool(b)) => a == b,
                    (Lit::Null, RuntimeVal::Null) => true,
                    _ => false,
                }
            }
            Pattern::Constructor(name, _) => {
                // In the interpreter, enum variants are represented as strings
                if let RuntimeVal::String(s) = val {
                    s == name
                } else {
                    false
                }
            }
            Pattern::Tuple(_) => true,
        }
    }

    #[cfg(feature = "polyglot")]
    fn init_polyglot_engine() {
        POLYGLOT_ENGINE.with(|engine| {
            if engine.borrow().is_none() {
                let mut e = PolyglotEngine::new();
                if let Err(err) = e.initialize() {
                    eprintln!("⚠️ Polyglot engine initialization failed: {:?}", err);
                }
                *engine.borrow_mut() = Some(e);
            }
        });
    }

    #[cfg(feature = "polyglot")]
    fn runtime_val_to_polyglot(&self, val: &RuntimeVal) -> PolyglotValue {
        match val {
            RuntimeVal::Int(i) => PolyglotValue::Int(*i),
            RuntimeVal::Float(f) => PolyglotValue::Float(*f),
            RuntimeVal::String(s) => PolyglotValue::String(s.clone()),
            RuntimeVal::Bool(b) => PolyglotValue::Bool(*b),
            RuntimeVal::Null => PolyglotValue::Null,
            RuntimeVal::Array(arr) => PolyglotValue::Array(arr.iter().map(|v| self.runtime_val_to_polyglot(v)).collect()),
            RuntimeVal::Map(m) => PolyglotValue::Map(m.iter().map(|(k,v)| (k.clone(), self.runtime_val_to_polyglot(v))).collect()),
            _ => PolyglotValue::Null,
        }
    }

    #[cfg(feature = "polyglot")]
    fn polyglot_val_to_runtime(&self, val: &PolyglotValue) -> RuntimeVal {
        use crate::polyglot::runtime_value::RuntimeValue as PRV;
        match val {
            PRV::Int(i) => RuntimeVal::Int(*i),
            PRV::Float(f) => RuntimeVal::Float(*f),
            PRV::String(s) => RuntimeVal::String(s.clone()),
            PRV::Bool(b) => RuntimeVal::Bool(*b),
            PRV::Null => RuntimeVal::Null,
            PRV::Array(arr) => RuntimeVal::Array(arr.iter().map(|v| self.polyglot_val_to_runtime(v)).collect()),
            PRV::Map(m) => RuntimeVal::Map(m.iter().map(|(k,v)| (k.clone(), self.polyglot_val_to_runtime(v))).collect()),
            _ => RuntimeVal::Null,
        }
    }
}

#[derive(Debug)]
enum ExecError {
    Error(String),
    Control(ControlFlow),
}

impl From<String> for ExecError {
    fn from(s: String) -> Self {
        ExecError::Error(s)
    }
}
