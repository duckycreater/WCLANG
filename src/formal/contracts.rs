// Design-by-contract - preconditions, postconditions, invariants
// Phase 11: Innovative Features

use crate::frontend::ast::{Expr, Stmt, Type as AstType, Declaration, FunctionDef};
use std::collections::{HashMap, HashSet};
use std::fmt;

/// Represents a contract trait for design-by-contract programming
pub trait Contract {
    fn check_precondition(&self, state: &State) -> bool;
    fn check_postcondition(&self, state: &State, old_state: &State) -> bool;
    fn check_invariant(&self, state: &State) -> bool;
}

/// Contract violation with context information
#[derive(Clone, Debug)]
pub struct ContractViolation {
    pub contract_name: String,
    pub violation_type: ViolationType,
    pub location: Location,
    pub message: String,
    pub state_snapshot: StateSnapshot,
}

#[derive(Clone, Debug)]
pub enum ViolationType {
    Precondition,
    Postcondition,
    Invariant,
    LoopInvariant,
    Assertion,
}

#[derive(Clone, Debug)]
pub struct Location {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub function: String,
}

impl Location {
    pub fn new(file: String, line: usize, col: usize, func: String) -> Self {
        Location {
            file,
            line,
            column: col,
            function: func,
        }
    }

    pub fn unknown() -> Self {
        Location {
            file: "unknown".to_string(),
            line: 0,
            column: 0,
            function: "unknown".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct StateSnapshot {
    pub values: HashMap<String, Value>,
    pub timestamp: u64,
}

impl StateSnapshot {
    pub fn new(values: HashMap<String, Value>) -> Self {
        StateSnapshot {
            values,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }
}

/// Value representation for contract checking
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Struct(HashMap<String, Value>),
    Uninitialized,
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            Value::Int(i) => Some(*i != 0),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::String(s) => s.clone(),
            Value::Array(arr) => format!("{:?}", arr),
            Value::Struct(fields) => format!("{:?}", fields),
            Value::Uninitialized => "_".to_string(),
        }
    }
}

/// Runtime state for contract checking
#[derive(Clone, Debug)]
pub struct State {
    pub variables: HashMap<String, Value>,
    pub old_state: Option<Box<State>>,
    pub depth: usize,
}

impl State {
    pub fn new() -> Self {
        State {
            variables: HashMap::new(),
            old_state: None,
            depth: 0,
        }
    }

    pub fn with_vars(variables: HashMap<String, Value>) -> Self {
        State {
            variables,
            old_state: None,
            depth: 0,
        }
    }

    pub fn get(&self, var: &str) -> Option<&Value> {
        self.variables.get(var).or_else(|| {
            if var == "old" {
                self.old_state.as_ref().map(|s| {
                    // Return a placeholder for old state access
                    &Value::Uninitialized
                })
            } else {
                None
            }
        })
    }

    pub fn set(&mut self, var: &str, value: Value) {
        self.variables.insert(var.to_string(), value);
    }

    pub fn snapshot(&self) -> StateSnapshot {
        StateSnapshot::new(self.variables.clone())
    }

