// Compile-time execution engine - CTFE for WClang
// Phase 11: Innovative Features

use crate::frontend::ast::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Compile-time evaluator for constant expressions
#[derive(Debug)]
pub struct ComptimeEvaluator {
    interpreter: CtfeInterpreter,
    const_context: ConstContext,
    type_values: TypeValueStore,
    cache: ConstEvalCache,
    depth_limit: usize,
    enable_trace: bool,
}

impl Default for ComptimeEvaluator {
    fn default() -> Self {
        Self::new()
    }
}

impl ComptimeEvaluator {
    pub fn new() -> Self {
        ComptimeEvaluator {
            interpreter: CtfeInterpreter::new(),
            const_context: ConstContext::new(),
            type_values: TypeValueStore::new(),
            cache: ConstEvalCache::new(),
            depth_limit: 128,
            enable_trace: false,
        }
    }

    /// Evaluate an expression at compile time
    pub fn evaluate(&mut self, expr: &Expr) -> Result<ConstValue, CtfeError> {
        let cache_key = self.expr_to_cache_key(expr);
        
        if let Some(cached) = self.cache.get(&cache_key) {
            return cached.clone();
        }
        
        let result = self.eval_expr(expr, 0);
        if let Ok(ref v) = result {
            self.cache.insert(cache_key, v.clone());
        }
        
        result
    }

    /// Check if an expression can be evaluated at compile time
    pub fn can_evaluate(&self, expr: &Expr) -> bool {
        self.can_eval_expr(expr, &HashSet::new())
    }

    fn can_eval_expr(&self, expr: &Expr, const_fns: &HashSet<String>) -> bool {
        match expr {
            Expr::Literal(_) => true,
            Expr::Identifier(_) => true,
            Expr::BinaryOp(left, _, right) => {
                self.can_eval_expr(left, const_fns) && self.can_eval_expr(right, const_fns)
            }
            Expr::UnaryOp(_, operand) => self.can_eval_expr(operand, const_fns),
            Expr::Call { callee, args, .. } => {
                let callee_name = self.get_callee_name(callee);
                if const_fns.contains(&callee_name) || self.is_const_fn(&callee_name) {
                    args.iter().all(|arg| self.can_eval_expr(arg, const_fns))
                } else {
                    false
                }
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                self.can_eval_expr(cond, const_fns) 
                    && self.can_eval_expr(then_expr, const_fns)
                    && self.can_eval_expr(else_expr, const_fns)
            }
            Expr::MemberAccess { obj, .. } => self.can_eval_expr(obj, const_fns),
            Expr::IndexAccess { obj, index } => {
                self.can_eval_expr(obj, const_fns) && self.can_eval_expr(index, const_fns)
            }
            _ => false,
        }
    }

    fn get_callee_name(&self, callee: &Expr) -> String {
        match callee {
            Expr::Identifier(s) => s.clone(),
            Expr::MemberAccess { obj, member, .. } => {
                format!("{}.{}", self.get_callee_name(obj), member)
            }
            _ => String::new(),
        }
    }

    fn is_const_fn(&self, name: &str) -> bool {
        matches!(
            name,
            "array::len" 
            | "array::is_empty"
            | "type_name"
            | "size_of"
            | "align_of"
            | "min_value"
            | "max_value"
            | "zero_value"
        )
    }

    fn eval_expr(&mut self, expr: &Expr, depth: usize) -> Result<ConstValue, CtfeError> {
        if depth > self.depth_limit {
            return Err(CtfeError::RecursionDepthExceeded(depth));
        }

        match expr {
            Expr::Literal(lit) => self.eval_literal(lit),
            Expr::Identifier(name) => self.eval_identifier(name),
            Expr::BinaryOp(left, op, right) => {
                self.eval_binary_op(left, op, right, depth)
            }
            Expr::UnaryOp(op, operand) => {
                self.eval_unary_op(op, operand, depth)
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                self.eval_ternary(cond, then_expr, else_expr, depth)
            }
            Expr::Call { callee, args, .. } => {
                self.eval_call(callee, args, depth)
            }
            Expr::MemberAccess { obj, member, .. } => {
                self.eval_member_access(obj, member)
            }
            Expr::IndexAccess { obj, index } => {
                self.eval_index_access(obj, index, depth)
            }
            Expr::Range { start, end, inclusive } => {
                self.eval_range(start, end, *inclusive, depth)
            }
            Expr::ArrayLiteral(items) => {
                self.eval_array_literal(items, depth)
            }
            Expr::StructLiteral { name, fields } => {
                self.eval_struct_literal(name, fields, depth)
            }
            Expr::Typeof(inner) => {
                self.eval_typeof(inner)
            }
            Expr::Comptime(inner) => {
                self.eval_expr(inner, depth)
            }
            _ => Err(CtfeError::UnsupportedExpression(format!("{:?}", expr))),
        }
    }

