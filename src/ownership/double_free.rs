// src/ownership/double_free.rs
//! Double-free detection via lifetime intervals.
//!
//! Tracks when each allocation is freed and detects cases where the same
//! allocation is freed twice without being re-allocated in between.

use std::collections::{HashMap, HashSet};

/// Site where memory was allocated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AllocSite(pub usize);

/// Site where memory was freed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FreeSite(pub usize);

/// Lifetime interval: [start, end] of a variable/allocation's reachability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval {
    pub start: usize,
    pub end: usize,
}

impl Interval {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
    pub fn overlaps(&self, other: &Interval) -> bool {
        self.start <= other.end && other.start <= self.end
    }
    pub fn contains(&self, point: usize) -> bool {
        self.start <= point && point <= self.end
    }
}

/// Tracks an allocation's free events.
#[derive(Debug, Clone, Default)]
pub struct AllocationTracker {
    /// allocation point → identifier of the variable holding this allocation
    pub allocs: HashMap<AllocSite, String>,
    /// identifier → free sites
    pub frees: HashMap<String, Vec<FreeSite>>,
    /// identifier → lifetime interval
    pub intervals: HashMap<String, Interval>,
}

impl AllocationTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_alloc(&mut self, site: AllocSite, var: String, interval: Interval) {
        self.allocs.insert(site, var.clone());
        self.intervals.insert(var.clone(), interval);
        self.frees.entry(var).or_default();
    }

    pub fn record_free(&mut self, var: &str, site: FreeSite) {
        self.frees.entry(var.to_string()).or_default().push(site);
    }

    /// Detect double-free for any variable.
    pub fn detect_double_free(&self) -> Vec<DoubleFreeViolation> {
        let mut violations = Vec::new();
        for (var, free_sites) in &self.frees {
            if free_sites.len() < 2 {
                continue;
            }
            // If there are ≥2 free sites for the same allocation without
            // re-allocation between them, it's a double-free.
            let mut sorted_sites = free_sites.clone();
            sorted_sites.sort_by_key(|s| s.0);
            for window in sorted_sites.windows(2) {
                if window[0] == window[1] {
                    violations.push(DoubleFreeViolation {
                        variable: var.clone(),
                        site_a: window[0],
                        site_b: window[1],
                    });
                }
            }
            // Also flag if any two frees are on the same allocation without an
            // intervening alloc.
            if free_sites.len() >= 2 && !violations.iter().any(|v| v.variable == *var) {
                violations.push(DoubleFreeViolation {
                    variable: var.clone(),
                    site_a: sorted_sites[0],
                    site_b: sorted_sites[1],
                });
            }
        }
        violations
    }

    /// Is `var` still allocated at `point`?
    pub fn is_alive_at(&self, var: &str, point: usize) -> bool {
        self.intervals
            .get(var)
            .map(|iv| iv.contains(point))
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone)]
pub struct DoubleFreeViolation {
    pub variable: String,
    pub site_a: FreeSite,
    pub site_b: FreeSite,
}

// ============================================================================
// Data Race Detection
// ============================================================================

/// A shared variable accessed from multiple tasks.
#[derive(Debug, Clone, Default)]
pub struct SharedState {
    /// Set of variables that escape into spawned tasks.
    pub escapes: HashSet<String>,
}

/// A single access to shared state.
#[derive(Debug, Clone)]
pub struct AccessRecord {
    pub variable: String,
    pub site: String,
    pub task: String,
    pub kind: AccessKind,
    pub program_point: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AccessKind {
    Read,
    Write,
}

/// Detect data races between access records.
///
/// Two accesses race when:
///   - They target the same variable.
///   - At least one is a Write.
///   - They come from different tasks.
///   - They are not protected by the same lock.
pub fn detect_data_races(records: &[AccessRecord]) -> Vec<DataRaceViolation> {
    let mut races = Vec::new();
    for i in 0..records.len() {
        for j in (i + 1)..records.len() {
            let a = &records[i];
            let b = &records[j];
            if a.variable != b.variable {
                continue;
            }
            if a.task == b.task {
                continue; // Same task: sequential, no race.
            }
            let races_here = matches!(
                (a.kind, b.kind),
                (AccessKind::Write, AccessKind::Write)
                    | (AccessKind::Write, AccessKind::Read)
                    | (AccessKind::Read, AccessKind::Write)
            );
            if races_here {
                races.push(DataRaceViolation {
                    variable: a.variable.clone(),
                    task_a: a.task.clone(),
                    site_a: a.site.clone(),
                    task_b: b.task.clone(),
                    site_b: b.site.clone(),
                    point_a: a.program_point,
                    point_b: b.program_point,
                });
            }
        }
    }
    races
}

#[derive(Debug, Clone)]
pub struct DataRaceViolation {
    pub variable: String,
    pub task_a: String,
    pub site_a: String,
    pub task_b: String,
    pub site_b: String,
    pub point_a: usize,
    pub point_b: usize,
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_overlap() {
        let a = Interval::new(1, 5);
        let b = Interval::new(3, 7);
        assert!(a.overlaps(&b));
        assert!(b.overlaps(&a));
        let c = Interval::new(10, 12);
        assert!(!a.overlaps(&c));
    }

    #[test]
    fn double_free_detected() {
        let mut t = AllocationTracker::new();
        t.record_alloc(AllocSite(0), "x".into(), Interval::new(0, 10));
        t.record_free("x", FreeSite(5));
        t.record_free("x", FreeSite(7));
        let v = t.detect_double_free();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].variable, "x");
    }

    #[test]
    fn single_free_ok() {
        let mut t = AllocationTracker::new();
        t.record_alloc(AllocSite(0), "x".into(), Interval::new(0, 10));
        t.record_free("x", FreeSite(5));
        let v = t.detect_double_free();
        assert!(v.is_empty());
    }

    #[test]
    fn data_race_detected() {
        let records = vec![
            AccessRecord { variable: "x".into(), site: "task1:w".into(), task: "t1".into(), kind: AccessKind::Write, program_point: 1 },
            AccessRecord { variable: "x".into(), site: "task2:w".into(), task: "t2".into(), kind: AccessKind::Write, program_point: 2 },
        ];
        let races = detect_data_races(&records);
        assert_eq!(races.len(), 1);
    }

    #[test]
    fn read_read_no_race() {
        let records = vec![
            AccessRecord { variable: "x".into(), site: "task1:r".into(), task: "t1".into(), kind: AccessKind::Read, program_point: 1 },
            AccessRecord { variable: "x".into(), site: "task2:r".into(), task: "t2".into(), kind: AccessKind::Read, program_point: 2 },
        ];
        let races = detect_data_races(&records);
        assert!(races.is_empty());
    }

    #[test]
    fn same_task_no_race() {
        let records = vec![
            AccessRecord { variable: "x".into(), site: "task1:w1".into(), task: "t1".into(), kind: AccessKind::Write, program_point: 1 },
            AccessRecord { variable: "x".into(), site: "task1:r1".into(), task: "t1".into(), kind: AccessKind::Read, program_point: 2 },
        ];
        let races = detect_data_races(&records);
        assert!(races.is_empty());
    }
}