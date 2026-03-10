use crate::ownership::borrow_intervals::{BorrowTracker, BorrowKind, BorrowInterval};

pub struct AliasAnalysis;

impl AliasAnalysis {
    /// Checks for overlapping mutable borrows or mixed mutable/shared borrows.
    pub fn check_conflicts(tracker: &BorrowTracker) -> Result<(), (String, BorrowInterval, BorrowInterval)> {
        for (owner, intervals) in &tracker.borrows {
            for i in 0..intervals.len() {
                for j in (i + 1)..intervals.len() {
                    let a = &intervals[i];
                    let b = &intervals[j];

                    // Check for overlap
                    // Overlap if max(start_a, start_b) <= min(end_a, end_b)
                    let start = std::cmp::max(a.start_step, b.start_step);
                    let end = std::cmp::min(a.end_step, b.end_step);

                    if start <= end {
                        // There's an overlap. Is it a conflict?
                        // Two shared borrows are fine. Anything else is a conflict.
                        if matches!(a.kind, BorrowKind::Mutable) || matches!(b.kind, BorrowKind::Mutable) {
                            return Err((owner.0.clone(), a.clone(), b.clone()));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