    fn eval_literal(&self, lit: &Lit) -> Result<ConstValue, CtfeError> {
        match lit {
            Lit::Int(i) => Ok(ConstValue::Int(*i)),
            Lit::Float(f) => Ok(ConstValue::Float(*f)),
            Lit::String(s) => Ok(ConstValue::String(s.clone())),
            Lit::Bool(b) => Ok(ConstValue::Bool(*b)),
            Lit::Null => Ok(ConstValue::Null),
            Lit::Array(items) => {
                let values: Result<Vec<ConstValue>, _> = items.iter()
                    .map(|item| self.eval_literal(item))
                    .collect();
                values.map(ConstValue::Array)
            }
            Lit::Map(pairs) => {
                let mut map = HashMap::new();
                for (k, v) in pairs {
                    let key = self.eval_literal(k)?;
                    let val = self.eval_literal(v)?;
                    if let ConstValue::String(s) = key {
                        map.insert(s, val);
                    }
                }
                Ok(ConstValue::Map(map))
            }
        }
    }

    fn eval_identifier(&self, name: &str) -> Result<ConstValue, CtfeError> {
        self.const_context.get(name)
            .cloned()
            .ok_or(CtfeError::UndefinedVariable(name.to_string()))
    }

    fn eval_binary_op(&mut self, left: &Expr, op: &str, right: &Expr, depth: usize) -> Result<ConstValue, CtfeError> {
        let left_val = self.eval_expr(left, depth + 1)?;
        let right_val = self.eval_expr(right, depth + 1)?;
        
        match (left_val, op, right_val) {
            (ConstValue::Int(a), "+", ConstValue::Int(b)) => Ok(ConstValue::Int(a + b)),
            (ConstValue::Int(a), "-", ConstValue::Int(b)) => Ok(ConstValue::Int(a - b)),
            (ConstValue::Int(a), "*", ConstValue::Int(b)) => Ok(ConstValue::Int(a * b)),
            (ConstValue::Int(a), "/", ConstValue::Int(b)) => {
                if b == 0 {
                    Err(CtfeError::DivisionByZero)
                } else {
                    Ok(ConstValue::Int(a / b))
                }
            }
            (ConstValue::Int(a), "%", ConstValue::Int(b)) => {
                if b == 0 {
                    Err(CtfeError::DivisionByZero)
                } else {
                    Ok(ConstValue::Int(a % b))
                }
            }
            (ConstValue::Int(a), "&", ConstValue::Int(b)) => Ok(ConstValue::Int(a & b)),
            (ConstValue::Int(a), "|", ConstValue::Int(b)) => Ok(ConstValue::Int(a | b)),
            (ConstValue::Int(a), "^", ConstValue::Int(b)) => Ok(ConstValue::Int(a ^ b)),
            (ConstValue::Int(a), "<<", ConstValue::Int(b)) => Ok(ConstValue::Int(a << b)),
            (ConstValue::Int(a), ">>", ConstValue::Int(b)) => Ok(ConstValue::Int(a >> b)),
            (ConstValue::Float(a), "+", ConstValue::Float(b)) => Ok(ConstValue::Float(a + b)),
            (ConstValue::Float(a), "-", ConstValue::Float(b)) => Ok(ConstValue::Float(a - b)),
            (ConstValue::Float(a), "*", ConstValue::Float(b)) => Ok(ConstValue::Float(a * b)),
            (ConstValue::Float(a), "/", ConstValue::Float(b)) => {
                if b == 0.0 {
                    Err(CtfeError::DivisionByZero)
                } else {
                    Ok(ConstValue::Float(a / b))
                }
            }
            (ConstValue::String(a), "+", ConstValue::String(b)) => Ok(ConstValue::String(format!("{}{}", a, b))),
            (ConstValue::String(a), "*", ConstValue::Int(b)) => Ok(ConstValue::String(a.repeat(b as usize))),
            (a, "==", b) => Ok(ConstValue::Bool(a == b)),
            (a, "!=", b) => Ok(ConstValue::Bool(a != b)),
            (ConstValue::Int(a), "<", ConstValue::Int(b)) => Ok(ConstValue::Bool(a < b)),
            (ConstValue::Int(a), ">", ConstValue::Int(b)) => Ok(ConstValue::Bool(a > b)),
            (ConstValue::Int(a), "<=", ConstValue::Int(b)) => Ok(ConstValue::Bool(a <= b)),
            (ConstValue::Int(a), ">=", ConstValue::Int(b)) => Ok(ConstValue::Bool(a >= b)),
            (ConstValue::Float(a), "<", ConstValue::Float(b)) => Ok(ConstValue::Bool(a < b)),
            (ConstValue::Float(a), ">", ConstValue::Float(b)) => Ok(ConstValue::Bool(a > b)),
            (ConstValue::Float(a), "<=", ConstValue::Float(b)) => Ok(ConstValue::Bool(a <= b)),
            (ConstValue::Float(a), ">=", ConstValue::Float(b)) => Ok(ConstValue::Bool(a >= b)),
            (ConstValue::Bool(a), "&&", ConstValue::Bool(b)) => Ok(ConstValue::Bool(a && b)),
            (ConstValue::Bool(a), "||", ConstValue::Bool(b)) => Ok(ConstValue::Bool(a || b)),
            _ => Err(CtfeError::TypeMismatch(format!("Cannot apply {} to operands", op))),
        }
    }

