// src/backend/values.rs
//! Runtime value types and control flow for the WClang interpreter.

use crate::frontend::ast::{ClassDecl, Block};
use std::collections::HashMap;

/// Runtime values used by the interpreter.
#[derive(Debug, Clone)]
#[repr(u8)]
pub enum RuntimeVal {
    Null = 0,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<RuntimeVal>),
    Map(HashMap<String, RuntimeVal>),
    Tensor(crate::runtime::tensor::Tensor),
    Function(String, Vec<String>, Block),
    Class(ClassDecl),
}

impl std::fmt::Display for RuntimeVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeVal::Int(v) => write!(f, "{}", v),
            RuntimeVal::Float(v) => {
                if *v == (*v as i64) as f64 && !v.is_infinite() && !v.is_nan() {
                    write!(f, "{:.1}", v)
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
            RuntimeVal::Tensor(t) => write!(f, "<tensor {:?}>", t.shape),
            RuntimeVal::Function(name, _, _) => write!(f, "<func {}>", name),
            RuntimeVal::Class(c) => write!(f, "<class {}>", c.name),
        }
    }
}

impl RuntimeVal {
    #[inline]
    pub fn is_truthy(&self) -> bool {
        match self {
            RuntimeVal::Bool(b) => *b,
            RuntimeVal::Null => false,
            RuntimeVal::Int(0) => false,
            RuntimeVal::String(s) => !s.is_empty(),
            RuntimeVal::Array(a) => !a.is_empty(),
            RuntimeVal::Map(m) => !m.is_empty(),
            RuntimeVal::Tensor(t) => !t.data.is_empty(),
            _ => true,
        }
    }

    #[inline]
    pub fn to_float(&self) -> Option<f64> {
        match self {
            RuntimeVal::Float(f) => Some(*f),
            RuntimeVal::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    #[inline]
    pub fn type_name(&self) -> &'static str {
        match self {
            RuntimeVal::Int(_) => "int",
            RuntimeVal::Float(_) => "float",
            RuntimeVal::String(_) => "string",
            RuntimeVal::Bool(_) => "bool",
            RuntimeVal::Null => "null",
            RuntimeVal::Array(_) => "array",
            RuntimeVal::Map(_) => "map",
            RuntimeVal::Tensor(_) => "tensor",
            RuntimeVal::Function(..) => "function",
            RuntimeVal::Class(_) => "class",
        }
    }
}

/// Signal that a `return`, `break`, or `continue` statement was executed.
#[derive(Debug, Clone)]
pub enum ControlFlow {
    Return(RuntimeVal),
    Break,
    Continue,
}

/// Execution error type: either a real error or a control flow signal.
#[derive(Debug, Clone)]
pub enum ExecError {
    Error(String),
    Control(ControlFlow),
}

impl From<String> for ExecError {
    fn from(s: String) -> Self {
        ExecError::Error(s)
    }
}
