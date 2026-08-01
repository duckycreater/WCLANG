// src/frontend/type_checker.rs
//! WClang Type Checker with Hindley-Milner Type Inference
//! 
//! Provides bidirectional type checking with:
//! - Hindley-Milner let-polymorphism inference
//! - Bidirectional type checking (infer/check modes)
//! - Generic type parameters with trait bounds
//! - Where clauses for complex constraints
//! - Subtype relationships and coercion
//! - Higher-ranked types (for<'a> T)
//! - Associated type resolution
//! - Pattern exhaustiveness checking

use crate::frontend::ast::*;
use std::collections::HashMap;

// ============================================================================
// Type Mode for Bidirectional Type Checking
// ============================================================================

/// Type checking mode for bidirectional type checking
#[derive(Debug, Clone)]
pub enum TypeMode {
    /// Infer mode: bottom-up type inference, expected type unknown
    Infer,
    /// Check mode: top-down type checking, expected type known
    Check(WCType),
}

impl TypeMode {
    #[inline]
    pub fn is_check(&self) -> bool {
        matches!(self, TypeMode::Check(_))
    }

    #[inline]
    pub fn expected_type(&self) -> Option<&WCType> {
        match self {
            TypeMode::Check(t) => Some(t),
            TypeMode::Infer => None,
        }
    }
}

// ============================================================================
// Higher-Ranked Types
// ============================================================================

/// Higher-ranked type wrapper for `for<'a> T` types
#[derive(Debug, Clone)]
pub struct HRType(pub Box<WCType>);

impl HRType {
    #[inline]
    pub fn new(inner: WCType) -> Self {
        HRType(Box::new(inner))
    }

    #[inline]
    pub fn inner(&self) -> &WCType {
        &self.0
    }
    
    pub fn for_all<F>(&self, mut f: F) -> WCType
    where
        F: FnMut(&str) -> WCType,
    {
        self.instantiate_hr(&mut HashMap::new(), &mut f)
    }
    
    fn instantiate_hr<'a, F>(&self, subst: &mut HashMap<String, WCType>, f: &mut F) -> WCType
    where
        F: FnMut(&str) -> WCType,
    {
        match self.inner() {
            WCType::WithLifetime(lifetime, inner) => {
                let concrete = f(lifetime);
                let mut new_subst = subst.clone();
                new_subst.insert(lifetime.clone(), concrete.clone());
                inner.instantiate_hr_recursive(&new_subst)
            }
            WCType::Ref(inner) => WCType::Ref(Box::new(inner.instantiate_hr_recursive(subst))),
            WCType::MutRef(inner) => WCType::MutRef(Box::new(inner.instantiate_hr_recursive(subst))),
            _ => self.inner().instantiate_hr_recursive(subst),
        }
    }
}

impl WCType {
    fn instantiate_hr_recursive(&self, subst: &HashMap<String, WCType>) -> WCType {
        match self {
            WCType::WithLifetime(l, inner) => {
                if let Some(replacement) = subst.get(l) {
                    replacement.clone()
                } else {
                    WCType::WithLifetime(l.clone(), Box::new(inner.instantiate_hr_recursive(subst)))
                }
            }
            WCType::Ref(inner) => WCType::Ref(Box::new(inner.instantiate_hr_recursive(subst))),
            WCType::MutRef(inner) => WCType::MutRef(Box::new(inner.instantiate_hr_recursive(subst))),
            WCType::Array(inner, size) => WCType::Array(Box::new(inner.instantiate_hr_recursive(subst)), *size),
            WCType::Slice(inner) => WCType::Slice(Box::new(inner.instantiate_hr_recursive(subst))),
            WCType::Ptr(inner) => WCType::Ptr(Box::new(inner.instantiate_hr_recursive(subst))),
            WCType::Async(inner) => WCType::Async(Box::new(inner.instantiate_hr_recursive(subst))),
            WCType::Fn { params, ret } => WCType::Fn {
                params: params.iter().map(|t| t.instantiate_hr_recursive(subst)).collect(),
                ret: Box::new(ret.instantiate_hr_recursive(subst)),
            },
            WCType::App(name, args) => WCType::App(name.clone(), args.iter().map(|t| t.instantiate_hr_recursive(subst)).collect()),
            WCType::Tuple(items) => WCType::Tuple(items.iter().map(|t| t.instantiate_hr_recursive(subst)).collect()),
            _ => self.clone(),
        }
    }
}

/// Check if `sub` is a subtype of `sup` (i.e., `sub <: sup`)
pub fn is_subtype(sub: &WCType, sup: &WCType) -> bool {
    match (sub, sup) {
        // Reflexivity: T <: T
        _ if sub == sup => true,
        
        // Int widening: Int(w1) <: Int(w2) when w1 <= w2
        (WCType::Int(w1), WCType::Int(w2)) => w1 <= w2,
        
        // Int to Float coercion: Int <: Float
        (WCType::Int(_), WCType::Float(_)) => true,
        
        // Immutable reference subtyping: &T <: &U if T <: U
        (WCType::Ref(inner_sub), WCType::Ref(inner_sup)) => is_subtype(inner_sub, inner_sup),
        
        // Mutable reference subtyping: &mut T <: &mut U if T <: U
        (WCType::MutRef(inner_sub), WCType::MutRef(inner_sup)) => is_subtype(inner_sub, inner_sup),
        
        // Covariant mutable reference (read-only)
        (_, WCType::Ref(_)) => true,
        
        // Named types: if names match
        (WCType::Named(n1), WCType::Named(n2)) => n1 == n2,
        
        // Unit is subtype of Unit
        (WCType::Unit, WCType::Unit) => true,
        
        // Never is subtype of everything
        (WCType::Never, _) => true,
        
        // Everything is subtype of Never (only in specific contexts)
        (_, WCType::Never) => true,
        
        // Tuple subtyping
        (WCType::Tuple(items1), WCType::Tuple(items2)) if items1.len() == items2.len() => {
            items1.iter().zip(items2.iter()).all(|(s, sup)| is_subtype(s, sup))
        }
        
        // Array subtyping
        (WCType::Array(elem1, size1), WCType::Array(elem2, size2)) if size1 == size2 => {
            is_subtype(elem1, elem2)
        }
        
        _ => false,
    }
}

// ============================================================================
// Type Representation
// ============================================================================

/// WClang type representation
#[derive(Debug, Clone, PartialEq)]
pub enum WCType {
    Int(i32),
    Float(f64),
    Bool,
    Char,
    String,
    Unit,
    Never,
    Named(String),
    Var(TypeVarId),
    App(String, Vec<WCType>),
    Tuple(Vec<WCType>),
    Fn { params: Vec<WCType>, ret: Box<WCType> },
    Ref(Box<WCType>),
    MutRef(Box<WCType>),
    Array(Box<WCType>, usize),
    Slice(Box<WCType>),
    Ptr(Box<WCType>),
    Tensor(Vec<usize>),
    Async(Box<WCType>),
    WithLifetime(String, Box<WCType>),
    Intersection(Vec<WCType>),
    DynTrait(String),
    Unknown,
}

impl WCType {
    #[inline] pub fn unit() -> Self { WCType::Unit }
    #[inline] pub fn int() -> Self { WCType::Int(32) }
    #[inline] pub fn float() -> Self { WCType::Float(f64::NAN) }
    #[inline] pub fn bool() -> Self { WCType::Bool }
    #[inline] pub fn string() -> Self { WCType::String }

    #[inline]
    pub fn is_primitive(&self) -> bool {
        matches!(self, WCType::Int(_) | WCType::Float(_) | WCType::Bool | WCType::Char | WCType::String | WCType::Unit | WCType::Never)
    }

    #[inline]
    pub fn is_infer(&self) -> bool {
        matches!(self, WCType::Var(_) | WCType::Unknown)
    }

    pub fn name(&self) -> String {
        match self {
            WCType::Int(bits) => format!("i{}", bits),
            WCType::Float(_) => "f64".to_string(),
            WCType::Bool => "bool".to_string(),
            WCType::Char => "char".to_string(),
            WCType::String => "String".to_string(),
            WCType::Unit => "()".to_string(),
            WCType::Never => "!".to_string(),
            WCType::Named(n) => n.clone(),
            WCType::Var(id) => format!("T{:?}", id.0),
            WCType::App(name, args) => {
                if args.is_empty() {
                    name.clone()
                } else {
                    format!("{}<{}>", name, args.iter().map(|t| t.name()).collect::<Vec<_>>().join(", "))
                }
            },
            WCType::Tuple(items) => format!("({})", items.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ")),
            WCType::Fn { params, ret } => format!("fn({}) -> {}", params.iter().map(|t| t.name()).collect::<Vec<_>>().join(", "), ret.name()),
            WCType::Ref(inner) => format!("&{}", inner.name()),
            WCType::MutRef(inner) => format!("&mut {}", inner.name()),
            WCType::Array(inner, size) => format!("[{}; {}]", inner.name(), size),
            WCType::Slice(inner) => format!("[{}]", inner.name()),
            WCType::Ptr(inner) => format!("*{}", inner.name()),
            WCType::Tensor(shape) => format!("Tensor[{}]", shape.iter().map(|s| s.to_string()).collect::<Vec<_>>().join("x")),
            WCType::Async(inner) => format!("async {}", inner.name()),
            WCType::Unknown => "?".to_string(),
            _ => "unknown".to_string(),
        }
    }

    pub fn apply_subst(&self, subst: &Substitution) -> WCType {
        match self {
            WCType::Var(id) => subst.get(id).cloned().unwrap_or_else(|| self.clone()),
            WCType::App(name, args) => WCType::App(name.clone(), args.iter().map(|t| t.apply_subst(subst)).collect()),
            WCType::Fn { params, ret } => WCType::Fn {
                params: params.iter().map(|t| t.apply_subst(subst)).collect(),
                ret: Box::new(ret.apply_subst(subst)),
            },
            WCType::Ref(inner) => WCType::Ref(Box::new(inner.apply_subst(subst))),
            WCType::MutRef(inner) => WCType::MutRef(Box::new(inner.apply_subst(subst))),
            WCType::Array(inner, size) => WCType::Array(Box::new(inner.apply_subst(subst)), *size),
            WCType::Slice(inner) => WCType::Slice(Box::new(inner.apply_subst(subst))),
            WCType::Ptr(inner) => WCType::Ptr(Box::new(inner.apply_subst(subst))),
            WCType::Async(inner) => WCType::Async(Box::new(inner.apply_subst(subst))),
            WCType::Tuple(items) => WCType::Tuple(items.iter().map(|t| t.apply_subst(subst)).collect()),
            _ => self.clone(),
        }
    }

    pub fn free_vars(&self) -> Vec<TypeVarId> {
        let mut vars = Vec::new();
        self.collect_free_vars(&mut vars);
        vars
    }

    fn collect_free_vars(&self, vars: &mut Vec<TypeVarId>) {
        match self {
            WCType::Var(id) => { if !vars.contains(id) { vars.push(*id); } }
            WCType::App(_, args) => args.iter().for_each(|t| t.collect_free_vars(vars)),
            WCType::Fn { params, ret } => {
                params.iter().for_each(|t| t.collect_free_vars(vars));
                ret.collect_free_vars(vars);
            }
            WCType::Ref(inner) | WCType::MutRef(inner) | WCType::Array(inner, _) 
            | WCType::Slice(inner) | WCType::Ptr(inner) | WCType::Async(inner) => {
                inner.collect_free_vars(vars);
            }
            WCType::Tuple(items) => items.iter().for_each(|t| t.collect_free_vars(vars)),
            _ => {}
        }
    }
}

/// Type variable identifier for inference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeVarId(pub usize);

/// Type scheme (polymorphic type) for let-binding
#[derive(Debug, Clone)]
pub struct TypeScheme {
    pub vars: Vec<TypeVarId>,
    pub type_: WCType,
}

impl TypeScheme {
    #[inline]
    pub fn new(type_: WCType) -> Self {
        TypeScheme { vars: Vec::new(), type_ }
    }