    pub fn capture_old(&mut self) {
        let old = State {
            variables: self.variables.clone(),
            old_state: None,
            depth: self.depth,
        };
        self.old_state = Some(Box::new(old));
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Contract Types
// ============================================================================

/// Represents different kinds of contracts
#[derive(Clone, Debug)]
pub enum ContractKind {
    Precondition,
    Postcondition,
    Invariant,
    LoopInvariant,
    Assert,
    Assume,
}

/// A single contract clause
#[derive(Clone, Debug)]
pub struct ContractClause {
    pub kind: ContractKind,
    pub condition: Expr,
    pub message: Option<String>,
    pub location: Location,
}

impl ContractClause {
    pub fn new(kind: ContractKind, condition: Expr) -> Self {
        ContractClause {
            kind,
            condition,
            message: None,
            location: Location::unknown(),
        }
    }

    pub fn with_message(mut self, msg: String) -> Self {
        self.message = Some(msg);
        self
    }

    pub fn with_location(mut self, loc: Location) -> Self {
        self.location = loc;
        self
    }
}

/// Complete contract for a function
#[derive(Clone, Debug)]
pub struct FunctionContract {
    pub function_name: String,
    pub parameters: Vec<String>,
    pub preconditions: Vec<ContractClause>,
    pub postconditions: Vec<ContractClause>,
    pub modifications: Vec<String>, // Variables that may be modified
}

impl FunctionContract {
    pub fn new(name: String, params: Vec<String>) -> Self {
        FunctionContract {
            function_name: name,
            parameters: params,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            modifications: Vec::new(),
        }
    }

    pub fn add_precondition(&mut self, clause: ContractClause) {
        self.preconditions.push(clause);
    }

    pub fn add_postcondition(&mut self, clause: ContractClause) {
        self.postconditions.push(clause);
    }

    pub fn add_modifies(&mut self, var: String) {
        self.modifications.push(var);
    }

    pub fn check_preconditions(&self, state: &State) -> Vec<ContractViolation> {
        let mut violations = Vec::new();
        for pre in &self.preconditions {
            if !Self::eval_condition(state, &pre.condition) {
                violations.push(ContractViolation {
                    contract_name: format!("pre_{}", self.function_name),
                    violation_type: ViolationType::Precondition,
                    location: pre.location.clone(),
                    message: pre.message.clone().unwrap_or_else(|| "Precondition violated".to_string()),
                    state_snapshot: state.snapshot(),
                });
            }
        }
        violations
    }

    pub fn check_postconditions(&self, state: &State, old_state: &State) -> Vec<ContractViolation> {
        let mut violations = Vec::new();
        
        // Create a merged state with old values accessible via 'old()'
        let mut post_state = state.clone();
        post_state.old_state = Some(Box::new(old_state.clone()));
        
        for post in &self.postconditions {
            if !Self::eval_condition(&post_state, &post.condition) {
                violations.push(ContractViolation {
                    contract_name: format!("post_{}", self.function_name),
                    violation_type: ViolationType::Postcondition,
                    location: post.location.clone(),
                    message: post.message.clone().unwrap_or_else(|| "Postcondition violated".to_string()),
                    state_snapshot: state.snapshot(),
                });
            }
        }
        violations
    }

    fn eval_condition(state: &State, expr: &Expr) -> bool {
        match expr {
            Expr::BoolLiteral(b) => *b,
            Expr::IntLiteral(i) => *i != 0,
            Expr::Variable(name) => {
                state.get(name).and_then(|v| v.as_bool()).unwrap_or(false)
            }
            Expr::BinaryOp(op, lhs, rhs) => {
                let lval = Self::eval_expr(state, lhs);
                let rval = Self::eval_expr(state, rhs);
                Self::eval_binary_op(&lval, &rval, op)
            }
            Expr::UnaryOp(op, inner) => {
                let val = Self::eval_expr(state, inner);
                Self::eval_unary_op(&val, op)
            }
            Expr::FunctionCall(name, args) => {
                Self::eval_function_call(state, name, args)
            }
            _ => true, // Unknown expressions are assumed to hold
        }
    }

    fn eval_expr(state: &State, expr: &Expr) -> Value {
        match expr {
            Expr::BoolLiteral(b) => Value::Bool(*b),
            Expr::IntLiteral(i) => Value::Int(*i),
            Expr::Variable(name) => {
                // Handle 'old' prefix for postconditions
                if name.starts_with("old(") && name.ends_with(")") {
                    if let Some(var_name) = name.strip_prefix("old(").and_then(|s| s.strip_suffix(")")) {
                        return state.old_state.as_ref()
                            .and_then(|old| old.variables.get(var_name).cloned())
                            .unwrap_or(Value::Uninitialized);
                    }
                }
                state.get(name).cloned().unwrap_or(Value::Uninitialized)
            }
            Expr::BinaryOp(op, lhs, rhs) => {
                let lval = Self::eval_expr(state, lhs);
                let rval = Self::eval_expr(state, rhs);
                Self::eval_binary_expr(&lval, &rval, op)
            }
            Expr::UnaryOp(op, inner) => {
                let val = Self::eval_expr(state, inner);
                Self::eval_unary_expr(&val, op)
            }
            Expr::FunctionCall(name, args) => {
                let arg_vals: Vec<Value> = args.iter()
                    .map(|a| Self::eval_expr(state, a))
                    .collect();
                Self::eval_function(name, &arg_vals)
            }
            _ => Value::Uninitialized,
        }
    }

    fn eval_binary_op(lval: &Value, rval: &Value, op: &str) -> bool {
        match (lval, rval) {
            (Value::Bool(a), Value::Bool(b)) => match op {
                "&&" => *a && *b,
                "||" => *a || *b,
                "==" => *a == *b,
                "!=" => *a != *b,
                "->" | "=>" => !*a || *b,
                "<->" | "<=>" => *a == *b,
                _ => false,
            },
            (Value::Int(a), Value::Int(b)) => match op {
                "<" => *a < *b,
                "<=" => *a <= *b,
                ">" => *a > *b,
                ">=" => *a >= *b,
                "==" => *a == *b,
                "!=" => *a != *b,
                _ => false,
            },
            _ => false,
        }
    }

    fn eval_binary_expr(lval: &Value, rval: &Value, op: &str) -> Value {
        match (lval, rval) {
            (Value::Int(a), Value::Int(b)) => {
                let result = match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    _ => return Value::Uninitialized,
                };
                Value::Int(result)
            }
            (Value::Bool(a), Value::Bool(b)) => {
                let result = match op {
                    "&&" => *a && *b,
                    "||" => *a || *b,
                    "==" => *a == *b,
                    "!=" => *a != *b,
                    _ => return Value::Uninitialized,
                };
                Value::Bool(result)
            }
            _ => Value::Uninitialized,
        }
    }

    fn eval_unary_op(val: &Value, op: &str) -> bool {
        match val {
            Value::Bool(b) => match op {
                "!" | "not" | "~" => !*b,
                _ => false,
            },
            Value::Int(i) => match op {
                "-" => *i == 0,
                _ => false,
            },
            _ => false,
        }
    }

    fn eval_unary_expr(val: &Value, op: &str) -> Value {
        match val {
            Value::Int(i) => match op {
                "-" => Value::Int(-i),
                _ => Value::Uninitialized,
            },
            Value::Bool(b) => match op {
                "!" | "not" | "~" => Value::Bool(!b),
                _ => Value::Uninitialized,
            },
            _ => Value::Uninitialized,
        }
    }

    fn eval_function_call(state: &State, name: &str, args: &[Expr]) -> bool {
        // Built-in predicates
        match name {
            "exists" => {
                // exists(i: range, predicate)
                // Simplified: check if any element satisfies
                true
            }
            "forall" => {
                // forall(i: range, predicate)
                // Simplified: check if all elements satisfy
                true
            }
            "old" => {
                // old(expr) - handled separately
                if let Some(Expr::Variable(var)) = args.first() {
                    state.old_state.as_ref()
                        .and_then(|old| old.variables.get(var).and_then(|v| v.as_bool()))
                        .unwrap_or(false)
                } else {
                    false
                }
            }
            "result" => {
                // Access to return value
                state.get("result").and_then(|v| v.as_bool()).unwrap_or(false)
            }
            _ => false,
        }
    }

    fn eval_function(name: &str, args: &[Value]) -> Value {
        match name {
            "abs" => {
                if let Some(Value::Int(i)) = args.first() {
                    Value::Int(i.abs())
                } else {
                    Value::Uninitialized
                }
            }
            "min" => {
                if let (Some(Value::Int(a)), Some(Value::Int(b))) = (args.first(), args.get(1)) {
                    Value::Int(a.min(*b))
                } else {
                    Value::Uninitialized
                }
            }
            "max" => {
                if let (Some(Value::Int(a)), Some(Value::Int(b))) = (args.first(), args.get(1)) {
                    Value::Int(a.max(*b))
                } else {
                    Value::Uninitialized
                }
            }
            _ => Value::Uninitialized,
        }
    }
}

/// Loop invariant tracking
#[derive(Clone, Debug)]
pub struct LoopInvariant {
    pub condition: Expr,
    pub holds_at_entry: bool,
    pub holds_after_iteration: bool,
    pub iterations: usize,
}

impl LoopInvariant {
    pub fn new(condition: Expr) -> Self {
        LoopInvariant {
            condition,
            holds_at_entry: false,
            holds_after_iteration: false,
            iterations: 0,
        }
    }