    fn eval_unary_op(&mut self, op: &str, operand: &Expr, depth: usize) -> Result<ConstValue, CtfeError> {
        let val = self.eval_expr(operand, depth + 1)?;
        
        match (op, val) {
            ("-", ConstValue::Int(i)) => Ok(ConstValue::Int(-i)),
            ("-", ConstValue::Float(f)) => Ok(ConstValue::Float(-f)),
            ("!", ConstValue::Bool(b)) => Ok(ConstValue::Bool(!b)),
            ("~", ConstValue::Int(i)) => Ok(ConstValue::Int(!i)),
            ("+", v) => Ok(v),
            _ => Err(CtfeError::TypeMismatch(format!("Cannot apply unary {} to operand", op))),
        }
    }

    fn eval_ternary(&mut self, cond: &Expr, then_expr: &Expr, else_expr: &Expr, depth: usize) -> Result<ConstValue, CtfeError> {
        let cond_val = self.eval_expr(cond, depth + 1)?;
        
        match cond_val {
            ConstValue::Bool(true) => self.eval_expr(then_expr, depth + 1),
            ConstValue::Bool(false) => self.eval_expr(else_expr, depth + 1),
            _ => Err(CtfeError::TypeMismatch("Condition must be boolean".to_string())),
        }
    }

    fn eval_call(&mut self, callee: &Expr, args: &[Expr], depth: usize) -> Result<ConstValue, CtfeError> {
        let callee_name = self.get_callee_name(callee);
        
        match callee_name.as_str() {
            "array::len" => {
                if args.len() == 1 {
                    let arr = self.eval_expr(&args[0], depth + 1)?;
                    match arr {
                        ConstValue::Array(items) => Ok(ConstValue::Int(items.len() as i64)),
                        ConstValue::String(s) => Ok(ConstValue::Int(s.len() as i64)),
                        _ => Err(CtfeError::TypeMismatch("len() requires array or string".to_string())),
                    }
                } else {
                    Err(CtfeError::WrongArgCount { expected: 1, found: args.len() })
                }
            }
            "array::is_empty" => {
                if args.len() == 1 {
                    let arr = self.eval_expr(&args[0], depth + 1)?;
                    match arr {
                        ConstValue::Array(items) => Ok(ConstValue::Bool(items.is_empty())),
                        ConstValue::String(s) => Ok(ConstValue::Bool(s.is_empty())),
                        _ => Err(CtfeError::TypeMismatch("is_empty() requires array or string".to_string())),
                    }
                } else {
                    Err(CtfeError::WrongArgCount { expected: 1, found: args.len() })
                }
            }
            "type_name" => {
                if args.len() == 1 {
                    let val = self.eval_expr(&args[0], depth + 1)?;
                    Ok(ConstValue::String(val.type_name()))
                } else {
                    Err(CtfeError::WrongArgCount { expected: 1, found: args.len() })
                }
            }
            "size_of" => {
                if args.len() == 1 {
                    let type_name = match &args[0] {
                        Expr::Identifier(s) => s.clone(),
                        Expr::Typeof(inner) => self.eval_typeof(inner)?.to_string(),
                        _ => return Err(CtfeError::InvalidArgument("size_of requires type".to_string())),
                    };
                    Ok(ConstValue::Int(self.type_values.get_size(&type_name).unwrap_or(0)))
                } else {
                    Err(CtfeError::WrongArgCount { expected: 1, found: args.len() })
                }
            }
            "min_value" => {
                if args.len() == 1 {
                    let type_name = match &args[0] {
                        Expr::Identifier(s) => s.clone(),
                        _ => return Err(CtfeError::InvalidArgument("min_value requires type".to_string())),
                    };
                    self.type_values.get_min_value(&type_name)
                        .map(ConstValue::Int)
                        .ok_or_else(|| CtfeError::UndefinedType(type_name))
                } else {
                    Err(CtfeError::WrongArgCount { expected: 1, found: args.len() })
                }
            }
            "max_value" => {
                if args.len() == 1 {
                    let type_name = match &args[0] {
                        Expr::Identifier(s) => s.clone(),
                        _ => return Err(CtfeError::InvalidArgument("max_value requires type".to_string())),
                    };
                    self.type_values.get_max_value(&type_name)
                        .map(ConstValue::Int)
                        .ok_or_else(|| CtfeError::UndefinedType(type_name))
                } else {
                    Err(CtfeError::WrongArgCount { expected: 1, found: args.len() })
                }
            }
            _ => {
                // User-defined const function
                self.interpreter.call_fn(&callee_name, args, depth, self)
            }
        }
    }

