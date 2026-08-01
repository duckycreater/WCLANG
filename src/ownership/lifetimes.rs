//! Lifetime analysis for WClang borrow checker.
//! Tracks lifetimes of variables and references to enforce the Law of Lifetime Bounds.

use std::collections::HashMap;

/// Represents the lifetime of a value or reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Lifetime {
    /// `'static` lifetime - lives for the entire program duration
    Static,
    /// Named scope lifetime - tied to a specific lexical scope
    Scope(String),
    /// Region-based lifetime - identified by a unique region ID
    Region(usize),
    /// Anonymous lifetime - inferred from context
    Anonymous,
}

impl Lifetime {
    /// Returns true if this lifetime outlives the other lifetime.
    pub fn outlives(&self, other: &Lifetime) -> bool {
        match (self, other) {
            // Static outlives everything
            (Lifetime::Static, _) => true,
            // Nothing outlives static except static itself
            (_, Lifetime::Static) => false,
            // Same scope/region outlives each other
            (Lifetime::Scope(a), Lifetime::Scope(b)) => a == b,
            (Lifetime::Region(a), Lifetime::Region(b)) => a == b,
            // Anonymous lifetimes are conservatively assumed to be equal
            (Lifetime::Anonymous, _) | (_, Lifetime::Anonymous) => true,
            // Different scopes/regions don't outlive each other
            _ => false,
        }
    }

    /// Computes the minimum (shortest) lifetime between two lifetimes.
    pub fn minimum(&self, other: &Lifetime) -> Lifetime {
        match (self, other) {
            // If either is static, the minimum is the other
            (Lifetime::Static, l) | (l, Lifetime::Static) => l.clone(),
            // Anonymous is the most restrictive
            (Lifetime::Anonymous, _) | (_, Lifetime::Anonymous) => Lifetime::Anonymous,
            // Same lifetimes
            _ if self == other => self.clone(),
            // Different named lifetimes - return anonymous as conservative estimate
            _ => Lifetime::Anonymous,
        }
    }

    /// Returns a human-readable name for the lifetime.
    pub fn name(&self) -> String {
        match self {
            Lifetime::Static => "'static".to_string(),
            Lifetime::Scope(s) => format!("'{}", s),
            Lifetime::Region(id) => format!("'region{}", id),
            Lifetime::Anonymous => "'_".to_string(),
        }
    }
}

/// Tracks lifetimes of variables during borrow checking.
#[derive(Debug, Default)]
pub struct LifetimeTracker {
    /// Map from variable name to its lifetime
    lifetimes: HashMap<String, Lifetime>,
    /// Counter for generating unique region IDs
    next_region: usize,
    /// Stack of active scope names
    scope_stack: Vec<String>,
}

impl LifetimeTracker {
    pub fn new() -> Self {
        LifetimeTracker {
            lifetimes: HashMap::new(),
            next_region: 0,
            scope_stack: vec!["root".to_string()],
        }
    }

    /// Push a new named scope.
    pub fn push_scope(&mut self, name: &str) {
        self.scope_stack.push(name.to_string());
    }

    /// Pop the current scope.
    pub fn pop_scope(&mut self) {
        if self.scope_stack.len() > 1 {
            self.scope_stack.pop();
        }
    }

    /// Get the current scope name.
    pub fn current_scope(&self) -> String {
        self.scope_stack
            .last()
            .cloned()
            .unwrap_or_else(|| "root".to_string())
    }

    /// Generate a new unique region ID.
    pub fn new_region(&mut self) -> usize {
        let region = self.next_region;
        self.next_region += 1;
        region
    }

    /// Declare a variable with its lifetime.
    pub fn declare(&mut self, name: &str, lifetime: Lifetime) {
        self.lifetimes.insert(name.to_string(), lifetime);
    }

    /// Get the lifetime of a variable.
    pub fn get(&self, name: &str) -> Option<&Lifetime> {
        self.lifetimes.get(name)
    }

    /// Set or update a variable's lifetime.
    pub fn set(&mut self, name: &str, lifetime: Lifetime) {
        self.lifetimes.insert(name.to_string(), lifetime);
    }

    /// Infer the lifetime of an expression based on its components.
    /// Returns the minimum (shortest) lifetime among the components.
    pub fn infer_lifetime(&self, expr_lifetimes: &[&Lifetime]) -> Lifetime {
        if expr_lifetimes.is_empty() {
            return Lifetime::Anonymous;
        }

        let mut min = expr_lifetimes[0].clone();
        for lt in expr_lifetimes.iter().skip(1) {
            min = min.minimum(lt);
            // Early exit if we hit anonymous (most restrictive)
            if matches!(min, Lifetime::Anonymous) {
                break;
            }
        }
        min
    }

    /// Check that a borrow's lifetime doesn't outlive the owner's lifetime.
    /// This enforces the Law of Lifetime Bounds: borrows cannot outlive their owners.
    pub fn check_lifetime_bounds(
        &self,
        owner: &str,
        borrow_lifetime: &Lifetime,
    ) -> Result<(), LifetimeError> {
        if let Some(owner_lifetime) = self.get(owner) {
            // The borrow's lifetime must not outlive the owner's lifetime
            if borrow_lifetime.outlives(owner_lifetime)
                && !matches!(owner_lifetime, Lifetime::Static)
            {
                return Err(LifetimeError::BorrowOutlivesOwner {
                    borrow_lifetime: borrow_lifetime.name(),
                    owner_lifetime: owner_lifetime.name(),
                    owner: owner.to_string(),
                });
            }
        }
        Ok(())
    }

    /// Create a lifetime for a new scope.
    pub fn scope_lifetime(&self) -> Lifetime {
        Lifetime::Scope(self.current_scope())
    }

    /// Create a fresh anonymous lifetime.
    pub fn fresh_lifetime(&mut self) -> Lifetime {
        Lifetime::Region(self.new_region())
    }
}

/// Error type for lifetime violations.
#[derive(Debug, Clone)]
pub enum LifetimeError {
    BorrowOutlivesOwner {
        borrow_lifetime: String,
        owner_lifetime: String,
        owner: String,
    },
}

impl std::fmt::Display for LifetimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LifetimeError::BorrowOutlivesOwner { owner, .. } => write!(f, "{}", owner),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_static_outlives_everything() {
        let static_lt = Lifetime::Static;
        let scope_lt = Lifetime::Scope("foo".to_string());
        let anon_lt = Lifetime::Anonymous;

        assert!(static_lt.outlives(&scope_lt));
        assert!(static_lt.outlives(&anon_lt));
        assert!(static_lt.outlives(&Lifetime::Region(1)));
    }

    #[test]
    fn test_nothing_outlives_static() {
        let static_lt = Lifetime::Static;
        assert!(!Lifetime::Scope("foo".to_string()).outlives(&static_lt));
        assert!(!Lifetime::Anonymous.outlives(&static_lt));
    }

    #[test]
    fn test_minimum_lifetime() {
        let scope1 = Lifetime::Scope("a".to_string());
        let scope2 = Lifetime::Scope("b".to_string());

        assert_eq!(scope1.minimum(&scope2), Lifetime::Anonymous);
        assert_eq!(
            scope1.minimum(&Lifetime::Static),
            Lifetime::Scope("a".to_string())
        );
    }
}