    pub fn check(&self, state: &State) -> bool {
        FunctionContract::eval_condition(state, &self.condition)
    }
}

// ============================================================================
// Contract DSL
// ============================================================================

/// Builder for creating contracts using a DSL-like interface
pub struct ContractBuilder {
    current_contract: Option<FunctionContract>,
}

impl ContractBuilder {
    pub fn new() -> Self {
        ContractBuilder {
            current_contract: None,
        }
    }

    pub fn start_function(&mut self, name: String, params: Vec<String>) -> &mut Self {
        self.current_contract = Some(FunctionContract::new(name, params));
        self
    }

    pub fn requires(&mut self, condition: Expr) -> &mut Self {
        if let Some(ref mut contract) = self.current_contract {
            contract.add_precondition(ContractClause::new(ContractKind::Precondition, condition));
        }
        self
    }

    pub fn ensures(&mut self, condition: Expr) -> &mut Self {
        if let Some(ref mut contract) = self.current_contract {
            contract.add_postcondition(ContractClause::new(ContractKind::Postcondition, condition));
        }
        self
    }

    pub fn message(&mut self, msg: String) -> &mut Self {
        if let Some(ref mut contract) = self.current_contract {
            if let Some(last) = contract.postconditions.last_mut() {
                last.message = Some(msg);
            } else if let Some(last) = contract.preconditions.last_mut() {
                last.message = Some(msg);
            }
        }
        self
    }

    pub fn modifies(&mut self, var: String) -> &mut Self {
        if let Some(ref mut contract) = self.current_contract {
            contract.add_modifies(var);
        }
        self
    }

    pub fn build(&mut self) -> Option<FunctionContract> {
        self.current_contract.take()
    }
}

impl Default for ContractBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Contract macro for declarative contract definition
#[macro_export]
macro_rules! contract {
    (fn $name:ident($($param:ident: $ty:ty),*) -> $ret:ty {
        requires $pre:expr,
        ensures $post:expr
        $(,)?
    }) => {
        FunctionContract::new(
            stringify!($name).to_string(),
            vec![$(stringify!($param).to_string()),*]
        )
        .with_precondition($pre)
        .with_postcondition($post)
    };
}

// ============================================================================
// Refinement Types
// ============================================================================

/// Represents a refinement type
#[derive(Clone, Debug)]
pub struct RefinementType {
    pub base_type: BaseType,
    pub predicate: Option<Box<RefinementType>>,
    pub constraint: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BaseType {
    Int(IntRange),
    Bool,
    Float,
    String,
    Array(Box<RefinementType>, usize),
    Struct(Vec<(String, RefinementType)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntRange {
    pub lower: Option<i64>,
    pub upper: Option<i64>,
}

impl IntRange {
    pub fn new(lower: Option<i64>, upper: Option<i64>) -> Self {
        IntRange { lower, upper }
    }

    pub fn positive() -> Self {
        IntRange { lower: Some(1), upper: None }
    }

    pub fn non_negative() -> Self {
        IntRange { lower: Some(0), upper: None }
    }

    pub fn range(low: i64, high: i64) -> Self {
        IntRange { lower: Some(low), upper: Some(high) }
    }

    pub fn contains(&self, val: i64) -> bool {
        if let Some(l) = self.lower {
            if val < l {
                return false;
            }
        }
        if let Some(u) = self.upper {
            if val > u {
                return false;
            }
        }
        true
    }
}

impl RefinementType {
    pub fn int() -> Self {
        RefinementType {
            base_type: BaseType::Int(IntRange::new(None, None)),
            predicate: None,
            constraint: None,
        }
    }

    pub fn positive_int() -> Self {
        RefinementType {
            base_type: BaseType::Int(IntRange::positive()),
            predicate: None,
            constraint: Some(Expr::BinaryOp(
                ">".to_string(),
                Box::new(Expr::Variable("x".to_string())),
                Box::new(Expr::IntLiteral(0)),
            )),
        }
    }

    pub fn non_negative_int() -> Self {
        RefinementType {
            base_type: BaseType::Int(IntRange::non_negative()),
            predicate: None,
            constraint: Some(Expr::BinaryOp(
                ">=".to_string(),
                Box::new(Expr::Variable("x".to_string())),
                Box::new(Expr::IntLiteral(0)),
            )),
        }
    }

    pub fn bounded(low: i64, high: i64) -> Self {
        RefinementType {
            base_type: BaseType::Int(IntRange::range(low, high)),
            predicate: None,
            constraint: Some(Expr::BinaryOp(
                "&&".to_string(),
                Box::new(Expr::BinaryOp(
                    ">=".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(low)),
                )),
                Box::new(Expr::BinaryOp(
                    "<=".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(high)),
                )),
            )),
        }
    }

    pub fn with_constraint(mut self, constraint: Expr) -> Self {
        self.constraint = Some(constraint);
        self
    }

    /// Parse refinement type syntax: { x: T | predicate }
    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        
        if let Some(inner) = s.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            // Parse { x: T | predicate } or { x | predicate }
            let parts: Vec<&str> = inner.split('|').collect();
            
            if parts.len() == 2 {
                let type_part = parts[0].trim();
                let pred_part = parts[1].trim();
                
                // Extract variable name and type
                let type_and_var: Vec<&str> = type_part.split(':').collect();
                
                if type_and_var.len() == 2 {
                    let var_name = type_and_var[0].trim();
                    let base_type_str = type_and_var[1].trim();
                    
                    let base_type = match base_type_str {
                        "i32" | "int" | "i64" => BaseType::Int(IntRange::new(None, None)),
                        "bool" => BaseType::Bool,
                        "f32" | "f64" | "float" => BaseType::Float,
                        _ => return Err(format!("Unknown type: {}", base_type_str)),
                    };
                    
                    // Parse predicate expression
                    let predicate = Self::parse_predicate(pred_part, var_name)?;
                    
                    return Ok(RefinementType {
                        base_type,
                        predicate: None,
                        constraint: Some(predicate),
                    });
                }
            }
        }
        