    fn eval_member_access(&self, obj: &Expr, member: &str) -> Result<ConstValue, CtfeError> {
        let obj_val = self.eval_const_expr(obj)?;
        
        match obj_val {
            ConstValue::Struct(fields) => {
                fields.get(member)
                    .cloned()
                    .ok_or_else(|| CtfeError::UndefinedField(member.to_string()))
            }
            ConstValue::Map(m) => {
                m.get(member)
                    .cloned()
                    .ok_or_else(|| CtfeError::UndefinedField(member.to_string()))
            }
            _ => Err(CtfeError::TypeMismatch(format!("Cannot access member {} on non-struct", member))),
        }
    }

    fn eval_index_access(&mut self, obj: &Expr, index: &Expr, depth: usize) -> Result<ConstValue, CtfeError> {
        let obj_val = self.eval_expr(obj, depth + 1)?;
        let idx_val = self.eval_expr(index, depth + 1)?;
        
        match (obj_val, idx_val) {
            (ConstValue::Array(items), ConstValue::Int(i)) => {
                let idx = if i < 0 {
                    (items.len() as i64 + i) as usize
                } else {
                    i as usize
                };
                items.get(idx)
                    .cloned()
                    .ok_or(CtfeError::IndexOutOfBounds { index: i, len: items.len() as i64 })
            }
            (ConstValue::String(s), ConstValue::Int(i)) => {
                let idx = if i < 0 {
                    (s.len() as i64 + i) as usize
                } else {
                    i as usize
                };
                s.chars()
                    .nth(idx)
                    .map(|c| ConstValue::String(c.to_string()))
                    .ok_or(CtfeError::IndexOutOfBounds { index: i, len: s.len() as i64 })
            }
            _ => Err(CtfeError::TypeMismatch("Invalid index operation".to_string())),
        }
    }

    fn eval_range(&mut self, start: &Expr, end: &Expr, inclusive: bool, depth: usize) -> Result<ConstValue, CtfeError> {
        let start_val = self.eval_expr(start, depth + 1)?;
        let end_val = self.eval_expr(end, depth + 1)?;
        
        match (start_val, end_val) {
            (ConstValue::Int(s), ConstValue::Int(e)) => {
                let end_idx = if inclusive { e + 1 } else { e };
                let items: Vec<ConstValue> = (s..end_idx)
                    .map(ConstValue::Int)
                    .collect();
                Ok(ConstValue::Array(items))
            }
            _ => Err(CtfeError::TypeMismatch("Range requires integer bounds".to_string())),
        }
    }

    fn eval_array_literal(&mut self, items: &[Expr], depth: usize) -> Result<ConstValue, CtfeError> {
        let mut values = Vec::new();
        for item in items {
            values.push(self.eval_expr(item, depth + 1)?);
        }
        Ok(ConstValue::Array(values))
    }

    fn eval_struct_literal(&mut self, name: &str, fields: &[(String, Expr)], depth: usize) -> Result<ConstValue, CtfeError> {
        let mut field_map = HashMap::new();
        for (field_name, field_value) in fields {
            field_map.insert(field_name.clone(), self.eval_expr(field_value, depth + 1)?);
        }
        Ok(ConstValue::Struct(field_map))
    }

    fn eval_typeof(&self, inner: &Expr) -> Result<ConstValue, CtfeError> {
        let val = self.eval_const_expr(inner)?;
        Ok(ConstValue::String(val.type_name()))
    }

    fn eval_const_expr(&self, expr: &Expr) -> Result<ConstValue, CtfeError> {
        match expr {
            Expr::Literal(lit) => self.eval_literal(lit),
            _ => Err(CtfeError::UnsupportedExpression(format!("{:?}", expr))),
        }
    }

    fn expr_to_cache_key(&self, expr: &Expr) -> String {
        format!("{:?}", expr)
    }

    /// Add a constant to the context
    pub fn add_const(&mut self, name: String, value: ConstValue) {
        self.const_context.insert(name, value);
    }

    /// Add a type value
    pub fn add_type_value(&mut self, name: String, value: TypeValue) {
        self.type_values.insert(name, value);
    }

    /// Get current constant context
    pub fn get_context(&self) -> &ConstContext {
        &self.const_context
    }

    /// Clear the context
    pub fn clear_context(&mut self) {
        self.const_context = ConstContext::new();
        self.cache.clear();
    }
}

/// Constant value types
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Null,
    Array(Vec<ConstValue>),
    Map(HashMap<String, ConstValue>),
    Struct(HashMap<String, ConstValue>),
    Type(String),
}

