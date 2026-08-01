use crate::ownership::ownership_graph::VarId;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BorrowKind {
    Shared,
    Mutable,
}

impl BorrowKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            BorrowKind::Shared => "shared",
            BorrowKind::Mutable => "mutable",
        }
    }
}

impl std::fmt::Display for BorrowKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct BorrowInterval {
    pub kind: BorrowKind,
    pub start_step: usize,
    pub end_step: usize,
    pub borrower: VarId,
}

#[derive(Debug, Default)]
pub struct BorrowTracker {
    pub borrows: HashMap<VarId, Vec<BorrowInterval>>,
}

impl BorrowTracker {
    pub fn new() -> Self {
        BorrowTracker {
            borrows: HashMap::new(),
        }
    }

    pub fn add_borrow(&mut self, owner: &str, borrower: &str, kind: BorrowKind, start: usize, end: usize) {
        let entry = self.borrows.entry(VarId(owner.to_string())).or_insert_with(Vec::new);
        entry.push(BorrowInterval {
            kind,
            start_step: start,
            end_step: end,
            borrower: VarId(borrower.to_string()),
        });
    }

    pub fn get_borrows(&self, owner: &str) -> Option<&Vec<BorrowInterval>> {
        self.borrows.get(&VarId(owner.to_string()))
    }
}
