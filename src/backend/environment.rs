// src/backend/environment.rs
//! Variable environment with lexical scoping for the WClang interpreter.

use crate::backend::values::RuntimeVal;
use fnv::FnvHashMap;

/// Scoped variable environment with FxHashMap for O(1) average lookup.
/// Each scope is a FnvHashMap of name → RuntimeVal.
/// Uses a flat global scope for hot-path lookups.
pub struct Environment {
    scopes: Vec<FnvHashMap<String, RuntimeVal>>,
    deferred: Vec<Vec<crate::frontend::ast::Block>>,
    global_scope: FnvHashMap<String, RuntimeVal>,
}

impl Environment {
    pub fn new() -> Self {
        let global_scope = FnvHashMap::with_capacity_and_hasher(256, Default::default());
        Environment {
            scopes: vec![FnvHashMap::with_capacity_and_hasher(64, Default::default())],
            deferred: vec![Vec::new()],
            global_scope,
        }
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(FnvHashMap::with_capacity_and_hasher(32, Default::default()));
        self.deferred.push(Vec::new());
    }

    pub fn pop_scope(&mut self) -> Vec<crate::frontend::ast::Block> {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
        self.deferred.pop().unwrap_or_default().into_iter().rev().collect()
    }

    pub fn add_defer(&mut self, block: crate::frontend::ast::Block) {
        if let Some(defers) = self.deferred.last_mut() {
            defers.push(block);
        }
    }

    #[inline]
    pub fn define(&mut self, name: String, value: RuntimeVal) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        }
    }

    #[inline]
    pub fn get(&self, name: &str) -> Option<RuntimeVal> {
        // Fast path: check current scope first
        if let Some(scope) = self.scopes.last() {
            if let Some(val) = scope.get(name) {
                return Some(val.clone());
            }
        }
        // Check global scope
        self.global_scope.get(name).cloned()
    }

    #[inline]
    pub fn assign(&mut self, name: &str, value: RuntimeVal) -> Result<(), String> {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return Ok(());
            }
        }
        if self.global_scope.contains_key(name) {
            self.global_scope.insert(name.to_string(), value);
            return Ok(());
        }
        Err(format!("Undefined variable '{}'", name))
    }

    pub fn all(&self) -> impl Iterator<Item = (&String, &RuntimeVal)> {
        self.global_scope.iter()
    }
}