impl ConstValue {
    pub fn type_name(&self) -> String {
        match self {
            ConstValue::Int(_) => "i64".to_string(),
            ConstValue::Float(_) => "f64".to_string(),
            ConstValue::String(_) => "string".to_string(),
            ConstValue::Bool(_) => "bool".to_string(),
            ConstValue::Null => "null".to_string(),
            ConstValue::Array(_) => "array".to_string(),
            ConstValue::Map(_) => "map".to_string(),
            ConstValue::Struct(_) => "struct".to_string(),
            ConstValue::Type(_) => "type".to_string(),
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            ConstValue::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            ConstValue::Float(f) => Some(*f),
            ConstValue::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            ConstValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_string(&self) -> Option<&str> {
        match self {
            ConstValue::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[ConstValue]> {
        match self {
            ConstValue::Array(a) => Some(a),
            _ => None,
        }
    }
}

impl std::fmt::Display for ConstValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConstValue::Int(i) => write!(f, "{}", i),
            ConstValue::Float(fl) => write!(f, "{}", fl),
            ConstValue::String(s) => write!(f, "\"{}\"", s),
            ConstValue::Bool(b) => write!(f, "{}", b),
            ConstValue::Null => write!(f, "null"),
            ConstValue::Array(a) => {
                let items: Vec<String> = a.iter().map(|v| v.to_string()).collect();
                write!(f, "[{}]", items.join(", "))
            }
            ConstValue::Map(m) => {
                let items: Vec<String> = m.iter()
                    .map(|(k, v)| format!("{}: {}", k, v))
                    .collect();
                write!(f, "{{{}}}", items.join(", "))
            }
            ConstValue::Struct(s) => {
                let items: Vec<String> = s.iter()
                    .map(|(k, v)| format!("{}: {}", k, v))
                    .collect();
                write!(f, "{{ {} }}", items.join(", "))
            }
            ConstValue::Type(t) => write!(f, "type({})", t),
        }
    }
}

/// CTFE errors
#[derive(Debug, Clone)]
pub enum CtfeError {
    UndefinedVariable(String),
    UndefinedFunction(String),
    UndefinedType(String),
    UndefinedField(String),
    TypeMismatch(String),
    DivisionByZero,
    IndexOutOfBounds { index: i64, len: i64 },
    WrongArgCount { expected: usize, found: usize },
    InvalidArgument(String),
    RecursionDepthExceeded(usize),
    UnsupportedExpression(String),
    Custom(String),
}

impl std::fmt::Display for CtfeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CtfeError::UndefinedVariable(v) => write!(f, "Undefined variable: {}", v),
            CtfeError::UndefinedFunction(f) => write!(f, "Undefined function: {}", f),
            CtfeError::UndefinedType(t) => write!(f, "Undefined type: {}", t),
            CtfeError::UndefinedField(field) => write!(f, "Undefined field: {}", field),
            CtfeError::TypeMismatch(msg) => write!(f, "Type mismatch: {}", msg),
            CtfeError::DivisionByZero => write!(f, "Division by zero"),
            CtfeError::IndexOutOfBounds { index, len } => {
                write!(f, "Index {} out of bounds for length {}", index, len)
            }
            CtfeError::WrongArgCount { expected, found } => {
                write!(f, "Expected {} arguments, found {}", expected, found)
            }
            CtfeError::InvalidArgument(msg) => write!(f, "Invalid argument: {}", msg),
            CtfeError::RecursionDepthExceeded(d) => {
                write!(f, "Recursion depth exceeded: {}", d)
            }
            CtfeError::UnsupportedExpression(expr) => {
                write!(f, "Unsupported expression: {}", expr)
            }
            CtfeError::Custom(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for CtfeError {}

/// Constant evaluation context
#[derive(Debug, Clone, Default)]
pub struct ConstContext {
    bindings: HashMap<String, ConstValue>,
    generic_params: HashMap<String, ConstValue>,
}

impl ConstContext {
    pub fn new() -> Self {
        ConstContext {
            bindings: HashMap::new(),
            generic_params: HashMap::new(),
        }
    }

    pub fn insert(&mut self, name: String, value: ConstValue) {
        self.bindings.insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<&ConstValue> {
        self.bindings.get(name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.bindings.contains_key(name)
    }

    pub fn set_generic_param(&mut self, name: String, value: ConstValue) {
        self.generic_params.insert(name, value);
    }

    pub fn get_generic_param(&self, name: &str) -> Option<&ConstValue> {
        self.generic_params.get(name)
    }

    pub fn clear(&mut self) {
        self.bindings.clear();
        self.generic_params.clear();
    }

    pub fn extend(&mut self, other: &ConstContext) {
        self.bindings.extend(other.bindings.clone());
        self.generic_params.extend(other.generic_params.clone());
    }
}

/// Type value store for compile-time type information
#[derive(Debug, Clone)]
pub struct TypeValueStore {
    types: HashMap<String, TypeValue>,
}

impl Default for TypeValueStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeValueStore {
    pub fn new() -> Self {
        let mut store = TypeValueStore {
            types: HashMap::new(),
        };
        store.init_primitive_types();
        store
    }

    fn init_primitive_types(&mut self) {
        // Integer types
        self.types.insert("i8".to_string(), TypeValue::integer(8, -128, 127));
        self.types.insert("i16".to_string(), TypeValue::integer(16, -32768, 32767));
        self.types.insert("i32".to_string(), TypeValue::integer(32, -2147483648, 2147483647));
        self.types.insert("i64".to_string(), TypeValue::integer(64, i64::MIN, i64::MAX));
        self.types.insert("u8".to_string(), TypeValue::integer(8, 0, 255));
        self.types.insert("u16".to_string(), TypeValue::integer(16, 0, 65535));
        self.types.insert("u32".to_string(), TypeValue::integer(32, 0, u32::MAX as i64));
        self.types.insert("u64".to_string(), TypeValue::integer(64, 0, i64::MAX));
        
        // Floating point types
        self.types.insert("f32".to_string(), TypeValue::float(32));
        self.types.insert("f64".to_string(), TypeValue::float(64));
        
        // Other primitives
        self.types.insert("bool".to_string(), TypeValue::new(1, 0, 1));
        self.types.insert("char".to_string(), TypeValue::new(4, 0, 0x10FFFF));
        self.types.insert("string".to_string(), TypeValue::pointer());
    }

    pub fn insert(&mut self, name: String, value: TypeValue) {
        self.types.insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<&TypeValue> {
        self.types.get(name)
    }

    pub fn get_size(&self, name: &str) -> Option<i64> {
        self.types.get(name).map(|t| t.size)
    }

    pub fn get_min_value(&self, name: &str) -> Option<i64> {
        self.types.get(name).and_then(|t| t.min_value)
    }

    pub fn get_max_value(&self, name: &str) -> Option<i64> {
        self.types.get(name).and_then(|t| t.max_value)
    }
}

/// Type value for compile-time type information
#[derive(Debug, Clone)]
pub struct TypeValue {
    pub size: i64,
    pub alignment: i64,
    pub min_value: Option<i64>,
    pub max_value: Option<i64>,
    pub is_integer: bool,
    pub is_float: bool,
    pub is_pointer: bool,
}

impl TypeValue {
    pub fn new(size: i64, min: i64, max: i64) -> Self {
        TypeValue {
            size,
            alignment: size,
            min_value: Some(min),
            max_value: Some(max),
            is_integer: true,
            is_float: false,
            is_pointer: false,
        }
    }

    pub fn integer(bits: i64, min: i64, max: i64) -> Self {
        Self::new(bits / 8, min, max)
    }

    pub fn float(bits: i64) -> Self {
        TypeValue {
            size: bits / 8,
            alignment: bits / 8,
            min_value: None,
            max_value: None,
            is_integer: false,
            is_float: true,
            is_pointer: false,
        }
    }

    pub fn pointer() -> Self {
        TypeValue {
            size: 8,
            alignment: 8,
            min_value: None,
            max_value: None,
            is_integer: false,
            is_float: false,
            is_pointer: true,
        }
    }
}

/// Constant evaluation cache
#[derive(Debug, Default)]
pub struct ConstEvalCache {
    cache: HashMap<String, ConstValue>,
}

impl ConstEvalCache {
    pub fn new() -> Self {
        ConstEvalCache {
            cache: HashMap::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&ConstValue> {
        self.cache.get(key)
    }

    pub fn insert(&mut self, key: String, value: ConstValue) {
        self.cache.insert(key, value);
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    pub fn len(&self) -> usize {
        self.cache.len()
    }
}

/// CTFE interpreter for user-defined const functions
#[derive(Debug)]
pub struct CtfeInterpreter {
    functions: HashMap<String, ConstFunction>,
}

impl Default for CtfeInterpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl CtfeInterpreter {
    pub fn new() -> Self {
        let mut interpreter = CtfeInterpreter {
            functions: HashMap::new(),
        };
        interpreter.register_builtins();
        interpreter
    }

    fn register_builtins(&mut self) {
        // Built-in const functions would be registered here
    }

    pub fn register_fn(&mut self, name: String, func: ConstFunction) {
        self.functions.insert(name, func);
    }

    pub fn call_fn(
        &mut self,
        name: &str,
        args: &[Expr],
        depth: usize,
        evaluator: &mut ComptimeEvaluator,
    ) -> Result<ConstValue, CtfeError> {
        if let Some(func) = self.functions.get(name) {
            func(args, evaluator, depth)
        } else {
            Err(CtfeError::UndefinedFunction(name.to_string()))
        }
    }
}

/// A constant function that can be evaluated at compile time
pub type ConstFunction = Arc<dyn Fn(&[Expr], &mut ComptimeEvaluator, usize) -> Result<ConstValue, CtfeError> + Send + Sync>;

/// Const generic value
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ConstGeneric {
    Int(i64),
    Bool(bool),
    Type(String),
}

impl ConstGeneric {
    pub fn from_expr(expr: &Expr) -> Option<Self> {
        match expr {
            Expr::Literal(Lit::Int(i)) => Some(ConstGeneric::Int(*i)),
            Expr::Literal(Lit::Bool(b)) => Some(ConstGeneric::Bool(*b)),
            Expr::Identifier(s) => Some(ConstGeneric::Type(s.clone())),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            ConstGeneric::Int(i) => Some(*i),
            _ => None,
        }
    }
}

/// Const generics support
#[derive(Debug, Default)]
pub struct ConstGenerics {
    params: HashMap<String, ConstGeneric>,
}

impl ConstGenerics {
    pub fn new() -> Self {
        ConstGenerics {
            params: HashMap::new(),
        }
    }

    pub fn set(&mut self, name: String, value: ConstGeneric) {
        self.params.insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<&ConstGeneric> {
        self.params.get(name)
    }

    pub fn evaluate(&self, expr: &Expr) -> Result<ConstGeneric, CtfeError> {
        match expr {
            Expr::Literal(Lit::Int(i)) => Ok(ConstGeneric::Int(*i)),
            Expr::Literal(Lit::Bool(b)) => Ok(ConstGeneric::Bool(*b)),
            Expr::Identifier(name) => {
                self.get(name)
                    .cloned()
                    .ok_or(CtfeError::UndefinedVariable(name.clone()))
            }
            Expr::BinaryOp(left, op, right) => {
                let l = self.evaluate(left)?;
                let r = self.evaluate(right)?;
                match (l, op.as_str(), r) {
                    (ConstGeneric::Int(a), "+", ConstGeneric::Int(b)) => Ok(ConstGeneric::Int(a + b)),
                    (ConstGeneric::Int(a), "-", ConstGeneric::Int(b)) => Ok(ConstGeneric::Int(a - b)),
                    (ConstGeneric::Int(a), "*", ConstGeneric::Int(b)) => Ok(ConstGeneric::Int(a * b)),
                    _ => Err(CtfeError::UnsupportedExpression(format!("const generic op: {}", op))),
                }
            }
            _ => Err(CtfeError::UnsupportedExpression(format!("{:?}", expr))),
        }
    }
}

/// Const propagation optimization
pub struct ConstPropagator {
    evaluator: ComptimeEvaluator,
}

impl ConstPropagator {
    pub fn new() -> Self {
        ConstPropagator {
            evaluator: ComptimeEvaluator::new(),
        }
    }

    pub fn propagate(&mut self, expr: &Expr) -> Expr {
        match expr {
            Expr::BinaryOp(left, op, right) => {
                let left_prop = self.propagate(left);
                let right_prop = self.propagate(right);
                
                if self.evaluator.can_evaluate(&Expr::BinaryOp(Box::new(left_prop.clone()), op.clone(), Box::new(right_prop.clone()))) {
                    if let Ok(val) = self.evaluator.evaluate(&Expr::BinaryOp(Box::new(left_prop), op.clone(), Box::new(right_prop))) {
                        return self.const_value_to_expr(val);
                    }
                }
                
                Expr::BinaryOp(Box::new(left_prop), op, Box::new(right_prop))
            }
            Expr::UnaryOp(op, operand) => {
                let operand_prop = self.propagate(operand);
                
                if self.evaluator.can_evaluate(&Expr::UnaryOp(op.clone(), Box::new(operand_prop.clone()))) {
                    if let Ok(val) = self.evaluator.evaluate(&Expr::UnaryOp(op.clone(), Box::new(operand_prop))) {
                        return self.const_value_to_expr(val);
                    }
                }
                
                Expr::UnaryOp(op, Box::new(operand_prop))
            }
            _ => expr.clone(),
        }
    }

    fn const_value_to_expr(&self, val: ConstValue) -> Expr {
        match val {
            ConstValue::Int(i) => Expr::Literal(Lit::Int(i)),
            ConstValue::Float(f) => Expr::Literal(Lit::Float(f)),
            ConstValue::String(s) => Expr::Literal(Lit::String(s)),
            ConstValue::Bool(b) => Expr::Literal(Lit::Bool(b)),
            ConstValue::Null => Expr::Literal(Lit::Null),
            _ => Expr::Identifier("__unevaluated".to_string()),
        }
    }
}

/// Evaluate WClang code string at compile time
pub fn eval_wclang_code(code: &str) -> Result<ConstValue, CtfeError> {
    // This would integrate with the parser and evaluator
    // For now, return an error indicating this feature needs integration
    Err(CtfeError::Custom("eval_wclang_code requires parser integration".to_string()))
}

/// Partial evaluator for partial application
pub struct PartialEvaluator {
    evaluator: ComptimeEvaluator,
}

impl PartialEvaluator {
    pub fn new() -> Self {
        PartialEvaluator {
            evaluator: ComptimeEvaluator::new(),
        }
    }

    /// Partially evaluate an expression with given context
    pub fn partial_eval(&mut self, expr: &Expr, context: &ConstContext) -> (Expr, Vec<String>) {
        let mut unknown_vars = Vec::new();
        
        // Substitute known constants and collect unknown variables
        let result = self.substitute_expr(expr, context, &mut unknown_vars);
        
        (result, unknown_vars)
    }

    fn substitute_expr(&self, expr: &Expr, context: &ConstContext, unknown: &mut Vec<String>) -> Expr {
        match expr {
            Expr::Identifier(name) => {
                if let Some(val) = context.get(name) {
                    self.const_value_to_expr(val.clone())
                } else {
                    unknown.push(name.clone());
                    expr.clone()
                }
            }
            Expr::BinaryOp(left, op, right) => {
                Expr::BinaryOp(
                    Box::new(self.substitute_expr(left, context, unknown)),
                    op.clone(),
                    Box::new(self.substitute_expr(right, context, unknown)),
                )
            }
            _ => expr.clone(),
        }
    }

    fn const_value_to_expr(&self, val: ConstValue) -> Expr {
        match val {
            ConstValue::Int(i) => Expr::Literal(Lit::Int(i)),
            ConstValue::Float(f) => Expr::Literal(Lit::Float(f)),
            ConstValue::String(s) => Expr::Literal(Lit::String(s)),
            ConstValue::Bool(b) => Expr::Literal(Lit::Bool(b)),
            ConstValue::Null => Expr::Literal(Lit::Null),
            _ => Expr::Identifier("__unevaluated".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_literal_eval() {
        let mut evaluator = ComptimeEvaluator::new();
        
        let result = evaluator.evaluate(&Expr::Literal(Lit::Int(42)));
        assert!(matches!(result, Ok(ConstValue::Int(42))));
    }

    #[test]
    fn test_binary_op() {
        let mut evaluator = ComptimeEvaluator::new();
        
        let expr = Expr::BinaryOp(
            Box::new(Expr::Literal(Lit::Int(10))),
            "+".to_string(),
            Box::new(Expr::Literal(Lit::Int(20))),
        );
        
        let result = evaluator.evaluate(&expr);
        assert!(matches!(result, Ok(ConstValue::Int(52))));
    }

    #[test]
    fn test_const_context() {
        let mut context = ConstContext::new();
        context.insert("x".to_string(), ConstValue::Int(5));
        
        assert!(matches!(context.get("x"), Some(ConstValue::Int(5))));
        assert!(context.get("y").is_none());
    }

    #[test]
    fn test_type_values() {
        let store = TypeValueStore::new();
        
        assert_eq!(store.get_size("i32"), Some(4));
        assert_eq!(store.get_min_value("i8"), Some(-128));
        assert_eq!(store.get_max_value("u8"), Some(255));
    }

    #[test]
    fn test_const_propagation() {
        let mut propagator = ConstPropagator::new();
        propagator.evaluator.add_const("x".to_string(), ConstValue::Int(10));
        
        let expr = Expr::BinaryOp(
            Box::new(Expr::Identifier("x".to_string())),
            "+".to_string(),
            Box::new(Expr::Literal(Lit::Int(5))),
        );
        
        let result = propagator.propagate(&expr);
        assert!(matches!(result, Expr::Literal(Lit::Int(15))));
    }

    #[test]
    fn test_ternary_eval() {
        let mut evaluator = ComptimeEvaluator::new();
        
        let expr = Expr::Ternary {
            cond: Box::new(Expr::Literal(Lit::Bool(true))),
            then_expr: Box::new(Expr::Literal(Lit::Int(1))),
            else_expr: Box::new(Expr::Literal(Lit::Int(2))),
        };
        
        let result = evaluator.evaluate(&expr);
        assert!(matches!(result, Ok(ConstValue::Int(1))));
    }

    #[test]
    fn test_array_len() {
        let mut evaluator = ComptimeEvaluator::new();
        
        let arr = Expr::Literal(Lit::Array(vec![
            Expr::Literal(Lit::Int(1)),
            Expr::Literal(Lit::Int(2)),
            Expr::Literal(Lit::Int(3)),
        ]));
        
        let len_expr = Expr::Call {
            callee: Box::new(Expr::Identifier("array::len".to_string())),
            args: vec![arr],
            type_args: vec![],
        };
        
        let result = evaluator.evaluate(&len_expr);
        assert!(matches!(result, Ok(ConstValue::Int(3))));
    }
}