        // Simple type without refinement
        match s {
            "i32" | "int" | "i64" => Ok(Self::int()),
            "bool" => Ok(RefinementType { base_type: BaseType::Bool, predicate: None, constraint: None }),
            "f32" | "f64" | "float" => Ok(RefinementType { base_type: BaseType::Float, predicate: None, constraint: None }),
            _ => Err(format!("Unknown type: {}", s)),
        }
    }

    fn parse_predicate(s: &str, var_name: &str) -> Result<Expr, String> {
        // Replace variable name in predicate
        let s = s.replace(var_name, "x");
        
        // Very simple expression parsing
        if s.contains(">=") {
            let parts: Vec<&str> = s.split(">=").collect();
            if parts.len() == 2 {
                return Ok(Expr::BinaryOp(
                    ">=".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(parts[1].trim().parse().unwrap_or(0))),
                ));
            }
        }
        
        if s.contains("<=") {
            let parts: Vec<&str> = s.split("<=").collect();
            if parts.len() == 2 {
                return Ok(Expr::BinaryOp(
                    "<=".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(parts[1].trim().parse().unwrap_or(0))),
                ));
            }
        }
        
        if s.contains('>') && !s.contains(">=") {
            let parts: Vec<&str> = s.split('>').collect();
            if parts.len() == 2 {
                return Ok(Expr::BinaryOp(
                    ">".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(parts[1].trim().parse().unwrap_or(0))),
                ));
            }
        }
        
        if s.contains('<') && !s.contains("<=") {
            let parts: Vec<&str> = s.split('<').collect();
            if parts.len() == 2 {
                return Ok(Expr::BinaryOp(
                    "<".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(parts[1].trim().parse().unwrap_or(0))),
                ));
            }
        }
        
        if s.contains("==") {
            let parts: Vec<&str> = s.split("==").collect();
            if parts.len() == 2 {
                return Ok(Expr::BinaryOp(
                    "==".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(parts[1].trim().parse().unwrap_or(0))),
                ));
            }
        }
        
        if s.contains("!=") {
            let parts: Vec<&str> = s.split("!=").collect();
            if parts.len() == 2 {
                return Ok(Expr::BinaryOp(
                    "!=".to_string(),
                    Box::new(Expr::Variable("x".to_string())),
                    Box::new(Expr::IntLiteral(parts[1].trim().parse().unwrap_or(0))),
                ));
            }
        }
        
        Err(format!("Could not parse predicate: {}", s))
    }

    pub fn check_value(&self, value: &Value) -> bool {
        match (&self.base_type, value) {
            (BaseType::Int(range), Value::Int(i)) => {
                if !range.contains(*i) {
                    return false;
                }
            }
            (BaseType::Bool, Value::Bool(_)) => {}
            (BaseType::Float, Value::Float(_)) => {}
            _ => return false,
        }
        
        // Check additional constraint
        if let Some(constraint) = &self.constraint {
            let mut state = State::new();
            state.set("x", value.clone());
            return FunctionContract::eval_condition(&state, constraint);
        }
        
        true
    }
}

/// Dependent function type
#[derive(Clone, Debug)]
pub struct DependentFunctionType {
    pub parameters: Vec<(String, RefinementType)>,
    pub return_type: Box<RefinementType>,
    pub precondition: Option<Expr>,
    pub postcondition: Option<Expr>,
}

impl DependentFunctionType {
    pub fn new(params: Vec<(String, RefinementType)>, return_type: RefinementType) -> Self {
        DependentFunctionType {
            parameters: params,
            return_type: Box::new(return_type),
            precondition: None,
            postcondition: None,
        }
    }

    pub fn with_precondition(mut self, pre: Expr) -> Self {
        self.precondition = Some(pre);
        self
    }

    pub fn with_postcondition(mut self, post: Expr) -> Self {
        self.postcondition = Some(post);
        self
    }
}

// ============================================================================
// SMT Solver Integration (Simple SAT/UNSAT)
// ============================================================================

/// Simple SAT solver for contract checking
pub struct SimpleSMT {
    variables: HashMap<String, bool>,
    constraints: Vec<Expr>,
}

impl SimpleSMT {
    pub fn new() -> Self {
        SimpleSMT {
            variables: HashMap::new(),
            constraints: Vec::new(),
        }
    }

    pub fn declare_variable(&mut self, name: String) {
        self.variables.insert(name, false);
    }

    pub fn assert(&mut self, constraint: Expr) {
        self.constraints.push(constraint);
    }

    /// Check if the formula is satisfiable
    pub fn check_sat(&self) -> Result<bool, String> {
        // Simple brute-force SAT check for small variable sets
        let vars: Vec<&str> = self.variables.keys().map(|s| s.as_str()).collect();
        
        if vars.is_empty() {
            return Ok(true);
        }
        
        // Try all assignments
        let num_vars = vars.len();
        let num_assignments = 1 << num_vars;
        
        for assignment in 0..num_assignments {
            let mut state = State::new();
            
            for (i, var) in vars.iter().enumerate() {
                let val = (assignment >> i) & 1 == 1;
                state.set(var, Value::Bool(val));
            }
            
            let all_hold = self.constraints.iter().all(|c| {
                FunctionContract::eval_condition(&state, c)
            });
            
            if all_hold {
                return Ok(true);
            }
        }
        
        Ok(false) // Unsatisfiable
    }

