//! Interior mutability support for WClang borrow checker.
//! Handles types that allow mutation through shared references: Rc, Arc, Cell, RefCell.

use std::collections::HashMap;

/// Represents a type with interior mutability semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InteriorMutabilityType {
    /// `Rc<T>` - Single-threaded reference counting
    Rc,
    /// `Arc<T>` - Multi-threaded atomic reference counting
    Arc,
    /// `Cell<T>` - For Copy types, provides set/get operations
    Cell,
    /// `RefCell<T>` - Dynamic borrow checking
    RefCell,
    /// `Mutex<T>` - Thread-safe interior mutability
    Mutex,
    /// `RwLock<T>` - Read-write lock
    RwLock,
}

impl InteriorMutabilityType {
    /// Check if this type has thread-safe interior mutability.
    pub fn is_thread_safe(&self) -> bool {
        matches!(
            self,
            InteriorMutabilityType::Arc
                | InteriorMutabilityType::Mutex
                | InteriorMutabilityType::RwLock
        )
    }

    /// Check if this type allows getting a value without borrowing.
    pub fn allows_copy_get(&self) -> bool {
        matches!(self, InteriorMutabilityType::Cell)
    }

    /// Check if this type uses dynamic borrow checking.
    pub fn is_dynamic_borrow(&self) -> bool {
        matches!(
            self,
            InteriorMutabilityType::RefCell
                | InteriorMutabilityType::Mutex
                | InteriorMutabilityType::RwLock
        )
    }

    /// Returns the method name for borrowing.
    pub fn borrow_method(&self) -> &'static str {
        match self {
            InteriorMutabilityType::Rc | InteriorMutabilityType::Arc => "borrow",
            InteriorMutabilityType::RefCell => "borrow",
            InteriorMutabilityType::Mutex => "lock",
            InteriorMutabilityType::RwLock => "read",
            InteriorMutabilityType::Cell => "get",
        }
    }

    /// Returns the method name for mutable borrowing.
    pub fn borrow_mut_method(&self) -> &'static str {
        match self {
            InteriorMutabilityType::Rc | InteriorMutabilityType::Arc => "borrow_mut",
            InteriorMutabilityType::RefCell => "borrow_mut",
            InteriorMutabilityType::Mutex => "lock",
            InteriorMutabilityType::RwLock => "write",
            InteriorMutabilityType::Cell => "set",
        }
    }
}

/// Tracks reference counts for Rc and Arc types.
#[derive(Debug, Clone)]
pub struct RefCount {
    /// Strong reference count
    pub strong: usize,
    /// Weak reference count
    pub weak: usize,
}

impl RefCount {
    pub fn new() -> Self {
        RefCount { strong: 1, weak: 0 }
    }

    pub fn clone(&mut self) {
        self.strong += 1;
    }

    pub fn downgrade(&mut self) {
        self.weak += 1;
    }

    pub fn drop(&mut self) -> bool {
        self.strong = self.strong.saturating_sub(1);
        self.strong == 0
    }

    pub fn weak_drop(&mut self) {
        self.weak = self.weak.saturating_sub(1);
    }

    pub fn can_drop(&self) -> bool {
        self.strong > 0
    }
}

impl Default for RefCount {
    fn default() -> Self {
        Self::new()
    }
}

/// Tracks active borrows in a RefCell-style dynamic borrow checker.
#[derive(Debug, Clone)]
pub enum DynamicBorrow {
    Shared(usize),
    Mutable(usize),
}

impl DynamicBorrow {
    /// Check if this borrow conflicts with another borrow.
    pub fn conflicts_with(&self, other: &DynamicBorrow) -> bool {
        match (self, other) {
            // Two shared borrows don't conflict
            (DynamicBorrow::Shared(_), DynamicBorrow::Shared(_)) => false,
            // Any borrow conflicts with a mutable borrow
            _ => true,
        }
    }
}

/// State of a dynamically borrowed value (RefCell-style).
#[derive(Debug, Clone)]
pub struct DynamicBorrowState {
    pub borrows: Vec<DynamicBorrow>,
}

impl DynamicBorrowState {
    pub fn new() -> Self {
        DynamicBorrowState {
            borrows: Vec::new(),
        }
    }

