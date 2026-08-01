// Model checker for concurrent programs
// Phase 11: Innovative Features

use crate::frontend::ast::{Expr, Stmt, Declaration};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

/// Represents a value in the model checker state
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Bool(bool),
    Int(i64),
    BoolVec(Vec<bool>),
    IntVec(Vec<i64>),
    Uninitialized,
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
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
            Value::BoolVec(v) => format!("{:?}", v),
            Value::IntVec(v) => format!("{:?}", v),
            Value::Uninitialized => "_".to_string(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Represents a type in the model checker
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Bool,
    Int,
    IntRange(i64, i64),
    Array(Box<Type>, usize),
    Custom(String),
}

impl Type {
    pub fn default_value(&self) -> Value {
        match self {
            Type::Bool => Value::Bool(false),
            Type::Int | Type::IntRange(_, _) => Value::Int(0),
            Type::Array(ty, len) => match ty.as_ref() {
                Type::Bool => Value::BoolVec(vec![false; *len]),
                Type::Int => Value::IntVec(vec![0; *len]),
                _ => Value::Uninitialized,
            },
            Type::Custom(_) => Value::Uninitialized,
        }
    }

    pub fn size(&self) -> usize {
        match self {
            Type::Bool => 1,
            Type::Int => 64,
            Type::IntRange(start, end) => ((end - start) as usize).max(1),
            Type::Array(ty, len) => ty.size() * len,
            Type::Custom(_) => 64,
        }
    }
}

/// Unique identifier for states
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StateId(usize);

impl StateId {
    pub fn new(id: usize) -> Self {
        StateId(id)
    }

    pub fn index(&self) -> usize {
        self.0
    }
}

/// Represents a program state
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub id: StateId,
    pub values: HashMap<String, Value>,
    pub pc: Option<String>, // program counter for concurrent programs
    pub thread_id: Option<usize>,
}

impl State {
    pub fn new(id: StateId) -> Self {
        State {
            id,
            values: HashMap::new(),
            pc: None,
            thread_id: None,
        }
    }

    pub fn with_values(mut self, values: HashMap<String, Value>) -> Self {
        self.values = values;
        self
    }

    pub fn get(&self, var: &str) -> Option<&Value> {
        self.values.get(var)
    }

    pub fn set(&mut self, var: &str, value: Value) {
        self.values.insert(var.to_string(), value);
    }

    pub fn project(&self, vars: &[String]) -> HashMap<String, Value> {
        vars.iter()
            .filter_map(|v| self.values.get(v).map(|val| (v.clone(), val.clone())))
            .collect()
    }
}

/// Represents a variable declaration
#[derive(Clone, Debug)]
pub struct VariableDecl {
    pub name: String,
    pub vtype: Type,
    pub initial_value: Option<Value>,
}

impl VariableDecl {
    pub fn new(name: String, vtype: Type) -> Self {
        VariableDecl {
            name,
            vtype,
            initial_value: None,
        }
    }

    pub fn with_initial(name: String, vtype: Type, initial: Value) -> Self {
        VariableDecl {
            name,
            vtype,
            initial_value: Some(initial),
        }
    }
}

/// Represents a transition in the state machine
#[derive(Clone, Debug)]
pub struct Transition {
    pub name: String,
    pub source: StateId,
    pub target: StateId,
    pub guard: Expr,  // boolean condition
    pub assignments: Vec<(String, Expr)>,
    pub enabled: bool,
}

impl Transition {
    pub fn new(name: String, source: StateId, target: StateId) -> Self {
        Transition {
            name,
            source,
            target,
            guard: Expr::BoolLiteral(true),
            assignments: Vec::new(),
            enabled: true,
        }
    }

    pub fn with_guard(mut self, guard: Expr) -> Self {
        self.guard = guard;
        self
    }

    pub fn with_assignment(mut self, var: String, expr: Expr) -> Self {
        self.assignments.push((var, expr));
        self
    }
}

/// Represents an invariant that must hold in all states
#[derive(Clone, Debug)]
pub struct Invariant {
    pub name: String,
    pub expr: Expr,
    pub is_assertion: bool, // true for assertions, false for user invariants
}

impl Invariant {
    pub fn new(name: String, expr: Expr) -> Self {
        Invariant {
            name,
            expr,
            is_assertion: false,
        }
    }

    pub fn assertion(name: String, expr: Expr) -> Self {
        Invariant {
            name,
            expr,
            is_assertion: true,
        }
    }
}

/// Represents the complete program to be model checked
#[derive(Clone, Debug)]
pub struct Program {
    pub declarations: Vec<Declaration>,
    pub variables: Vec<VariableDecl>,
    pub transitions: Vec<Transition>,
    pub invariants: Vec<Invariant>,
    pub fairness_constraints: Vec<Expr>,
    pub assume_auses: Vec<(Expr, Expr)>, // (assume, assert) pairs
}

impl Program {
    pub fn new() -> Self {
        Program {
            declarations: Vec::new(),
            variables: Vec::new(),
            transitions: Vec::new(),
            invariants: Vec::new(),
            fairness_constraints: Vec::new(),
            assume_auses: Vec::new(),
        }
    }

    pub fn add_variable(&mut self, var: VariableDecl) {
        self.variables.push(var);
    }

    pub fn add_transition(&mut self, trans: Transition) {
        self.transitions.push(trans);
    }

    pub fn add_invariant(&mut self, inv: Invariant) {
        self.invariants.push(inv);
    }

    pub fn initial_state(&self) -> State {
        let mut state = State::new(StateId::new(0));
        for var in &self.variables {
            let val = var.initial_value.clone().unwrap_or_else(|| var.vtype.default_value());
            state.set(&var.name, val);
        }
        state
    }

    pub fn initial_states(&self) -> Vec<State> {
        vec![self.initial_state()]
    }

    pub fn enabled_transitions(&self, state: &State) -> Vec<&Transition> {
        self.transitions
            .iter()
            .filter(|t| t.source == state.id && t.enabled && self.eval_guard(state, &t.guard))
            .collect()
    }

    fn eval_guard(&self, state: &State, expr: &Expr) -> bool {
        match self.eval_expr(state, expr) {
            Value::Bool(b) => b,
            _ => false,
        }
    }

    fn eval_expr(&self, state: &State, expr: &Expr) -> Value {
        match expr {
            Expr::BoolLiteral(b) => Value::Bool(*b),
            Expr::IntLiteral(i) => Value::Int(*i),
            Expr::Variable(name) => state.get(name).cloned().unwrap_or(Value::Uninitialized),
            Expr::BinaryOp(op, lhs, rhs) => self.eval_binary_op(state, op, lhs, rhs),
            Expr::UnaryOp(op, expr) => self.eval_unary_op(state, op, expr),
            Expr::FunctionCall(name, args) => self.eval_function_call(state, name, args),
            _ => Value::Uninitialized,
        }
    }