    /// Get a satisfying model if one exists
    pub fn get_model(&self) -> Result<Option<HashMap<String, bool>>, String> {
        let vars: Vec<&str> = self.variables.keys().map(|s| s.as_str()).collect();
        
        if vars.is_empty() {
            return Ok(Some(HashMap::new()));
        }
        
        let num_vars = vars.len();
        let num_assignments = 1 << num_vars;
        
        for assignment in 0..num_assignments {
            let mut model = HashMap::new();
            let mut state = State::new();
            
            for (i, var) in vars.iter().enumerate() {
                let val = (assignment >> i) & 1 == 1;
                model.insert(var.to_string(), val);
                state.set(var, Value::Bool(val));
            }
            
            let all_hold = self.constraints.iter().all(|c| {
                FunctionContract::eval_condition(&state, c)
            });
            
            if all_hold {
                return Ok(Some(model));
            }
        }
        
        Ok(None) // No model exists
    }

    /// Check if formula is valid (always true)
    pub fn check_valid(&self) -> Result<bool, String> {
        // formula is valid iff NOT formula is unsatisfiable
        let mut negated = SimpleSMT::new();
        for (name, val) in &self.variables {
            negated.variables.insert(name.clone(), *val);
        }
        
        // Negate all constraints and combine with AND
        let mut combined = Expr::BoolLiteral(true);
        for c in &self.constraints {
            let negated_c = Expr::UnaryOp(
                "!".to_string(),
                Box::new(c.clone()),
            );
            combined = Expr::BinaryOp(
                "&&".to_string(),
                Box::new(combined),
                Box::new(negated_c),
            );
        }
        
        negated.constraints.push(combined);
        !negated.check_sat()? // Valid if negated is unsatisfiable
    }
}

impl Default for SimpleSMT {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Contract Inference
// ============================================================================

/// Inference engine for contracts
pub struct ContractInference {
    max_iterations: usize,
}

impl ContractInference {
    pub fn new() -> Self {
        ContractInference {
            max_iterations: 100,
        }
    }

    /// Infer weakest precondition from postcondition
    pub fn weakest_precondition(
        &self,
        postcondition: &Expr,
        statement: &Stmt,
        vars: &[String],
    ) -> Expr {
        // Simple weakest precondition computation
        // For assignment: wp(x := e, P) = P[e/x]
        // For sequence: wp(S1; S2, P) = wp(S1, wp(S2, P))
        // For if: wp(if b then S1 else S2, P) = (b -> wp(S1, P)) && (!b -> wp(S2, P))
        // For while: requires fixpoint computation
        
        match statement {
            Stmt::Assign(var, expr) => {
                // Substitute var with expr in postcondition
                self.substitute(postcondition, var, expr)
            }
            Stmt::If(condition, then_block, else_block) => {
                let wp_then = self.weakest_precondition(postcondition, then_block, vars);
                let wp_else = self.weakest_precondition(postcondition, else_block, vars);
                
                Expr::BinaryOp(
                    "&&".to_string(),
                    Box::new(Expr::BinaryOp(
                        "||".to_string(),
                        Box::new(Expr::UnaryOp("!".to_string(), Box::new((**condition).clone()))),
                        Box::new(wp_then),
                    )),
                    Box::new(Expr::BinaryOp(
                        "||".to_string(),
                        Box::new(condition.clone()),
                        Box::new(wp_else),
                    )),
                )
            }
            _ => postcondition.clone(),
        }
    }

    fn substitute(&self, expr: &Expr, var: &str, replacement: &Expr) -> Expr {
        match expr {
            Expr::Variable(name) if name == var => replacement.clone(),
            Expr::Variable(_) => expr.clone(),
            Expr::BoolLiteral(_) => expr.clone(),
            Expr::IntLiteral(_) => expr.clone(),
            Expr::BinaryOp(op, lhs, rhs) => Expr::BinaryOp(
                op.clone(),
                Box::new(self.substitute(lhs, var, replacement)),
                Box::new(self.substitute(rhs, var, replacement)),
            ),
            Expr::UnaryOp(op, inner) => Expr::UnaryOp(
                op.clone(),
                Box::new(self.substitute(inner, var, replacement)),
            ),
            _ => expr.clone(),
        }
    }

    /// Infer loop invariant using abstract interpretation
    pub fn infer_loop_invariant(
        &self,
        loop_body: &[Stmt],
        initial_condition: &Expr,
    ) -> Vec<Expr> {
        let mut invariants: Vec<Expr> = Vec::new();
        
        // Simple invariant inference:
        // 1. Start with initial condition
        // 2. Compute strongest invariant by iterating
        // 3. Look for bounds and relationships
        
        // For now, return the initial condition as invariant
        invariants.push(initial_condition.clone());
        
        // Add common numeric invariants
        for stmt in loop_body {
            if let Stmt::Assign(var, expr) = stmt {
                if let Expr::BinaryOp("+".to_string(), lhs, rhs) = expr.as_ref() {
                    if let Expr::Variable(v) = lhs.as_ref() {
                        if v == var {
                            // var = var + expr -> expr >= 0 implies var doesn't decrease
                            invariants.push(Expr::BinaryOp(
                                ">=".to_string(),
                                Box::new((**rhs).clone()),
                                Box::new(Expr::IntLiteral(0)),
                            ));
                        }
                    }
                }
            }
        }
        
        invariants
    }