    /// Try to add a shared borrow. Returns error if there's an active mutable borrow.
    pub fn borrow(&mut self, step: usize) -> Result<(), String> {
        for borrow in &self.borrows {
            if matches!(borrow, DynamicBorrow::Mutable(_)) {
                return Err("cannot borrow as shared: already borrowed as mutable".to_string());
            }
        }
        self.borrows.push(DynamicBorrow::Shared(step));
        Ok(())
    }

    /// Try to add a mutable borrow. Returns error if there are any active borrows.
    pub fn borrow_mut(&mut self, step: usize) -> Result<(), String> {
        if !self.borrows.is_empty() {
            return Err("cannot borrow as mutable: another borrow is active".to_string());
        }
        self.borrows.push(DynamicBorrow::Mutable(step));
        Ok(())
    }

    /// Release a borrow at the given step.
    pub fn release(&mut self, step: usize) {
        self.borrows.retain(|b| match b {
            DynamicBorrow::Shared(s) | DynamicBorrow::Mutable(s) => *s != step,
        });
    }

    /// Check if there are any active borrows.
    pub fn has_borrows(&self) -> bool {
        !self.borrows.is_empty()
    }

    /// Get the count of active borrows.
    pub fn borrow_count(&self) -> usize {
        self.borrows.len()
    }
}

impl Default for DynamicBorrowState {
    fn default() -> Self {
        Self::new()
    }
}

/// Tracks interior mutability types and their states during borrow checking.
#[derive(Debug, Default)]
pub struct InteriorMutabilityTracker {
    /// Map from variable name to its interior mutability type
    types: HashMap<String, InteriorMutabilityType>,
    /// Reference counts for Rc/Arc
    ref_counts: HashMap<String, RefCount>,
    /// Dynamic borrow states for RefCell/Mutex/RwLock
    dynamic_borrows: HashMap<String, DynamicBorrowState>,
}

impl InteriorMutabilityTracker {
    pub fn new() -> Self {
        InteriorMutabilityTracker {
            types: HashMap::new(),
            ref_counts: HashMap::new(),
            dynamic_borrows: HashMap::new(),
        }
    }

    /// Register a variable with interior mutability.
    pub fn register(&mut self, name: &str, immut_type: InteriorMutabilityType) {
        self.types.insert(name.to_string(), immut_type.clone());

        // Initialize reference counts for Rc/Arc
        if matches!(
            immut_type,
            InteriorMutabilityType::Rc | InteriorMutabilityType::Arc
        ) {
            self.ref_counts.insert(name.to_string(), RefCount::new());
        }

        // Initialize dynamic borrow state for RefCell/Mutex/RwLock
        if immut_type.is_dynamic_borrow() {
            self.dynamic_borrows
                .insert(name.to_string(), DynamicBorrowState::new());
        }
    }

    /// Check if a variable has interior mutability.
    pub fn has_interior_mutability(&self, name: &str) -> bool {
        self.types.contains_key(name)
    }

    /// Get the interior mutability type of a variable.
    pub fn get_type(&self, name: &str) -> Option<&InteriorMutabilityType> {
        self.types.get(name)
    }

    /// Check if a type allows mutation through shared reference.
    pub fn allows_mut_through_shared(&self, name: &str) -> bool {
        match self.get_type(name) {
            Some(InteriorMutabilityType::Cell) => true,
            Some(InteriorMutabilityType::RefCell) => true,
            Some(InteriorMutabilityType::Mutex) => true,
            Some(InteriorMutabilityType::RwLock) => true,
            _ => false,
        }
    }

    /// Clone the reference count for a Rc/Arc.
    pub fn clone_ref(&mut self, name: &str) -> Result<(), String> {
        if let Some(rc) = self.ref_counts.get_mut(name) {
            rc.clone();
            Ok(())
        } else {
            Err(format!("no reference count found for {}", name))
        }
    }

    /// Drop a Rc/Arc reference.
    pub fn drop_ref(&mut self, name: &str) -> bool {
        if let Some(rc) = self.ref_counts.get_mut(name) {
            rc.drop()
        } else {
            false
        }
    }

    /// Try to borrow from a RefCell-style type.
    pub fn try_borrow(&mut self, name: &str, mutable: bool, step: usize) -> Result<(), String> {
        if let Some(state) = self.dynamic_borrows.get_mut(name) {
            if mutable {
                state.borrow_mut(step)
            } else {
                state.borrow(step)
            }
        } else {
            Err(format!("{} is not a dynamically borrowed type", name))
        }
    }