    pub fn instantiate<F>(&self, mut f: F) -> WCType
    where
        F: FnMut() -> WCType,
    {
        if self.vars.is_empty() {
            self.type_.clone()
        } else {
            let mut subst = HashMap::new();
            for var in &self.vars {
                subst.insert(*var, f());
            }
            self.type_.apply_subst(&subst)
        }
    }
}

// ============================================================================
// Substitution
// ============================================================================

pub type Substitution = HashMap<TypeVarId, WCType>;

#[derive(Debug, Clone)]
pub enum UnificationError {
    OccursCheck { var: TypeVarId, type_: WCType },
    TypeMismatch { expected: WCType, found: WCType },
    UnresolvedVariable(TypeVarId),
    TraitNotSatisfied { type_: WCType, trait_: String },
    ArityMismatch { expected: usize, found: usize },
}

impl std::fmt::Display for UnificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UnificationError::OccursCheck { var, type_ } => {
                write!(f, "occurs check: {} occurs in {}", var.0, type_.name())
            }
            UnificationError::TypeMismatch { expected, found } => {
                write!(f, "expected `{}`, found `{}`", expected.name(), found.name())
            }
            UnificationError::UnresolvedVariable(var) => {
                write!(f, "unresolved type variable: {:?}", var)
            }
            UnificationError::TraitNotSatisfied { type_, trait_ } => {
                write!(f, "type `{}` does not satisfy trait `{}`", type_.name(), trait_)
            }
            UnificationError::ArityMismatch { expected, found } => {
                write!(f, "arity mismatch: expected {}, found {}", expected, found)
            }
        }
    }
}

pub type UnifyResult<T> = Result<T, UnificationError>;

pub fn unify(a: &WCType, b: &WCType) -> UnifyResult<Substitution> {
    let mut subst = HashMap::new();
    unify_with(a, b, &mut subst)?;
    Ok(subst)
}

pub fn unify_with(a: &WCType, b: &WCType, subst: &mut Substitution) -> UnifyResult<()> {
    let a = a.apply_subst(subst);
    let b = b.apply_subst(subst);

    match (&a, &b) {
        (WCType::Var(v1), WCType::Var(v2)) if v1 == v2 => Ok(()),
        (WCType::Var(v), t) | (t, WCType::Var(v)) => {
            if occurs_in(v, t) {
                Err(UnificationError::OccursCheck { var: *v, type_: t.clone() })
            } else {
                subst.insert(*v, t.clone());
                Ok(())
            }
        }
        (WCType::Unknown, t) | (t, WCType::Unknown) => {
            if let WCType::Var(v) = t {
                subst.insert(*v, WCType::Unknown);
            }
            Ok(())
        }
        // Int -> Float coercion: prefer Float as the result type
        (WCType::Int(_), WCType::Float(_)) | (WCType::Float(_), WCType::Int(_)) => {
            subst.insert(TypeVarId(subst.len()), WCType::Float(f64::NAN));
            Ok(())
        }
        // Int width widening: Int(w1) <: Int(w2) when w1 <= w2
        (WCType::Int(w1), WCType::Int(w2)) if w1 <= w2 => Ok(()),
        (WCType::Int(w1), WCType::Int(w2)) if w1 > w2 => {
            Err(UnificationError::TypeMismatch { expected: a, found: b })
        }
        (WCType::Float(_), WCType::Float(_)) => Ok(()),
        (WCType::Named(n1), WCType::Named(n2)) if n1 == n2 => Ok(()),
        (WCType::Fn { params: p1, ret: r1 }, WCType::Fn { params: p2, ret: r2 }) => {
            if p1.len() != p2.len() {
                return Err(UnificationError::ArityMismatch { expected: p1.len(), found: p2.len() });
            }
            for (a, b) in p1.iter().zip(p2.iter()) {
                unify_with(a, b, subst)?;
            }
            unify_with(r1, r2, subst)
        }
        (WCType::App(n1, a1), WCType::App(n2, a2)) if n1 == n2 => {
            if a1.len() != a2.len() {
                return Err(UnificationError::ArityMismatch { expected: a1.len(), found: a2.len() });
            }
            for (t1, t2) in a1.iter().zip(a2.iter()) {
                unify_with(t1, t2, subst)?;
            }
            Ok(())
        }
        // Immutable reference subtyping: &T <: &U if T <: U
        (WCType::Ref(t1), WCType::Ref(t2)) => unify_with(t1, t2, subst),
        // Mutable reference subtyping: &mut T <: &mut U if T <: U
        (WCType::MutRef(t1), WCType::MutRef(t2)) => unify_with(t1, t2, subst),
        // Ref to MutRef conversion (covariant)
        (WCType::Ref(t1), WCType::MutRef(t2)) => unify_with(t1, t2, subst),
        (WCType::Array(t1, s1), WCType::Array(t2, s2)) if s1 == s2 => unify_with(t1, t2, subst),
        (WCType::Slice(t1), WCType::Slice(t2)) => unify_with(t1, t2, subst),
        (WCType::Tuple(items1), WCType::Tuple(items2)) if items1.len() == items2.len() => {
            for (t1, t2) in items1.iter().zip(items2.iter()) {
                unify_with(t1, t2, subst)?;
            }
            Ok(())
        }
        // Handle intersection types
        (WCType::Intersection(items1), WCType::Intersection(items2)) => {
            for (t1, t2) in items1.iter().zip(items2.iter()) {
                unify_with(t1, t2, subst)?;
            }
            Ok(())
        }
        (WCType::Intersection(items), t) | (t, WCType::Intersection(items)) => {
            for item in items {
                unify_with(item, t, subst)?;
            }
            Ok(())
        }
        // Never type unifies with anything
        (WCType::Never, t) | (t, WCType::Never) => Ok(()),
        _ => Err(UnificationError::TypeMismatch { expected: a, found: b }),
    }
}

fn occurs_in(var: &TypeVarId, type_: &WCType) -> bool {
    match type_ {
        WCType::Var(v) => v == var,
        WCType::App(_, args) => args.iter().any(|t| occurs_in(var, t)),
        WCType::Fn { params, ret } => params.iter().any(|t| occurs_in(var, t)) || occurs_in(var, ret),
        WCType::Ref(inner) | WCType::MutRef(inner) | WCType::Array(inner, _)
        | WCType::Slice(inner) | WCType::Ptr(inner) | WCType::Async(inner) => occurs_in(var, inner),
        WCType::Tuple(items) => items.iter().any(|t| occurs_in(var, t)),
        _ => false,
    }
}

// ============================================================================
// Type Checker Context
// ============================================================================

/// Trait context for tracking trait implementations
#[derive(Debug, Clone)]
pub struct TraitContext {
    /// Trait implementations indexed by (type_name, trait_name)
    pub implementations: HashMap<(String, String), TraitImpl>,
    /// Associated type bindings from trait implementations
    pub associated_types: HashMap<(String, String, String), WCType>,
    /// Pending trait obligations to check
    pub obligations: Vec<TraitObligation>,
}

#[derive(Debug, Clone)]
pub struct TraitImpl {
    pub trait_name: String,
    pub type_name: String,
    pub methods: HashMap<String, WCType>,
}

#[derive(Debug, Clone)]
pub struct TraitObligation {
    pub type_: WCType,
    pub trait_name: String,
    pub span: Span,
}

impl TraitContext {
    pub fn new() -> Self {
        TraitContext {
            implementations: HashMap::new(),
            associated_types: HashMap::new(),
            obligations: Vec::new(),
        }
    }

    /// Register a trait implementation for a type
    pub fn register_impl(&mut self, impl_block: &TraitImpl) {
        let key = (impl_block.type_name.clone(), impl_block.trait_name.clone());
        self.implementations.insert(key, impl_block.clone());
    }

    /// Check if a type satisfies a trait
    #[inline]
    pub fn satisfies_trait(&self, type_name: &str, trait_name: &str) -> bool {
        let key = (type_name.to_string(), trait_name.to_string());
        self.implementations.contains_key(&key)
    }

    /// Get an implementation for a type and trait
    #[inline]
    pub fn get_impl(&self, type_name: &str, trait_name: &str) -> Option<&TraitImpl> {
        let key = (type_name.to_string(), trait_name.to_string());
        self.implementations.get(&key)
    }