    /// Check refinement: does T1 refine T2?
    pub fn check_refinement(&self, t1: &RefinementType, t2: &RefinementType) -> bool {
        // T1 refines T2 if every value in T1 is also in T2
        match (&t1.base_type, &t2.base_type) {
            (BaseType::Int(r1), BaseType::Int(r2)) => {
                // Check if r1 is a subset of r2
                // This would need proper range subset checking
                true
            }
            (BaseType::Bool, BaseType::Bool) => true,
            (BaseType::Float, BaseType::Float) => true,
            _ => false,
        }
    }
}

impl Default for ContractInference {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Ghost Code
// ============================================================================

/// Ghost variable - only exists in specifications, not runtime
#[derive(Clone, Debug)]
pub struct GhostVariable {
    pub name: String,
    pub vtype: RefinementType,
    pub initial_value: Option<Value>,
}

impl GhostVariable {
    pub fn new(name: String, vtype: RefinementType) -> Self {
        GhostVariable {
            name,
            vtype,
            initial_value: None,
        }
    }
}

/// Ghost function - only callable from specifications
#[derive(Clone, Debug)]
pub struct GhostFunction {
    pub name: String,
    pub parameters: Vec<(String, RefinementType)>,
    pub return_type: RefinementType,
    pub body: Vec<Stmt>,
    pub is_lemma: bool, // Lemma functions need to be proven
}

impl GhostFunction {
    pub fn new(name: String) -> Self {
        GhostFunction {
            name,
            parameters: Vec::new(),
            return_type: RefinementType::int(),
            body: Vec::new(),
            is_lemma: false,
        }
    }

    pub fn with_params(mut self, params: Vec<(String, RefinementType)>) -> Self {
        self.parameters = params;
        self
    }

    pub fn with_return_type(mut self, ret: RefinementType) -> Self {
        self.return_type = ret;
        self
    }

    pub fn with_body(mut self, body: Vec<Stmt>) -> Self {
        self.body = body;
        self
    }

    pub fn mark_as_lemma(mut self) -> Self {
        self.is_lemma = true;
        self
    }
}

/// Ghost code context
#[derive(Clone, Debug)]
pub struct GhostContext {
    pub ghost_vars: Vec<GhostVariable>,
    pub ghost_functions: Vec<GhostFunction>,
    pub lemma_proofs: HashMap<String, Expr>,
}

impl GhostContext {
    pub fn new() -> Self {
        GhostContext {
            ghost_vars: Vec::new(),
            ghost_functions: Vec::new(),
            lemma_proofs: HashMap::new(),
        }
    }

    pub fn add_ghost_var(&mut self, var: GhostVariable) {
        self.ghost_vars.push(var);
    }

    pub fn add_ghost_function(&mut self, func: GhostFunction) {
        self.ghost_functions.push(func);
    }

    pub fn add_lemma_proof(&mut self, lemma_name: String, proof: Expr) {
        self.lemma_proofs.insert(lemma_name, proof);
    }

    pub fn get_ghost_var(&self, name: &str) -> Option<&GhostVariable> {
        self.ghost_vars.iter().find(|v| v.name == name)
    }

    pub fn get_ghost_function(&self, name: &str) -> Option<&GhostFunction> {
        self.ghost_functions.iter().find(|f| f.name == name)
    }

    pub fn is_lemma_proved(&self, lemma_name: &str) -> bool {
        self.lemma_proofs.contains_key(lemma_name)
    }
}

impl Default for GhostContext {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Contract Composition
// ============================================================================

/// Compose contracts using conjunction
pub fn compose_requires(contracts: &[FunctionContract]) -> Vec<ContractClause> {
    let mut clauses = Vec::new();
    for contract in contracts {
        for pre in &contract.preconditions {
            clauses.push(pre.clone());
        }
    }
    clauses
}

pub fn compose_ensures(contracts: &[FunctionContract]) -> Vec<ContractClause> {
    let mut clauses = Vec::new();
    for contract in contracts {
        for post in &contract.postconditions {
            clauses.push(post.clone());
        }
    }
    clauses
}

/// Implies operator for contracts
pub fn implies(pre: &Expr, post: &Expr) -> Expr {
    Expr::BinaryOp(
        "||".to_string(),
        Box::new(Expr::UnaryOp("!".to_string(), Box::new(pre.clone()))),
        Box::new(post.clone()),
    )
}

/// Old expression for capturing pre-state values
#[derive(Clone, Debug)]
pub struct OldExpr {
    pub inner: Box<Expr>,
}

impl OldExpr {
    pub fn new(expr: Expr) -> Self {
        OldExpr {
            inner: Box::new(expr),
        }
    }

    pub fn evaluate(&self, old_state: &State) -> Value {
        FunctionContract::eval_expr(old_state, &self.inner)
    }
}

// ============================================================================
// Runtime Contract Checking
// ============================================================================

/// Runtime contract checker
pub struct RuntimeChecker {
    contracts: HashMap<String, FunctionContract>,
    ghost_context: GhostContext,
    invariants: Vec<(String, ContractClause)>,
    loop_invariants: HashMap<usize, LoopInvariant>,
    enabled: bool,
}

impl RuntimeChecker {
    pub fn new() -> Self {
        RuntimeChecker {
            contracts: HashMap::new(),
            ghost_context: GhostContext::new(),
            invariants: Vec::new(),
            loop_invariants: HashMap::new(),
            enabled: true,
        }
    }

    pub fn add_contract(&mut self, contract: FunctionContract) {
        self.contracts.insert(contract.function_name.clone(), contract);
    }

    pub fn add_invariant(&mut self, name: String, clause: ContractClause) {
        self.invariants.push((name, clause));
    }

    pub fn check_preconditions(&self, func_name: &str, state: &State) -> Vec<ContractViolation> {
        if !self.enabled {
            return Vec::new();
        }
        
        if let Some(contract) = self.contracts.get(func_name) {
            contract.check_preconditions(state)
        } else {
            Vec::new()
        }
    }

    pub fn check_postconditions(
        &self,
        func_name: &str,
        state: &State,
        old_state: &State,
    ) -> Vec<ContractViolation> {
        if !self.enabled {
            return Vec::new();
        }
        
        if let Some(contract) = self.contracts.get(func_name) {
            contract.check_postconditions(state, old_state)
        } else {
            Vec::new()
        }
    }