    fn eval_binary_op(&self, state: &State, op: &str, lhs: &Expr, rhs: &Expr) -> Value {
        let lval = self.eval_expr(state, lhs);
        let rval = self.eval_expr(state, rhs);
        
        match (lval, rval) {
            (Value::Bool(a), Value::Bool(b)) => {
                let result = match op {
                    "&&" => a && b,
                    "||" => a || b,
                    "==" => a == b,
                    "!=" => a != b,
                    _ => return Value::Uninitialized,
                };
                Value::Bool(result)
            }
            (Value::Int(a), Value::Int(b)) => {
                let result = match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "<" => (a < b) as i64,
                    "<=" => (a <= b) as i64,
                    ">" => (a > b) as i64,
                    ">=" => (a >= b) as i64,
                    "==" => (a == b) as i64,
                    "!=" => (a != b) as i64,
                    "&&" => ((a != 0) && (b != 0)) as i64,
                    "||" => ((a != 0) || (b != 0)) as i64,
                    _ => return Value::Uninitialized,
                };
                Value::Int(result)
            }
            _ => Value::Uninitialized,
        }
    }

    fn eval_unary_op(&self, state: &State, op: &str, expr: &Expr) -> Value {
        let val = self.eval_expr(state, expr);
        match val {
            Value::Bool(b) => {
                match op {
                    "!" => Value::Bool(!b),
                    _ => Value::Uninitialized,
                }
            }
            Value::Int(i) => {
                match op {
                    "-" => Value::Int(-i),
                    _ => Value::Uninitialized,
                }
            }
            _ => Value::Uninitialized,
        }
    }

    fn eval_function_call(&self, state: &State, name: &str, args: &[Expr]) -> Value {
        // Built-in functions
        match name {
            "abs" => {
                if let Some(Value::Int(i)) = args.first().and_then(|e| self.eval_expr(state, e).as_int()) {
                    Value::Int(i.abs())
                } else {
                    Value::Uninitialized
                }
            }
            "min" => {
                if let (Some(Value::Int(a)), Some(Value::Int(b))) = 
                    (args.first().and_then(|e| self.eval_expr(state, e).as_int()),
                     args.get(1).and_then(|e| self.eval_expr(state, e).as_int())) {
                    Value::Int(a.min(b))
                } else {
                    Value::Uninitialized
                }
            }
            "max" => {
                if let (Some(Value::Int(a)), Some(Value::Int(b))) = 
                    (args.first().and_then(|e| self.eval_expr(state, e).as_int()),
                     args.get(1).and_then(|e| self.eval_expr(state, e).as_int())) {
                    Value::Int(a.max(b))
                } else {
                    Value::Uninitialized
                }
            }
            _ => Value::Uninitialized,
        }
    }

    pub fn apply_transition(&self, state: &State, trans: &Transition) -> State {
        let mut new_state = state.clone();
        new_state.id = StateId::new(state.id.index() + 1);
        
        for (var, expr) in &trans.assignments {
            let val = self.eval_expr(state, expr);
            new_state.set(var, val);
        }
        
        new_state
    }
}

impl Default for Program {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// LTL (Linear Temporal Logic) Parser and Semantics
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub enum LTLFormula {
    // Atomic propositions
    True,
    False,
    Prop(String),
    
    // Boolean operators
    Not(Box<LTLFormula>),
    And(Box<LTLFormula>, Box<LTLFormula>),
    Or(Box<LTLFormula>, Box<LTLFormula>),
    Implies(Box<LTLFormula>, Box<LTLFormula>),
    Equiv(Box<LTLFormula>, Box<LTLFormula>),
    
    // Temporal operators
    Next(Box<LTLFormula>),           // X (next state)
    Eventually(Box<LTLFormula>),       // F (finally/eventually)
    Globally(Box<LTLFormula>),         // G (globally/always)
    Until(Box<LTLFormula>, Box<LTLFormula>),  // phi U psi
    Release(Box<LTLFormula>, Box<LTLFormula>), // phi R psi (release)
    WeakUntil(Box<LTLFormula>, Box<LTLFormula>), // phi W psi (weak until)
}

impl LTLFormula {
    pub fn parse(s: &str) -> Result<Self, String> {
        let tokens: Vec<&str> = s.split_whitespace().collect();
        let mut parser = LTLParser { tokens, pos: 0 };
        parser.parse_formula()
    }

    /// Get all atomic propositions in the formula
    pub fn get_props(&self) -> HashSet<String> {
        let mut props = HashSet::new();
        self.collect_props(&mut props);
        props
    }

    fn collect_props(&self, props: &mut HashSet<String>) {
        match self {
            LTLFormula::Prop(p) => { props.insert(p.clone()); }
            LTLFormula::Not(f) => f.collect_props(props),
            LTLFormula::And(l, r) => { l.collect_props(props); r.collect_props(props); }
            LTLFormula::Or(l, r) => { l.collect_props(props); r.collect_props(props); }
            LTLFormula::Implies(l, r) => { l.collect_props(props); r.collect_props(props); }
            LTLFormula::Equiv(l, r) => { l.collect_props(props); r.collect_props(props); }
            LTLFormula::Next(f) => f.collect_props(props),
            LTLFormula::Eventually(f) => f.collect_props(props),
            LTLFormula::Globally(f) => f.collect_props(props),
            LTLFormula::Until(l, r) => { l.collect_props(props); r.collect_props(props); }
            LTLFormula::Release(l, r) => { l.collect_props(props); r.collect_props(props); }
            LTLFormula::WeakUntil(l, r) => { l.collect_props(props); r.collect_props(props); }
            _ => {}
        }
    }

    /// Convert to negation normal form
    pub fn to_nnf(&self) -> Self {
        match self {
            LTLFormula::Not(f) => f.push_negation(),
            LTLFormula::And(l, r) => LTLFormula::And(
                Box::new(l.to_nnf()),
                Box::new(r.to_nnf()),
            ),
            LTLFormula::Or(l, r) => LTLFormula::Or(
                Box::new(l.to_nnf()),
                Box::new(r.to_nnf()),
            ),
            LTLFormula::Implies(l, r) => LTLFormula::Or(
                Box::new(LTLFormula::Not(Box::new(l.to_nnf()))),
                Box::new(r.to_nnf()),
            ),
            LTLFormula::Equiv(l, r) => LTLFormula::And(
                Box::new(LTLFormula::Implies(Box::new((**l).clone()), Box::new((**r).clone()))),
                Box::new(LTLFormula::Implies(Box::new((**r).clone()), Box::new((**l).clone()))),
            ),
            LTLFormula::Next(f) => LTLFormula::Next(Box::new(f.to_nnf())),
            LTLFormula::Eventually(f) => LTLFormula::Eventually(Box::new(f.to_nnf())),
            LTLFormula::Globally(f) => LTLFormula::Globally(Box::new(f.to_nnf())),
            LTLFormula::Until(l, r) => LTLFormula::Until(
                Box::new(l.to_nnf()),
                Box::new(r.to_nnf()),
            ),
            LTLFormula::Release(l, r) => LTLFormula::Release(
                Box::new(l.to_nnf()),
                Box::new(r.to_nnf()),
            ),
            LTLFormula::WeakUntil(l, r) => LTLFormula::WeakUntil(
                Box::new(l.to_nnf()),
                Box::new(r.to_nnf()),
            ),
            _ => self.clone(),
        }
    }