    /// Get associated type for a trait implementation
    #[inline]
    pub fn get_associated_type(&self, type_name: &str, trait_name: &str, assoc_name: &str) -> Option<WCType> {
        let key = (type_name.to_string(), trait_name.to_string(), assoc_name.to_string());
        self.associated_types.get(&key).cloned()
    }

    /// Register an associated type
    #[inline]
    pub fn register_associated_type(&mut self, type_name: &str, trait_name: &str, assoc_name: &str, ty: WCType) {
        let key = (type_name.to_string(), trait_name.to_string(), assoc_name.to_string());
        self.associated_types.insert(key, ty);
    }

    /// Add a trait obligation to be checked later
    #[inline]
    pub fn add_obligation(&mut self, type_: WCType, trait_name: String, span: Span) {
        self.obligations.push(TraitObligation { type_, trait_name, span });
    }

    /// Check all pending obligations
    pub fn check_obligations(&self) -> Vec<TypeError> {
        let mut errors = Vec::new();
        for obl in &self.obligations {
            let type_name = match &obl.type_ {
                WCType::Named(n) => n.clone(),
                WCType::Var(v) => format!("T{:?}", v.0),
                _ => obl.type_.name(),
            };
            if !self.satisfies_trait(&type_name, &obl.trait_name) {
                errors.push(TypeError {
                    kind: TypeErrorKind::TraitNotSatisfied { 
                        type_: obl.type_.clone(), 
                        trait_: obl.trait_name.clone() 
                    },
                    location: obl.span.clone(),
                    message: format!("type `{}` does not satisfy trait `{}`", type_name, obl.trait_name),
                    hint: Some(format!("consider implementing `{}` for `{}`", obl.trait_name, type_name)),
                    suggestions: Vec::new(),
                });
            }
        }
        errors
    }
}

impl Default for TraitContext {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TypeContext {
    pub subst: Substitution,
    pub var_counter: usize,
    env: HashMap<String, TypeScheme>,
    pub structs: HashMap<String, StructDef>,
    pub enums: HashMap<String, EnumDef>,
    pub traits: HashMap<String, TraitDef>,
    pub trait_ctx: TraitContext,
    pub expected_ret: Option<WCType>,
    /// Where clause constraints
    pub where_constraints: Vec<WhereConstraint>,
}

/// Where clause constraint
#[derive(Debug, Clone)]
pub struct WhereConstraint {
    pub type_: WCType,
    pub bounds: Vec<TraitBound>,
}

/// Trait bound (e.g., T: Clone, T: Iterator<Item = i32>)
#[derive(Debug, Clone)]
pub struct TraitBound {
    pub trait_name: String,
    pub type_params: Vec<WCType>,
    pub associated_types: HashMap<String, WCType>,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<(String, WCType)>,
    pub type_params: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<EnumVariantDef>,
    pub type_params: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct EnumVariantDef {
    pub name: String,
    pub fields: Vec<WCType>,
}

#[derive(Debug, Clone)]
pub struct TraitDef {
    pub name: String,
    pub methods: Vec<TraitMethod>,
    pub type_params: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TraitMethod {
    pub name: String,
    pub sig: WCType,
}

impl TypeContext {
    pub fn new() -> Self {
        TypeContext {
            subst: HashMap::new(),
            var_counter: 0,
            env: HashMap::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            traits: HashMap::new(),
            trait_ctx: TraitContext::new(),
            expected_ret: None,
            where_constraints: Vec::new(),
        }
    }

    #[inline]
    pub fn fresh_var(&mut self) -> WCType {
        let var = TypeVarId(self.var_counter);
        self.var_counter += 1;
        WCType::Var(var)
    }

    #[inline]
    pub fn lookup(&self, name: &str) -> Option<TypeScheme> {
        self.env.get(name).cloned()
    }

    #[inline]
    pub fn insert(&mut self, name: String, scheme: TypeScheme) {
        self.env.insert(name, scheme);
    }

    pub fn generalize(&self, type_: &WCType) -> TypeScheme {
        let free_in_env: Vec<TypeVarId> = self.env.values()
            .flat_map(|s| s.type_.free_vars())
            .collect();
        let free_in_type = type_.free_vars();
        let vars: Vec<TypeVarId> = free_in_type.into_iter()
            .filter(|v| !free_in_env.contains(v))
            .collect();
        TypeScheme { vars, type_: type_.clone() }
    }

    pub fn apply(&self, type_: &WCType) -> WCType {
        type_.apply_subst(&self.subst)
    }

    pub fn merge_subst(&mut self, other: Substitution) {
        for (var, type_) in other {
            if !self.subst.contains_key(&var) {
                self.subst.insert(var, type_.apply_subst(&self.subst));
            }
        }
    }

    /// Add a where constraint
    pub fn add_where_constraint(&mut self, constraint: WhereConstraint) {
        self.where_constraints.push(constraint);
    }

    /// Get all where constraints for a type variable
    pub fn get_where_constraints(&self, var: &TypeVarId) -> Vec<&TraitBound> {
        self.where_constraints.iter()
            .filter(|c| match &c.type_ {
                WCType::Var(v) => v == var,
                _ => false,
            })
            .flat_map(|c| c.bounds.iter())
            .collect()
    }

    /// Check if a type satisfies all where clause constraints
    pub fn check_where_constraints(&self, type_: &WCType) -> Vec<TypeError> {
        let mut errors = Vec::new();
        for constraint in &self.where_constraints {
            for bound in &constraint.bounds {
                if !self.trait_ctx.satisfies_trait(&type_.name(), &bound.trait_name) {
                    errors.push(TypeError {
                        kind: TypeErrorKind::TraitNotSatisfied {
                            type_: type_.clone(),
                            trait_: bound.trait_name.clone(),
                        },
                        location: Span { line: 0, column: 0 },
                        message: format!("type `{}` does not satisfy trait `{}`", type_.name(), bound.trait_name),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
            }
        }
        errors
    }
}

// ============================================================================
// Type Errors
// ============================================================================

#[derive(Debug, Clone)]
pub struct TypeError {
    pub kind: TypeErrorKind,
    pub location: Span,
    pub message: String,
    pub hint: Option<String>,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum TypeErrorKind {
    Unification(UnificationError),
    UndefinedVariable(String),
    UndefinedType(String),
    UndefinedTrait(String),
    FieldNotFound { type_: String, field: String },
    NotCallable(WCType),
    NotIndexable(WCType),
    ArityMismatch { expected: usize, found: usize },
    InvalidAssignment { left: WCType, right: WCType },
    InvalidReturn { expected: WCType, found: WCType },
    InexhaustivePattern { missing: Vec<String> },
    TraitBoundViolation { type_: WCType, bound: String },
    TraitNotSatisfied { type_: WCType, trait_: String },
}

impl std::fmt::Display for TypeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}:{}] {}", self.location.line, self.location.column, self.message)?;
        if !self.suggestions.is_empty() {
            write!(f, "\n  suggestions:")?;
            for suggestion in &self.suggestions {
                write!(f, "\n    - {}", suggestion)?;
            }
        }
        if let Some(hint) = &self.hint {
            write!(f, "\n  help: {}", hint)?;
        }
        Ok(())
    }
}

impl TypeError {
    /// Create an undefined variable error with suggestions
    pub fn undefined_var(name: &str, available: &[String], span: Span) -> Self {
        let suggestions = Self::suggest_similar(name, available);
        TypeError {
            kind: TypeErrorKind::UndefinedVariable(name.to_string()),
            location: span,
            message: format!("undefined variable: `{}`", name),
            hint: if suggestions.is_empty() { None } else { Some("did you mean one of these?".to_string()) },
            suggestions,
        }
    }

    /// Create an undefined type error with suggestions
    pub fn undefined_type(name: &str, available: &[String], span: Span) -> Self {
        let suggestions = Self::suggest_similar(name, available);
        TypeError {
            kind: TypeErrorKind::UndefinedType(name.to_string()),
            location: span,
            message: format!("undefined type: `{}`", name),
            hint: if suggestions.is_empty() { None } else { Some("did you mean one of these?".to_string()) },
            suggestions,
        }
    }

    /// Create a field not found error with suggestions
    pub fn field_not_found(type_name: &str, field: &str, available: &[String], span: Span) -> Self {
        let suggestions = Self::suggest_similar(field, available);
        TypeError {
            kind: TypeErrorKind::FieldNotFound { type_: type_name.to_string(), field: field.to_string() },
            location: span,
            message: format!("type `{}` has no field `{}`", type_name, field),
            hint: if suggestions.is_empty() { None } else { Some("did you mean one of these?".to_string()) },
            suggestions,
        }
    }

    /// Suggest similar names based on Levenshtein distance
    fn suggest_similar(name: &str, available: &[String]) -> Vec<String> {
        let mut candidates: Vec<(usize, String)> = available.iter()
            .filter(|s| !s.is_empty())
            .map(|s| (Self::levenshtein(name, s), s.clone()))
            .filter(|(dist, _)| *dist <= 3 && *dist > 0)
            .collect();
        candidates.sort_by_key(|(dist, _)| *dist);
        candidates.into_iter().take(3).map(|(_, s)| s).collect()
    }