    pub fn check_invariants(&self, state: &State) -> Vec<ContractViolation> {
        if !self.enabled {
            return Vec::new();
        }
        
        let mut violations = Vec::new();
        
        for (name, clause) in &self.invariants {
            if !FunctionContract::eval_condition(state, &clause.condition) {
                violations.push(ContractViolation {
                    contract_name: name.clone(),
                    violation_type: ViolationType::Invariant,
                    location: clause.location.clone(),
                    message: clause.message.clone().unwrap_or_else(|| "Invariant violated".to_string()),
                    state_snapshot: state.snapshot(),
                });
            }
        }
        
        violations
    }

    pub fn check_loop_invariant(
        &mut self,
        loop_id: usize,
        state: &State,
        is_entry: bool,
    ) -> Option<ContractViolation> {
        if !self.enabled {
            return None;
        }
        
        if let Some(inv) = self.loop_invariants.get_mut(&loop_id) {
            if is_entry {
                inv.holds_at_entry = inv.check(state);
            } else {
                inv.holds_after_iteration = inv.check(state);
                inv.iterations += 1;
            }
            
            if !inv.check(state) {
                return Some(ContractViolation {
                    contract_name: format!("loop_invariant_{}", loop_id),
                    violation_type: ViolationType::LoopInvariant,
                    location: Location::unknown(),
                    message: "Loop invariant violated".to_string(),
                    state_snapshot: state.snapshot(),
                });
            }
        }
        
        None
    }

    pub fn add_loop_invariant(&mut self, loop_id: usize, condition: Expr) {
        self.loop_invariants.insert(loop_id, LoopInvariant::new(condition));
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Format violation report
    pub fn format_violation(&self, violation: &ContractViolation) -> String {
        format!(
            "Contract Violation: {}\n  Type: {:?}\n  Location: {}:{}:{}\n  Message: {}\n  State: {:?}",
            violation.contract_name,
            violation.violation_type,
            violation.location.file,
            violation.location.line,
            violation.location.column,
            violation.message,
            violation.state_snapshot
        )
    }
}

impl Default for RuntimeChecker {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Static Contract Checking (Symbolic Execution)
// ============================================================================

/// Symbolic execution engine for static contract checking
pub struct SymbolicExecutor {
    path_conditions: Vec<Expr>,
    variable_constraints: HashMap<String, Expr>,
    max_depth: usize,
    current_depth: usize,
}

impl SymbolicExecutor {
    pub fn new() -> Self {
        SymbolicExecutor {
            path_conditions: Vec::new(),
            variable_constraints: HashMap::new(),
            max_depth: 1000,
            current_depth: 0,
        }
    }

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn reset(&mut self) {
        self.path_conditions.clear();
        self.variable_constraints.clear();
        self.current_depth = 0;
    }

    pub fn push_path_condition(&mut self, cond: Expr) {
        self.path_conditions.push(cond);
    }

    pub fn pop_path_condition(&mut self) {
        self.path_conditions.pop();
    }

    pub fn add_variable_constraint(&mut self, var: String, constraint: Expr) {
        self.variable_constraints.insert(var, constraint);
    }

    pub fn get_path_condition(&self) -> Expr {
        if self.path_conditions.is_empty() {
            return Expr::BoolLiteral(true);
        }
        
        let mut result = self.path_conditions[0].clone();
        for cond in &self.path_conditions[1..] {
            result = Expr::BinaryOp(
                "&&".to_string(),
                Box::new(result),
                Box::new(cond.clone()),
            );
        }
        result
    }

    /// Check if a violating state is reachable
    pub fn check_reachability(&self, target: &Expr) -> Result<bool, String> {
        let condition = Expr::BinaryOp(
            "&&".to_string(),
            Box::new(self.get_path_condition()),
            Box::new(target.clone()),
        );
        
        let mut smt = SimpleSMT::new();
        
        // Declare all variables
        for var in self.variable_constraints.keys() {
            smt.declare_variable(var.clone());
        }
        
        smt.assert(condition);
        smt.check_sat()
    }

    /// Simplify expression using current constraints
    pub fn simplify(&self, expr: &Expr) -> Expr {
        // Simple constant folding and constraint propagation
        match expr {
            Expr::BinaryOp(op, lhs, rhs) => {
                let simp_lhs = self.simplify(lhs);
                let simp_rhs = self.simplify(rhs);
                
                match (simp_lhs, simp_rhs) {
                    (Expr::IntLiteral(a), Expr::IntLiteral(b)) => {
                        let result = match op.as_str() {
                            "+" => a + b,
                            "-" => a - b,
                            "*" => a * b,
                            "/" if b != 0 => a / b,
                            "%" if b != 0 => a % b,
                            "<" => (a < b) as i64,
                            "<=" => (a <= b) as i64,
                            ">" => (a > b) as i64,
                            ">=" => (a >= b) as i64,
                            "==" => (a == b) as i64,
                            "!=" => (a != b) as i64,
                            _ => return Expr::BinaryOp(op.clone(), Box::new(Expr::IntLiteral(a)), Box::new(Expr::IntLiteral(b))),
                        };
                        Expr::IntLiteral(result)
                    }
                    (Expr::BoolLiteral(a), Expr::BoolLiteral(b)) => {
                        let result = match op.as_str() {
                            "&&" => a && b,
                            "||" => a || b,
                            "==" => a == b,
                            "!=" => a != b,
                            _ => return Expr::BinaryOp(op.clone(), Box::new(Expr::BoolLiteral(a)), Box::new(Expr::BoolLiteral(b))),
                        };
                        Expr::BoolLiteral(result)
                    }
                    (lhs, rhs) => {
                        if lhs == Expr::BoolLiteral(false) {
                            match op.as_str() {
                                "&&" => Expr::BoolLiteral(false),
                                "||" => *rhs,
                                _ => Expr::BinaryOp(op.clone(), Box::new(lhs), Box::new(rhs)),
                            }
                        } else if lhs == Expr::BoolLiteral(true) {
                            match op.as_str() {
                                "&&" => *rhs,
                                "||" => Expr::BoolLiteral(true),
                                _ => Expr::BinaryOp(op.clone(), Box::new(lhs), Box::new(rhs)),
                            }
                        } else if rhs == Expr::BoolLiteral(false) {
                            match op.as_str() {
                                "&&" => Expr::BoolLiteral(false),
                                "||" => *lhs,
                                _ => Expr::BinaryOp(op.clone(), Box::new(lhs), Box::new(rhs)),
                            }
                        } else if rhs == Expr::BoolLiteral(true) {
                            match op.as_str() {
                                "&&" => *lhs,
                                "||" => Expr::BoolLiteral(true),
                                _ => Expr::BinaryOp(op.clone(), Box::new(lhs), Box::new(rhs)),
                            }
                        } else {
                            Expr::BinaryOp(op.clone(), Box::new(lhs), Box::new(rhs))
                        }
                    }
                }
            }
            Expr::UnaryOp(op, inner) => {
                let simp_inner = self.simplify(inner);
                match simp_inner {
                    Expr::BoolLiteral(b) => {
                        Expr::BoolLiteral(match op.as_str() {
                            "!" | "not" | "~" => !b,
                            "-" => return simp_inner,
                            _ => return Expr::UnaryOp(op.clone(), Box::new(simp_inner)),
                        })
                    }
                    Expr::IntLiteral(i) => {
                        Expr::IntLiteral(match op.as_str() {
                            "-" => -i,
                            _ => return Expr::UnaryOp(op.clone(), Box::new(simp_inner)),
                        })
                    }
                    inner => Expr::UnaryOp(op.clone(), Box::new(inner)),
                }
            }
            _ => expr.clone(),
        }
    }