    /// Release a borrow.
    pub fn release_borrow(&mut self, name: &str, step: usize) {
        if let Some(state) = self.dynamic_borrows.get_mut(name) {
            state.release(step);
        }
    }

    /// Check if a value can be accessed at the current point.
    pub fn can_access(&self, name: &str) -> bool {
        if let Some(state) = self.dynamic_borrows.get(name) {
            !state.has_borrows()
        } else {
            true
        }
    }

    /// Get active borrow info for debugging/error messages.
    pub fn get_borrow_info(&self, name: &str) -> Option<String> {
        self.dynamic_borrows.get(name).map(|state| {
            let shared = state
                .borrows
                .iter()
                .filter(|b| matches!(b, DynamicBorrow::Shared(_)))
                .count();
            let mutable = state
                .borrows
                .iter()
                .filter(|b| matches!(b, DynamicBorrow::Mutable(_)))
                .count();
            format!("{{shared: {}, mutable: {}}}", shared, mutable)
        })
    }

    /// Check if the type allows a move (even if borrowed).
    /// Interior mutability types can often be moved/cloned even while borrowed.
    pub fn allows_move_while_borrowed(&self, name: &str) -> bool {
        match self.get_type(name) {
            Some(InteriorMutabilityType::Rc) => true, // Rc can be cloned
            Some(InteriorMutabilityType::Arc) => true, // Arc can be cloned
            _ => false,
        }
    }
}

/// Helper to determine if a type annotation indicates interior mutability.
pub fn parse_interior_mutability_type(type_name: &str) -> Option<InteriorMutabilityType> {
    match type_name.trim() {
        "Rc" | "rc" => Some(InteriorMutabilityType::Rc),
        "Arc" | "arc" => Some(InteriorMutabilityType::Arc),
        "Cell" | "cell" => Some(InteriorMutabilityType::Cell),
        "RefCell" | "refcell" => Some(InteriorMutabilityType::RefCell),
        "Mutex" | "mutex" => Some(InteriorMutabilityType::Mutex),
        "RwLock" | "rwlock" => Some(InteriorMutabilityType::RwLock),
        s if s.starts_with("Rc<") => Some(InteriorMutabilityType::Rc),
        s if s.starts_with("Arc<") => Some(InteriorMutabilityType::Arc),
        s if s.starts_with("Cell<") => Some(InteriorMutabilityType::Cell),
        s if s.starts_with("RefCell<") => Some(InteriorMutabilityType::RefCell),
        s if s.starts_with("Mutex<") => Some(InteriorMutabilityType::Mutex),
        s if s.starts_with("RwLock<") => Some(InteriorMutabilityType::RwLock),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ref_count() {
        let mut rc = RefCount::new();
        assert_eq!(rc.strong, 1);

        rc.clone();
        assert_eq!(rc.strong, 2);

        assert!(!rc.drop());
        assert_eq!(rc.strong, 1);

        assert!(!rc.drop());
        assert_eq!(rc.strong, 0);
    }

    #[test]
    fn test_dynamic_borrow_shared() {
        let mut state = DynamicBorrowState::new();
        assert!(state.borrow(1).is_ok());
        assert!(state.borrow(2).is_ok());
        assert_eq!(state.borrow_count(), 2);

        state.release(1);
        assert_eq!(state.borrow_count(), 1);
    }

    #[test]
    fn test_dynamic_borrow_mutable() {
        let mut state = DynamicBorrowState::new();
        assert!(state.borrow_mut(1).is_ok());
        assert!(state.borrow(2).is_err()); // Can't borrow shared while mutable
        assert!(state.borrow_mut(3).is_err()); // Can't borrow mutable while mutable

        state.release(1);
        assert!(state.borrow(2).is_ok());
    }

    #[test]
    fn test_parse_interior_mutability() {
        assert!(matches!(
            parse_interior_mutability_type("Rc<T>"),
            Some(InteriorMutabilityType::Rc)
        ));
        assert!(matches!(
            parse_interior_mutability_type("Arc<T>"),
            Some(InteriorMutabilityType::Arc)
        ));
        assert!(matches!(
            parse_interior_mutability_type("RefCell<i32>"),
            Some(InteriorMutabilityType::RefCell)
        ));
        assert!(matches!(
            parse_interior_mutability_type("Cell<bool>"),
            Some(InteriorMutabilityType::Cell)
        ));
    }
}