    /// Calculate Levenshtein distance between two strings
    fn levenshtein(a: &str, b: &str) -> usize {
        let a_chars: Vec<char> = a.chars().collect();
        let b_chars: Vec<char> = b.chars().collect();
        let a_len = a_chars.len();
        let b_len = b_chars.len();

        if a_len == 0 { return b_len; }
        if b_len == 0 { return a_len; }

        let mut matrix = vec![vec![0; b_len + 1]; a_len + 1];

        for i in 0..=a_len { matrix[i][0] = i; }
        for j in 0..=b_len { matrix[0][j] = j; }

        for i in 1..=a_len {
            for j in 1..=b_len {
                let cost = if a_chars[i - 1] == b_chars[j - 1] { 0 } else { 1 };
                matrix[i][j] = std::cmp::min(
                    std::cmp::min(matrix[i - 1][j] + 1, matrix[i][j - 1] + 1),
                    matrix[i - 1][j - 1] + cost,
                );
            }
        }

        matrix[a_len][b_len]
    }
}

pub type TypeResult<T> = Result<T, Vec<TypeError>>;

// ============================================================================
// Bidirectional Type Checking
// ============================================================================

impl TypeChecker {
    /// Check an expression against an expected type (top-down)
    /// Falls back to inference if expected type is Unknown or Var
    pub fn check(&mut self, expr: &Expr, expected: &WCType, span: Span) -> TypeResult<WCType> {
        let mode = TypeMode::Check(expected.clone());
        
        match expr {
            // Lambda expressions benefit most from bidirectional checking
            Expr::Lambda { params, body } => {
                self.check_lambda(params, body, expected, span)
            }
            // Literals can be checked against expected types
            Expr::Literal(lit) => {
                let inferred = self.infer_literal(lit);
                if let Err(e) = unify_with(&inferred, expected, &mut self.ctx.subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e),
                        location: span,
                        message: format!("expected `{}`, found `{}`", expected.name(), inferred.name()),
                        hint: Some("literal type mismatch".to_string()),
                        suggestions: Vec::new(),
                    });
                }
                Ok(expected.clone())
            }
            // For other expressions, fall back to inference then check
            _ => {
                let inferred = self.infer_expr(expr, span.clone())?;
                if let Err(e) = unify_with(&inferred, expected, &mut self.ctx.subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e),
                        location: span,
                        message: format!("expected `{}`, found `{}`", expected.name(), inferred.name()),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
                Ok(self.ctx.apply(expected))
            }
        }
    }

    /// Check a lambda expression against an expected function type
    fn check_lambda(&mut self, params: &[Param], body: &ExprOrBlock, expected: &WCType, span: Span) -> TypeResult<WCType> {
        let fn_type = match expected {
            WCType::Fn { params: expected_params, ret } if expected_params.len() == params.len() => {
                Some((expected_params.clone(), *ret.clone()))
            }
            _ => None,
        };

        if let Some((expected_params, expected_ret)) = fn_type {
            // Bind parameters with expected types
            for (p, expected_t) in params.iter().zip(expected_params.iter()) {
                let param_type = p.type_ann.as_ref()
                    .map(|t| self.parse_type(t))
                    .unwrap_or_else(|| expected_t.clone());
                self.ctx.insert(p.name.clone(), TypeScheme::new(param_type));
            }
            
            // Check body against expected return type
            match body {
                ExprOrBlock::Expr(e) => {
                    let body_type = self.check(e, &expected_ret, span)?;
                    Ok(WCType::Fn { 
                        params: expected_params, 
                        ret: Box::new(body_type) 
                    })
                }
                ExprOrBlock::Block(b) => {
                    self.check_block(b, span.line)?;
                    Ok(WCType::Fn { 
                        params: expected_params, 
                        ret: Box::new(expected_ret) 
                    })
                }
            }
        } else {
            // Can't determine expected types, fall back to inference
            self.infer_expr(&Expr::Lambda { 
                params: params.to_vec(), 
                body: Box::new(body.clone()) 
            }, span)
        }
    }
}

// ============================================================================
// Where Clause Checking
// ============================================================================

impl TypeChecker {
    /// Parse and check a where clause
    pub fn check_where_clause(&mut self, constraints: &[Constraint], span: Span) -> TypeResult<()> {
        for constraint in constraints {
            let param_var = self.find_type_param(&constraint.param);
            if let Some(var) = param_var {
                // Register trait obligation
                self.ctx.trait_ctx.add_obligation(
                    WCType::Var(var),
                    constraint.trait_name.clone(),
                    span.clone(),
                );
            }
        }
        Ok(())
    }

    /// Find a type parameter by name
    fn find_type_param(&self, name: &str) -> Option<TypeVarId> {
        // Search through substitutions to find matching variable
        for (var, type_) in &self.ctx.subst {
            if let WCType::Named(n) = type_ {
                if n == name {
                    return Some(*var);
                }
            }
        }
        None
    }

    /// Parse where clause string into WhereConstraint
    pub fn parse_where_clause(&mut self, type_str: &str, bounds_str: &[String]) -> WhereConstraint {
        let type_ = self.parse_type(type_str);
        let bounds = bounds_str.iter().filter_map(|b| self.parse_trait_bound(b)).collect();
        WhereConstraint { type_, bounds }
    }

    /// Parse a trait bound string (e.g., "T: Clone", "T: Iterator<Item = i32>")
    fn parse_trait_bound(&mut self, bound_str: &str) -> Option<TraitBound> {
        let parts: Vec<&str> = bound_str.split(':').collect();
        if parts.len() != 2 {
            return None;
        }
        
        let trait_name = parts[1].trim().to_string();
        let associated_types = self.parse_associated_types(parts[1]);
        
        Some(TraitBound {
            trait_name,
            type_params: Vec::new(),
            associated_types,
        })
    }

    /// Parse associated type constraints (e.g., "Item = i32")
    fn parse_associated_types(&mut self, trait_str: &str) -> HashMap<String, WCType> {
        let mut assoc_types = HashMap::new();
        
        if let Some(start) = trait_str.find('<') {
            let generics = &trait_str[start + 1..trait_str.len() - 1];
            for part in generics.split(',') {
                let kv: Vec<&str> = part.split('=').collect();
                if kv.len() == 2 {
                    let key = kv[0].trim().to_string();
                    let value = self.parse_type(kv[1].trim());
                    assoc_types.insert(key, value);
                }
            }
        }
        
        assoc_types
    }
}

// ============================================================================
// Pattern Exhaustiveness Checking
// ============================================================================

#[derive(Debug, Clone)]
pub enum PatternSet {
    Empty,
    Single(Pattern),
    Or(Box<PatternSet>, Box<PatternSet>),
    Struct {
        fields: Vec<(String, PatternSet)>,
        wildcards: usize,
    },
    Tuple(Vec<PatternSet>),
}

impl PatternSet {
    /// Create a pattern set from a match arm pattern
    pub fn from_pattern(pattern: &Pattern) -> Self {
        match pattern {
            Pattern::Wildcard => PatternSet::Empty,
            Pattern::Literal(lit) => PatternSet::Single(Pattern::Literal(lit.clone())),
            Pattern::Identifier(name) => PatternSet::Single(Pattern::Identifier(name.clone())),
            Pattern::Constructor(name, subpatterns) => {
                if subpatterns.is_empty() {
                    PatternSet::Single(Pattern::Constructor(name.clone(), vec![]))
                } else {
                    let field_sets: Vec<PatternSet> = subpatterns.iter()
                        .map(|p| Self::from_pattern(p))
                        .collect();
                    PatternSet::Struct {
                        fields: vec![(name.clone(), if field_sets.len() == 1 {
                            field_sets[0].clone()
                        } else {
                            PatternSet::Tuple(field_sets)
                        })],
                        wildcards: 0,
                    }
                }
            }
            Pattern::Tuple(patterns) => {
                PatternSet::Tuple(patterns.iter().map(|p| Self::from_pattern(p)).collect())
            }
        }
    }

    /// Check if pattern set is exhaustive
    pub fn is_exhaustive(&self) -> bool {
        match self {
            PatternSet::Empty => true,
            PatternSet::Single(_) => false,
            PatternSet::Or(a, b) => a.is_exhaustive() && b.is_exhaustive(),
            PatternSet::Struct { fields: _, wildcards } => *wildcards > 0,
            PatternSet::Tuple(items) => items.iter().all(|p| p.is_exhaustive()),
        }
    }

    /// Get missing patterns for error reporting
    pub fn missing_patterns(&self) -> Vec<String> {
        match self {
            PatternSet::Empty => vec!["_".to_string()],
            PatternSet::Single(p) => vec![format!("{:?}", p)],
            PatternSet::Or(a, b) => {
                let mut a_missing = a.missing_patterns();
                let mut b_missing = b.missing_patterns();
                a_missing.append(&mut b_missing);
                a_missing
            }
            PatternSet::Struct { fields, wildcards } => {
                if *wildcards > 0 {
                    vec![]
                } else {
                    fields.iter().map(|(n, _)| format!("{} {{ ... }}", n)).collect()
                }
            }
            PatternSet::Tuple(items) => {
                if items.is_empty() {
                    vec!["()".to_string()]
                } else {
                    vec![format!("({})", items.iter().enumerate()
                        .map(|(i, p)| if p.is_exhaustive() { "_" } else { "?" })
                        .collect::<Vec<_>>()
                        .join(", "))]
                }
            }
        }
    }
}

impl TypeChecker {
    /// Check match expression for exhaustiveness
    pub fn check_exhaustive(&mut self, target_type: &WCType, arms: &[MatchArm], span: Span) -> TypeResult<()> {
        // Build pattern matrix
        let mut all_patterns: Vec<PatternSet> = Vec::new();
        
        for arm in arms {
            let ps = PatternSet::from_pattern(&arm.pattern);
            all_patterns.push(ps);
        }
        
        // Combine all patterns
        let combined = Self::combine_patterns(all_patterns);
        
        if !combined.is_exhaustive() {
            let missing = combined.missing_patterns();
            self.errors.push(TypeError {
                kind: TypeErrorKind::InexhaustivePattern { 
                    missing: missing.clone() 
                },
                location: span,
                message: format!(
                    "non-exhaustive match: patterns `{}` are not covered", 
                    missing.join(", ")
                ),
                hint: Some("consider adding a catch-all pattern".to_string()),
                suggestions: vec!["add a wildcard pattern `_` at the end".to_string()],
            });
        }
        
        Ok(())
    }

    /// Combine multiple pattern sets
    fn combine_patterns(patterns: Vec<PatternSet>) -> PatternSet {
        if patterns.is_empty() {
            return PatternSet::Empty;
        }
        
        patterns.into_iter().fold(PatternSet::Empty, |acc, p| {
            PatternSet::Or(Box::new(acc), Box::new(p))
        })
    }
}

// ============================================================================
// Type Checker
// ============================================================================

pub struct TypeChecker {
    ctx: TypeContext,
    errors: Vec<TypeError>,
}

impl TypeChecker {
    pub fn new() -> Self {
        TypeChecker {
            ctx: TypeContext::new(),
            errors: Vec::new(),
        }
    }