    fn push_negation(&self) -> Self {
        match self {
            LTLFormula::True => LTLFormula::False,
            LTLFormula::False => LTLFormula::True,
            LTLFormula::Prop(_) => LTLFormula::Not(Box::new(self.clone())),
            LTLFormula::Not(f) => (*f).clone(),
            LTLFormula::And(l, r) => LTLFormula::Or(
                Box::new(LTLFormula::Not(Box::new((**l).clone())).push_negation()),
                Box::new(LTLFormula::Not(Box::new((**r).clone())).push_negation()),
            ),
            LTLFormula::Or(l, r) => LTLFormula::And(
                Box::new(LTLFormula::Not(Box::new((**l).clone())).push_negation()),
                Box::new(LTLFormula::Not(Box::new((**r).clone())).push_negation()),
            ),
            LTLFormula::Implies(l, r) => LTLFormula::And(
                Box::new((**l).clone()),
                Box::new(LTLFormula::Not(Box::new((**r).clone())).push_negation()),
            ),
            LTLFormula::Next(f) => LTLFormula::Next(Box::new(f.push_negation())),
            LTLFormula::Eventually(f) => LTLFormula::Globally(Box::new(f.push_negation())),
            LTLFormula::Globally(f) => LTLFormula::Eventually(Box::new(f.push_negation())),
            LTLFormula::Until(l, r) => LTLFormula::Release(
                Box::new(l.push_negation()),
                Box::new(r.push_negation()),
            ),
            LTLFormula::Release(l, r) => LTLFormula::Until(
                Box::new(l.push_negation()),
                Box::new(r.push_negation()),
            ),
            LTLFormula::WeakUntil(l, r) => LTLFormula::Release(
                Box::new(l.push_negation()),
                Box::new(r.push_negation()),
            ),
            LTLFormula::Equiv(l, r) => LTLFormula::Or(
                Box::new(LTLFormula::And(
                    Box::new((**l).clone()),
                    Box::new((**r).clone()),
                )),
                Box::new(LTLFormula::And(
                    Box::new(LTLFormula::Not(Box::new((**l).clone()))),
                    Box::new(LTLFormula::Not(Box::new((**r).clone()))),
                )),
            ),
        }
    }
}

struct LTLParser<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
}

