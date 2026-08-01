//! Bump/arena allocator for short-lived compiler data structures.
//!
//! The arena hands out owned values that callers move out as needed and
//! can drop all together via [`reset`]. We deliberately do NOT expose
//! shared references that escape the arena, because the parser/IR
//! mostly contains self-referential nodes that prefer `Box<T>`.
//!
//! Use cases inside WClang:
//!
//! * Diagnostic payloads stored while the front/mid-end is running.
//! * Scratch storage for typed hash tables that are rebuilt every pass.
//! * Benchmarks: stop using `Vec<Box<Node>>` and instead push into an arena.
//!
//! ```ignore
//! let mut arena: Arena<MyNode> = Arena::new();
//! arena.push(MyNode { .. });
//! arena.reset();
//! ```

/// A simple, non-copying arena.
pub struct Arena<T> {
    storage: Vec<T>,
    len: usize,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Arena<T> {
    /// Create an empty arena.
    pub fn new() -> Self {
        Self {
            storage: Vec::new(),
            len: 0,
        }
    }

    /// Create an arena with the given capacity (number of elements).
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            storage: Vec::with_capacity(cap),
            len: 0,
        }
    }

    /// Number of elements currently parked in the arena.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` iff the arena currently holds no elements.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Capacity of the underlying buffer.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.storage.capacity()
    }

    /// Append a value. Returns the insertion index for callers that want
    /// to keep a numeric handle instead of a reference.
    pub fn push(&mut self, value: T) -> usize {
        let idx = self.storage.len();
        self.storage.push(value);
        self.len += 1;
        idx
    }

    /// Borrow the element at the given insertion index.
    pub fn get(&self, idx: usize) -> Option<&T> {
        self.storage.get(idx)
    }

    /// Mutably borrow the element at the given insertion index.
    pub fn get_mut(&mut self, idx: usize) -> Option<&mut T> {
        self.storage.get_mut(idx)
    }

    /// Iterate live elements (does not include any slot cleared by [`reset`]).
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.storage.iter()
    }

    /// Drop every element but keep the underlying capacity.
    pub fn reset(&mut self) {
        self.storage.clear();
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    struct Node {
        v: i64,
        label: &'static str,
    }

    #[test]
    fn push_and_reset() {
        let mut a: Arena<Node> = Arena::with_capacity(4);
        let i1 = a.push(Node { v: 1, label: "a" });
        let i2 = a.push(Node { v: 2, label: "b" });
        assert_eq!(a.get(i1).unwrap().v, 1);
        assert_eq!(a.get(i2).unwrap().v, 2);
        assert_eq!(a.len(), 2);

        a.reset();
        assert_eq!(a.len(), 0);
        assert!(a.is_empty());

        let i3 = a.push(Node { v: 3, label: "c" });
        assert_eq!(a.get(i3).unwrap().v, 3);
    }
}