    pub fn check_program(&mut self, program: &Program) -> TypeResult<HashMap<String, WCType>> {
        for node in &program.statements {
            let _ = self.collect_decl(&node.node, node.span.line);
        }

        let mut result = HashMap::new();
        for node in &program.statements {
            let type_ = self.check_decl(&node.node, Span { line: node.span.line, column: node.span.column })?;
            if let Some((name, t)) = type_ {
                result.insert(name, self.ctx.apply(&t));
            }
        }

        if self.errors.is_empty() {
            Ok(result)
        } else {
            Err(std::mem::take(&mut self.errors))
        }
    }

    fn collect_decl(&mut self, item: &BlockItem, _line: usize) -> TypeResult<()> {
        match item {
            BlockItem::Decl(decl) => {
                match decl {
                    Decl::Func(f) => {
                        if let Some(name) = &f.name {
                            let type_ = self.infer_func_type(f);
                            let scheme = self.ctx.generalize(&type_);
                            self.ctx.insert(name.clone(), scheme);
                        }
                    }
                    Decl::Struct(s) => {
                        let fields: Vec<(String, WCType)> = s.fields.iter().map(|(n, t)| {
                            (n.clone(), self.parse_type(t))
                        }).collect();
                        self.ctx.structs.insert(s.name.clone(), StructDef {
                            name: s.name.clone(),
                            fields,
                            type_params: s.type_params.iter().map(|p| p.name.clone()).collect(),
                        });
                    }
                    Decl::Enum(e) => {
                        let variants: Vec<EnumVariantDef> = e.variants.iter().map(|v| EnumVariantDef {
                            name: v.name.clone(),
                            fields: v.fields.iter().map(|(n, t)| self.parse_type(t)).collect(),
                        }).collect();
                        self.ctx.enums.insert(e.name.clone(), EnumDef {
                            name: e.name.clone(),
                            variants,
                            type_params: e.type_params.clone(),
                        });
                    }
                    Decl::Trait(t) => {
                        let methods: Vec<TraitMethod> = t.methods.iter().filter_map(|m| {
                            let name = m.name.clone()?;
                            Some(TraitMethod {
                                name,
                                sig: self.infer_func_type(m),
                            })
                        }).collect();
                        self.ctx.traits.insert(t.name.clone(), TraitDef {
                            name: t.name.clone(),
                            methods,
                            type_params: t.type_params.iter().map(|p| p.name.clone()).collect(),
                        });
                    }
                    Decl::Class(c) => {
                        // Register class as a struct-like type
                        let fields: Vec<(String, WCType)> = Vec::new(); // Fields would be extracted from body
                        self.ctx.structs.insert(c.name.clone(), StructDef {
                            name: c.name.clone(),
                            fields,
                            type_params: c.type_params.iter().map(|p| p.name.clone()).collect(),
                        });
                    }
                    Decl::Impl(impl_decl) => {
                        // Register impl methods for trait resolution
                        for method in &impl_decl.methods {
                            if let Some(name) = &method.name {
                                let type_ = self.infer_func_type(method);
                                let scheme = self.ctx.generalize(&type_);
                                self.ctx.insert(format!("{}_{}", impl_decl.target_type, name), scheme);
                            }
                        }
                    }
                    Decl::TypeAlias { name, target } => {
                        let target_type = self.parse_type(target);
                        let alias_type = WCType::Named(name.clone());
                        self.ctx.insert(name.clone(), TypeScheme::new(target_type));
                    }
                    Decl::Module { name, body, .. } => {
                        // Recursively collect module contents
                        for decl_node in body {
                            self.collect_decl(&BlockItem::Decl(decl_node.node.clone()), _line)?;
                        }
                        // Register module name
                        self.ctx.insert(name.clone(), TypeScheme::new(WCType::Named(format!("module_{}", name))));
                    }
                    Decl::Use { .. } | Decl::Import { .. } | Decl::Server { .. } 
                    | Decl::Component { .. } | Decl::Macro { .. } | Decl::Capability { .. } => {
                        // These are resolved at module level
                    }
                }
            }
            BlockItem::Stmt(_) | BlockItem::Expr(_) => {}
        }
        Ok(())
    }

    fn check_decl(&mut self, item: &BlockItem, span: Span) -> TypeResult<Option<(String, WCType)>> {
        match item {
            BlockItem::Decl(decl) => {
                match decl {
                    Decl::Func(f) => {
                        if let Some(name) = &f.name {
                            // Check where clause constraints
                            if !f.constraints.is_empty() {
                                self.check_where_clause(&f.constraints, span.clone())?;
                            }
                            let type_ = self.check_func(f, span)?;
                            Ok(Some((name.clone(), type_)))
                        } else {
                            Ok(None)
                        }
                    }
                    Decl::Class(c) => {
                        // Check where clause constraints on class
                        if !c.constraints.is_empty() {
                            self.check_where_clause(&c.constraints, span.clone())?;
                        }
                        // Register class as a named type
                        let class_type = WCType::Named(c.name.clone());
                        self.ctx.insert(c.name.clone(), TypeScheme::new(class_type.clone()));
                        Ok(Some((c.name.clone(), class_type)))
                    }
                    Decl::Struct(s) => {
                        // Check where clause constraints on struct
                        if !s.constraints.is_empty() {
                            self.check_where_clause(&s.constraints, span.clone())?;
                        }
                        Ok(Some((s.name.clone(), WCType::Named(s.name.clone()))))
                    }
                    Decl::Enum(e) => {
                        Ok(Some((e.name.clone(), WCType::Named(e.name.clone()))))
                    }
                    Decl::Trait(t) => {
                        // Check where clause constraints on trait
                        if !t.constraints.is_empty() {
                            self.check_where_clause(&t.constraints, span.clone())?;
                        }
                        Ok(Some((t.name.clone(), WCType::DynTrait(t.name.clone()))))
                    }
                    Decl::Impl(impl_decl) => {
                        self.check_impl(impl_decl, span)
                    }
                    Decl::TypeAlias { name, target } => {
                        let target_type = self.parse_type(target);
                        let alias_type = WCType::Named(name.clone());
                        self.ctx.insert(name.clone(), TypeScheme::new(target_type));
                        Ok(Some((name.clone(), alias_type)))
                    }
                    Decl::Use { alias, .. } => {
                        // Use declarations are resolved at module level
                        // For now, just return unit type
                        Ok(None)
                    }
                    Decl::Import { module, alias, .. } => {
                        // Import declarations are resolved at module level
                        let imported_name = alias.as_ref().unwrap_or(module);
                        Ok(Some((imported_name.clone(), WCType::Named(imported_name.clone()))))
                    }
                    Decl::Module { name, body, .. } => {
                        self.check_module(&Decl::Module { name: name.clone(), body: body.clone(), visibility: String::new() }, span)
                    }
                    Decl::Server { routes } => {
                        // Server declarations define routes, return unit for now
                        for route in routes {
                            self.check_block(&route.body, span.line)?;
                        }
                        Ok(Some((format!("Server"), WCType::Unit)))
                    }
                    Decl::Component { name, body, .. } => {
                        // Component declarations are UI elements
                        self.check_block(body, span.line)?;
                        Ok(Some((name.clone(), WCType::Named(name.clone()))))
                    }
                    Decl::Macro { name, .. } => {
                        // Macro declarations don't have runtime type checking
                        Ok(Some((name.clone(), WCType::Named("Macro".to_string()))))
                    }
                    Decl::Capability { .. } => {
                        // Capability declarations are metadata only
                        Ok(None)
                    }
                }
            }
            BlockItem::Stmt(stmt) => {
                self.check_stmt(stmt, span)?;
                Ok(None)
            }
            BlockItem::Expr(expr) => {
                self.infer_expr(expr, span)?;
                Ok(None)
            }
        }
    }

    /// Check an impl block
    fn check_impl(&mut self, impl_decl: &ImplDecl, span: Span) -> TypeResult<Option<(String, WCType)>> {
        // Check where clause constraints
        if !impl_decl.constraints.is_empty() {
            self.check_where_clause(&impl_decl.constraints, span.clone())?;
        }

        // Register the impl in trait context
        let mut methods = HashMap::new();
        for method in &impl_decl.methods {
            if let Some(name) = &method.name {
                let method_type = self.infer_func_type(method);
                methods.insert(name.clone(), method_type);
            }
        }

        let impl_block = TraitImpl {
            trait_name: impl_decl.trait_name.clone().unwrap_or_default(),
            type_name: impl_decl.target_type.clone(),
            methods,
        };

        if let Some(trait_name) = &impl_decl.trait_name {
            self.ctx.trait_ctx.register_impl(&impl_block);
        }

        // Check each method
        for method in &impl_decl.methods {
            let _ = self.check_func(method, span.clone())?;
        }

        Ok(Some((format!("impl_{}", impl_decl.target_type), WCType::Unit)))
    }

    /// Check a module declaration
    fn check_module(&mut self, module_decl: &Decl, span: Span) -> TypeResult<Option<(String, WCType)>> {
        // Module declarations contain nested declarations
        if let Decl::Module { name, body, .. } = module_decl {
            for decl_node in body {
                self.check_decl(&BlockItem::Decl(decl_node.node.clone()), span.clone())?;
            }
            Ok(Some((name.clone(), WCType::Named(format!("module_{}", name)))))
        } else {
            Ok(None)
        }
    }

    fn infer_func_type(&mut self, f: &FuncDecl) -> WCType {
        let params: Vec<WCType> = f.params.iter().map(|p| {
            p.type_ann.as_ref()
                .map(|t| self.parse_type(t))
                .unwrap_or_else(|| self.ctx.fresh_var())
        }).collect();
        let ret = f.return_type.as_ref()
            .map(|t| self.parse_type(t))
            .unwrap_or(WCType::Unit);
        WCType::Fn { params, ret: Box::new(ret) }
    }

