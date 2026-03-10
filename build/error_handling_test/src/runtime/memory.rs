/// WCLANG Ultimate Runtime - Memory & Safety Module
/// Implements Rust-like ownership, borrowing, and RAII

use std::sync::atomic::{AtomicUsize, Ordering};
use std::cell::RefCell;
use std::collections::HashMap;

// ============================================================================
// Memory Ownership System
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnershipState {
    Owned,
    Borrowed,
    MutBorrowed,
    Moved,
    Dropped,
}

/// Tracks ownership state for runtime safety checks
pub struct OwnershipTracker {
    states: RefCell<HashMap<usize, OwnershipState>>,
    borrow_counts: RefCell<HashMap<usize, usize>>,
}

impl OwnershipTracker {
    pub fn new() -> Self {
        OwnershipTracker {
            states: RefCell::new(HashMap::new()),
            borrow_counts: RefCell::new(HashMap::new()),
        }
    }

    pub fn register(&self, id: usize) {
        self.states.borrow_mut().insert(id, OwnershipState::Owned);
        self.borrow_counts.borrow_mut().insert(id, 0);
    }

    pub fn borrow(&self, id: usize) -> Result<(), &'static str> {
        let state = *self.states.borrow().get(&id).unwrap_or(&OwnershipState::Dropped);
        match state {
            OwnershipState::Owned | OwnershipState::Borrowed => {
                *self.borrow_counts.borrow_mut().entry(id).or_insert(0) += 1;
                self.states.borrow_mut().insert(id, OwnershipState::Borrowed);
                Ok(())
            }
            OwnershipState::MutBorrowed => Err("Cannot borrow: already mutably borrowed"),
            OwnershipState::Moved => Err("Cannot borrow: value has been moved"),
            OwnershipState::Dropped => Err("Cannot borrow: value has been dropped"),
        }
    }

    pub fn borrow_mut(&self, id: usize) -> Result<(), &'static str> {
        let state = *self.states.borrow().get(&id).unwrap_or(&OwnershipState::Dropped);
        let count = *self.borrow_counts.borrow().get(&id).unwrap_or(&0);
        
        match state {
            OwnershipState::Owned if count == 0 => {
                self.states.borrow_mut().insert(id, OwnershipState::MutBorrowed);
                Ok(())
            }
            OwnershipState::Owned => Err("Cannot mutably borrow: active borrows exist"),
            OwnershipState::Borrowed => Err("Cannot mutably borrow: active borrows exist"),
            OwnershipState::MutBorrowed => Err("Cannot mutably borrow: already mutably borrowed"),
            OwnershipState::Moved => Err("Cannot borrow: value has been moved"),
            OwnershipState::Dropped => Err("Cannot borrow: value has been dropped"),
        }
    }

    pub fn do_move(&self, id: usize) -> Result<(), &'static str> {
        let state = *self.states.borrow().get(&id).unwrap_or(&OwnershipState::Dropped);
        match state {
            OwnershipState::Owned => {
                self.states.borrow_mut().insert(id, OwnershipState::Moved);
                Ok(())
            }
            _ => Err("Cannot move: value is borrowed or already moved"),
        }
    }

    pub fn drop(&self, id: usize) {
        self.states.borrow_mut().insert(id, OwnershipState::Dropped);
    }
}

thread_local! {
    static OWNERSHIP: OwnershipTracker = OwnershipTracker::new();
}

// ============================================================================
// RAII / Defer System
// ============================================================================

pub struct DeferGuard<F: FnOnce()> {
    cleanup: Option<F>,
}

impl<F: FnOnce()> DeferGuard<F> {
    pub fn new(f: F) -> Self {
        DeferGuard { cleanup: Some(f) }
    }
}

impl<F: FnOnce()> Drop for DeferGuard<F> {
    fn drop(&mut self) {
        if let Some(f) = self.cleanup.take() {
            f();
        }
    }
}

#[macro_export]
macro_rules! defer {
    ($($body:tt)*) => {
        let _guard = $crate::memory::DeferGuard::new(|| { $($body)* });
    };
}

// ============================================================================
// Lifetime Tracking (Compile-time representation)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Lifetime {
    pub name: String,
    pub scope_id: usize,
}

impl Lifetime {
    pub fn static_lifetime() -> Self {
        Lifetime { name: "'static".to_string(), scope_id: 0 }
    }

    pub fn anonymous(scope_id: usize) -> Self {
        Lifetime { name: format!("'_{}", scope_id), scope_id }
    }
}

// ============================================================================
// Thread Safety Markers (Send/Sync equivalent)
// ============================================================================

pub trait WCSend: Send {}
pub trait WCSync: Sync {}

// Auto-implement for types that are already Send/Sync
impl<T: Send> WCSend for T {}
impl<T: Sync> WCSync for T {}

/// Marker for types that are NOT thread-safe
pub struct NotThreadSafe {
    _marker: std::marker::PhantomData<*const ()>,
}

// ============================================================================
// C ABI Exports
// ============================================================================

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

#[no_mangle]
pub extern "C" fn wc_memory_register() -> usize {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    OWNERSHIP.with(|o| o.register(id));
    id
}

#[no_mangle]
pub extern "C" fn wc_memory_borrow(id: usize) -> i32 {
    OWNERSHIP.with(|o| match o.borrow(id) {
        Ok(()) => 0,
        Err(_) => -1,
    })
}

#[no_mangle]
pub extern "C" fn wc_memory_borrow_mut(id: usize) -> i32 {
    OWNERSHIP.with(|o| match o.borrow_mut(id) {
        Ok(()) => 0,
        Err(_) => -1,
    })
}

#[no_mangle]
pub extern "C" fn wc_memory_move(id: usize) -> i32 {
    OWNERSHIP.with(|o| match o.do_move(id) {
        Ok(()) => 0,
        Err(_) => -1,
    })
}

#[no_mangle]
pub extern "C" fn wc_memory_drop(id: usize) {
    OWNERSHIP.with(|o| o.drop(id));
}