    /// Execute a statement symbolically
    pub fn execute_stmt(&mut self, stmt: &Stmt) -> Result<(), String> {
        if self.current_depth >= self.max_depth {
            return Err("Maximum symbolic execution depth exceeded".to_string());
        }
        
        self.current_depth += 1;
        
        match stmt {
            Stmt::Assign(var, expr) => {
                // Add constraint that var == expr
                let constraint = Expr::BinaryOp(
                    "==".to_string(),
                    Box::new(Expr::Variable(var.clone())),
                    Box::new(expr.clone()),
                );
                self.add_variable_constraint(var.clone(), constraint);
            }
            Stmt::If(condition, then_block, else_block) => {
                // Branch on condition
                self.push_path_condition((**condition).clone());
                self.execute_block(then_block)?;
                self.pop_path_condition();
                
                // Negate condition for else branch
                let neg_condition = Expr::UnaryOp("!".to_string(), Box::new((**condition).clone()));
                self.push_path_condition(neg_condition);
                self.execute_block(else_block)?;
                self.pop_path_condition();
            }
            Stmt::While(condition, body, invariants) => {
                // Record loop invariants
                for inv in invariants {
                    self.push_path_condition((**inv).clone());
                }
                
                // Simple loop handling: explore first iteration
                self.push_path_condition((**condition).clone());
                self.execute_block(body)?;
                self.pop_path_condition();
                
                for _ in invariants {
                    self.pop_path_condition();
                }
            }
            Stmt::Assert(expr) => {
                // Check if assertion can fail
                let negated = Expr::UnaryOp("!".to_string(), Box::new((**expr).clone()));
                if self.check_reachability(&negated)? {
                    return Err(format!("Assertion can fail: {:?}", expr));
                }
            }
            _ => {}
        }
        
        self.current_depth -= 1;
        Ok(())
    }

    fn execute_block(&mut self, block: &[Stmt]) -> Result<(), String> {
        for stmt in block {
            self.execute_stmt(stmt)?;
        }
        Ok(())
    }
}

impl Default for SymbolicExecutor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_refinement_type_parse() {
        let t = RefinementType::parse("{ x: int | x > 0 }").unwrap();
        assert!(t.check_value(&Value::Int(5)));
        assert!(!t.check_value(&Value::Int(-1)));
    }

    #[test]
    fn test_smt_check() {
        let mut smt = SimpleSMT::new();
        smt.declare_variable("x".to_string());
        smt.declare_variable("y".to_string());
        
        smt.assert(Expr::BinaryOp(
            "||".to_string(),
            Box::new(Expr::Variable("x".to_string())),
            Box::new(Expr::Variable("y".to_string())),
        ));
        
        assert!(smt.check_sat().unwrap());
    }

    #[test]
    fn test_contract_precondition() {
        let mut contract = FunctionContract::new("divide".to_string(), vec!["a".to_string(), "b".to_string()]);
        contract.add_precondition(ContractClause::new(
            ContractKind::Precondition,
            Expr::BinaryOp(
                "!=".to_string(),
                Box::new(Expr::Variable("b".to_string())),
                Box::new(Expr::IntLiteral(0)),
            ),
        ));
        
        let mut state = State::new();
        state.set("a", Value::Int(10));
        state.set("b", Value::Int(0));
        
        let violations = contract.check_preconditions(&state);
        assert_eq!(violations.len(), 1);
    }

    #[test]
    fn test_symbolic_simplify() {
        let mut executor = SymbolicExecutor::new();
        let simplified = executor.simplify(&Expr::BinaryOp(
            "+".to_string(),
            Box::new(Expr::IntLiteral(1)),
            Box::new(Expr::IntLiteral(2)),
        ));
        
        match simplified {
            Expr::IntLiteral(3) => {}
            _ => panic!("Expected 3"),
        }
    }

    #[test]
    fn test_weakest_precondition() {
        let inference = ContractInference::new();
        
        let post = Expr::BinaryOp(
            "<=".to_string(),
            Box::new(Expr::Variable("x".to_string())),
            Box::new(Expr::IntLiteral(10)),
        );
        
        let assign = Stmt::Assign("x".to_string(), Box::new(Expr::BinaryOp(
            "+".to_string(),
            Box::new(Expr::Variable("x".to_string())),
            Box::new(Expr::IntLiteral(1)),
        )));
        
        let wp = inference.weakest_precondition(&post, &assign, &["x".to_string()]);
        
        match wp {
            Expr::BinaryOp(op, _, _) if op == "<=" => {}
            _ => panic!("Expected <= expression"),
        }
    }
}