    fn check_func(&mut self, f: &FuncDecl, span: Span) -> TypeResult<WCType> {
        let prev_ret = self.ctx.expected_ret.take();

        let mut param_types = Vec::new();
        for p in &f.params {
            let type_ = p.type_ann.as_ref()
                .map(|t| self.parse_type(t))
                .unwrap_or_else(|| self.ctx.fresh_var());
            param_types.push(type_.clone());
            self.ctx.insert(p.name.clone(), TypeScheme::new(type_));
        }

        let ret_type = f.return_type.as_ref()
            .map(|t| self.parse_type(t))
            .unwrap_or(WCType::Unit);

        self.ctx.expected_ret = Some(ret_type.clone());
        self.check_block(&f.body, span.line)?;

        self.ctx.expected_ret = prev_ret;
        Ok(WCType::Fn { params: param_types, ret: Box::new(ret_type) })
    }

    fn check_stmt(&mut self, stmt: &Stmt, span: Span) -> TypeResult<()> {
        match stmt {
            Stmt::VarDecl { name, value, type_ann, .. } => {
                let inferred = self.infer_expr(value, span.clone())?;
                let declared = type_ann.as_ref()
                    .map(|t| self.parse_type(t))
                    .unwrap_or_else(|| inferred.clone());
                if let Err(e) = unify_with(&inferred, &declared, &mut self.ctx.subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: format!("type mismatch: {}", e),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
                let applied = self.ctx.apply(&declared);
                self.ctx.insert(name.clone(), TypeScheme::new(applied));
            }
            Stmt::ConstDecl { name, value } => {
                let type_ = self.infer_expr(value, span)?;
                self.ctx.insert(name.clone(), TypeScheme::new(type_));
            }
            Stmt::ExprStmt(expr) => { self.infer_expr(expr, span)?; }
            Stmt::If { cond, then_branch, else_branch } => {
                let cond_type = self.infer_expr(cond, span.clone())?;
                if let Err(e) = unify_with(&cond_type, &WCType::Bool, &mut self.ctx.subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: "condition must be bool".to_string(),
                        hint: Some("if/else conditions require a boolean expression".to_string()),
                        suggestions: Vec::new(),
                    });
                }
                self.check_block(then_branch, span.line)?;
                if let Some(els) = else_branch {
                    self.check_block(els, span.line)?;
                }
            }
            Stmt::While { cond, body } => {
                let cond_type = self.infer_expr(cond, span.clone())?;
                if let Err(e) = unify_with(&cond_type, &WCType::Bool, &mut self.ctx.subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: "condition must be bool".to_string(),
                        hint: Some("while conditions require a boolean expression".to_string()),
                        suggestions: Vec::new(),
                    });
                }
                self.check_block(body, span.line)?;
            }
            Stmt::ForIn { var_name, iterable, body } => {
                let iter_type = self.infer_expr(iterable, span.clone())?;
                let elem_type = self.infer_element_type(&iter_type)?;
                self.ctx.insert(var_name.clone(), TypeScheme::new(elem_type));
                self.check_block(body, span.line)?;
            }
            Stmt::Return(val) => {
                if let Some(expr) = val {
                    let ret_type = self.infer_expr(expr, span.clone())?;
                    if let Some(expected) = &self.ctx.expected_ret {
                        if let Err(e) = unify_with(&ret_type, expected, &mut self.ctx.subst) {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::InvalidReturn { expected: expected.clone(), found: ret_type },
                                location: span,
                                message: format!("return type mismatch: {}", e),
                                hint: None,
                                suggestions: Vec::new(),
                            });
                        }
                    }
                }
            }
            Stmt::Throw(expr) => { self.infer_expr(expr, span)?; }
            Stmt::TryCatch { try_block, catch_param, catch_block, .. } => {
                self.check_block(try_block, span.line)?;
                if let (Some(param), Some(cblock)) = (catch_param, catch_block) {
                    let ex_type = param.type_ann.as_ref()
                        .map(|t| self.parse_type(t))
                        .unwrap_or_else(|| self.ctx.fresh_var());
                    self.ctx.insert(param.name.clone(), TypeScheme::new(ex_type));
                    self.check_block(cblock, span.line)?;
                }
            }
            Stmt::UnsafeBlock(body) | Stmt::Defer(body) => {
                self.check_block(body, span.line)?;
            }
            Stmt::Signal { name, initial_value } => {
                let val_type = self.infer_expr(initial_value, span)?;
                self.ctx.insert(name.clone(), TypeScheme::new(val_type));
            }
            Stmt::Effect { body, .. } => {
                self.check_block(body, span.line)?;
            }
        }
        Ok(())
    }

    fn check_block(&mut self, block: &Block, line: usize) -> TypeResult<()> {
        for node in &block.statements {
            let span = Span { line: node.span.line, column: node.span.column };
            match &node.node {
                BlockItem::Decl(decl) => {
                    if let Decl::Func(f) = decl {
                        if let Some(name) = &f.name {
                            let type_ = self.check_func(f, span)?;
                            self.ctx.insert(name.clone(), self.ctx.generalize(&type_));
                        }
                    } else {
                        self.check_decl(&node.node, span)?;
                    }
                }
                BlockItem::Stmt(stmt) => self.check_stmt(stmt, span)?,
                BlockItem::Expr(expr) => { self.infer_expr(expr, span)?; }
            }
        }
        Ok(())
    }

    fn infer_element_type(&mut self, iter_type: &WCType) -> TypeResult<WCType> {
        let applied = self.ctx.apply(iter_type);
        match &applied {
            WCType::Array(elem, _) => Ok(*elem.clone()),
            WCType::Slice(elem) => Ok(*elem.clone()),
            WCType::String => Ok(WCType::Char),
            WCType::App(name, args) if name == "Iterator" || name == "IntoIterator" => {
                Ok(args.first().cloned().unwrap_or_else(|| self.ctx.fresh_var()))
            }
            WCType::App(name, args) if name == "Range" || name == "RangeInclusive" || name == "RangeFrom" => {
                Ok(args.first().cloned().unwrap_or_else(|| self.ctx.fresh_var()))
            }
            WCType::Var(_) | WCType::Unknown => Ok(self.ctx.fresh_var()),
            _ => {
                self.errors.push(TypeError {
                    kind: TypeErrorKind::NotIndexable(applied.clone()),
                    location: Span { line: 0, column: 0 },
                    message: format!("type `{}` is not iterable", applied.name()),
                    hint: Some("implement the `IntoIterator` trait".to_string()),
                    suggestions: vec!["consider adding `impl IntoIterator for {}`".to_string()],
                });
                Ok(self.ctx.fresh_var())
            }
        }
    }

    fn infer_expr(&mut self, expr: &Expr, span: Span) -> TypeResult<WCType> {
        match expr {
            Expr::Literal(lit) => Ok(self.infer_literal(lit)),
            Expr::Identifier(name) => {
                match self.ctx.lookup(name) {
                    Some(scheme) => {
                        let counter_ptr = &mut self.ctx.var_counter as *mut usize;
                        let instantiated = scheme.instantiate(|| unsafe {
                            let c = *counter_ptr;
                            *counter_ptr = c + 1;
                            WCType::Var(TypeVarId(c))
                        });
                        Ok(instantiated)
                    }
                    None => {
                        let available: Vec<String> = self.ctx.env.keys().cloned().collect();
                        self.errors.push(TypeError::undefined_var(name, &available, span));
                        Ok(WCType::Unknown)
                    }
                }
            }
            Expr::BinaryOp(left, op, right) => self.infer_binary_op(left, op, right, span),
            Expr::UnaryOp(op, operand) => self.infer_unary_op(operand, op, span),
            Expr::Assignment(left, _, right) => {
                let right_type = self.infer_expr(right, span)?;
                Ok(WCType::Unit)
            }
            Expr::Call { callee, args, type_args: _ } => {
                self.infer_call(callee, args, span)
            }
            Expr::MemberAccess { obj, member, .. } => {
                let obj_type = self.infer_expr(obj, span)?;
                self.infer_member_access(&obj_type, member, span)
            }
            Expr::IndexAccess { obj, index } => {
                let obj_type = self.infer_expr(obj, span)?;
                self.infer_expr(index, span)?;
                self.infer_index(&obj_type, span)
            }
            Expr::Ternary { cond, then_expr, else_expr } => {
                let cond_type = self.infer_expr(cond, span)?;
                if let Err(e) = unify_with(&cond_type, &WCType::Bool, &mut self.ctx.subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: "condition must be bool".to_string(),
                        hint: Some("ternary condition requires a boolean expression".to_string()),
                        suggestions: Vec::new(),
                    });
                }
                let then_type = self.infer_expr(then_expr, span)?;
                let else_type = self.infer_expr(else_expr, span)?;
                let mut subst = self.ctx.subst.clone();
                if let Err(e) = unify_with(&then_type, &else_type, &mut subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: format!("ternary branches have incompatible types: {}", e),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
                self.ctx.merge_subst(subst);
                Ok(self.ctx.apply(&then_type))
            }
            Expr::Elvis { expr, fallback } => {
                let _expr_type = self.infer_expr(expr, span)?;
                self.infer_expr(fallback, span)
            }
            Expr::Range { start, end, .. } => {
                let start_type = self.infer_expr(start, span)?;
                let _end_type = self.infer_expr(end, span)?;
                Ok(WCType::App("Range".to_string(), vec![start_type]))
            }
            Expr::Lambda { params, body } => {
                let param_types: Vec<WCType> = params.iter().map(|p| {
                    p.type_ann.as_ref()
                        .map(|t| self.parse_type(t))
                        .unwrap_or_else(|| self.ctx.fresh_var())
                }).collect();
                for (p, t) in params.iter().zip(param_types.iter()) {
                    self.ctx.insert(p.name.clone(), TypeScheme::new(t.clone()));
                }
                let body_type = match body.as_ref() {
                    ExprOrBlock::Expr(e) => self.infer_expr(e, span)?,
                    ExprOrBlock::Block(b) => {
                        self.check_block(b, span.line)?;
                        WCType::Unit
                    }
                };
                Ok(WCType::Fn { params: param_types, ret: Box::new(body_type) })
            }
            Expr::Match { target, arms } => {
                let target_type = self.infer_expr(target, span)?;
                let mut result_type = self.ctx.fresh_var();
                for arm in arms {
                    let arm_type = self.infer_match_arm(arm, &target_type, span.clone())?;
                    if let Err(e) = unify_with(&result_type, &arm_type, &mut self.ctx.subst) {
                        self.errors.push(TypeError {
                            kind: TypeErrorKind::Unification(e.clone()),
                            location: span,
                            message: format!("match arms have incompatible types: {}", e),
                            hint: None,
                            suggestions: Vec::new(),
                        });
                    }
                    result_type = self.ctx.apply(&result_type);
                }
                // Check exhaustiveness
                let _ = self.check_exhaustive(&target_type, arms, span);
                Ok(result_type)
            }
            Expr::Borrow { target, mutable } => {
                let target_type = self.infer_expr(target, span)?;
                if *mutable {
                    Ok(WCType::MutRef(Box::new(target_type)))
                } else {
                    Ok(WCType::Ref(Box::new(target_type)))
                }
            }
            Expr::Move(target) | Expr::Drop(target) => self.infer_expr(target, span),
            Expr::ForceUnwrap(inner) => self.infer_expr(inner, span),
            Expr::Await(inner) => {
                let inner_type = self.infer_expr(inner, span)?;
                if let WCType::Async(t) = &inner_type {
                    Ok(*t.clone())
                } else {
                    Ok(inner_type)
                }
            }
            Expr::AddressOf(inner) => {
                let inner_type = self.infer_expr(inner, span)?;
                Ok(WCType::Ref(Box::new(inner_type)))
            }
            Expr::StructLiteral { name, fields } => {
                if let Some(def) = self.ctx.structs.get(name) {
                    let mut all_fields: Vec<String> = def.fields.iter().map(|(n, _)| n.clone()).collect();
                    for (fname, _) in fields {
                        if !def.fields.iter().any(|(n, _)| n == fname) {
                            self.errors.push(TypeError::field_not_found(name, fname, &all_fields, span));
                        }
                    }
                    Ok(WCType::Named(name.clone()))
                } else {
                    let available: Vec<String> = self.ctx.structs.keys().cloned().collect();
                    self.errors.push(TypeError::undefined_type(name, &available, span));
                    Ok(WCType::Unknown)
                }
            }
            Expr::New { type_name, .. } => Ok(self.parse_type(type_name)),
            Expr::TensorLiteral(_) => Ok(WCType::Tensor(vec![])),
            Expr::HtmlLiteral { .. } => Ok(WCType::Named("Element".to_string())),
            Expr::Spawn(body) => {
                self.check_block(body, span.line)?;
                Ok(WCType::Named("Task".to_string()))
            }
            Expr::Scope(body) => {
                self.check_block(body, span.line)?;
                Ok(WCType::Unit)
            }
            Expr::ArraySlice { obj, .. } => {
                let obj_type = self.infer_expr(obj, span)?;
                if let WCType::Slice(elem) = &obj_type {
                    Ok(WCType::Slice(elem.clone()))
                } else {
                    Ok(WCType::Slice(Box::new(self.ctx.fresh_var())))
                }
            }
            Expr::GenericInstantiation { target, type_args } => {
                let target_type = self.infer_expr(target, span)?;
                let parsed_args: Vec<WCType> = type_args.iter().map(|t| self.parse_type(t)).collect();
                Ok(WCType::App(target_type.name(), parsed_args))
            }
            Expr::Typeof(inner) => {
                let _inner_type = self.infer_expr(inner, span)?;
                Ok(WCType::Named("Type".to_string()))
            }
            Expr::Comptime(inner) => self.infer_expr(inner, span),
            Expr::PointerDereference(inner) => {
                let inner_type = self.infer_expr(inner, span)?;
                if let WCType::Ptr(t) = &inner_type {
                    Ok(*t.clone())
                } else {
                    Ok(self.ctx.fresh_var())
                }
            }
            Expr::Sandbox { body, .. } => {
                self.check_block(body, span.line)?;
                Ok(WCType::Unit)
            }
        }
    }

    fn infer_literal(&mut self, lit: &Lit) -> WCType {
        match lit {
            Lit::Int(_) => WCType::Int(64),
            Lit::Float(_) => WCType::Float(f64::NAN),
            Lit::String(_) => WCType::String,
            Lit::Bool(_) => WCType::Bool,
            Lit::Null => WCType::Named("Null".to_string()),
            Lit::Array(items) => {
                let mut dummy_tc = TypeChecker::new();
                let elem_type = items.first()
                    .map(|i| dummy_tc.infer_expr(i, Span { line: 0, column: 0 }).unwrap_or(WCType::Var(TypeVarId(0))))
                    .unwrap_or(WCType::Var(TypeVarId(0)));
                WCType::Array(Box::new(elem_type), items.len())
            }
            Lit::Map(_) => WCType::Named("Map".to_string()),
        }
    }

    fn infer_binary_op(&mut self, left: &Expr, op: &str, right: &Expr, span: Span) -> TypeResult<WCType> {
        let left_type = self.infer_expr(left, span.clone())?;
        let right_type = self.infer_expr(right, span.clone())?;

        let result = match op {
            "+" | "-" | "*" | "/" | "%" | "**" | "<<" | ">>" | "&" | "|" | "^" => {
                let mut subst = self.ctx.subst.clone();
                if let Err(e) = unify_with(&left_type, &right_type, &mut subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: format!("cannot apply `{}` to `{}` and `{}`", op, left_type.name(), right_type.name()),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                    return Ok(self.ctx.fresh_var());
                }
                self.ctx.merge_subst(subst);
                self.ctx.apply(&left_type)
            }
            "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                let mut subst = self.ctx.subst.clone();
                let _ = unify_with(&left_type, &right_type, &mut subst);
                self.ctx.merge_subst(subst);
                WCType::Bool
            }
            "&&" | "||" => {
                let mut subst = self.ctx.subst.clone();
                let _ = unify_with(&left_type, &WCType::Bool, &mut subst);
                let _ = unify_with(&right_type, &WCType::Bool, &mut subst);
                self.ctx.merge_subst(subst);
                WCType::Bool
            }
            "++" => WCType::String,
            "|>" => right_type,
            _ => self.ctx.fresh_var(),
        };
        Ok(result)
    }

    fn infer_unary_op(&mut self, operand: &Expr, op: &str, span: Span) -> TypeResult<WCType> {
        let operand_type = self.infer_expr(operand, span.clone())?;
        match op {
            "-" => Ok(operand_type),
            "!" => {
                let mut subst = self.ctx.subst.clone();
                if let Err(e) = unify_with(&operand_type, &WCType::Bool, &mut subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: format!("operand of `!` must be bool, found `{}`", operand_type.name()),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
                self.ctx.merge_subst(subst);
                Ok(WCType::Bool)
            }
            _ => Ok(self.ctx.fresh_var()),
        }
    }

    fn infer_call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> TypeResult<WCType> {
        let callee_type = self.infer_expr(callee, span.clone())?;
        let arg_types: Vec<WCType> = args.iter()
            .map(|a| self.infer_expr(a, span.clone()))
            .collect::<TypeResult<Vec<_>>>()?;

        match &callee_type {
            WCType::Fn { params, ret } => {
                if params.len() != arg_types.len() {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::ArityMismatch { expected: params.len(), found: arg_types.len() },
                        location: span,
                        message: format!("function expects {} arguments but {} were provided", params.len(), arg_types.len()),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
                let mut subst = self.ctx.subst.clone();
                for (arg_t, param_t) in arg_types.iter().zip(params.iter()) {
                    if let Err(e) = unify_with(arg_t, param_t, &mut subst) {
                        self.errors.push(TypeError {
                            kind: TypeErrorKind::Unification(e.clone()),
                            location: span,
                            message: format!("argument type mismatch: {}", e),
                            hint: None,
                            suggestions: Vec::new(),
                        });
                    }
                }
                self.ctx.merge_subst(subst);
                Ok(self.ctx.apply(ret))
            }
            WCType::Var(_) => {
                let ret_type = self.ctx.fresh_var();
                let fn_type = WCType::Fn {
                    params: arg_types,
                    ret: Box::new(ret_type.clone()),
                };
                let mut subst = self.ctx.subst.clone();
                if let Err(e) = unify_with(&callee_type, &fn_type, &mut subst) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::Unification(e.clone()),
                        location: span,
                        message: format!("cannot call: {}", e),
                        hint: None,
                        suggestions: Vec::new(),
                    });
                }
                self.ctx.merge_subst(subst);
                Ok(ret_type)
            }
            _ => {
                let callee_name = callee_type.name();
                self.errors.push(TypeError {
                    kind: TypeErrorKind::NotCallable(callee_type),
                    location: span,
                    message: format!("value of type `{}` is not callable", callee_name),
                    hint: None,
                    suggestions: Vec::new(),
                });
                Ok(self.ctx.fresh_var())
            }
        }
    }

    fn infer_member_access(&mut self, obj_type: &WCType, member: &str, span: Span) -> TypeResult<WCType> {
        let applied = self.ctx.apply(obj_type);

        if let WCType::Named(name) = &applied {
            if let Some(def) = self.ctx.structs.get(name) {
                let fields: Vec<String> = def.fields.iter().map(|(n, _)| n.clone()).collect();
                if let Some((_, field_type)) = def.fields.iter().find(|(n, _)| n == member) {
                    return Ok(field_type.clone());
                } else {
                    self.errors.push(TypeError::field_not_found(name, member, &fields, span));
                    return Ok(self.ctx.fresh_var());
                }
            }
        }

        if let WCType::Tuple(items) = &applied {
            if let Ok(idx) = member.parse::<usize>() {
                if let Some(t) = items.get(idx) {
                    return Ok(t.clone());
                }
            }
        }

        let applied_name = applied.name();
        self.errors.push(TypeError {
            kind: TypeErrorKind::FieldNotFound { type_: applied_name.clone(), field: member.to_string() },
            location: span,
            message: format!("type `{}` has no field `{}`", applied_name, member),
            hint: None,
            suggestions: Vec::new(),
        });
        Ok(self.ctx.fresh_var())
    }

    fn infer_index(&mut self, obj_type: &WCType, span: Span) -> TypeResult<WCType> {
        let applied = self.ctx.apply(obj_type);
        match &applied {
            WCType::Array(elem, _) => Ok(*elem.clone()),
            WCType::Slice(elem) => Ok(*elem.clone()),
            WCType::Tuple(items) => {
                Ok(items.first().cloned().unwrap_or(WCType::Never))
            }
            WCType::String => Ok(WCType::Char),
            WCType::Var(_) => Ok(self.ctx.fresh_var()),
            _ => {
                self.errors.push(TypeError {
                    kind: TypeErrorKind::NotIndexable(applied.clone()),
                    location: span,
                    message: format!("type `{}` does not support indexing", applied.name()),
                    hint: None,
                    suggestions: Vec::new(),
                });
                Ok(self.ctx.fresh_var())
            }
        }
    }

    fn infer_match_arm(&mut self, arm: &MatchArm, target_type: &WCType, span: Span) -> TypeResult<WCType> {
        match &arm.body {
            ExprOrBlock::Expr(e) => self.infer_expr(e, span),
            ExprOrBlock::Block(b) => {
                self.check_block(b, span.line)?;
                Ok(WCType::Unit)
            }
        }
    }

    pub fn parse_type(&mut self, type_str: &str) -> WCType {
        let type_str = type_str.trim();
        if type_str.starts_with("&mut ") {
            let inner = self.parse_type(&type_str[5..]);
            return WCType::MutRef(Box::new(inner));
        }
        if type_str.starts_with('&') {
            let inner = self.parse_type(&type_str[1..]);
            return WCType::Ref(Box::new(inner));
        }
        if let Some(bracket_pos) = type_str.find('[') {
            if type_str.contains("; ") && type_str.ends_with(']') {
                let inner_start = bracket_pos + 1;
                let semi_pos = type_str.find("; ").unwrap();
                let size_start = semi_pos + 2;
                let inner = self.parse_type(&type_str[inner_start..semi_pos]);
                let size = type_str[size_start..type_str.len() - 1].trim().parse::<usize>().unwrap_or(0);
                let prefix = &type_str[..bracket_pos];
                return WCType::App(prefix.to_string(), vec![inner, WCType::Int(size as i32)]);
            } else if type_str.ends_with(']') {
                let inner = self.parse_type(&type_str[bracket_pos + 1..type_str.len() - 1]);
                return WCType::Slice(Box::new(inner));
            }
        }
        if let Some(bracket_pos) = type_str.find('<') {
            let name = type_str[..bracket_pos].to_string();
            let mut depth = 0;
            let mut args = Vec::new();
            let mut current = String::new();
            for ch in type_str[bracket_pos + 1..type_str.len() - 1].chars() {
                match ch {
                    '<' => { depth += 1; current.push(ch); }
                    '>' => { depth -= 1; current.push(ch); }
                    ',' if depth == 0 => { args.push(self.parse_type(&current)); current.clear(); }
                    _ => current.push(ch),
                }
            }
            if !current.is_empty() { args.push(self.parse_type(&current)); }
            return WCType::App(name, args);
        }
        if type_str.starts_with('(') && type_str.ends_with(')') {
            let mut items = Vec::new();
            let mut depth = 0;
            let mut current = String::new();
            for ch in type_str[1..type_str.len() - 1].trim().chars() {
                match ch {
                    '(' | '<' | '[' => { depth += 1; current.push(ch); }
                    ')' | '>' | ']' => { depth -= 1; current.push(ch); }
                    ',' if depth == 0 => { items.push(self.parse_type(&current)); current.clear(); }
                    _ => current.push(ch),
                }
            }
            if !current.trim().is_empty() { items.push(self.parse_type(&current)); }
            return WCType::Tuple(items);
        }
        match type_str {
            "i8" => WCType::Int(8),
            "i16" => WCType::Int(16),
            "i32" => WCType::Int(32),
            "i64" => WCType::Int(64),
            "i128" => WCType::Int(128),
            "f32" => WCType::Float(f32::NAN.into()),
            "f64" | "float" | "Double" => WCType::Float(f64::NAN),
            "bool" | "boolean" => WCType::Bool,
            "char" => WCType::Char,
            "String" | "string" => WCType::String,
            "()" | "unit" => WCType::Unit,
            "Never" | "!" | "bottom" => WCType::Never,
            "Tensor" | "tensor" => WCType::Tensor(vec![]),
            _ => WCType::Named(type_str.to_string()),
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_span(line: usize) -> Span {
        Span { line, column: 1 }
    }

    #[test]
    fn test_unify_primitives() {
        let result = unify(&WCType::Int(32), &WCType::Int(32));
        assert!(result.is_ok());
    }

    #[test]
    fn test_unify_type_variable() {
        let mut ctx = TypeContext::new();
        let var = ctx.fresh_var();
        let result = unify_with(&var, &WCType::Int(32), &mut ctx.subst);
        assert!(result.is_ok());
        let applied = ctx.apply(&var);
        assert!(matches!(applied, WCType::Int(32)));
    }

    #[test]
    fn test_occurs_check() {
        let mut ctx = TypeContext::new();
        let var = ctx.fresh_var();
        let recursive = WCType::Fn {
            params: vec![],
            ret: Box::new(var.clone()),
        };
        let result = unify_with(&var, &recursive, &mut ctx.subst);
        assert!(matches!(result, Err(UnificationError::OccursCheck { .. })));
    }

    #[test]
    fn test_parse_basic_types() {
        let mut tc = TypeChecker::new();
        assert!(matches!(tc.parse_type("i32"), WCType::Int(32)));
        assert!(matches!(tc.parse_type("f64"), WCType::Float(_)));
        assert!(matches!(tc.parse_type("bool"), WCType::Bool));
    }

    #[test]
    fn test_parse_generic_types() {
        let mut tc = TypeChecker::new();
        let t = tc.parse_type("Vec<T>");
        if let WCType::App(name, args) = t {
            assert_eq!(name, "Vec");
            assert_eq!(args.len(), 1);
        } else { panic!("expected App type"); }
    }

    #[test]
    fn test_type_name() {
        assert_eq!(WCType::int().name(), "i32");
        assert_eq!(WCType::float().name(), "f64");
        assert_eq!(WCType::bool().name(), "bool");
        assert_eq!(WCType::string().name(), "String");
        assert_eq!(WCType::Named("MyType".to_string()).name(), "MyType");
    }

    #[test]
    fn test_int_to_float_coercion() {
        let mut ctx = TypeContext::new();
        let result = unify_with(&WCType::Int(64), &WCType::Float(f64::NAN), &mut ctx.subst);
        assert!(result.is_ok());
    }

    #[test]
    fn test_int_widening() {
        let mut ctx = TypeContext::new();
        // i8 <: i16 (widening)
        let result = unify_with(&WCType::Int(8), &WCType::Int(16), &mut ctx.subst);
        assert!(result.is_ok());
    }

    #[test]
    fn test_ref_subtyping() {
        let result = is_subtype(&WCType::Ref(Box::new(WCType::Int(32))), &WCType::Ref(Box::new(WCType::Int(32))));
        assert!(result);
    }

    #[test]
    fn test_trait_context() {
        let mut trait_ctx = TraitContext::new();
        
        // Register an implementation
        let impl_block = TraitImpl {
            trait_name: "Clone".to_string(),
            type_name: "MyStruct".to_string(),
            methods: HashMap::new(),
        };
        trait_ctx.register_impl(&impl_block);
        
        // Check satisfaction
        assert!(trait_ctx.satisfies_trait("MyStruct", "Clone"));
        assert!(!trait_ctx.satisfies_trait("OtherStruct", "Clone"));
    }

    #[test]
    fn test_associated_types() {
        let mut trait_ctx = TraitContext::new();
        
        trait_ctx.register_associated_type("Vec", "Iterator", "Item", WCType::Int(32));
        
        let item_type = trait_ctx.get_associated_type("Vec", "Iterator", "Item");
        assert!(item_type.is_some());
    }

    #[test]
    fn test_pattern_exhaustiveness() {
        // Wildcard pattern should be exhaustive
        let ps = PatternSet::from_pattern(&Pattern::Wildcard);
        assert!(ps.is_exhaustive());
        
        // Single literal should not be exhaustive
        let ps = PatternSet::from_pattern(&Pattern::Literal(Lit::Int(1)));
        assert!(!ps.is_exhaustive());
    }

    #[test]
    fn test_error_suggestions() {
        let available = vec!["foo".to_string(), "bar".to_string(), "baz".to_string()];
        
        // Test Levenshtein-based suggestions
        let suggestions = TypeError::suggest_similar("fooo", &available);
        assert!(!suggestions.is_empty());
        assert!(suggestions.contains(&"foo".to_string()));
    }

    #[test]
    fn test_hr_type() {
        let hr = HRType::new(WCType::Fn {
            params: vec![WCType::WithLifetime("'a".to_string(), Box::new(WCType::Ref(Box::new(WCType::Var(TypeVarId(0))))))],
            ret: Box::new(WCType::Var(TypeVarId(0))),
        });
        
        let counter = std::cell::Cell::new(0);
        let result = hr.for_all(|_| {
            counter.set(counter.get() + 1);
            WCType::Int(32)
        });
        
        // Should have instantiated the lifetime
        assert!(counter.get() > 0);
    }

    #[test]
    fn test_where_constraint() {
        let mut tc = TypeChecker::new();
        tc.ctx.add_where_constraint(WhereConstraint {
            type_: WCType::Var(TypeVarId(0)),
            bounds: vec![
                TraitBound {
                    trait_name: "Clone".to_string(),
                    type_params: vec![],
                    associated_types: HashMap::new(),
                }
            ],
        });
        
        let constraints = tc.ctx.get_where_constraints(&TypeVarId(0));
        assert!(!constraints.is_empty());
    }

    #[test]
    fn test_bidirectional_check_infer_mode() {
        let mode = TypeMode::Infer;
        assert!(!mode.is_check());
        assert!(mode.expected_type().is_none());
    }

    #[test]
    fn test_bidirectional_check_mode() {
        let expected = WCType::Int(32);
        let mode = TypeMode::Check(expected.clone());
        assert!(mode.is_check());
        assert_eq!(mode.expected_type(), Some(&expected));
    }
}