impl<'a> LTLParser<'a> {
    fn parse_formula(&mut self) -> Result<LTLFormula, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<LTLFormula, String> {
        let mut left = self.parse_and()?;
        while self.peek() == Some("|") || self.peek() == Some("||") {
            self.advance();
            let right = self.parse_and()?;
            left = LTLFormula::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<LTLFormula, String> {
        let mut left = self.parse_implication()?;
        while self.peek() == Some("&") || self.peek() == Some("&&") {
            self.advance();
            let right = self.parse_implication()?;
            left = LTLFormula::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_implication(&mut self) -> Result<LTLFormula, String> {
        let left = self.parse_equivalence()?;
        if self.peek() == Some("->") || self.peek() == Some("=>") {
            self.advance();
            let right = self.parse_implication()?;
            return Ok(LTLFormula::Implies(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn parse_equivalence(&mut self) -> Result<LTLFormula, String> {
        let mut left = self.parse_until()?;
        while self.peek() == Some("<->") || self.peek() == Some("<=>") {
            self.advance();
            let right = self.parse_until()?;
            left = LTLFormula::Equiv(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_until(&mut self) -> Result<LTLFormula, String> {
        let left = self.parse_release()?;
        if self.peek() == Some("U") {
            self.advance();
            let right = self.parse_release()?;
            return Ok(LTLFormula::Until(Box::new(left), Box::new(right)));
        }
        if self.peek() == Some("W") {
            self.advance();
            let right = self.parse_release()?;
            return Ok(LTLFormula::WeakUntil(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn parse_release(&mut self) -> Result<LTLFormula, String> {
        let left = self.parse_next()?;
        if self.peek() == Some("R") {
            self.advance();
            let right = self.parse_next()?;
            return Ok(LTLFormula::Release(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn parse_next(&mut self) -> Result<LTLFormula, String> {
        if self.peek() == Some("X") {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(LTLFormula::Next(Box::new(inner)));
        }
        self.parse_unary()
    }

    fn parse_unary(&mut self) -> Result<LTLFormula, String> {
        if self.peek() == Some("!") || self.peek() == Some("~") || self.peek() == Some("not") {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(LTLFormula::Not(Box::new(inner)));
        }
        if self.peek() == Some("F") {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(LTLFormula::Eventually(Box::new(inner)));
        }
        if self.peek() == Some("G") {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(LTLFormula::Globally(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<LTLFormula, String> {
        if self.peek() == Some("(") {
            self.advance();
            let formula = self.parse_formula()?;
            if self.peek() == Some(")") {
                self.advance();
                Ok(formula)
            } else {
                Err("Expected ')'".to_string())
            }
        } else if self.peek() == Some("true") || self.peek() == Some("1") {
            self.advance();
            Ok(LTLFormula::True)
        } else if self.peek() == Some("false") || self.peek() == Some("0") {
            self.advance();
            Ok(LTLFormula::False)
        } else if let Some(token) = self.advance() {
            Ok(LTLFormula::Prop(token.to_string()))
        } else {
            Err("Unexpected end of formula".to_string())
        }
    }

    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<&str> {
        let result = self.tokens.get(self.pos).copied();
        self.pos += 1;
        result
    }
}

// ============================================================================
// CTL (Computation Tree Logic) Parser and Semantics
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub enum CTLFormula {
    True,
    False,
    Prop(String),
    Not(Box<CTLFormula>),
    And(Box<CTLFormula>, Box<CTLFormula>),
    Or(Box<CTLFormula>, Box<CTLFormula>),
    Implies(Box<CTLFormula>, Box<CTLFormula>),
    
    // Path quantifiers + temporal operators
    EX(Box<CTLFormula>),  // exists next
    AX(Box<CTLFormula>),  // forall next
    EG(Box<CTLFormula>),  // exists globally
    AG(Box<CTLFormula>),  // forall globally
    EF(Box<CTLFormula>),  // exists eventually
    AF(Box<CTLFormula>),  // forall eventually
    EU(Box<CTLFormula>, Box<CTLFormula>),  // exists until
    AU(Box<CTLFormula>, Box<CTLFormula>),  // forall until
}

impl CTLFormula {
    pub fn parse(s: &str) -> Result<Self, String> {
        let tokens: Vec<&str> = s.split_whitespace().collect();
        let mut parser = CTLParser { tokens, pos: 0 };
        parser.parse_formula()
    }

    pub fn is_state_formula(&self) -> bool {
        match self {
            CTLFormula::True | CTLFormula::False | CTLFormula::Prop(_) => true,
            CTLFormula::Not(f) => f.is_state_formula(),
            CTLFormula::And(l, r) | CTLFormula::Or(l, r) | CTLFormula::Implies(l, r) => {
                l.is_state_formula() && r.is_state_formula()
            }
            _ => false,
        }
    }
}

struct CTLParser<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
}

impl<'a> CTLParser<'a> {
    fn parse_formula(&mut self) -> Result<CTLFormula, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<CTLFormula, String> {
        let mut left = self.parse_and()?;
        while self.peek() == Some("|") || self.peek() == Some("||") || self.peek() == Some("or") {
            self.advance();
            let right = self.parse_and()?;
            left = CTLFormula::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<CTLFormula, String> {
        let mut left = self.parse_implication()?;
        while self.peek() == Some("&") || self.peek() == Some("&&") || self.peek() == Some("and") {
            self.advance();
            let right = self.parse_implication()?;
            left = CTLFormula::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_implication(&mut self) -> Result<CTLFormula, String> {
        let left = self.parse_path()?;
        if self.peek() == Some("->") || self.peek() == Some("=>") {
            self.advance();
            let right = self.parse_implication()?;
            return Ok(CTLFormula::Implies(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn parse_path(&mut self) -> Result<CTLFormula, String> {
        let state = self.parse_unary()?;
        if let Some(op) = self.peek() {
            let formula = match op {
                "EX" => {
                    self.advance();
                    let inner = self.parse_unary()?;
                    CTLFormula::EX(Box::new(inner))
                }
                "AX" => {
                    self.advance();
                    let inner = self.parse_unary()?;
                    CTLFormula::AX(Box::new(inner))
                }
                "EG" => {
                    self.advance();
                    let inner = self.parse_unary()?;
                    CTLFormula::EG(Box::new(inner))
                }
                "AG" => {
                    self.advance();
                    let inner = self.parse_unary()?;
                    CTLFormula::AG(Box::new(inner))
                }
                "EF" => {
                    self.advance();
                    let inner = self.parse_unary()?;
                    CTLFormula::EF(Box::new(inner))
                }
                "AF" => {
                    self.advance();
                    let inner = self.parse_unary()?;
                    CTLFormula::AF(Box::new(inner))
                }
                "EU" => {
                    self.advance();
                    let left = self.parse_unary()?;
                    if self.peek() == Some("U") {
                        self.advance();
                        let right = self.parse_unary()?;
                        CTLFormula::EU(Box::new(left), Box::new(right))
                    } else {
                        return Err("Expected 'U' after EU".to_string());
                    }
                }
                "AU" => {
                    self.advance();
                    let left = self.parse_unary()?;
                    if self.peek() == Some("U") {
                        self.advance();
                        let right = self.parse_unary()?;
                        CTLFormula::AU(Box::new(left), Box::new(right))
                    } else {
                        return Err("Expected 'U' after AU".to_string());
                    }
                }
                _ => return Ok(state),
            };
            Ok(formula)
        } else {
            Ok(state)
        }
    }

    fn parse_unary(&mut self) -> Result<CTLFormula, String> {
        if self.peek() == Some("!") || self.peek() == Some("~") || self.peek() == Some("not") {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(CTLFormula::Not(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<CTLFormula, String> {
        if self.peek() == Some("(") {
            self.advance();
            let formula = self.parse_formula()?;
            if self.peek() == Some(")") {
                self.advance();
                Ok(formula)
            } else {
                Err("Expected ')'".to_string())
            }
        } else if self.peek() == Some("true") || self.peek() == Some("1") {
            self.advance();
            Ok(CTLFormula::True)
        } else if self.peek() == Some("false") || self.peek() == Some("0") {
            self.advance();
            Ok(CTLFormula::False)
        } else if let Some(token) = self.advance() {
            Ok(CTLFormula::Prop(token.to_string()))
        } else {
            Err("Unexpected end of formula".to_string())
        }
    }

    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<&str> {
        let result = self.tokens.get(self.pos).copied();
        self.pos += 1;
        result
    }
}

// ============================================================================
// Buchi Automaton for LTL Model Checking
// ============================================================================

/// Represents a Buchi automaton state
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BuchiState {
    pub id: usize,
    pub label: HashSet<String>,  // atomic propositions that hold
    pub is_initial: bool,
    pub is_accepting: bool,
}

/// Transition in a Buchi automaton
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BuchiTransition {
    pub from: usize,
    pub to: usize,
    pub label: HashSet<String>,  // empty means epsilon transition
}

/// Buchi automaton for LTL model checking
#[derive(Clone, Debug)]
pub struct BuchiAutomaton {
    pub states: Vec<BuchiState>,
    pub transitions: Vec<BuchiTransition>,
    pub initial_states: Vec<usize>,
    pub accepting_states: Vec<usize>,
}

impl BuchiAutomaton {
    pub fn new() -> Self {
        BuchiAutomaton {
            states: Vec::new(),
            transitions: Vec::new(),
            initial_states: Vec::new(),
            accepting_states: Vec::new(),
        }
    }

    pub fn from_ltl(formula: &LTLFormula) -> Self {
        let nnf = formula.to_nnf();
        let props = formula.get_props();
        let mut automaton = BuchiAutomaton::new();
        
        // Create initial state
        automaton.add_state(HashSet::new(), true, false);
        automaton.initial_states.push(0);
        
        // Transform to GNBA (Generalized NBA) then to NBA
        automaton.generate_from_nnf(&nnf, &props);
        
        automaton
    }

    fn add_state(&mut self, label: HashSet<String>, is_initial: bool, is_accepting: bool) -> usize {
        let id = self.states.len();
        self.states.push(BuchiState {
            id,
            label,
            is_initial,
            is_accepting,
        });
        if is_accepting {
            self.accepting_states.push(id);
        }
        id
    }

    fn add_transition(&mut self, from: usize, to: usize, label: HashSet<String>) {
        self.transitions.push(BuchiTransition { from, to, label });
    }

    fn generate_from_nnf(&mut self, formula: &LTLFormula, props: &HashSet<String>) {
        // Simplified Buchi automaton generation
        match formula {
            LTLFormula::True => {
                self.add_state(HashSet::new(), false, true);
            }
            LTLFormula::False => {
                // Empty automaton - no accepting states
            }
            LTLFormula::Prop(p) => {
                let mut label = HashSet::new();
                label.insert(p.clone());
                self.add_state(label, false, false);
            }
            LTLFormula::And(l, r) => {
                // Product construction
                self.generate_and(l, r, props);
            }
            LTLFormula::Or(l, r) => {
                // Union construction
                self.generate_or(l, r, props);
            }
            LTLFormula::Next(f) => {
                self.generate_next(f, props);
            }
            LTLFormula::Eventually(f) => {
                // F phi = true U phi
                self.generate_eventually(f, props);
            }
            LTLFormula::Globally(f) => {
                self.generate_globally(f, props);
            }
            LTLFormula::Until(_, _) => {
                self.generate_until(formula, props);
            }
            _ => {
                // Default: create a simple automaton
            }
        }
    }

    fn generate_and(&mut self, l: &LTLFormula, r: &LTLFormula, props: &HashSet<String>) {
        let mut left = self.clone();
        left.generate_from_nnf(l, props);
        let mut right = self.clone();
        right.generate_from_nnf(r, props);
        
        // Product of two automata
        let mut product = BuchiAutomaton::new();
        for i in &left.initial_states {
            for j in &right.initial_states {
                product.add_state(HashSet::new(), true, false);
            }
        }
        // Simplified: just add both as alternatives
        self.states.extend(left.states);
        self.transitions.extend(left.transitions);
        self.states.extend(right.states);
        self.transitions.extend(right.transitions);
    }

    fn generate_or(&mut self, l: &LTLFormula, r: &LTLFormula, props: &HashSet<String>) {
        let mut left = self.clone();
        left.generate_from_nnf(l, props);
        let mut right = self.clone();
        right.generate_from_nnf(r, props);
        
        self.states.extend(left.states);
        self.transitions.extend(left.transitions);
        self.states.extend(right.states);
        self.transitions.extend(right.transitions);
    }

    fn generate_next(&mut self, f: &LTLFormula, props: &HashSet<String>) {
        let mut inner = self.clone();
        inner.generate_from_nnf(f, props);
        
        let base = self.states.len();
        for state in inner.states {
            self.add_state(state.label, false, state.is_accepting);
        }
        for trans in inner.transitions {
            self.add_transition(base + trans.from, base + trans.to, trans.label);
        }
    }

    fn generate_eventually(&mut self, f: &LTLFormula, props: &HashSet<String>) {
        // F phi: eventually phi becomes true
        let mut inner = self.clone();
        inner.generate_from_nnf(f, props);
        
        // Add accepting state
        let accept_id = self.add_state(HashSet::new(), false, true);
        
        // Add transitions to accepting state on any label that satisfies phi
        for state in &inner.states {
            self.add_transition(state.id, accept_id, state.label.clone());
        }
        
        // Add self-loop on accepting state
        self.add_transition(accept_id, accept_id, HashSet::new());
    }

    fn generate_globally(&mut self, f: &LTLFormula, props: &HashSet<String>) {
        // G phi: always phi
        let mut inner = self.clone();
        inner.generate_from_nnf(f, props);
        
        for state in inner.states {
            let new_state_id = self.add_state(state.label.clone(), false, true);
            for trans in &inner.transitions {
                if trans.from == state.id {
                    self.add_transition(new_state_id, new_state_id, trans.label.clone());
                }
            }
        }
    }

    fn generate_until(&mut self, formula: &LTLFormula, props: &HashSet<String>) {
        if let LTLFormula::Until(left, right) = formula {
            // phi U psi: phi holds until psi holds
            let mut left_auto = self.clone();
            left_auto.generate_from_nnf(left, props);
            let mut right_auto = self.clone();
            right_auto.generate_from_nnf(right, props);
            
            // Simplified: accept when right holds
            for state in &right_auto.states {
                if state.label.is_empty() || !right_auto.accepting_states.contains(&state.id) {
                    let new_id = self.add_state(state.label.clone(), false, true);
                    for trans in &right_auto.transitions {
                        if trans.from == state.id {
                            self.add_transition(new_id, new_id, trans.label.clone());
                        }
                    }
                }
            }
        }
    }
}

impl Default for BuchiAutomaton {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// State Space Exploration Strategies
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchStrategy {
    DepthFirst,
    BreadthFirst,
    BestFirst,
}

#[derive(Clone, Debug)]
pub struct SearchStats {
    pub states_explored: usize,
    pub transitions_explored: usize,
    pub max_depth: usize,
    pub time_elapsed_ms: u128,
}

impl Default for SearchStats {
    fn default() -> Self {
        SearchStats {
            states_explored: 0,
            transitions_explored: 0,
            max_depth: 0,
            time_elapsed_ms: 0,
        }
    }
}

/// Represents a counterexample trace
#[derive(Clone, Debug)]
pub struct Counterexample {
    pub trace: Vec<State>,
    pub violating_invariant: String,
    pub violating_state: usize,
}

impl Counterexample {
    pub fn new(trace: Vec<State>, invariant: String, state: usize) -> Self {
        Counterexample {
            trace,
            violating_invariant: invariant,
            violating_state: state,
        }
    }

    pub fn render(&self) -> String {
        let mut output = String::from("COUNTEREXAMPLE TRACE:\n");
        output.push_str(&format!("Violation: {}\n\n", self.violating_invariant));
        
        for (i, state) in self.trace.iter().enumerate() {
            output.push_str(&format!("Step {}: State #{}\n", i, state.id.index()));
            for (var, val) in &state.values {
                output.push_str(&format!("  {} = {}\n", var, val));
            }
            output.push('\n');
        }
        
        output
    }
}

// ============================================================================
// Main Model Checker
// ============================================================================

pub struct ModelChecker {
    program: Program,
    search_strategy: SearchStrategy,
    max_depth: usize,
    max_states: usize,
    enable_symmetry_reduction: bool,
    enable_partial_order_reduction: bool,
}

impl ModelChecker {
    pub fn new(program: Program) -> Self {
        ModelChecker {
            program,
            search_strategy: SearchStrategy::DepthFirst,
            max_depth: 1000,
            max_states: 1_000_000,
            enable_symmetry_reduction: false,
            enable_partial_order_reduction: false,
        }
    }

    pub fn with_strategy(mut self, strategy: SearchStrategy) -> Self {
        self.search_strategy = strategy;
        self
    }

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn with_max_states(mut self, states: usize) -> Self {
        self.max_states = states;
        self
    }

    pub fn enable_symmetry_reduction(mut self) -> Self {
        self.enable_symmetry_reduction = true;
        self
    }

    pub fn enable_partial_order_reduction(mut self) -> Self {
        self.enable_partial_order_reduction = true;
        self
    }

    // ========================================================================
    // Basic Model Checking
    // ========================================================================

    /// Check all invariants using DFS
    pub fn check_invariants_dfs(&self) -> Result<(), Counterexample> {
        let mut visited: HashSet<Vec<String>> = HashSet::new();
        let initial = self.program.initial_state();
        
        self.dfs_check(&initial, &mut visited, 0)
    }

    fn dfs_check(&self, state: &State, visited: &mut HashSet<Vec<String>>, depth: usize) -> Result<(), Counterexample> {
        if depth > self.max_depth {
            return Ok(());
        }

        // Encode state for visited check
        let encoded = self.encode_state(state);
        if visited.contains(&encoded) {
            return Ok(());
        }
        visited.insert(encoded);

        // Check invariants
        for invariant in &self.program.invariants {
            if !self.check_invariant(state, &invariant.expr) {
                let mut trace = vec![state.clone()];
                return Err(Counterexample::new(trace, invariant.name.clone(), depth));
            }
        }

        // Explore enabled transitions
        let enabled = self.program.enabled_transitions(state);
        for trans in enabled {
            let next_state = self.program.apply_transition(state, trans);
            self.dfs_check(&next_state, visited, depth + 1)?;
        }

        Ok(())
    }

    /// Check all invariants using BFS
    pub fn check_invariants_bfs(&self) -> Result<(), Counterexample> {
        let mut visited: HashSet<Vec<String>> = HashSet::new();
        let mut queue: VecDeque<(State, usize)> = VecDeque::new();
        
        let initial = self.program.initial_state();
        queue.push_back((initial.clone(), 0));
        visited.insert(self.encode_state(&initial));

        while let Some((state, depth)) = queue.pop_front() {
            if depth > self.max_depth {
                continue;
            }

            // Check invariants
            for invariant in &self.program.invariants {
                if !self.check_invariant(&state, &invariant.expr) {
                    let trace = vec![state];
                    return Err(Counterexample::new(trace, invariant.name.clone(), depth));
                }
            }

            // Explore enabled transitions
            let enabled = self.program.enabled_transitions(&state);
            for trans in enabled {
                let next_state = self.program.apply_transition(&state, trans);
                let encoded = self.encode_state(&next_state);
                
                if !visited.contains(&encoded) {
                    visited.insert(encoded);
                    queue.push_back((next_state, depth + 1));
                }
            }
        }

        Ok(())
    }

    fn encode_state(&self, state: &State) -> Vec<String> {
        let mut vars: Vec<String> = self.program.variables.iter().map(|v| v.name.clone()).collect();
        vars.sort();
        vars.iter().map(|v| {
            state.get(v).map(|val| val.to_string()).unwrap_or_else(|| "_".to_string())
        }).collect()
    }

    fn check_invariant(&self, state: &State, expr: &Expr) -> bool {
        match self.program.eval_expr(state, expr) {
            Value::Bool(b) => b,
            Value::Int(i) => i != 0,
            _ => true,
        }
    }

    // ========================================================================
    // Bounded Model Checking (BMC)
    // ========================================================================

    /// Bounded model checking with k unrolling
    pub fn bounded_check(&self, k: usize) -> Result<Option<Counterexample>, String> {
        for bound in 0..=k {
            if let Err(counterexample) = self.bmc_check_bound(bound) {
                return Ok(Some(counterexample));
            }
        }
        Ok(None)
    }

    fn bmc_check_bound(&self, bound: usize) -> Result<(), Counterexample> {
        let mut path: Vec<State> = vec![self.program.initial_state()];
        
        self.bmc_recursive(&path, 0, bound)
    }

    fn bmc_recursive(&self, path: &[State], depth: usize, bound: usize) -> Result<(), Counterexample> {
        if depth > bound {
            return Ok(());
        }

        let current = &path[depth];

        // Check invariants at this depth
        for invariant in &self.program.invariants {
            if !self.check_invariant(current, &invariant.expr) {
                return Err(Counterexample::new(
                    path.to_vec(),
                    invariant.name.clone(),
                    depth,
                ));
            }
        }

        // Generate next states
        let enabled = self.program.enabled_transitions(current);
        for trans in enabled {
            let next_state = self.program.apply_transition(current, trans);
            let mut new_path = path.to_vec();
            new_path.push(next_state);
            
            if let Err(c) = self.bmc_recursive(&new_path, depth + 1, bound) {
                return Err(c);
            }
        }

        Ok(())
    }

    // ========================================================================
    // K-Induction
    // ========================================================================

    /// K-induction: base case + inductive step
    pub fn k_induction_check(&self, k: usize) -> Result<bool, String> {
        // Base case: check all paths up to k
        if let Err(c) = self.bmc_check_bound(k) {
            return Ok(false);
        }

        // Inductive step: assume property holds for k steps, prove for k+1
        self.inductive_step(k)
    }

    fn inductive_step(&self, k: usize) -> Result<bool, String> {
        // Simplified: check if we can find a counterexample at depth k+1
        // that doesn't exist at depth k
        let mut visited_k: HashSet<Vec<String>> = HashSet::new();
        self.collect_states_at_depth(k, &mut visited_k)?;

        let mut visited_k1: HashSet<Vec<String>> = HashSet::new();
        self.collect_states_at_depth(k + 1, &mut visited_k1)?;

        // Check if there are states at depth k+1 not reachable at depth k
        for state_encoding in &visited_k1 {
            if !visited_k.contains(state_encoding) {
                // Found a state that violates induction
                return Ok(false);
            }
        }

        Ok(true)
    }

    fn collect_states_at_depth(&self, depth: usize, visited: &mut HashSet<Vec<String>>) -> Result<(), String> {
        let mut queue: VecDeque<(State, usize)> = VecDeque::new();
        let initial = self.program.initial_state();
        queue.push_back((initial.clone(), 0));
        visited.insert(self.encode_state(&initial));

        while let Some((state, d)) = queue.pop_front() {
            if d > depth {
                continue;
            }

            if d == depth {
                continue;
            }

            let enabled = self.program.enabled_transitions(&state);
            for trans in enabled {
                let next_state = self.program.apply_transition(&state, trans);
                let encoded = self.encode_state(&next_state);
                
                if !visited.contains(&encoded) {
                    visited.insert(encoded);
                    queue.push_back((next_state, d + 1));
                }
            }
        }

        Ok(())
    }

    // ========================================================================
    // CTL Model Checking via Fixed-Point Algorithms
    // ========================================================================

    /// Check a CTL formula
    pub fn check_ctl(&self, formula: &CTLFormula) -> Result<HashSet<StateId>, String> {
        self.eval_ctl(formula)
    }

    fn eval_ctl(&self, formula: &CTLFormula) -> Result<HashSet<StateId>, String> {
        match formula {
            CTLFormula::True => Ok(self.all_states()),
            CTLFormula::False => Ok(HashSet::new()),
            CTLFormula::Prop(p) => Ok(self.states_satisfying_prop(p)),
            CTLFormula::Not(f) => {
                let sat = self.eval_ctl(f)?;
                let all = self.all_states();
                Ok(all.difference(&sat).cloned().collect())
            }
            CTLFormula::And(l, r) => {
                let sat_l = self.eval_ctl(l)?;
                let sat_r = self.eval_ctl(r)?;
                Ok(sat_l.intersection(&sat_r).cloned().collect())
            }
            CTLFormula::Or(l, r) => {
                let sat_l = self.eval_ctl(l)?;
                let sat_r = self.eval_ctl(r)?;
                Ok(sat_l.union(&sat_r).cloned().collect())
            }
            CTLFormula::Implies(l, r) => {
                let not_l = self.eval_ctl(&CTLFormula::Not(Box::new((**l).clone())))?;
                self.eval_ctl(&CTLFormula::Or(Box::new(CTLFormula::Not(Box::new((**l).clone()))), Box::new((**r).clone())))
            }
            CTLFormula::EX(f) => self.ex_exists_next(f),
            CTLFormula::AX(f) => {
                let ex_not = self.ex_exists_next(&CTLFormula::Not(Box::new((**f).clone())))?;
                let all = self.all_states();
                Ok(all.difference(&ex_not).cloned().collect())
            }
            CTLFormula::EF(f) => self.ex_eventually(f),
            CTLFormula::AF(f) => {
                let eg_not = self.eg_globally(&CTLFormula::Not(Box::new((**f).clone())))?;
                let all = self.all_states();
                Ok(all.difference(&eg_not).cloned().collect())
            }
            CTLFormula::EG(f) => self.eg_globally(f),
            CTLFormula::AG(f) => {
                let ef_not = self.ex_eventually(&CTLFormula::Not(Box::new((**f).clone())))?;
                let all = self.all_states();
                Ok(all.difference(&ef_not).cloned().collect())
            }
            CTLFormula::EU(left, right) => self.eu_exists_until(left, right),
            CTLFormula::AU(left, right) => {
                // AU phi psi = !(EG(!psi && !phi) || E(!psi U (!psi && !phi && !psi)))
                let not_r = CTLFormula::Not(Box::new((**right).clone()));
                let not_r_and_not_l = CTLFormula::And(
                    Box::new(not_r.clone()),
                    Box::new(CTLFormula::Not(Box::new((**left).clone()))),
                );
                let eg_part = self.eg_globally(&not_r_and_not_l)?;
                let eu_part = self.eu_exists_until(&not_r, &CTLFormula::And(
                    Box::new(not_r.clone()),
                    Box::new(CTLFormula::Not(Box::new((**right).clone()))),
                ))?;
                let violation = eg_part.union(&eu_part).cloned().collect::<HashSet<_>>();
                let all = self.all_states();
                Ok(all.difference(&violation).cloned().collect())
            }
        }
    }

    fn all_states(&self) -> HashSet<StateId> {
        let mut states: HashSet<StateId> = HashSet::new();
        states.insert(StateId::new(0)); // Simplified
        states
    }

    fn states_satisfying_prop(&self, prop: &str) -> HashSet<StateId> {
        // Simplified: look for states where a variable with this name is true
        let mut result: HashSet<StateId> = HashSet::new();
        // In a real implementation, would iterate through all reachable states
        result
    }

    /// EX f: exists a next state where f holds
    fn ex_exists_next(&self, f: &CTLFormula) -> Result<HashSet<StateId>, String> {
        let f_sat = self.eval_ctl(f)?;
        let mut result: HashSet<StateId> = HashSet::new();

        for trans in &self.program.transitions {
            if f_sat.contains(&trans.target) {
                result.insert(trans.source);
            }
        }

        Ok(result)
    }

    /// EF f: exists a path where eventually f holds (forward reachability)
    fn ex_eventually(&self, f: &CTLFormula) -> Result<HashSet<StateId>, String> {
        let f_sat = self.eval_ctl(f)?;
        let mut w = f_sat.clone();
        let mut result = f_sat;

        // Fixed-point iteration
        while !w.is_empty() {
            let mut new_w: HashSet<StateId> = HashSet::new();
            
            for state_id in &w {
                for trans in &self.program.transitions {
                    if trans.target == *state_id && !result.contains(&trans.source) {
                        new_w.insert(trans.source);
                        result.insert(trans.source);
                    }
                }
            }
            
            w = new_w;
        }

        Ok(result)
    }

    /// EG f: exists a path where f holds globally (fairness)
    fn eg_globally(&self, f: &CTLFormula) -> Result<HashSet<StateId>, String> {
        let f_sat = self.eval_ctl(f)?;
        let mut w = f_sat.clone();
        let mut result = f_sat;

        // Fixed-point iteration with pre
        loop {
            let mut new_w: HashSet<StateId> = HashSet::new();
            
            for state_id in &w {
                // Check if there's a transition to another state in w
                let has_transition = self.program.transitions.iter().any(|t| {
                    t.source == *state_id && result.contains(&t.target)
                });
                
                if has_transition {
                    // Keep this state
                } else if result.contains(state_id) {
                    result.remove(state_id);
                    new_w.insert(*state_id);
                }
            }
            
            if new_w.is_empty() {
                break;
            }
            w = new_w;
        }

        Ok(result)
    }

    /// EU phi psi: exists a path where phi holds until psi holds
    fn eu_exists_until(&self, phi: &CTLFormula, psi: &CTLFormula) -> Result<HashSet<StateId>, String> {
        let phi_sat = self.eval_ctl(phi)?;
        let psi_sat = self.eval_ctl(psi)?;
        
        let mut w = psi_sat.clone();
        let mut result = psi_sat;

        // Fixed-point iteration
        loop {
            let mut new_w: HashSet<StateId> = HashSet::new();
            
            for state_id in &w {
                for trans in &self.program.transitions {
                    if trans.target == *state_id && phi_sat.contains(&trans.source) && !result.contains(&trans.source) {
                        new_w.insert(trans.source);
                        result.insert(trans.source);
                    }
                }
            }
            
            if new_w.is_empty() {
                break;
            }
            w = new_w;
        }

        Ok(result)
    }

    // ========================================================================
    // LTL Model Checking via Buchi Automata
    // ========================================================================

    /// Check an LTL formula
    pub fn check_ltl(&self, formula: &LTLFormula) -> Result<bool, String> {
        // 1. Convert LTL to Buchi automaton
        let buchi = BuchiAutomaton::from_ltl(formula);
        
        // 2. Build product of program and property automaton
        let product = self.product_with_buchi(&buchi);
        
        // 3. Check emptiness using nested DFS
        let is_empty = self.check_buchi_emptiness(&product);
        
        Ok(is_empty) // If empty, property holds
    }

    fn product_with_buchi(&self, buchi: &BuchiAutomaton) -> ProductAutomaton {
        ProductAutomaton {
            program: &self.program,
            buchi,
        }
    }

    fn check_buchi_emptiness(&self, product: &ProductAutomaton) -> bool {
        // Nested DFS algorithm for Buchi emptiness
        let mut visited: HashSet<(StateId, usize)> = HashSet::new();
        let mut path: Vec<(StateId, usize)> = Vec::new();
        
        // Start from initial states
        for &buchi_state in &product.buchi.initial_states {
            let init_state = self.program.initial_state();
            if let Err(found_cycle) = self.nested_dfs(
                init_state.id,
                buchi_state,
                product,
                &mut visited,
                &mut path,
            ) {
                // Found accepting cycle = counterexample
                return false;
            }
        }
        
        true // No accepting cycle = property holds
    }

    fn nested_dfs(
        &self,
        state_id: StateId,
        buchi_state: usize,
        product: &ProductAutomaton,
        visited: &mut HashSet<(StateId, usize)>,
        path: &mut Vec<(StateId, usize)>,
    ) -> Result<(), bool> {
        let key = (state_id, buchi_state);
        
        if visited.contains(&key) {
            // Check if this is an accepting state
            if product.buchi.accepting_states.contains(&buchi_state) {
                return Err(true); // Found accepting cycle
            }
            return Ok(());
        }
        
        visited.insert(key);
        path.push(key);
        
        // Get enabled transitions from program state
        let state = State::new(state_id);
        let transitions = self.program.enabled_transitions(&state);
        
        for trans in transitions {
            let next_state = self.program.apply_transition(&state, trans);
            
            // Find matching Buchi transitions
            for buchi_trans in &product.buchi.transitions {
                if buchi_trans.from == buchi_state {
                    if buchi_trans.label.is_empty() || self.label_matches(&buchi_trans.label, &next_state) {
                        self.nested_dfs(
                            next_state.id,
                            buchi_trans.to,
                            product,
                            visited,
                            path,
                        )?;
                    }
                }
            }
        }
        
        path.pop();
        Ok(())
    }

    fn label_matches(&self, label: &HashSet<String>, state: &State) -> bool {
        // Check if all propositions in label hold in the state
        for prop in label {
            if let Some(Value::Bool(b)) = state.get(prop) {
                if !b {
                    return false;
                }
            }
        }
        true
    }

    // ========================================================================
    // Symbolic Model Checking with Bitsets
    // ========================================================================

    /// Symbolic model checking using bitsets (for small state spaces)
    pub fn symbolic_check(&self) -> Result<HashSet<StateId>, String> {
        let num_states = self.max_states;
        let mut reachable: BitSet = BitSet::new(num_states);
        let mut frontier: BitSet = BitSet::new(num_states);
        
        // Initialize with initial states
        frontier.set(0);
        reachable.set(0);
        
        // Compute reachable states
        loop {
            let mut new_frontier: BitSet = BitSet::new(num_states);
            
            for state_idx in frontier.iter() {
                let state = State::new(StateId::new(state_idx));
                let enabled = self.program.enabled_transitions(&state);
                
                for trans in enabled {
                    let next_idx = trans.target.index();
                    if !reachable.get(next_idx) {
                        new_frontier.set(next_idx);
                        reachable.set(next_idx);
                    }
                }
            }
            
            if new_frontier.is_empty() {
                break;
            }
            
            frontier = new_frontier;
        }
        
        Ok(reachable.to_state_set())
    }

    /// Compute transition relation symbolically
    pub fn compute_transition_relation(&self) -> BitSet {
        let num_states = self.max_states;
        let mut relation: BitSet = BitSet::new(num_states * num_states);
        
        for trans in &self.program.transitions {
            let src = trans.source.index();
            let tgt = trans.target.index();
            relation.set(src * num_states + tgt);
        }
        
        relation
    }

    // ========================================================================
    // Concurrent Program Modeling
    // ========================================================================

    /// Model interleavings of concurrent threads
    pub fn model_concurrent_threads(&mut self, threads: Vec<Program>) {
        // Create product program for thread interleavings
        // Simplified: add all transitions from all threads
        for thread in threads {
            for trans in thread.transitions {
                let mut new_trans = trans;
                new_trans.source = StateId::new(trans.source.index() + self.program.variables.len());
                new_trans.target = StateId::new(trans.target.index() + self.program.variables.len());
                self.program.add_transition(new_trans);
            }
            self.program.variables.extend(thread.variables);
        }
    }

    /// Add fairness constraints
    pub fn add_fairness_constraint(&mut self, constraint: Expr) {
        self.program.fairness_constraints.push(constraint);
    }

    /// Add assume-assert pairs for verification
    pub fn add_assume_assert(&mut self, assume: Expr, assert: Expr) {
        self.program.assume_auses.push((assume, assert));
    }

    /// Model non-deterministic choice
    pub fn add_non_deterministic_choice(&mut self, choices: Vec<(String, Expr)>) {
        // Create transitions for each choice
        for (i, (_, expr)) in choices.iter().enumerate() {
            let trans = Transition::new(
                format!("choice_{}", i),
                StateId::new(0),
                StateId::new(0),
            ).with_assignment("choice".to_string(), expr.clone());
            
            self.program.add_transition(trans);
        }
    }

    // ========================================================================
    // Counterexample Generation
    // ========================================================================

    /// Find shortest path to violating state
    pub fn find_shortest_counterexample(&self) -> Option<Counterexample> {
        let mut visited: HashMap<StateId, (StateId, Transition)> = HashMap::new();
        let mut queue: VecDeque<State> = VecDeque::new();
        
        let initial = self.program.initial_state();
        queue.push_back(initial.clone());

        while let Some(state) = queue.pop_front() {
            // Check invariants
            for invariant in &self.program.invariants {
                if !self.check_invariant(&state, &invariant.expr) {
                    // Reconstruct trace
                    let trace = self.reconstruct_trace(&state, &visited);
                    return Some(Counterexample::new(trace, invariant.name.clone(), trace.len()));
                }
            }

            // Explore transitions
            let enabled = self.program.enabled_transitions(&state);
            for trans in enabled {
                let next_state = self.program.apply_transition(&state, trans);
                
                if !visited.contains_key(&next_state.id) {
                    visited.insert(next_state.id, (state.id, trans.clone()));
                    queue.push_back(next_state);
                }
            }
        }

        None
    }

    fn reconstruct_trace(&self, end_state: &State, parents: &HashMap<StateId, (StateId, Transition)>) -> Vec<State> {
        let mut trace = vec![end_state.clone()];
        let mut current = end_state.id;
        
        while let Some((parent_id, _)) = parents.get(&current) {
            // We need to fetch the actual parent state
            // In a real implementation, would store full states
            current = *parent_id;
        }
        
        trace.reverse();
        trace
    }

    /// Generate witness in standard format
    pub fn generate_witness(&self, counterexample: &Counterexample) -> String {
        let mut output = String::new();
        
        output.push_str("[\n");
        output.push_str("  \"format_version\" = \"1.0\",\n");
        output.push_str(&format!("  \"violation\" = {{\n"));
        output.push_str(&format!("    \"property\" = \"{}\",\n", counterexample.violating_invariant));
        output.push_str(&format!("    \"trace\" = {{\n"));
        
        for (i, state) in counterexample.trace.iter().enumerate() {
            output.push_str(&format!("      \"step_{}\" = {{\n", i));
            for (var, val) in &state.values {
                output.push_str(&format!("        \"{}\" = \"{}\",\n", var, val));
            }
            output.push_str("      },\n");
        }
        
        output.push_str("    }}\n");
        output.push_str("  }}\n");
        output.push_str("]\n");
        
        output
    }

    // ========================================================================
    // Integration with WClang AST
    // ========================================================================

    /// Parse contracts and convert to model checker representation
    pub fn from_ast(declarations: Vec<Declaration>) -> Self {
        let mut program = Program::new();
        
        for decl in declarations {
            match decl {
                Declaration::Function(f) => {
                    // Extract pre/postconditions as invariants
                    for attr in &f.attributes {
                        if attr.name == "requires" {
                            let inv = Invariant::new(
                                format!("pre_{}", f.name),
                                attr.args.first().cloned().unwrap_or(Expr::BoolLiteral(true)),
                            );
                            program.add_invariant(inv);
                        } else if attr.name == "ensures" {
                            let inv = Invariant::new(
                                format!("post_{}", f.name),
                                attr.args.first().cloned().unwrap_or(Expr::BoolLiteral(true)),
                            );
                            program.add_invariant(inv);
                        }
                    }
                }
                Declaration::Variable(v) => {
                    let var_type = match &v.vtype {
                        crate::frontend::ast::Type::Int => Type::Int,
                        crate::frontend::ast::Type::Bool => Type::Bool,
                        _ => Type::Int,
                    };
                    let var = VariableDecl::new(v.name.clone(), var_type);
                    program.add_variable(var);
                }
                _ => {}
            }
        }
        
        ModelChecker::new(program)
    }

    /// Output verification result
    pub fn result_string(&self, result: Result<(), Counterexample>) -> String {
        match result {
            Ok(()) => "PASSED".to_string(),
            Err(c) => {
                let mut output = "FAILED\n".to_string();
                output.push_str(&c.render());
                output
            }
        }
    }
}

/// Simple bitset implementation for symbolic model checking
#[derive(Clone)]
struct BitSet {
    bits: Vec<u64>,
    size: usize,
}

impl BitSet {
    fn new(size: usize) -> Self {
        let num_words = (size + 63) / 64;
        BitSet {
            bits: vec![0; num_words],
            size,
        }
    }

    fn set(&mut self, idx: usize) {
        if idx < self.size {
            self.bits[idx / 64] |= 1 << (idx % 64);
        }
    }

    fn get(&self, idx: usize) -> bool {
        if idx < self.size {
            self.bits[idx / 64] & (1 << (idx % 64)) != 0
        } else {
            false
        }
    }

    fn is_empty(&self) -> bool {
        self.bits.iter().all(|&w| w == 0)
    }

    fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.bits.iter().enumerate().flat_map(|(word_idx, &word)| {
            (0..64).filter_map(move |bit_idx| {
                let global_idx = word_idx * 64 + bit_idx;
                if global_idx < self.size && word & (1 << bit_idx) != 0 {
                    Some(global_idx)
                } else {
                    None
                }
            })
        })
    }

    fn to_state_set(&self) -> HashSet<StateId> {
        self.iter().map(|i| StateId::new(i)).collect()
    }
}

/// Product automaton for LTL model checking
struct ProductAutomaton<'a> {
    program: &'a Program,
    buchi: &'a BuchiAutomaton,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ltl_parser() {
        let formula = LTLFormula::parse("F x").unwrap();
        match formula {
            LTLFormula::Eventually(_) => {}
            _ => panic!("Expected Eventually"),
        }
    }

    #[test]
    fn test_ctl_parser() {
        let formula = CTLFormula::parse("AG EF x").unwrap();
        match formula {
            CTLFormula::AG(_) => {}
            _ => panic!("Expected AG"),
        }
    }

    #[test]
    fn test_model_checker() {
        let mut program = Program::new();
        program.add_variable(VariableDecl::with_initial("x".to_string(), Type::Int, Value::Int(0)));
        
        let checker = ModelChecker::new(program);
        assert!(checker.check_invariants_dfs().is_ok());
    }

    #[test]
    fn test_bounded_check() {
        let mut program = Program::new();
        program.add_variable(VariableDecl::with_initial("x".to_string(), Type::Int, Value::Int(0)));
        
        let checker = ModelChecker::new(program);
        assert!(checker.bounded_check(10).unwrap().is_none());
    }
}
